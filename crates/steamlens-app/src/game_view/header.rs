use std::borrow::Cow;

use super::state::GameViewState;
use super::view::{
    achievement_search_id, build_back_leading, build_game_reload_button, tier_color,
};
use super::{GameViewMessage, types};

pub fn header_content<'a>(
    state: &'a GameViewState,
    theme: crate::ui::theme::AppTheme,
) -> crate::screen::AppHeaderContent<'a> {
    use crate::screen::{SegmentItem, SegmentedControlConfig};
    use types::AchievementSort;

    let set_ui = state.derived.set_ui_active();
    let active_sort = state.achievement_sort.effective(set_ui);
    let sort_items: Vec<SegmentItem<'_>> = AchievementSort::offered(set_ui)
        .map(|s| SegmentItem {
            label: Cow::Borrowed(s.short_label()),
            tooltip: Some(s.tooltip()),
            selected: active_sort == s,
            on_press: crate::Message::GameView(GameViewMessage::AchievementSortChanged(s)),
        })
        .collect();

    let unlocked_toggle = SegmentedControlConfig {
        label: None,
        items: vec![SegmentItem {
            label: Cow::Borrowed("Unlocked at top"),
            tooltip: Some("Group unlocked achievements at the top"),
            selected: state.unlocked_at_top,
            on_press: crate::Message::GameView(GameViewMessage::UnlockedAtTopToggled),
        }],
    };

    crate::screen::AppHeaderContent {
        search: Some(crate::screen::SearchConfig {
            placeholder: "Search achievements\u{2026}",
            value: state.search_query.as_str(),
            id: achievement_search_id(),
        }),
        segments: vec![
            unlocked_toggle,
            SegmentedControlConfig {
                label: Some("SORT"),
                items: sort_items,
            },
        ],
        screen_actions: vec![build_game_reload_button()],
        leading: Some(build_back_leading()),
        status_filter: Some(build_achievement_status_strip(state)),
        category_filter: Some(build_rarity_tier_strip(state, theme)),
        theme,
    }
}

fn build_achievement_status_strip(state: &GameViewState) -> crate::screen::FilterStrip<'_> {
    use types::AchievementFilter;
    let buttons = [
        AchievementFilter::All,
        AchievementFilter::Unlocked,
        AchievementFilter::Locked,
    ]
    .into_iter()
    .map(|f| crate::screen::FilterButton {
        label: Cow::Borrowed(f.label()),
        selected: state.filter == f,
        on_press: crate::Message::GameView(GameViewMessage::FilterChanged(f)),
    })
    .collect();

    crate::screen::FilterStrip { buttons }
}

