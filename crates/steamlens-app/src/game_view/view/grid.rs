use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use iced::widget::{button, column, container, row, space, stack, text};
use iced::{Alignment, Color, Element, Length, Padding};

use super::card::{SetChip, achievement_card_widget, legendary_glow_overlay};
use super::set_tabs::{empty_notice, tab_strip};
use crate::game_view::types::RarityTier;
use crate::game_view::types::{AchievementRow, BulkOp, bulk_counts, bulk_labels};
use crate::game_view::{GameViewMessage, GameViewState};
use crate::ui::grid::{GridLayout, responsive_card_grid};
use crate::ui::theme::{palette, theme_from_iced};
use crate::ui::widgets::skeleton::{SKELETON_DEFAULT_RADIUS, skeleton_box};

const BULK_SCOPE_MAX_WIDTH: f32 = 160.0;
pub(super) const ACH_CARD_GAP: f32 = 12.0;
pub(super) const ACH_MIN_GAP: f32 = 12.0;
pub(super) const ACH_CARD_WIDTH: f32 = 260.0;
pub(super) const ACH_CARD_TEXT_COL_SPACING: u32 = 2;
pub(super) const ACH_CARD_ICON: f32 = 64.0;
pub(super) const ACH_CARD_HEIGHT: f32 = 140.0;
pub(super) const ACH_CARD_TITLE_TEXT_SIZE: f32 = 13.0;
pub(super) const ACH_CARD_DESCRIPTION_TEXT_SIZE: f32 = 11.0;
pub(super) const SKELETON_ACH_CARD_STATUS_PILL_WIDTH: f32 = 80.0;
pub(super) const SKELETON_ACH_CARD_RARITY_PILL_WIDTH: f32 = 60.0;
pub(super) const SKELETON_ACH_CARD_PILL_HEIGHT: f32 = 18.0;

static ACH_GRID_SCROLL_ID: LazyLock<iced::widget::Id> =
    LazyLock::new(|| iced::widget::Id::new("achievement-grid"));

pub(super) fn achievements_tab<'a>(
    state: &'a GameViewState,
    skeleton_phase: f32,
    app_theme: crate::ui::theme::AppTheme,
) -> Element<'a, GameViewMessage> {
    let mut col = column![].spacing(0).height(Length::Fill);
    if let Some(strip) = tab_strip(state) {
        col = col.push(strip);
    }
    col = col.push(achievement_list(state, skeleton_phase, app_theme));
    col.into()
}

pub(super) fn bulk_action_buttons(state: &GameViewState) -> Element<'_, GameViewMessage> {
    let labels = bulk_labels(
        state.scope(),
        bulk_counts(&state.achievements, &state.derived.visible_indices),
        state.cache_only,
    );
    let mk_outlined =
        |lbl: String, use_accent: bool, m: GameViewMessage| -> Element<'_, GameViewMessage> {
            button(
                text(lbl)
                    .size(12)
                    .style(move |t: &iced::Theme| iced::widget::text::Style {
                        color: Some(if use_accent {
                            palette(theme_from_iced(t)).accent
                        } else {
                            palette(theme_from_iced(t)).text_muted
                        }),
                    }),
            )
            .on_press(m)
            .padding(Padding::default().left(12).right(12).top(6).bottom(6))
            .style(move |t: &iced::Theme, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                let p = palette(theme_from_iced(t));
                button::Style {
                    background: if hovered {
                        Some(iced::Background::Color(p.hover))
                    } else {
                        None
                    },
                    border: iced::Border {
                        color: p.border,
                        width: 1.0,
                        radius: 6.0.into(),
                    },
                    text_color: if use_accent { p.accent } else { p.text_muted },
                    ..button::Style::default()
                }
            })
            .into()
        };

    let mut actions = row![].spacing(6).align_y(Alignment::Center);
    if let Some(caption) = labels.scope_caption {
        actions = actions.push(
            container(text(caption).size(12).wrapping(text::Wrapping::None).style(
                |t: &iced::Theme| iced::widget::text::Style {
                    color: Some(palette(theme_from_iced(t)).text_primary),
                },
            ))
            .max_width(BULK_SCOPE_MAX_WIDTH)
            .clip(true),
        );
    }
    actions = actions
        .push(mk_outlined(
            labels.unlock,
            true,
            GameViewMessage::BulkAction(BulkOp::Unlock),
        ))
        .push(mk_outlined(
            labels.lock,
            false,
            GameViewMessage::BulkAction(BulkOp::Lock),
        ))
        .push(mk_outlined(
            labels.invert,
            false,
            GameViewMessage::BulkAction(BulkOp::Invert),
        ));
    if let Some(note) = labels.note {
        actions = actions.push(text(note).size(11).wrapping(text::Wrapping::None).style(
            |t: &iced::Theme| iced::widget::text::Style {
                color: Some(palette(theme_from_iced(t)).text_muted),
            },
        ));
    }
    actions.into()
}

