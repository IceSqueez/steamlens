use std::collections::HashMap;

use super::rarity::RarityTier;
use super::rows::AchievementRow;
use super::set_filter::SetFilter;
use super::set_summary::SetSummary;

const TIERS: [RarityTier; 5] = [
    RarityTier::Common,
    RarityTier::Uncommon,
    RarityTier::Rare,
    RarityTier::Mythical,
    RarityTier::Legendary,
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TierCounts {
    by_tier: [usize; 5],
    pub hidden: usize,
}

impl TierCounts {
    pub fn get(&self, tier: RarityTier) -> usize {
        TIERS
            .iter()
            .position(|&t| t == tier)
            .map_or(0, |i| self.by_tier[i])
    }
}

pub fn scoped_rows(
    achievements: &[AchievementRow],
    scope: SetFilter,
) -> impl Iterator<Item = &AchievementRow> {
    achievements.iter().filter(move |row| scope.matches(row))
}

pub fn scoped_tier_counts<'a>(
    rows: impl IntoIterator<Item = &'a AchievementRow>,
    tier_map: &HashMap<String, RarityTier>,
) -> TierCounts {
    let mut counts = TierCounts::default();
    for row in rows {
        if row.data.is_hidden {
            counts.hidden += 1;
        }
        if let Some(tier) = tier_map.get(&row.data.id)
            && let Some(i) = TIERS.iter().position(|t| t == tier)
        {
            counts.by_tier[i] += 1;
        }
    }
    counts
}

