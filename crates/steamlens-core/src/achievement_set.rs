use std::collections::{HashMap, HashSet};

use steamlens_vdf::{KeyValuePair, Value};

use crate::error::SteamError;
use crate::ipc::AchievementSet;
use crate::stat_schema::load_schema_root;

#[derive(Debug, Clone, PartialEq, Eq)]
struct SetDescriptor {
    id: i32,
    name: String,
    dlc_app_id: Option<u32>,
    order: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AchievementSetLayout {
    sets: Vec<SetDescriptor>,
    membership: HashMap<String, i32>,
}

impl AchievementSetLayout {
    pub(crate) fn load(app_id: u32) -> Result<Self, SteamError> {
        Ok(load_schema_root(app_id)?
            .map(|root| extract_layout(&root, app_id))
            .unwrap_or_default())
    }

    /// `None` means Base Game: the achievement has no group, or its group is unknown or empty.
    pub fn set_id_of(&self, api_name: &str) -> Option<i32> {
        self.membership.get(api_name).copied()
    }

    /// Sets are sorted by `(order, id)`; a set without a DLC app id is always owned.
    pub fn resolve_sets(&self, is_owned: impl Fn(u32) -> bool) -> Vec<AchievementSet> {
        let mut counts: HashMap<i32, u32> = HashMap::new();
        for id in self.membership.values() {
            *counts.entry(*id).or_default() += 1;
        }
        self.sets
            .iter()
            .map(|set| AchievementSet {
                id: set.id,
                name: set.name.clone(),
                dlc_app_id: set.dlc_app_id,
                order: set.order,
                is_owned: set.dlc_app_id.is_none_or(&is_owned),
                achievement_count: counts.get(&set.id).copied().unwrap_or(0),
            })
            .collect()
    }
}

fn child<'a>(pairs: &'a [KeyValuePair], key: &str) -> Option<&'a Value> {
    pairs.iter().find(|p| p.key == key).map(|p| &p.value)
}

fn resolve_name(id: i32, names: Option<&[KeyValuePair]>) -> String {
    let non_empty = |value: &Value| value.as_str().filter(|s| !s.is_empty()).map(str::to_owned);
    names
        .and_then(|pairs| {
            child(pairs, "english").and_then(non_empty).or_else(|| {
                pairs
                    .iter()
                    .filter(|p| p.key != "token")
                    .find_map(|p| non_empty(&p.value))
            })
        })
        .unwrap_or_else(|| format!("Set {id}"))
}

fn parse_group(pair: &KeyValuePair) -> Option<SetDescriptor> {
    let id = pair.key.parse::<i32>().ok()?;
    let fields = pair.value.as_section()?;
    let names = child(fields, "name").and_then(Value::as_section);
    Some(SetDescriptor {
        id,
        name: resolve_name(id, names),
        dlc_app_id: child(fields, "dlcappid")
            .and_then(Value::as_i32)
            .and_then(|v| u32::try_from(v).ok())
            .filter(|v| *v != 0),
        order: child(fields, "order").and_then(Value::as_i32).unwrap_or(0),
    })
}

