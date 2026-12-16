use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use super::types::{
    AchievementFilter, AchievementRow, AchievementSort, RarityTier, SetFilter, SetSummary, StatRow,
    TierCounts, VisibleQuery, compute_set_summaries, compute_tier_map, dirty_count,
    has_stat_errors, scope_set, scoped_rows, scoped_tier_counts, set_ui_applies,
    visible_achievement_indices,
};
use super::widget::compute_game_summary_with_tier_map;
use crate::ui::widgets::widget::WidgetSummary;

#[derive(Debug, Default)]
pub struct DerivedGameView {
    pub tier_map: Arc<HashMap<String, RarityTier>>,
    pub visible_indices: Vec<usize>,
    pub summary: WidgetSummary,
    pub has_legendary_visible: bool,
    pub tier_counts: TierCounts,
    pub sets: Vec<SetSummary>,
}

impl DerivedGameView {
    pub fn set_ui_active(&self) -> bool {
        set_ui_applies(&self.sets)
    }
}

#[derive(Debug, Clone)]
pub struct SeededGameView {
    pub game_name: String,
    pub achievements: Vec<AchievementRow>,
    pub stats: Vec<StatRow>,
    pub sets: Vec<steamlens_core::AchievementSet>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GameViewPhase {
    Connecting,
    WaitingStats,
    Ready,
    Saving,
    Error,
}

impl std::fmt::Debug for GameViewState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GameViewState")
            .field("app_id", &self.app_id)
            .field("phase", &self.phase)
            .finish()
    }
}

pub struct GameViewState {
    pub app_id: u32,
    pub game_name: String,
    pub phase: GameViewPhase,

    pub achievements: Vec<AchievementRow>,
    pub stats: Vec<StatRow>,
    pub sets: Vec<steamlens_core::AchievementSet>,
    pub reveal_queue: VecDeque<String>,
    pub tier_breakdown: Vec<(RarityTier, u32)>,

    pub search_query: String,
    pub stats_search_query: String,
    pub filter: AchievementFilter,
    pub achievement_sort: AchievementSort,
    pub rarity_tier_set: HashSet<RarityTier>,
    pub include_hidden: bool,
    pub unlocked_at_top: bool,
    pub set_filter: SetFilter,

    pub apply_confirm_input: String,
    pub show_apply_modal: bool,

    pub spinner_angle: f32,
    pub rare_glow_phase: f32,
    pub reveal_accumulator: f32,

    pub error_message: String,

    pub pending_icons: HashMap<String, steamlens_core::AchievementIcon>,
    pub pending_rarity_percent: Option<HashMap<String, f32>>,

    pub hovered_bar_slice: Option<RarityTier>,

    pub expected_total: u32,

    pub genre: Option<String>,
    pub playtime_minutes: Option<u32>,

    pub cache_only: bool,

    pub global_percentages_retries: u8,

    pub achievement_grid_scroll_y: f32,

    pub icon_handles: HashMap<String, iced::widget::image::Handle>,

    pub derived: DerivedGameView,
}

impl GameViewState {
    pub fn new(app_id: u32) -> Self {
        Self {
            app_id,
            game_name: format!("App {app_id}"),
            phase: GameViewPhase::Connecting,
            achievements: Vec::new(),
            stats: Vec::new(),
            sets: Vec::new(),
            reveal_queue: VecDeque::new(),
            tier_breakdown: Vec::new(),
            search_query: String::new(),
            stats_search_query: String::new(),
            filter: AchievementFilter::All,
            achievement_sort: AchievementSort::UnlockChance,
            rarity_tier_set: HashSet::new(),
            include_hidden: false,
            unlocked_at_top: true,
            set_filter: SetFilter::All,
            apply_confirm_input: String::new(),
            show_apply_modal: false,
            spinner_angle: 0.0,
            rare_glow_phase: 0.0,
            reveal_accumulator: 0.0,
            error_message: String::new(),
            pending_icons: HashMap::new(),
            pending_rarity_percent: None,
            hovered_bar_slice: None,
            expected_total: 0,
            genre: None,
            playtime_minutes: None,
            cache_only: false,
            global_percentages_retries: 0,
            achievement_grid_scroll_y: 0.0,
            icon_handles: HashMap::new(),
            derived: DerivedGameView::default(),
        }
    }

