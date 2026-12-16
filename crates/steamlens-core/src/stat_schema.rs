use std::io;
use std::path::PathBuf;

use steamlens_vdf::Value;

use crate::error::SteamError;
use crate::paths;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatKind {
    Int,
    Float,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StatDescriptor {
    pub name: String,
    pub display_name: Option<String>,
    pub kind: StatKind,
    pub max_value: Option<u64>,
    pub default_value: Option<i64>,
    pub min_value: Option<i64>,
}

pub(crate) fn load_schema_root(app_id: u32) -> Result<Option<Value>, SteamError> {
    let steam_root = paths::steam_install_root_candidates()
        .into_iter()
        .next()
        .unwrap_or_else(|| PathBuf::from("."));
    let path =
        paths::appcache_stats_dir(&steam_root).join(format!("UserGameStatsSchema_{app_id}.bin"));

    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Ok(None),
    };

    steamlens_vdf::parse(&bytes)
        .map(Some)
        .map_err(|source| SteamError::SchemaParseError { source })
}

pub(crate) fn load(app_id: u32) -> Result<Vec<StatDescriptor>, SteamError> {
    Ok(load_schema_root(app_id)?
        .map(|root| extract_stats(&root, app_id))
        .unwrap_or_default())
}

fn extract_stats(vdf_root: &Value, app_id: u32) -> Vec<StatDescriptor> {
    let path = format!("{app_id}/stats");
    let stats_section = match vdf_root.get(&path) {
        Some(value) => value,
        None => return Vec::new(),
    };

    let pairs = match stats_section.as_section() {
        Some(pairs) => pairs,
        None => return Vec::new(),
    };

    let mut descriptors = Vec::new();

    for stat_pair in pairs {
        let children = match stat_pair.value.as_section() {
            Some(children) => children,
            None => continue,
        };

        let type_str = children
            .iter()
            .find(|p| p.key == "type")
            .and_then(|p| p.value.as_str())
            .unwrap_or("");

        let kind = match type_str {
            "INT" => StatKind::Int,
            "FLOAT" => StatKind::Float,
            _ => continue,
        };

        let name = match children
            .iter()
            .find(|p| p.key == "name")
            .and_then(|p| p.value.as_str())
        {
            Some(name) if !name.is_empty() => name.to_owned(),
            _ => continue,
        };

        let max_value = children
            .iter()
            .find(|p| p.key == "max")
            .and_then(|p| p.value.as_i32())
            .map(|v| v as u64);

        let default_value = children
            .iter()
            .find(|p| p.key == "default")
            .and_then(|p| p.value.as_i32())
            .map(|v| v as i64);

        let min_value = children
            .iter()
            .find(|p| p.key == "min")
            .and_then(|p| p.value.as_i32())
            .map(|v| v as i64);

        let display_name = children
            .iter()
            .find(|p| p.key == "display")
            .and_then(|p| p.value.as_section())
            .and_then(|display_children| {
                display_children
                    .iter()
                    .find(|p| p.key == "name")
                    .and_then(|p| p.value.as_str())
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_owned())
            });

        descriptors.push(StatDescriptor {
            name,
            display_name,
            kind,
            max_value,
            default_value,
            min_value,
        });
    }

    descriptors
}

#[cfg(test)]
mod tests {
    use steamlens_vdf::{KeyValuePair, Value};

    use super::*;

    fn make_stat_entry(index: &str, type_str: &str, name: &str) -> KeyValuePair {
        KeyValuePair {
            key: index.to_owned(),
            value: Value::Section(vec![
                KeyValuePair {
                    key: "type".to_owned(),
                    value: Value::String(type_str.to_owned()),
                },
                KeyValuePair {
                    key: "name".to_owned(),
                    value: Value::String(name.to_owned()),
                },
            ]),
        }
    }

    fn make_schema_root(app_id: u32, stat_entries: Vec<KeyValuePair>) -> Value {
        Value::Section(vec![KeyValuePair {
            key: app_id.to_string(),
            value: Value::Section(vec![KeyValuePair {
                key: "stats".to_owned(),
                value: Value::Section(stat_entries),
            }]),
        }])
    }

    #[test]
    fn extract_int_and_float_skips_achievements() {
        let root = make_schema_root(
            105600,
            vec![
                make_stat_entry("0", "INT", "NumFishCaught"),
                make_stat_entry("1", "FLOAT", "TimeElapsed"),
                make_stat_entry("2", "ACHIEVEMENTS", "AchievBits"),
            ],
        );

        let stats = extract_stats(&root, 105600);
        assert_eq!(stats.len(), 2);
        assert_eq!(stats[0].name, "NumFishCaught");
        assert_eq!(stats[0].kind, StatKind::Int);
        assert_eq!(stats[1].name, "TimeElapsed");
        assert_eq!(stats[1].kind, StatKind::Float);
    }

    #[test]
    fn extract_optional_fields_present() {
        let root = make_schema_root(
            1,
            vec![KeyValuePair {
                key: "0".to_owned(),
                value: Value::Section(vec![
                    KeyValuePair {
                        key: "type".to_owned(),
                        value: Value::String("INT".to_owned()),
                    },
                    KeyValuePair {
                        key: "name".to_owned(),
                        value: Value::String("kills".to_owned()),
                    },
                    KeyValuePair {
                        key: "max".to_owned(),
                        value: Value::Int32(9999),
                    },
                    KeyValuePair {
                        key: "default".to_owned(),
                        value: Value::Int32(0),
                    },
                    KeyValuePair {
                        key: "min".to_owned(),
                        value: Value::Int32(-1),
                    },
                ]),
            }],
        );

        let stats = extract_stats(&root, 1);
        assert_eq!(stats.len(), 1);
        assert_eq!(stats[0].max_value, Some(9999));
        assert_eq!(stats[0].default_value, Some(0));
        assert_eq!(stats[0].min_value, Some(-1));
    }

    #[test]
    fn extract_optional_fields_absent() {
        let root = make_schema_root(99, vec![make_stat_entry("0", "INT", "score")]);
        let stats = extract_stats(&root, 99);
        assert_eq!(stats.len(), 1);
        assert!(stats[0].max_value.is_none());
        assert!(stats[0].default_value.is_none());
        assert!(stats[0].min_value.is_none());
    }

    #[test]
    fn extract_missing_app_section_returns_empty() {
        let root = Value::Section(vec![]);
        let stats = extract_stats(&root, 12345);
        assert!(stats.is_empty());
    }

    #[test]
    fn extract_skips_entry_with_empty_name() {
        let root = make_schema_root(
            1,
            vec![
                make_stat_entry("0", "INT", ""),
                make_stat_entry("1", "INT", "valid"),
            ],
        );
        let stats = extract_stats(&root, 1);
        assert_eq!(stats.len(), 1);
        assert_eq!(stats[0].name, "valid");
    }

    #[test]
    fn load_returns_empty_for_nonexistent_path() {
        let result = load(0xDEAD_BEEF);
        assert!(result.is_ok());
        assert!(result.unwrap().is_empty());
    }
}