fn extract_layout(root: &Value, app_id: u32) -> AchievementSetLayout {
    let mut groups: HashMap<i32, SetDescriptor> = HashMap::new();
    if let Some(pairs) = root
        .get(&format!("{app_id}/groups"))
        .and_then(Value::as_section)
    {
        for descriptor in pairs.iter().filter_map(parse_group) {
            groups.entry(descriptor.id).or_insert(descriptor);
        }
    }

    let mut membership: HashMap<String, i32> = HashMap::new();
    if let Some(stats) = root
        .get(&format!("{app_id}/stats"))
        .and_then(Value::as_section)
    {
        for stat in stats {
            let Some(fields) = stat.value.as_section() else {
                continue;
            };
            if child(fields, "type").and_then(Value::as_str) != Some("ACHIEVEMENTS") {
                continue;
            }
            let Some(bits) = child(fields, "bits").and_then(Value::as_section) else {
                continue;
            };
            for bit in bits {
                let Some(bit_fields) = bit.value.as_section() else {
                    continue;
                };
                let Some(name) = child(bit_fields, "name")
                    .and_then(Value::as_str)
                    .filter(|n| !n.is_empty())
                else {
                    continue;
                };
                let Some(group_id) = child(bit_fields, "groupid").and_then(Value::as_i32) else {
                    continue;
                };
                if groups.contains_key(&group_id) {
                    membership.insert(name.to_owned(), group_id);
                } else {
                    tracing::trace!(achievement = name, group_id, "unknown achievement group");
                }
            }
        }
    }

    let populated: HashSet<i32> = membership.values().copied().collect();
    let mut sets: Vec<SetDescriptor> = groups
        .into_values()
        .filter(|set| populated.contains(&set.id))
        .collect();
    sets.sort_by_key(|set| (set.order, set.id));

    AchievementSetLayout { sets, membership }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(key: &str, value: Value) -> KeyValuePair {
        KeyValuePair {
            key: key.to_owned(),
            value,
        }
    }

    fn section(key: &str, children: Vec<KeyValuePair>) -> KeyValuePair {
        pair(key, Value::Section(children))
    }

    fn text(key: &str, value: &str) -> KeyValuePair {
        pair(key, Value::String(value.to_owned()))
    }

    fn int(key: &str, value: i32) -> KeyValuePair {
        pair(key, Value::Int32(value))
    }

    fn group(id: i32, english: Option<&str>, order: i32, dlc: Option<i32>) -> KeyValuePair {
        let mut names = vec![text("token", "SET_TOKEN")];
        if let Some(name) = english {
            names.push(text("english", name));
        }
        let mut fields = vec![section("name", names), int("order", order)];
        if let Some(dlc) = dlc {
            fields.push(int("dlcappid", dlc));
        }
        section(&id.to_string(), fields)
    }

    fn bit(index: usize, name: &str, group_id: Option<i32>) -> KeyValuePair {
        let mut fields = vec![text("name", name)];
        if let Some(group_id) = group_id {
            fields.push(int("groupid", group_id));
        }
        section(&index.to_string(), fields)
    }

    fn schema(groups: Vec<KeyValuePair>, bits: Vec<KeyValuePair>) -> Value {
        let mut app = Vec::new();
        if !groups.is_empty() {
            app.push(section("groups", groups));
        }
        app.push(section(
            "stats",
            vec![
                section(
                    "1",
                    vec![
                        text("type", "INT"),
                        text("name", "counter"),
                        int("groupid", 1),
                    ],
                ),
                section(
                    "2",
                    vec![text("type", "ACHIEVEMENTS"), section("bits", bits)],
                ),
            ],
        ));
        Value::Section(vec![section("42", app)])
    }

    fn ids(layout: &AchievementSetLayout) -> Vec<i32> {
        layout.resolve_sets(|_| true).iter().map(|s| s.id).collect()
    }

    #[test]
    fn no_groups_yields_empty_layout() {
        let layout = extract_layout(&schema(vec![], vec![bit(0, "A", None)]), 42);
        assert!(layout.resolve_sets(|_| true).is_empty());
        assert_eq!(layout.set_id_of("A"), None);
    }

    #[test]
    fn missing_sections_yield_empty_layout() {
        let root = Value::Section(vec![section("42", vec![])]);
        assert_eq!(extract_layout(&root, 42), AchievementSetLayout::default());
        assert_eq!(
            extract_layout(&Value::Section(vec![]), 42),
            AchievementSetLayout::default()
        );
    }

    #[test]
    fn groups_with_and_without_dlc() {
        let root = schema(
            vec![
                group(1, Some("Extra"), 1, None),
                group(2, Some("Paid"), 2, Some(777)),
            ],
            vec![
                bit(0, "BASE", None),
                bit(1, "FREE", Some(1)),
                bit(2, "DLC", Some(2)),
            ],
        );
        let layout = extract_layout(&root, 42);
        let sets = layout.resolve_sets(|dlc| dlc != 777);
        assert_eq!(sets.len(), 2);
        assert_eq!(sets[0].dlc_app_id, None);
        assert!(sets[0].is_owned);
        assert_eq!(sets[1].dlc_app_id, Some(777));
        assert!(!sets[1].is_owned);
        assert!(layout.resolve_sets(|_| true)[1].is_owned);
        assert_eq!(layout.set_id_of("BASE"), None);
        assert_eq!(layout.set_id_of("FREE"), Some(1));
        assert_eq!(layout.set_id_of("DLC"), Some(2));
    }

    #[test]
    fn member_count_follows_schema_membership() {
        let root = schema(
            vec![
                group(1, Some("Extra"), 1, None),
                group(2, Some("Paid"), 2, Some(777)),
            ],
            vec![
                bit(0, "BASE", None),
                bit(1, "F1", Some(1)),
                bit(2, "D1", Some(2)),
                bit(3, "D2", Some(2)),
                bit(4, "D3", Some(2)),
                bit(5, "LOST", Some(99)),
            ],
        );
        let counts: Vec<u32> = extract_layout(&root, 42)
            .resolve_sets(|_| true)
            .iter()
            .map(|s| s.achievement_count)
            .collect();
        assert_eq!(counts, vec![1, 3]);
    }

    #[test]
    fn unknown_group_falls_back_to_base() {
        let root = schema(
            vec![group(1, Some("Extra"), 0, None)],
            vec![bit(0, "A", Some(99)), bit(1, "B", Some(1))],
        );
        let layout = extract_layout(&root, 42);
        assert_eq!(layout.set_id_of("A"), None);
        assert_eq!(layout.set_id_of("B"), Some(1));
    }

    #[test]
    fn absent_pipe_id_has_no_set() {
        let root = schema(
            vec![group(1, Some("Extra"), 0, None)],
            vec![bit(0, "A", Some(1))],
        );
        assert_eq!(extract_layout(&root, 42).set_id_of("NOT_IN_SCHEMA"), None);
    }

    #[test]
    fn empty_group_is_omitted() {
        let root = schema(
            vec![
                group(1, Some("Used"), 0, None),
                group(2, Some("Empty"), 1, Some(5)),
            ],
            vec![bit(0, "A", Some(1))],
        );
        assert_eq!(ids(&extract_layout(&root, 42)), vec![1]);
    }

    #[test]
    fn group_id_zero_and_negative_ids_work() {
        let root = schema(
            vec![
                group(0, Some("Zero"), 0, None),
                group(-3, Some("Neg"), 0, None),
            ],
            vec![bit(0, "A", Some(0)), bit(1, "B", Some(-3))],
        );
        let layout = extract_layout(&root, 42);
        assert_eq!(layout.set_id_of("A"), Some(0));
        assert_eq!(layout.set_id_of("B"), Some(-3));
        assert_eq!(ids(&layout), vec![-3, 0]);
    }

    #[test]
    fn sorts_by_order_then_id_with_negative_and_zero_order() {
        let root = schema(
            vec![
                group(9, Some("A"), 2, None),
                group(5, Some("B"), 2, None),
                group(7, Some("C"), -1, None),
                group(3, Some("D"), 0, None),
            ],
            vec![
                bit(0, "a", Some(9)),
                bit(1, "b", Some(5)),
                bit(2, "c", Some(7)),
                bit(3, "d", Some(3)),
            ],
        );
        assert_eq!(ids(&extract_layout(&root, 42)), vec![7, 3, 5, 9]);
    }

    #[test]
    fn name_falls_back_to_other_language_then_placeholder() {
        let other_language = section(
            "1",
            vec![
                section("name", vec![text("token", "T"), text("german", "Zusatz")]),
                int("order", 0),
            ],
        );
        let no_names = section("2", vec![int("order", 1)]);
        let empty_english = section(
            "3",
            vec![
                section("name", vec![text("english", ""), text("token", "T")]),
                int("order", 2),
            ],
        );
        let root = schema(
            vec![other_language, no_names, empty_english],
            vec![
                bit(0, "a", Some(1)),
                bit(1, "b", Some(2)),
                bit(2, "c", Some(3)),
            ],
        );
        let names: Vec<String> = extract_layout(&root, 42)
            .resolve_sets(|_| true)
            .into_iter()
            .map(|s| s.name)
            .collect();
        assert_eq!(names, vec!["Zusatz", "Set 2", "Set 3"]);
    }

    #[test]
    fn english_wins_and_token_is_never_exposed() {
        let root = schema(
            vec![group(1, Some("Extra Content"), 0, None)],
            vec![bit(0, "a", Some(1))],
        );
        let sets = extract_layout(&root, 42).resolve_sets(|_| true);
        assert_eq!(sets[0].name, "Extra Content");

        let token_only = schema(vec![group(1, None, 0, None)], vec![bit(0, "a", Some(1))]);
        let sets = extract_layout(&token_only, 42).resolve_sets(|_| true);
        assert_eq!(sets[0].name, "Set 1");
    }

    #[test]
    fn non_achievement_stats_are_ignored() {
        let root = schema(
            vec![group(1, Some("Extra"), 0, None)],
            vec![bit(0, "A", None)],
        );
        let layout = extract_layout(&root, 42);
        assert_eq!(layout.set_id_of("counter"), None);
        assert!(layout.resolve_sets(|_| true).is_empty());
    }

    #[test]
    fn invalid_dlc_app_ids_are_treated_as_free() {
        let root = schema(
            vec![
                group(1, Some("Neg"), 0, Some(-5)),
                group(2, Some("Zero"), 1, Some(0)),
            ],
            vec![bit(0, "a", Some(1)), bit(1, "b", Some(2))],
        );
        let sets = extract_layout(&root, 42).resolve_sets(|_| false);
        assert!(sets.iter().all(|s| s.dlc_app_id.is_none() && s.is_owned));
    }
}