pub(super) fn achievement_list(
    state: &GameViewState,
    skeleton_phase: f32,
    app_theme: crate::ui::theme::AppTheme,
) -> Element<'_, GameViewMessage> {
    if let Some(notice) = empty_notice(state, app_theme) {
        return notice;
    }

    if state.achievements.is_empty() {
        return build_skeleton_ach_grid(state, skeleton_phase);
    }

    let cards: Vec<&AchievementRow> = state
        .derived
        .visible_indices
        .iter()
        .map(|&i| &state.achievements[i])
        .collect();

    let query_lower = state.search_query.to_lowercase();
    let glow_pulse = (state.rare_glow_phase.sin() + 1.0) * 0.5;
    let tier_map = state.derived.tier_map.clone();
    let cache_only = state.cache_only;
    let icon_handles = &state.icon_handles;
    let set_chips = set_chip_lookup(state);

    responsive_card_grid(
        cards,
        GridLayout {
            card_w: ACH_CARD_WIDTH,
            card_h: ACH_CARD_HEIGHT,
            min_gap: ACH_MIN_GAP,
            row_spacing: ACH_CARD_GAP,
            padding_top: 8.0,
            padding_bottom: 4.0,
        },
        ACH_GRID_SCROLL_ID.clone(),
        state.achievement_grid_scroll_y,
        GameViewMessage::AchievementGridScrolled,
        move |entry: &&AchievementRow| {
            let tier = tier_map.get(&entry.data.id).copied();
            let icon_handle = icon_handles.get(&entry.data.id).cloned();
            let set_chip = set_chips.get(&entry.data.set_id).cloned();
            let is_ready = entry.is_spoiler_hidden()
                || cache_only
                || (entry.data.icon.is_some() && entry.rarity_percent.is_some());
            if is_ready {
                let static_card = achievement_card_widget(
                    entry,
                    ACH_CARD_WIDTH,
                    query_lower.clone(),
                    tier,
                    app_theme,
                    icon_handle,
                    set_chip,
                );
                if matches!(tier, Some(RarityTier::Legendary)) && entry.effective_achieved() {
                    let overlay = legendary_glow_overlay(
                        glow_pulse,
                        ACH_CARD_WIDTH,
                        ACH_CARD_HEIGHT,
                        app_theme,
                    );
                    stack![static_card, overlay].into()
                } else {
                    static_card
                }
            } else {
                build_skeleton_ach_card(ACH_CARD_WIDTH, skeleton_phase)
            }
        },
    )
}

pub(super) fn set_chip_lookup(state: &GameViewState) -> HashMap<Option<i32>, SetChip> {
    state
        .derived
        .sets
        .iter()
        .map(|set| {
            (
                set.id,
                SetChip {
                    color_index: set.color_index,
                    name: Arc::from(set.name.as_str()),
                },
            )
        })
        .collect()
}

