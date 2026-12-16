use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use super::filters::{AchievementFilter, AchievementSort};
use super::rarity::RarityTier;
#[cfg(test)]
use super::rarity::compute_tier_map;
use super::rows::AchievementRow;
use super::set_filter::SetFilter;
use super::set_summary::SetSummary;

fn display_group(row: &AchievementRow) -> u8 {
    if row.data.is_achieved {
        0
    } else if row.data.is_hidden {
        2
    } else {
        1
    }
}

fn is_hidden_pending_unlock(row: &AchievementRow) -> bool {
    row.data.is_hidden && !row.data.is_achieved
}

fn tier_rank(tier: Option<RarityTier>) -> u8 {
    match tier {
        Some(RarityTier::Common) => 0,
        Some(RarityTier::Uncommon) => 1,
        Some(RarityTier::Rare) => 2,
        Some(RarityTier::Mythical) => 3,
        Some(RarityTier::Legendary) => 4,
        None => 5,
    }
}

pub struct VisibleQuery<'a> {
    pub filter: AchievementFilter,
    pub search: &'a str,
    pub sort: AchievementSort,
    pub rarity_tier_set: &'a HashSet<RarityTier>,
    pub include_hidden: bool,
    pub unlocked_at_top: bool,
    pub set_filter: SetFilter,
    pub sets: &'a [SetSummary],
}

pub fn visible_achievement_indices(
    achievements: &[AchievementRow],
    tier_map: &HashMap<String, RarityTier>,
    q: &VisibleQuery<'_>,
) -> Vec<usize> {
    let query = q.search.to_lowercase();
    let mut filtered: Vec<(usize, &AchievementRow)> = achievements
        .iter()
        .enumerate()
        .filter(|(_, row)| {
            if !row.has_appeared {
                return false;
            }
            let is_spoiler = row.is_spoiler_hidden();
            let is_hidden_attribute = row.data.is_hidden;
            let filter_ok = match q.filter {
                AchievementFilter::All => true,
                AchievementFilter::Unlocked => row.data.is_achieved,
                AchievementFilter::Locked => !row.data.is_achieved,
            };
            let search_ok = query.is_empty()
                || row.data.display_name.to_lowercase().contains(&query)
                || row.data.description.to_lowercase().contains(&query)
                || row.data.id.to_lowercase().contains(&query);
            let any_pill_selected = !q.rarity_tier_set.is_empty() || q.include_hidden;
            let rarity_ok = if !any_pill_selected {
                true
            } else {
                let tier_match = !is_spoiler
                    && match tier_map.get(&row.data.id).copied() {
                        Some(tier) => q.rarity_tier_set.contains(&tier),
                        None => false,
                    };
                let hidden_match = is_hidden_attribute && q.include_hidden;
                tier_match || hidden_match
            };
            filter_ok && search_ok && rarity_ok && q.set_filter.matches(row)
        })
        .collect();
    sort_indexed_for_display(&mut filtered, tier_map, q.sort, q.unlocked_at_top, q.sets);
    filtered.into_iter().map(|(i, _)| i).collect()
}

fn cmp_unlock_chance(a: &AchievementRow, b: &AchievementRow, unlocked_at_top: bool) -> Ordering {
    let hidden_cmp = is_hidden_pending_unlock(a).cmp(&is_hidden_pending_unlock(b));
    let group_cmp = if unlocked_at_top {
        display_group(a).cmp(&display_group(b))
    } else {
        Ordering::Equal
    };
    hidden_cmp
        .then(group_cmp)
        .then_with(|| match (a.rarity_percent, b.rarity_percent) {
            (Some(x), Some(y)) => y.partial_cmp(&x).unwrap_or(Ordering::Equal),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        })
        .then_with(|| cmp_name(a, b))
}

fn cmp_rarity_and_name(
    a: &AchievementRow,
    b: &AchievementRow,
    tier_map: &HashMap<String, RarityTier>,
    unlocked_at_top: bool,
) -> Ordering {
    let hidden_cmp = is_hidden_pending_unlock(a).cmp(&is_hidden_pending_unlock(b));
    let group_cmp = if unlocked_at_top {
        display_group(a).cmp(&display_group(b))
    } else {
        Ordering::Equal
    };
    hidden_cmp
        .then(group_cmp)
        .then_with(|| {
            tier_rank(tier_map.get(&a.data.id).copied())
                .cmp(&tier_rank(tier_map.get(&b.data.id).copied()))
        })
        .then_with(|| cmp_name(a, b))
}