    pub fn recompute_derived(&mut self) {
        let tier_map = compute_tier_map(&self.achievements);
        let set_summaries = compute_set_summaries(&self.achievements, &self.sets);
        if let SetFilter::Set(id) = self.set_filter
            && !set_summaries.iter().any(|s| s.id == id)
        {
            self.set_filter = SetFilter::All;
        }
        self.derived.tier_map = Arc::new(tier_map);
        self.derived.sets = set_summaries;
        self.recompute_scope();
    }

    pub fn recompute_scope(&mut self) {
        self.recompute_visible_only();
        let tier_map = Arc::clone(&self.derived.tier_map);
        let mut summary = compute_game_summary_with_tier_map(self.scoped_rows(), &tier_map);
        if summary.achievement_total == 0
            && let Some(set) = self.scope()
        {
            summary.achievement_total = set.total;
        }
        self.derived.summary = summary;
        self.derived.tier_counts = scoped_tier_counts(self.scoped_rows(), &tier_map);
        let has_legendary_visible = self.scoped_rows().any(|r| {
            r.has_appeared
                && tier_map
                    .get(&r.data.id)
                    .is_some_and(|&t| t == RarityTier::Legendary)
        });
        self.derived.has_legendary_visible = has_legendary_visible;
    }

    pub fn recompute_visible_only(&mut self) {
        self.derived.visible_indices = visible_achievement_indices(
            &self.achievements,
            &self.derived.tier_map,
            &self.visible_query(),
        );
    }

    pub fn scope(&self) -> Option<&SetSummary> {
        scope_set(self.set_filter, &self.derived.sets)
    }

    fn scoped_rows(&self) -> impl Iterator<Item = &AchievementRow> {
        scoped_rows(&self.achievements, self.set_filter)
    }

    fn visible_query(&self) -> VisibleQuery<'_> {
        VisibleQuery {
            filter: self.filter,
            search: &self.search_query,
            sort: self.achievement_sort,
            rarity_tier_set: &self.rarity_tier_set,
            include_hidden: self.include_hidden,
            unlocked_at_top: self.unlocked_at_top,
            set_filter: self.set_filter,
            sets: &self.derived.sets,
        }
    }

    pub fn dirty_count(&self) -> usize {
        dirty_count(&self.achievements, &self.stats)
    }

    pub fn has_stat_errors(&self) -> bool {
        has_stat_errors(&self.stats)
    }

    pub fn has_pending_reveals(&self) -> bool {
        !self.reveal_queue.is_empty()
    }

    pub fn apply_confirm_matches(&self) -> bool {
        self.apply_confirm_input
            .trim()
            .eq_ignore_ascii_case("confirmed")
    }

    pub fn has_fading_cards(&self) -> bool {
        self.achievements
            .iter()
            .any(|r| r.has_appeared && r.card_opacity < 1.0)
    }

    pub fn tick_animations(&mut self, delta_secs: f32) {
        const SPINNER_DEG_PER_SEC: f32 = 180.0;
        const CARD_OPACITY_PER_SEC: f32 = 6.0;
        const GLOW_RAD_PER_SEC: f32 = 3.0;
        const REVEAL_INTERVAL_SECS: f32 = 0.005;

        let busy = matches!(
            self.phase,
            GameViewPhase::Connecting | GameViewPhase::WaitingStats | GameViewPhase::Saving
        );
        if busy {
            self.spinner_angle = (self.spinner_angle + SPINNER_DEG_PER_SEC * delta_secs) % 360.0;
        }

        if self.has_fading_cards() {
            for row in &mut self.achievements {
                if row.has_appeared && row.card_opacity < 1.0 {
                    row.card_opacity =
                        (row.card_opacity + CARD_OPACITY_PER_SEC * delta_secs).min(1.0);
                }
            }
        }

        if self.derived.has_legendary_visible {
            self.rare_glow_phase = (self.rare_glow_phase + GLOW_RAD_PER_SEC * delta_secs)
                % (2.0 * std::f32::consts::PI);
        }

        if self.has_pending_reveals() {
            self.reveal_accumulator += delta_secs;
            let mut popped_any = false;
            while self.reveal_accumulator >= REVEAL_INTERVAL_SECS {
                self.reveal_accumulator -= REVEAL_INTERVAL_SECS;
                let Some(id) = self.reveal_queue.pop_front() else {
                    self.reveal_accumulator = 0.0;
                    break;
                };
                if let Some(row) = self.achievements.iter_mut().find(|r| r.data.id == id) {
                    row.has_appeared = true;
                    popped_any = true;
                }
            }
            if popped_any {
                self.recompute_derived();
            }
        } else {
            self.reveal_accumulator = 0.0;
        }
    }

    pub fn has_active_animations(&self) -> bool {
        matches!(
            self.phase,
            GameViewPhase::Connecting | GameViewPhase::WaitingStats | GameViewPhase::Saving
        ) || self.has_pending_reveals()
            || self.has_fading_cards()
            || self.derived.has_legendary_visible
    }
}