fn build_rarity_tier_strip(
    state: &GameViewState,
    theme: crate::ui::theme::AppTheme,
) -> iced::Element<'_, crate::Message> {
    use crate::ui::widgets::pill::pill;
    use iced::widget::{Space, row, text};
    use iced::{Alignment, Color, Length};
    use types::RarityTier;

    const TIER_PILL_RADIUS: f32 = 14.0;
    const TIER_PILL_PAD_H: u32 = 9;
    const TIER_PILL_PAD_V: u32 = 4;

    let tier_counts = &state.derived.tier_counts;
    let hidden_count = tier_counts.hidden;

    let any_selected = !state.rarity_tier_set.is_empty() || state.include_hidden;

    let mut chips: Vec<iced::Element<'_, crate::Message>> = Vec::new();
    for (tier, label) in [
        (RarityTier::Common, "Common"),
        (RarityTier::Uncommon, "Uncommon"),
        (RarityTier::Rare, "Rare"),
        (RarityTier::Mythical, "Mythical"),
        (RarityTier::Legendary, "Legendary"),
    ] {
        let count = tier_counts.get(tier);
        let color = tier_color(tier, theme);
        let inner = row![
            text(label).size(11).color(color),
            text(format!("{count}"))
                .size(11)
                .color(Color { a: 0.65, ..color }),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        let is_selected = state.rarity_tier_set.contains(&tier);
        let mut chip = pill(inner, color)
            .radius(TIER_PILL_RADIUS)
            .padding(TIER_PILL_PAD_H, TIER_PILL_PAD_V)
            .reserve_dot_space(true)
            .selected(is_selected)
            .on_press(crate::Message::GameView(
                GameViewMessage::RarityTierToggled(tier),
            ));
        if !any_selected || is_selected {
            chip = chip.with_dot(color);
        }
        chips.push(chip.into());
    }

    let hidden_color = crate::ui::theme::palette(crate::ui::theme::AppTheme::Dark).text_muted;
    let hidden_inner = row![
        text("Hidden").size(11).color(hidden_color),
        text(format!("{hidden_count}")).size(11).color(Color {
            a: 0.65,
            ..hidden_color
        }),
    ]
    .spacing(4)
    .align_y(Alignment::Center);
    let mut hidden_pill = pill(hidden_inner, hidden_color)
        .radius(TIER_PILL_RADIUS)
        .padding(TIER_PILL_PAD_H, TIER_PILL_PAD_V)
        .reserve_dot_space(true)
        .selected(state.include_hidden)
        .on_press(crate::Message::GameView(GameViewMessage::HiddenPillToggled));
    if !any_selected || state.include_hidden {
        hidden_pill = hidden_pill.with_dot(hidden_color);
    }
    chips.push(hidden_pill.into());

    if !state.rarity_tier_set.is_empty() || state.include_hidden {
        chips.push(Space::new().width(Length::Fill).into());
        let clear_label = text("Clear").size(11).color(hidden_color);
        chips.push(
            pill(clear_label, hidden_color)
                .radius(TIER_PILL_RADIUS)
                .padding(TIER_PILL_PAD_H, TIER_PILL_PAD_V)
                .selected(false)
                .on_press(crate::Message::GameView(
                    GameViewMessage::RarityFilterCleared,
                ))
                .into(),
        );
    }

    row(chips)
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_view::types::{AchievementData, AchievementRow, SetFilter};
    use crate::ui::theme::AppTheme;

    fn state_with(set_ids: &[Option<i32>]) -> GameViewState {
        let mut state = GameViewState::new(0);
        state.achievements = set_ids
            .iter()
            .enumerate()
            .map(|(i, set_id)| {
                AchievementRow::from(AchievementData {
                    set_id: *set_id,
                    id: format!("a{i}"),
                    display_name: format!("a{i}"),
                    description: String::new(),
                    is_hidden: false,
                    is_achieved: false,
                    unlock_time: None,
                    permission: 0,
                    icon: None,
                })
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

    fn selected_sort(state: &GameViewState) -> Vec<(String, bool)> {
        let content = header_content(state, AppTheme::Dark);
        let sort = content
            .segments
            .into_iter()
            .find(|seg| seg.label == Some("SORT"))
            .map(|seg| seg.items)
            .unwrap_or_default();
        sort.into_iter()
            .map(|item| (item.label.into_owned(), item.selected))
            .collect()
    }

    #[test]
    fn sort_segments_omit_by_set_below_the_gate() {
        let state = state_with(&[None, None, Some(1)]);
        assert!(
            selected_sort(&state)
                .iter()
                .any(|(label, _)| label == "By set")
        );
        let below = state_with(&[None, None]);
        assert!(
            selected_sort(&below)
                .iter()
                .all(|(label, _)| label != "By set")
        );
    }

    #[test]
    fn persisted_by_set_highlights_the_default_sort_below_the_gate() {
        let mut state = state_with(&[None, None]);
        state.achievement_sort = types::AchievementSort::BySet;
        let selected: Vec<_> = selected_sort(&state)
            .into_iter()
            .filter(|(_, on)| *on)
            .collect();
        assert_eq!(selected, vec![("Unlock chance".to_owned(), true)]);
    }

    #[test]
    fn tier_pill_counts_follow_the_selected_set() {
        let mut state = state_with(&[None, None, Some(1)]);
        state.set_filter = SetFilter::Set(Some(1));
        state.recompute_scope();
        assert_eq!(state.derived.summary.achievement_total, 1);
    }
}