pub fn scope_set(scope: SetFilter, sets: &[SetSummary]) -> Option<&SetSummary> {
    match scope {
        SetFilter::All => None,
        SetFilter::Set(id) => sets.iter().find(|s| s.id == id),
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BulkCounts {
    pub unlock: usize,
    pub lock: usize,
    pub invert: usize,
}

pub fn bulk_counts(achievements: &[AchievementRow], visible: &[usize]) -> BulkCounts {
    let mut counts = BulkCounts::default();
    for row in visible.iter().filter_map(|&i| achievements.get(i)) {
        if row.data.permission != 0 {
            continue;
        }
        counts.invert += 1;
        if row.data.is_achieved {
            counts.lock += 1;
        } else {
            counts.unlock += 1;
        }
    }
    counts
}

pub const UNOWNED_DLC_NOTE: &str = "DLC not owned \u{2014} Steam may ignore these changes";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BulkLabels {
    pub unlock: String,
    pub lock: String,
    pub invert: String,
    pub scope_caption: Option<String>,
    pub note: Option<&'static str>,
}

pub fn bulk_labels(scope: Option<&SetSummary>, counts: BulkCounts, offline: bool) -> BulkLabels {
    match scope {
        None => BulkLabels {
            unlock: "Unlock all".to_owned(),
            lock: "Lock all".to_owned(),
            invert: "Invert".to_owned(),
            scope_caption: None,
            note: None,
        },
        Some(set) => BulkLabels {
            unlock: format!("Unlock {}", counts.unlock),
            lock: format!("Lock {}", counts.lock),
            invert: format!("Invert {}", counts.invert),
            scope_caption: Some(set.name.clone()),
            note: set.is_locked_dlc(offline).then_some(UNOWNED_DLC_NOTE),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_view::types::rows::AchievementData;

    fn row(id: &str, set_id: Option<i32>, achieved: bool, hidden: bool) -> AchievementRow {
        AchievementRow::from(AchievementData {
            set_id,
            id: id.to_owned(),
            display_name: id.to_owned(),
            description: String::new(),
            is_achieved: achieved,
            unlock_time: None,
            is_hidden: hidden,
            permission: 0,
            icon: None,
        })
    }

    fn summary(name: &str, owned: bool) -> SetSummary {
        SetSummary {
            id: Some(1),
            name: name.to_owned(),
            unlocked: 0,
            total: 0,
            is_owned: owned,
            has_rows: true,
            color_index: 1,
        }
    }

    fn tiers() -> HashMap<String, RarityTier> {
        HashMap::from([
            ("a".to_owned(), RarityTier::Common),
            ("b".to_owned(), RarityTier::Legendary),
            ("c".to_owned(), RarityTier::Legendary),
            ("d".to_owned(), RarityTier::Rare),
        ])
    }

    fn rows() -> Vec<AchievementRow> {
        vec![
            row("a", None, true, false),
            row("b", Some(1), false, true),
            row("c", Some(1), true, false),
            row("d", Some(2), false, true),
        ]
    }

    #[test]
    fn all_scope_counts_every_row() {
        let rows = rows();
        let counts = scoped_tier_counts(scoped_rows(&rows, SetFilter::All), &tiers());
        assert_eq!(counts.get(RarityTier::Common), 1);
        assert_eq!(counts.get(RarityTier::Legendary), 2);
        assert_eq!(counts.get(RarityTier::Rare), 1);
        assert_eq!(counts.get(RarityTier::Mythical), 0);
        assert_eq!(counts.hidden, 2);
    }

    #[test]
    fn set_scope_counts_only_its_rows() {
        let rows = rows();
        let counts = scoped_tier_counts(scoped_rows(&rows, SetFilter::Set(Some(1))), &tiers());
        assert_eq!(counts.get(RarityTier::Legendary), 2);
        assert_eq!(counts.get(RarityTier::Common), 0);
        assert_eq!(counts.get(RarityTier::Rare), 0);
        assert_eq!(counts.hidden, 1);
    }

    #[test]
    fn base_scope_counts_only_rows_without_a_set() {
        let rows = rows();
        let counts = scoped_tier_counts(scoped_rows(&rows, SetFilter::Set(None)), &tiers());
        assert_eq!(counts.get(RarityTier::Common), 1);
        assert_eq!(counts.get(RarityTier::Legendary), 0);
        assert_eq!(counts.hidden, 0);
    }

    #[test]
    fn scope_set_resolves_only_for_a_selected_known_set() {
        let sets = vec![summary("Moon", true)];
        assert!(scope_set(SetFilter::All, &sets).is_none());
        assert!(scope_set(SetFilter::Set(Some(9)), &sets).is_none());
        assert_eq!(
            scope_set(SetFilter::Set(Some(1)), &sets).map(|s| s.name.as_str()),
            Some("Moon")
        );
    }

    #[test]
    fn bulk_counts_skip_protected_rows_and_split_by_state() {
        let mut rows = rows();
        rows[3].data.permission = 2;
        let counts = bulk_counts(&rows, &[0, 1, 2, 3, 99]);
        assert_eq!(
            counts,
            BulkCounts {
                unlock: 1,
                lock: 2,
                invert: 3
            }
        );
    }

    #[test]
    fn all_scope_keeps_the_plain_labels() {
        let labels = bulk_labels(None, BulkCounts::default(), false);
        assert_eq!(labels.unlock, "Unlock all");
        assert_eq!(labels.lock, "Lock all");
        assert_eq!(labels.invert, "Invert");
        assert!(labels.scope_caption.is_none() && labels.note.is_none());
    }

    #[test]
    fn set_scope_shows_counts_and_the_set_name() {
        let counts = BulkCounts {
            unlock: 18,
            lock: 3,
            invert: 21,
        };
        let labels = bulk_labels(Some(&summary("Moonspell", true)), counts, false);
        assert_eq!(labels.unlock, "Unlock 18");
        assert_eq!(labels.lock, "Lock 3");
        assert_eq!(labels.invert, "Invert 21");
        assert_eq!(labels.scope_caption.as_deref(), Some("Moonspell"));
        assert!(labels.note.is_none());
    }

    #[test]
    fn unowned_dlc_note_appears_online_only() {
        let dlc = summary("Paid", false);
        let online = bulk_labels(Some(&dlc), BulkCounts::default(), false);
        assert_eq!(online.note, Some(UNOWNED_DLC_NOTE));
        let offline = bulk_labels(Some(&dlc), BulkCounts::default(), true);
        assert!(offline.note.is_none());
    }
}