pub(crate) fn compute_tier_breakdown(achievements: &[AchievementRow]) -> Vec<(RarityTier, u32)> {
    let tier_map = compute_tier_map(achievements);
    let mut counts: HashMap<RarityTier, u32> = HashMap::new();
    for row in achievements {
        if row.effective_achieved()
            && let Some(&tier) = tier_map.get(&row.data.id)
        {
            *counts.entry(tier).or_insert(0) += 1;
        }
    }
    [
        RarityTier::Common,
        RarityTier::Uncommon,
        RarityTier::Rare,
        RarityTier::Mythical,
        RarityTier::Legendary,
    ]
    .iter()
    .filter_map(|&t| counts.get(&t).map(|&c| (t, c)))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_view::types::{AchievementData, compute_tier_map};

    fn state_with(set_ids: &[Option<i32>]) -> GameViewState {
        let mut state = GameViewState::new(0);
        state.achievements = set_ids
            .iter()
            .enumerate()
            .map(|(i, set_id)| {
                let mut row = AchievementRow::from(AchievementData {
                    set_id: *set_id,
                    id: format!("a{i}"),
                    display_name: format!("a{i}"),
                    description: String::new(),
                    is_hidden: false,
                    is_achieved: i % 3 == 0,
                    unlock_time: None,
                    permission: 0,
                    icon: None,
                });
                row.has_appeared = true;
                row.rarity_percent = Some(i as f32);
                row
            })
            .collect();
        state.sets = vec![steamlens_core::AchievementSet {
            id: 1,
            name: "Extra".to_owned(),
            dlc_app_id: None,
            order: 0,
            is_owned: true,
            achievement_count: 0,
        }];
        state.recompute_derived();
        state
    }

    fn pipeline_without_sets(state: &GameViewState) -> Vec<usize> {
        let tier_map = compute_tier_map(&state.achievements);
        visible_achievement_indices(
            &state.achievements,
            &tier_map,
            &VisibleQuery {
                filter: state.filter,
                search: &state.search_query,
                sort: state.achievement_sort,
                rarity_tier_set: &state.rarity_tier_set,
                include_hidden: state.include_hidden,
                unlocked_at_top: state.unlocked_at_top,
                set_filter: SetFilter::All,
                sets: &[],
            },
        )
    }

    #[test]
    fn zero_or_one_set_games_have_no_set_ui_and_unchanged_pipeline() {
        for ids in [
            vec![],
            vec![None; 5],
            vec![Some(1); 4],
            vec![None, None, None, None, None, None],
        ] {
            let state = state_with(&ids);
            assert!(!state.derived.set_ui_active());
            assert!(state.derived.sets.is_empty());
            assert_eq!(state.derived.visible_indices, pipeline_without_sets(&state));
        }
    }

    #[test]
    fn two_sets_enable_the_set_ui_without_changing_the_unfiltered_list() {
        let state = state_with(&[None, Some(1), Some(1), None]);
        assert!(state.derived.set_ui_active());
        assert_eq!(state.derived.visible_indices, pipeline_without_sets(&state));
    }

    #[test]
    fn set_filter_narrows_visible_indices_and_scopes_the_summary() {
        let mut state = state_with(&[None, Some(1), Some(1), None]);
        let whole = state.derived.summary;
        assert_eq!(whole.achievement_total, 4);
        assert_eq!(whole.earned_total, 2);

        state.set_filter = SetFilter::Set(Some(1));
        state.recompute_scope();
        assert_eq!(state.derived.visible_indices.len(), 2);
        assert!(
            state
                .derived
                .visible_indices
                .iter()
                .all(|&i| state.achievements[i].data.set_id == Some(1))
        );
        assert_eq!(state.derived.summary.achievement_total, 2);
        assert_eq!(state.derived.summary.earned_total, 0);

        state.set_filter = SetFilter::All;
        state.recompute_scope();
        assert_eq!(
            state.derived.summary.achievement_total,
            whole.achievement_total
        );
        assert_eq!(state.derived.summary.earned_total, whole.earned_total);
        assert_eq!(
            state.derived.summary.rated_unlocked(),
            whole.rated_unlocked()
        );
    }

    #[test]
    fn scope_all_matches_the_whole_game_summary() {
        let state = state_with(&[None, Some(1), Some(1), None, None]);
        let whole = crate::game_view::widget::compute_game_summary(&state.achievements);
        let derived = state.derived.summary;
        assert_eq!(derived.achievement_total, whole.achievement_total);
        assert_eq!(derived.earned_total, whole.earned_total);
        assert_eq!(derived.rated_unlocked(), whole.rated_unlocked());
        assert!(state.scope().is_none());
    }

    #[test]
    fn tier_counts_follow_the_scope_with_global_tiers() {
        let mut state = state_with(&[None, Some(1), Some(1), None, None, Some(1)]);
        let tier_map = state.derived.tier_map.clone();
        let count_in = |set: Option<i32>, tier: RarityTier| {
            state
                .achievements
                .iter()
                .filter(|r| r.data.set_id == set)
                .filter(|r| tier_map.get(&r.data.id) == Some(&tier))
                .count()
        };
        let expected_set: Vec<usize> = [RarityTier::Common, RarityTier::Legendary]
            .iter()
            .map(|&t| count_in(Some(1), t))
            .collect();
        let total_in_set: usize = [
            RarityTier::Common,
            RarityTier::Uncommon,
            RarityTier::Rare,
            RarityTier::Mythical,
            RarityTier::Legendary,
        ]
        .iter()
        .map(|&t| state.derived.tier_counts.get(t))
        .sum();
        assert_eq!(total_in_set, tier_map.len());

        state.set_filter = SetFilter::Set(Some(1));
        state.recompute_scope();
        assert_eq!(
            state.derived.tier_counts.get(RarityTier::Common),
            expected_set[0]
        );
        assert_eq!(
            state.derived.tier_counts.get(RarityTier::Legendary),
            expected_set[1]
        );
        let scoped_total: usize = [
            RarityTier::Common,
            RarityTier::Uncommon,
            RarityTier::Rare,
            RarityTier::Mythical,
            RarityTier::Legendary,
        ]
        .iter()
        .map(|&t| state.derived.tier_counts.get(t))
        .sum();
        assert_eq!(scoped_total, 3);
        assert!(Arc::ptr_eq(&tier_map, &state.derived.tier_map));
    }

    #[test]
    fn rowless_unowned_scope_reports_the_schema_total() {
        let mut state = state_with(&[None, None]);
        state.sets = vec![steamlens_core::AchievementSet {
            id: 7,
            name: "Paid".to_owned(),
            dlc_app_id: None,
            order: 0,
            is_owned: false,
            achievement_count: 12,
        }];
        state.recompute_derived();
        state.set_filter = SetFilter::Set(Some(7));
        state.recompute_scope();
        assert_eq!(state.derived.summary.achievement_total, 12);
        assert_eq!(state.derived.summary.earned_total, 0);
    }

    #[test]
    fn below_the_gate_the_scope_is_always_the_whole_game() {
        let mut state = state_with(&[Some(1), Some(1), Some(1)]);
        state.set_filter = SetFilter::Set(Some(1));
        state.recompute_derived();
        assert_eq!(state.set_filter, SetFilter::All);
        assert_eq!(state.derived.summary.achievement_total, 3);
        assert!(state.scope().is_none());
    }

    #[test]
    fn stale_set_filter_resets_to_all_when_the_set_disappears() {
        let mut state = state_with(&[None, Some(1)]);
        state.set_filter = SetFilter::Set(Some(1));
        state.recompute_derived();
        assert_eq!(state.set_filter, SetFilter::Set(Some(1)));

        state.achievements.retain(|r| r.data.set_id.is_none());
        state.recompute_derived();
        assert_eq!(state.set_filter, SetFilter::All);
        assert_eq!(state.derived.visible_indices.len(), 1);
    }

    #[test]
    fn pending_toggles_do_not_change_set_counts() {
        let mut state = state_with(&[None, Some(1), Some(1), None]);
        let before = state.derived.sets.clone();
        state.achievements[1].is_dirty = true;
        state.recompute_derived();
        assert_eq!(state.derived.sets, before);
    }
}