pub(super) fn build_skeleton_ach_grid(
    state: &GameViewState,
    skeleton_phase: f32,
) -> Element<'static, GameViewMessage> {
    let count = state
        .achievements
        .len()
        .max(state.expected_total as usize)
        .max(6);

    let placeholders: Vec<()> = (0..count).map(|_| ()).collect();

    responsive_card_grid(
        placeholders,
        GridLayout {
            card_w: ACH_CARD_WIDTH,
            card_h: ACH_CARD_HEIGHT,
            min_gap: ACH_MIN_GAP,
            row_spacing: ACH_CARD_GAP,
            padding_top: 8.0,
            padding_bottom: 4.0,
        },
        ACH_GRID_SCROLL_ID.clone(),
        state.achievement_grid_scroll_y,
        GameViewMessage::AchievementGridScrolled,
        move |_: &()| build_skeleton_ach_card(ACH_CARD_WIDTH, skeleton_phase),
    )
}

pub(super) fn build_skeleton_ach_card(
    card_w: f32,
    phase: f32,
) -> Element<'static, GameViewMessage> {
    let icon = skeleton_box(ACH_CARD_ICON, ACH_CARD_ICON, SKELETON_DEFAULT_RADIUS, phase);

    let title_w = card_w * 0.60;
    let desc_w = card_w * 0.80;

    let text_col = column![
        skeleton_box(
            title_w,
            ACH_CARD_TITLE_TEXT_SIZE,
            SKELETON_DEFAULT_RADIUS,
            phase
        ),
        skeleton_box(
            desc_w,
            ACH_CARD_DESCRIPTION_TEXT_SIZE,
            SKELETON_DEFAULT_RADIUS,
            phase
        ),
    ]
    .spacing(ACH_CARD_TEXT_COL_SPACING);

    let top_row = row![icon, text_col]
        .spacing(8)
        .align_y(Alignment::Start)
        .padding(Padding::from([8u16, 8]));

    let pill1 = skeleton_box(
        SKELETON_ACH_CARD_STATUS_PILL_WIDTH,
        SKELETON_ACH_CARD_PILL_HEIGHT,
        SKELETON_DEFAULT_RADIUS,
        phase,
    );
    let pill2 = skeleton_box(
        SKELETON_ACH_CARD_RARITY_PILL_WIDTH,
        SKELETON_ACH_CARD_PILL_HEIGHT,
        SKELETON_DEFAULT_RADIUS,
        phase,
    );

    let bottom_row = container(
        row![pill1, space().width(Length::Fill), pill2]
            .align_y(Alignment::Center)
            .padding(Padding::default().right(8).bottom(8)),
    )
    .width(Length::Fill);

    let separator = container(iced::widget::rule::horizontal(1))
        .padding(Padding::default().left(8).right(8).top(8).bottom(0))
        .width(Length::Fixed(card_w));

    let card_body = column![
        top_row,
        iced::widget::Space::new().height(Length::Fixed(10.0)),
        separator,
        iced::widget::Space::new().height(Length::Fill),
        bottom_row,
    ]
    .spacing(0);

    let card_container = container(card_body)
        .width(Length::Fixed(card_w))
        .height(Length::Fixed(ACH_CARD_HEIGHT))
        .style(|t: &iced::Theme| container::Style {
            background: Some(iced::Background::Color(palette(theme_from_iced(t)).border)),
            border: iced::Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            ..container::Style::default()
        });

    card_container.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_view::types::{AchievementData, AchievementRow};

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
        state.recompute_derived();
        state
    }

    #[test]
    fn no_chips_for_zero_or_one_non_empty_set() {
        for ids in [vec![], vec![None, None], vec![Some(4), Some(4)]] {
            assert!(set_chip_lookup(&state_with(&ids)).is_empty());
        }
    }

    #[test]
    fn chips_map_each_set_to_its_color_index() {
        let chips = set_chip_lookup(&state_with(&[None, Some(7), Some(7)]));
        assert_eq!(chips.len(), 2);
        assert_eq!(chips[&None].color_index, 0);
        assert_eq!(chips[&Some(7)].color_index, 1);
    }
}