fn cmp_name_grouped(a: &AchievementRow, b: &AchievementRow, unlocked_at_top: bool) -> Ordering {
    let hidden_cmp = is_hidden_pending_unlock(a).cmp(&is_hidden_pending_unlock(b));
    let group_cmp = if unlocked_at_top {
        display_group(a).cmp(&display_group(b))
    } else {
        Ordering::Equal
    };
    hidden_cmp.then(group_cmp).then_with(|| cmp_name(a, b))
}

fn cmp_name(a: &AchievementRow, b: &AchievementRow) -> Ordering {
    a.data
        .display_name
        .to_lowercase()
        .cmp(&b.data.display_name.to_lowercase())
}

fn set_ranks(sets: &[SetSummary]) -> HashMap<Option<i32>, usize> {
    sets.iter()
        .enumerate()
        .map(|(rank, set)| (set.id, rank))
        .collect()
}

fn sort_indexed_for_display(
    rows: &mut [(usize, &AchievementRow)],
    tier_map: &HashMap<String, RarityTier>,
    sort: AchievementSort,
    unlocked_at_top: bool,
    sets: &[SetSummary],
) {
    match sort.effective(!sets.is_empty()) {
        AchievementSort::UnlockChance => {
            rows.sort_by(|(_, a), (_, b)| cmp_unlock_chance(a, b, unlocked_at_top));
        }
        AchievementSort::RarityAndName => {
            rows.sort_by(|(_, a), (_, b)| cmp_rarity_and_name(a, b, tier_map, unlocked_at_top));
        }
        AchievementSort::Name => {
            rows.sort_by(|(_, a), (_, b)| cmp_name_grouped(a, b, unlocked_at_top));
        }
        AchievementSort::BySet => {
            let ranks = set_ranks(sets);
            let rank =
                |row: &AchievementRow| ranks.get(&row.data.set_id).copied().unwrap_or(usize::MAX);
            rows.sort_by(|(_, a), (_, b)| {
                rank(a)
                    .cmp(&rank(b))
                    .then_with(|| cmp_unlock_chance(a, b, unlocked_at_top))
            });
        }
    }
}

