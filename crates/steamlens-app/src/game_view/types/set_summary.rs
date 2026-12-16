use std::collections::BTreeMap;

use steamlens_core::AchievementSet;

use super::rows::AchievementRow;

pub const BASE_GAME_NAME: &str = "Base Game";

const MIN_SETS_FOR_SET_UI: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetSummary {
    pub id: Option<i32>,
    pub name: String,
    pub unlocked: u32,
    pub total: u32,
    pub is_owned: bool,
    pub has_rows: bool,
    pub color_index: usize,
}

impl SetSummary {
    pub fn is_locked_dlc(&self, offline: bool) -> bool {
        !self.is_owned && !offline
    }
}

pub fn set_ui_applies(summaries: &[SetSummary]) -> bool {
    summaries.len() >= MIN_SETS_FOR_SET_UI
}

/// Returns an empty list unless the set UI applies, so Base Game is never
/// materialised for single-set games. A set counts when it has rows or a
/// non-zero schema `achievement_count`; rowless sets report that count as their
/// total with nothing unlocked. Counts follow the committed `is_achieved` flag,
/// like the game summary, so pending toggles do not move them.
pub fn compute_set_summaries(
    achievements: &[AchievementRow],
    sets: &[AchievementSet],
) -> Vec<SetSummary> {
    let mut counts: BTreeMap<Option<i32>, (u32, u32)> = BTreeMap::new();
    for row in achievements {
        let entry = counts.entry(row.data.set_id).or_default();
        entry.1 += 1;
        if row.data.is_achieved {
            entry.0 += 1;
        }
    }

    let mut out: Vec<SetSummary> = Vec::new();
    let mut push = |id: Option<i32>,
                    name: String,
                    is_owned: bool,
                    has_rows: bool,
                    (unlocked, total): (u32, u32)| {
        let color_index = out.len();
        out.push(SetSummary {
            id,
            name,
            unlocked,
            total,
            is_owned,
            has_rows,
            color_index,
        });
    };

    if let Some(base) = counts.remove(&None) {
        push(None, BASE_GAME_NAME.to_owned(), true, true, base);
    }
    for set in sets {
        match counts.remove(&Some(set.id)) {
            Some(c) => push(Some(set.id), set.name.clone(), set.is_owned, true, c),
            None if set.achievement_count > 0 => push(
                Some(set.id),
                set.name.clone(),
                set.is_owned,
                false,
                (0, set.achievement_count),
            ),
            None => {}
        }
    }
    for (id, c) in counts {
        let name = id.map_or_else(|| BASE_GAME_NAME.to_owned(), |n| format!("Set {n}"));
        push(id, name, true, true, c);
    }

    if set_ui_applies(&out) {
        out
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_view::types::rows::AchievementData;

    fn row(id: &str, set_id: Option<i32>, achieved: bool) -> AchievementRow {
        AchievementRow::from(AchievementData {
            set_id,
            id: id.to_owned(),
            display_name: id.to_owned(),
            description: String::new(),
            is_achieved: achieved,
            unlock_time: None,
            is_hidden: false,
            permission: 0,
            icon: None,
        })
    }

    fn set(id: i32, order: i32, name: &str, owned: bool) -> AchievementSet {
        set_with_count(id, order, name, owned, 0)
    }

    fn set_with_count(id: i32, order: i32, name: &str, owned: bool, count: u32) -> AchievementSet {
        AchievementSet {
            id,
            name: name.to_owned(),
            dlc_app_id: None,
            order,
            is_owned: owned,
            achievement_count: count,
        }
    }

    #[test]
    fn no_rows_means_no_set_ui() {
        assert!(compute_set_summaries(&[], &[]).is_empty());
    }

    #[test]
    fn single_base_set_has_no_set_ui() {
        let rows = vec![row("a", None, true), row("b", None, false)];
        let summaries = compute_set_summaries(&rows, &[set(1, 0, "Extra", true)]);
        assert!(summaries.is_empty());
        assert!(!set_ui_applies(&summaries));
    }

    #[test]
    fn single_named_set_has_no_set_ui() {
        let rows = vec![row("a", Some(1), true), row("b", Some(1), false)];
        assert!(compute_set_summaries(&rows, &[set(1, 0, "Extra", true)]).is_empty());
    }

    #[test]
    fn empty_sets_are_omitted_and_do_not_count_toward_the_gate() {
        let rows = vec![row("a", None, true), row("b", None, false)];
        let sets = vec![set(1, 0, "A", true), set(2, 1, "B", true)];
        assert!(compute_set_summaries(&rows, &sets).is_empty());
    }

    #[test]
    fn two_non_empty_sets_enable_the_set_ui() {
        let rows = vec![row("a", None, true), row("b", Some(1), false)];
        let summaries = compute_set_summaries(&rows, &[set(1, 0, "Extra", true)]);
        assert_eq!(summaries.len(), 2);
        assert!(set_ui_applies(&summaries));
    }

    #[test]
    fn base_first_then_sets_by_given_order_with_sequential_colors() {
        let rows = vec![
            row("d", Some(5), false),
            row("c", Some(2), true),
            row("a", None, true),
            row("b", None, false),
        ];
        let sets = vec![set(2, 0, "Alpha", true), set(5, 1, "Beta", false)];
        let summaries = compute_set_summaries(&rows, &sets);

        let ids: Vec<_> = summaries.iter().map(|s| s.id).collect();
        assert_eq!(ids, vec![None, Some(2), Some(5)]);
        assert_eq!(summaries[0].name, BASE_GAME_NAME);
        assert_eq!(summaries[1].name, "Alpha");
        assert_eq!(
            summaries.iter().map(|s| s.color_index).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        assert!(summaries[0].is_owned && summaries[1].is_owned && !summaries[2].is_owned);
    }

    #[test]
    fn counts_use_committed_state_and_ignore_pending_toggles() {
        let mut pending = row("a", None, false);
        pending.is_dirty = true;
        let rows = vec![pending, row("b", None, true), row("c", Some(1), false)];
        let summaries = compute_set_summaries(&rows, &[set(1, 0, "Extra", true)]);
        assert_eq!((summaries[0].unlocked, summaries[0].total), (1, 2));
        assert_eq!((summaries[1].unlocked, summaries[1].total), (0, 1));
    }

    #[test]
    fn rows_with_unknown_set_id_still_get_a_summary() {
        let rows = vec![row("a", None, true), row("b", Some(42), false)];
        let summaries = compute_set_summaries(&rows, &[]);
        assert_eq!(summaries.len(), 2);
        assert_eq!(summaries[1].id, Some(42));
        assert_eq!(summaries[1].name, "Set 42");
    }

    #[test]
    fn totals_add_up_to_the_achievement_count() {
        let rows = vec![
            row("a", None, true),
            row("b", Some(1), true),
            row("c", Some(1), false),
            row("d", Some(2), false),
        ];
        let sets = vec![set(1, 0, "X", true), set(2, 1, "Y", true)];
        let summaries = compute_set_summaries(&rows, &sets);
        assert_eq!(summaries.iter().map(|s| s.total).sum::<u32>(), 4);
        assert_eq!(summaries.iter().map(|s| s.unlocked).sum::<u32>(), 2);
    }

    #[test]
    fn rowless_set_with_schema_members_counts_toward_the_gate() {
        let rows = vec![row("a", None, true)];
        let sets = vec![set_with_count(7, 0, "Paid", false, 12)];
        let summaries = compute_set_summaries(&rows, &sets);
        assert_eq!(summaries.len(), 2);
        assert!(set_ui_applies(&summaries));
    }

    #[test]
    fn rowless_set_reports_schema_total_with_nothing_unlocked() {
        let rows = vec![row("a", None, true)];
        let sets = vec![set_with_count(7, 0, "Paid", false, 12)];
        let paid = &compute_set_summaries(&rows, &sets)[1];
        assert_eq!((paid.unlocked, paid.total), (0, 12));
        assert!(!paid.has_rows);
        assert!(!paid.is_owned);
        assert_eq!(paid.color_index, 1);
    }

    #[test]
    fn rowless_set_with_zero_members_is_ignored() {
        let rows = vec![row("a", None, true)];
        let sets = vec![set_with_count(7, 0, "Ghost", false, 0)];
        assert!(compute_set_summaries(&rows, &sets).is_empty());
    }

    #[test]
    fn two_rowless_sets_alone_enable_the_gate_without_base() {
        let sets = vec![
            set_with_count(1, 0, "A", false, 3),
            set_with_count(2, 1, "B", false, 4),
        ];
        let summaries = compute_set_summaries(&[], &sets);
        assert_eq!(
            summaries.iter().map(|s| s.id).collect::<Vec<_>>(),
            vec![Some(1), Some(2)]
        );
    }

    #[test]
    fn set_with_rows_uses_row_counts_even_when_schema_count_differs() {
        let rows = vec![row("a", None, true), row("b", Some(1), true)];
        let sets = vec![set_with_count(1, 0, "Extra", false, 9)];
        let extra = &compute_set_summaries(&rows, &sets)[1];
        assert_eq!((extra.unlocked, extra.total), (1, 1));
        assert!(extra.has_rows);
    }

    #[test]
    fn lock_styling_applies_only_to_unowned_sets_while_online() {
        let rows = vec![row("a", None, true)];
        let sets = vec![set_with_count(7, 0, "Paid", false, 5)];
        let summaries = compute_set_summaries(&rows, &sets);
        assert!(!summaries[0].is_locked_dlc(false));
        assert!(summaries[1].is_locked_dlc(false));
        assert!(!summaries[1].is_locked_dlc(true));
    }
}