#[cfg(test)]
pub fn visible_achievement_ids<'a>(
    achievements: &'a [AchievementRow],
    filter: AchievementFilter,
    search: &str,
    sort: AchievementSort,
    rarity_tier_set: &std::collections::HashSet<RarityTier>,
    include_hidden: bool,
) -> Vec<&'a str> {
    let tier_map = compute_tier_map(achievements);
    visible_achievement_indices(
        achievements,
        &tier_map,
        &VisibleQuery {
            filter,
            search,
            sort,
            rarity_tier_set,
            include_hidden,
            unlocked_at_top: true,
            set_filter: SetFilter::All,
            sets: &[],
        },
    )
    .into_iter()
    .map(|i| achievements[i].data.id.as_str())
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_view::types::rows::AchievementData;

    fn make_achievement_row(id: &str, rarity: Option<f32>) -> AchievementRow {
        AchievementRow {
            data: AchievementData {
                set_id: None,
                id: id.to_owned(),
                display_name: id.to_owned(),
                description: String::new(),
                is_achieved: false,
                unlock_time: None,
                is_hidden: false,
                permission: 0,
                icon: None,
            },
            is_dirty: false,
            is_revealed: false,
            has_appeared: false,
            card_opacity: 0.0,
            rarity_percent: rarity,
        }
    }

    fn make_appeared(id: &str, rarity: Option<f32>) -> AchievementRow {
        AchievementRow {
            has_appeared: true,
            ..make_achievement_row(id, rarity)
        }
    }

    fn make_linear_rows(count: usize) -> Vec<AchievementRow> {
        (0..count)
            .map(|i| {
                let pct = (i as f32 / (count - 1).max(1) as f32) * 100.0;
                make_achievement_row(&format!("a{i}"), Some(pct))
            })
            .collect()
    }

    fn make_hidden_row(
        id: &str,
        is_achieved: bool,
        is_revealed: bool,
        rarity: Option<f32>,
    ) -> AchievementRow {
        AchievementRow {
            data: AchievementData {
                set_id: None,
                id: id.to_owned(),
                display_name: id.to_owned(),
                description: String::new(),
                is_achieved,
                unlock_time: None,
                is_hidden: true,
                permission: 0,
                icon: None,
            },
            is_dirty: false,
            is_revealed,
            has_appeared: true,
            card_opacity: 1.0,
            rarity_percent: rarity,
        }
    }

    #[test]
    fn sort_by_name_ignores_tier() {
        let rows = vec![
            make_appeared("zebra", Some(1.0)),
            make_appeared("apple", Some(90.0)),
            make_appeared("mango", Some(30.0)),
        ];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::All,
            "",
            AchievementSort::Name,
            &std::collections::HashSet::new(),
            false,
        );
        assert_eq!(ids, vec!["apple", "mango", "zebra"]);
    }

    #[test]
    fn sort_by_unlock_chance_high_percent_first() {
        let rows = vec![
            make_appeared("rare_ach", Some(2.0)),
            make_appeared("common_ach", Some(95.0)),
            make_appeared("mid_ach", Some(40.0)),
        ];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::All,
            "",
            AchievementSort::UnlockChance,
            &std::collections::HashSet::new(),
            false,
        );
        assert_eq!(ids[0], "common_ach", "highest % first");
        assert_eq!(ids[1], "mid_ach");
        assert_eq!(ids[2], "rare_ach", "lowest % last");
    }

    #[test]
    fn sort_by_unlock_chance_none_goes_to_end() {
        let rows = vec![
            make_appeared("no_data", None),
            make_appeared("has_data", Some(50.0)),
        ];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::All,
            "",
            AchievementSort::UnlockChance,
            &std::collections::HashSet::new(),
            false,
        );
        assert_eq!(ids[0], "has_data");
        assert_eq!(ids[1], "no_data", "None rarity goes to end");
    }

    #[test]
    fn rarity_filter_legendary_only() {
        let rows: Vec<AchievementRow> = make_linear_rows(10)
            .into_iter()
            .map(|mut r| {
                r.has_appeared = true;
                r
            })
            .collect();
        let map = compute_tier_map(&rows);
        let legendary_count = map
            .values()
            .filter(|&&t| t == RarityTier::Legendary)
            .count();

        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::All,
            "",
            AchievementSort::RarityAndName,
            &std::collections::HashSet::from([RarityTier::Legendary]),
            false,
        );
        assert_eq!(
            ids.len(),
            legendary_count,
            "filter must return exactly the legendary tier count"
        );
    }

    #[test]
    fn rarity_filter_excludes_no_data_when_specific() {
        let rows = vec![
            make_appeared("r1", Some(10.0)),
            make_appeared("r2", Some(50.0)),
            make_appeared("r3", Some(90.0)),
            make_appeared("no_data", None),
        ];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::All,
            "",
            AchievementSort::RarityAndName,
            &std::collections::HashSet::from([RarityTier::Common]),
            false,
        );
        assert!(
            !ids.contains(&"no_data"),
            "unrated must be excluded by specific filter"
        );
    }

    #[test]
    fn filter_locked_keeps_dirty_unlock_toggle_in_locked_group() {
        let row = AchievementRow {
            has_appeared: true,
            is_dirty: true,
            ..make_achievement_row("dirty_unlock", None)
        };
        let rows = [row];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::Locked,
            "",
            AchievementSort::Name,
            &std::collections::HashSet::new(),
            false,
        );
        assert!(
            ids.contains(&"dirty_unlock"),
            "pending-unlock row must still be visible under Locked filter (persisted state = locked)"
        );
    }

    #[test]
    fn filter_unlocked_keeps_dirty_lock_toggle_in_unlocked_group() {
        let row = AchievementRow {
            has_appeared: true,
            is_dirty: true,
            data: AchievementData {
                set_id: None,
                id: "dirty_lock".to_owned(),
                display_name: "dirty_lock".to_owned(),
                description: String::new(),
                is_achieved: true,
                unlock_time: None,
                is_hidden: false,
                permission: 0,
                icon: None,
            },
            is_revealed: false,
            card_opacity: 1.0,
            rarity_percent: None,
        };
        let rows = [row];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::Unlocked,
            "",
            AchievementSort::Name,
            &std::collections::HashSet::new(),
            false,
        );
        assert!(
            ids.contains(&"dirty_lock"),
            "pending-lock row must still be visible under Unlocked filter (persisted state = unlocked)"
        );
    }

    #[test]
    fn filter_locked_default_includes_spoiler() {
        let rows = vec![
            make_appeared("regular_locked", None),
            make_hidden_row("spoiler", false, false, None),
            make_hidden_row("revealed_hidden", false, true, None),
        ];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::Locked,
            "",
            AchievementSort::Name,
            &std::collections::HashSet::new(),
            false,
        );
        assert!(
            ids.contains(&"regular_locked"),
            "regular locked row must appear under Locked filter"
        );
        assert!(
            ids.contains(&"revealed_hidden"),
            "revealed hidden (no longer spoiler) must appear under Locked filter"
        );
        assert!(
            ids.contains(&"spoiler"),
            "no pills selected = Locked filter includes spoiler-locked rows by default"
        );
    }

    #[test]
    fn filter_locked_with_only_hidden_pill_keeps_just_spoilers() {
        let rows = vec![
            make_appeared("regular_locked", None),
            make_hidden_row("spoiler", false, false, None),
        ];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::Locked,
            "",
            AchievementSort::Name,
            &std::collections::HashSet::new(),
            true,
        );
        assert_eq!(ids, vec!["spoiler"]);
    }

    #[test]
    fn filter_unlocked_includes_earned_hidden() {
        let rows = vec![make_hidden_row("earned_secret", true, false, None)];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::Unlocked,
            "",
            AchievementSort::Name,
            &std::collections::HashSet::new(),
            false,
        );
        assert!(
            ids.contains(&"earned_secret"),
            "earned hidden achievement (is_achieved=true) must be visible under Unlocked"
        );
    }

    #[test]
    fn default_state_shows_spoilers_under_status_all() {
        let rows = vec![
            make_appeared("regular", None),
            make_hidden_row("spoiler", false, false, None),
        ];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::All,
            "",
            AchievementSort::Name,
            &std::collections::HashSet::new(),
            false,
        );
        assert!(
            ids.contains(&"spoiler"),
            "no pills selected = show everything, including spoilers"
        );
    }

    #[test]
    fn rarity_filter_legendary_excludes_spoiler() {
        let rows = vec![
            make_appeared("a0", Some(1.0)),
            make_appeared("a1", Some(2.0)),
            make_appeared("a2", Some(3.0)),
            make_hidden_row("hidden_legendary", false, false, Some(0.5)),
        ];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::All,
            "",
            AchievementSort::Name,
            &std::collections::HashSet::from([RarityTier::Legendary]),
            false,
        );
        assert!(
            !ids.contains(&"hidden_legendary"),
            "spoiler-hidden achievement must be excluded from Legendary rarity filter"
        );
    }

    #[test]
    fn no_pills_selected_shows_all_including_spoilers() {
        let rows = vec![
            make_appeared("a0", Some(1.0)),
            make_appeared("a1", Some(2.0)),
            make_appeared("a2", Some(3.0)),
            make_hidden_row("hidden_legendary", false, false, Some(0.5)),
        ];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::All,
            "",
            AchievementSort::Name,
            &std::collections::HashSet::new(),
            false,
        );
        assert_eq!(ids.len(), 4);
        assert!(
            ids.contains(&"hidden_legendary"),
            "no pills selected = default show-all includes spoilers"
        );
    }

    #[test]
    fn only_hidden_pill_filters_to_spoilers_only() {
        let rows = vec![
            make_appeared("a0", Some(1.0)),
            make_hidden_row("hidden_legendary", false, false, Some(0.5)),
        ];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::All,
            "",
            AchievementSort::Name,
            &std::collections::HashSet::new(),
            true,
        );
        assert_eq!(ids, vec!["hidden_legendary"]);
    }

    #[test]
    fn tier_and_hidden_pills_show_union() {
        let rows = vec![
            make_appeared("non_legendary_common", Some(80.0)),
            make_appeared("legendary_a", Some(1.0)),
            make_appeared("legendary_b", Some(1.0)),
            make_hidden_row("hidden_row", false, false, Some(60.0)),
        ];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::All,
            "",
            AchievementSort::Name,
            &std::collections::HashSet::from([RarityTier::Legendary]),
            true,
        );
        assert!(
            ids.contains(&"hidden_row"),
            "Hidden pill must surface spoiler even when it does not sit in the chosen tier"
        );
        assert!(
            ids.contains(&"legendary_a") && ids.contains(&"legendary_b"),
            "Legendary pill must surface non-spoiler legendaries"
        );
        assert!(
            !ids.contains(&"non_legendary_common"),
            "Non-legendary, non-spoiler row must be excluded from Legendary + Hidden union"
        );
    }

    #[test]
    fn rarity_filter_legendary_includes_earned_hidden() {
        let rows = vec![
            make_appeared("a0", Some(2.0)),
            make_appeared("a1", Some(3.0)),
            make_appeared("a2", Some(4.0)),
            make_hidden_row("earned_legendary", true, false, Some(1.0)),
        ];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::All,
            "",
            AchievementSort::Name,
            &std::collections::HashSet::from([RarityTier::Legendary]),
            false,
        );
        assert!(
            ids.contains(&"earned_legendary"),
            "earned hidden achievement (no longer spoiler) must appear under Legendary rarity filter"
        );
    }

    #[test]
    fn hidden_pending_unlock_lands_at_end_under_unlock_chance_sort() {
        let rows = vec![
            make_appeared("visible_rare", Some(2.0)),
            make_hidden_row("hidden_locked", false, false, Some(1.0)),
            make_appeared("visible_common", Some(80.0)),
        ];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::All,
            "",
            AchievementSort::UnlockChance,
            &std::collections::HashSet::new(),
            true,
        );
        assert_eq!(
            ids.last().copied(),
            Some("hidden_locked"),
            "hidden locked achievement must sort to end ignoring its rarity"
        );
    }

    #[test]
    fn revealed_but_still_locked_hidden_remains_at_end() {
        let rows = vec![
            make_appeared("visible_a", Some(50.0)),
            make_hidden_row("revealed_hidden", false, true, Some(1.0)),
            make_appeared("visible_b", Some(80.0)),
        ];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::All,
            "",
            AchievementSort::UnlockChance,
            &std::collections::HashSet::new(),
            true,
        );
        assert_eq!(
            ids.last().copied(),
            Some("revealed_hidden"),
            "reveal does not promote hidden into normal sort — only unlock does"
        );
    }

    #[test]
    fn hidden_pending_unlock_at_end_for_name_sort() {
        let rows = vec![
            make_hidden_row("aaa_hidden", false, false, Some(1.0)),
            make_appeared("bbb_visible", Some(50.0)),
            make_appeared("ccc_visible", Some(80.0)),
        ];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::All,
            "",
            AchievementSort::Name,
            &std::collections::HashSet::new(),
            true,
        );
        assert_eq!(
            ids.last().copied(),
            Some("aaa_hidden"),
            "alphabetically-first hidden still pushed to end"
        );
    }

    #[test]
    fn hidden_pending_unlock_at_end_for_rarity_sort() {
        let rows = vec![
            make_hidden_row("hidden_legendary_candidate", false, false, Some(0.5)),
            make_appeared("visible_legendary", Some(1.0)),
            make_appeared("visible_common", Some(80.0)),
        ];
        let ids = visible_achievement_ids(
            &rows,
            AchievementFilter::All,
            "",
            AchievementSort::RarityAndName,
            &std::collections::HashSet::new(),
            true,
        );
        assert_eq!(
            ids.last().copied(),
            Some("hidden_legendary_candidate"),
            "even Legendary-tier hidden card sorts to end until unlocked"
        );
    }

    #[test]
    fn achieved_hidden_sorts_by_unlock_chance_not_pinned_to_end() {
        let rows = vec![
            make_hidden_row("hidden_unlocked", true, false, Some(1.0)),
            make_appeared("visible_rare", Some(5.0)),
            make_appeared("visible_common", Some(80.0)),
        ];
        let mut tier_map = std::collections::HashMap::new();
        tier_map.insert("hidden_unlocked".to_owned(), RarityTier::Legendary);
        tier_map.insert("visible_rare".to_owned(), RarityTier::Mythical);
        tier_map.insert("visible_common".to_owned(), RarityTier::Common);

        let indices = visible_achievement_indices(
            &rows,
            &tier_map,
            &VisibleQuery {
                filter: AchievementFilter::All,
                search: "",
                sort: AchievementSort::UnlockChance,
                rarity_tier_set: &HashSet::new(),
                include_hidden: false,
                unlocked_at_top: false,
                set_filter: SetFilter::All,
                sets: &[],
            },
        );
        let ordered: Vec<&str> = indices.iter().map(|&i| rows[i].data.id.as_str()).collect();

        assert_eq!(
            ordered,
            vec!["visible_common", "visible_rare", "hidden_unlocked"],
            "unlocked hidden joins normal sort by rarity (highest % first)"
        );
    }

    #[test]
    fn hidden_pending_unlock_respected_when_unlocked_at_top_toggle_off() {
        let rows = vec![
            make_appeared("visible", Some(50.0)),
            make_hidden_row("hidden_locked", false, false, Some(1.0)),
        ];
        let mut tier_map = std::collections::HashMap::new();
        tier_map.insert("visible".to_owned(), RarityTier::Common);
        tier_map.insert("hidden_locked".to_owned(), RarityTier::Legendary);

        let indices = visible_achievement_indices(
            &rows,
            &tier_map,
            &VisibleQuery {
                filter: AchievementFilter::All,
                search: "",
                sort: AchievementSort::UnlockChance,
                rarity_tier_set: &HashSet::new(),
                include_hidden: false,
                unlocked_at_top: false,
                set_filter: SetFilter::All,
                sets: &[],
            },
        );
        let ordered: Vec<&str> = indices.iter().map(|&i| rows[i].data.id.as_str()).collect();
        assert_eq!(
            ordered.last().copied(),
            Some("hidden_locked"),
            "even with unlocked_at_top off, hidden-pending must stay last"
        );
    }

    fn in_set(mut row: AchievementRow, set_id: Option<i32>) -> AchievementRow {
        row.data.set_id = set_id;
        row
    }

    fn set_rows() -> Vec<AchievementRow> {
        vec![
            in_set(make_appeared("base_a", Some(50.0)), None),
            in_set(make_appeared("base_b", Some(2.0)), None),
            in_set(make_appeared("dlc_a", Some(40.0)), Some(3)),
            in_set(make_appeared("dlc_b", Some(1.5)), Some(3)),
            in_set(make_appeared("free_a", Some(30.0)), Some(1)),
        ]
    }

    fn query_with(set_filter: SetFilter) -> VisibleQuery<'static> {
        static NO_TIERS: std::sync::LazyLock<HashSet<RarityTier>> =
            std::sync::LazyLock::new(HashSet::new);
        VisibleQuery {
            filter: AchievementFilter::All,
            search: "",
            sort: AchievementSort::Name,
            rarity_tier_set: &NO_TIERS,
            include_hidden: false,
            unlocked_at_top: true,
            set_filter,
            sets: &[],
        }
    }

    fn ids_for(rows: &[AchievementRow], query: &VisibleQuery<'_>) -> Vec<String> {
        let tier_map = compute_tier_map(rows);
        visible_achievement_indices(rows, &tier_map, query)
            .into_iter()
            .map(|i| rows[i].data.id.clone())
            .collect()
    }

    #[test]
    fn set_filter_all_is_a_no_op() {
        let rows = set_rows();
        assert_eq!(
            ids_for(&rows, &query_with(SetFilter::All)),
            vec!["base_a", "base_b", "dlc_a", "dlc_b", "free_a"]
        );
    }

    #[test]
    fn set_filter_narrows_to_one_set() {
        let rows = set_rows();
        assert_eq!(
            ids_for(&rows, &query_with(SetFilter::Set(Some(3)))),
            vec!["dlc_a", "dlc_b"]
        );
    }

    #[test]
    fn set_filter_base_matches_rows_without_set() {
        let rows = set_rows();
        assert_eq!(
            ids_for(&rows, &query_with(SetFilter::Set(None))),
            vec!["base_a", "base_b"]
        );
    }

    #[test]
    fn set_filter_unknown_set_yields_nothing() {
        let rows = set_rows();
        assert!(ids_for(&rows, &query_with(SetFilter::Set(Some(99)))).is_empty());
    }

    #[test]
    fn set_filter_combines_with_search_status_and_tier() {
        let mut rows = set_rows();
        rows[3].data.is_achieved = true;
        let tiers = HashSet::from([RarityTier::Legendary]);

        let mut query = query_with(SetFilter::Set(Some(3)));
        query.search = "dlc_";
        assert_eq!(ids_for(&rows, &query), vec!["dlc_b", "dlc_a"]);

        query.search = "dlc_b";
        assert_eq!(ids_for(&rows, &query), vec!["dlc_b"]);

        query.search = "";
        query.filter = AchievementFilter::Unlocked;
        assert_eq!(ids_for(&rows, &query), vec!["dlc_b"]);

        query.filter = AchievementFilter::Locked;
        assert_eq!(ids_for(&rows, &query), vec!["dlc_a"]);

        query.filter = AchievementFilter::All;
        query.rarity_tier_set = &tiers;
        assert_eq!(
            ids_for(&rows, &query),
            vec!["dlc_b"],
            "only the rarest row of the chosen set survives the tier pill"
        );

        let mut other_set = query_with(SetFilter::Set(Some(1)));
        other_set.rarity_tier_set = &tiers;
        assert!(ids_for(&rows, &other_set).is_empty());
    }

    fn summaries_for(rows: &[AchievementRow]) -> Vec<SetSummary> {
        let sets = [(1, 0), (3, 1)].map(|(id, order)| steamlens_core::AchievementSet {
            id,
            name: format!("Set {id}"),
            dlc_app_id: None,
            order,
            is_owned: true,
            achievement_count: 0,
        });
        crate::game_view::types::compute_set_summaries(rows, &sets)
    }

    fn by_set_ids(
        rows: &[AchievementRow],
        sets: &[SetSummary],
        unlocked_at_top: bool,
    ) -> Vec<String> {
        let mut query = query_with(SetFilter::All);
        query.sort = AchievementSort::BySet;
        query.unlocked_at_top = unlocked_at_top;
        query.sets = sets;
        ids_for(rows, &query)
    }

    #[test]
    fn by_set_orders_base_first_then_sets_with_default_order_inside() {
        let rows = set_rows();
        let sets = summaries_for(&rows);
        assert_eq!(
            by_set_ids(&rows, &sets, true),
            vec!["base_a", "base_b", "free_a", "dlc_a", "dlc_b"]
        );
    }

    #[test]
    fn by_set_applies_unlocked_at_top_within_each_set_only() {
        let mut rows = set_rows();
        rows[1].data.is_achieved = true;
        rows[3].data.is_achieved = true;
        let sets = summaries_for(&rows);
        assert_eq!(
            by_set_ids(&rows, &sets, true),
            vec!["base_b", "base_a", "free_a", "dlc_b", "dlc_a"]
        );
        assert_eq!(
            by_set_ids(&rows, &sets, false),
            vec!["base_a", "base_b", "free_a", "dlc_a", "dlc_b"]
        );
    }

    #[test]
    fn by_set_is_stable_for_equal_rows() {
        let mut rows = vec![
            in_set(make_appeared("same", Some(10.0)), Some(3)),
            in_set(make_appeared("same", Some(10.0)), Some(3)),
            in_set(make_appeared("base", Some(10.0)), None),
        ];
        rows[0].data.description = "first".to_owned();
        rows[1].data.description = "second".to_owned();
        let sets = summaries_for(&rows);
        let mut query = query_with(SetFilter::All);
        query.sort = AchievementSort::BySet;
        query.sets = &sets;
        let tier_map = compute_tier_map(&rows);
        let indices = visible_achievement_indices(&rows, &tier_map, &query);
        assert_eq!(indices, vec![2, 0, 1]);
    }

    #[test]
    fn by_set_below_the_gate_equals_the_default_order() {
        let rows = set_rows();
        let mut by_set = query_with(SetFilter::All);
        by_set.sort = AchievementSort::BySet;
        let mut default = query_with(SetFilter::All);
        default.sort = AchievementSort::UnlockChance;
        assert_eq!(ids_for(&rows, &by_set), ids_for(&rows, &default));
    }
}
