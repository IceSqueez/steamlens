use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{Space, button, column, container, row, scrollable, text};
use iced::{Alignment, Background, Border, Color, Element, Font, Length, Padding};

use crate::game_view::types::{SetFilter, SetSummary};
use crate::game_view::{GameViewMessage, GameViewState};
use crate::ui::set_color::set_color;
use crate::ui::theme::{AppTheme, ThemePalette, palette, theme_from_iced};
use crate::ui::widgets::tooltip_box::tooltip_box;

const STRIP_HEIGHT: f32 = 36.0;
const STRIP_PAD_LEFT: f32 = 16.0;
const TAB_PAD_X: f32 = 12.0;
const TAB_PAD_TOP: f32 = 6.0;
const TAB_PAD_BOTTOM: f32 = 4.0;
const TAB_CONTENT_SPACING: f32 = 6.0;
const NAME_TEXT_SIZE: f32 = 12.0;
const COUNT_TEXT_SIZE: f32 = 11.0;
const MAX_NAME_CHARS: usize = 18;
const LINE_HEIGHT: f32 = 2.0;
const DIVIDER_HEIGHT: f32 = 16.0;
const DIVIDER_MARGIN: f32 = 6.0;
const COUNT_ALPHA: f32 = 0.65;
const LOCKED_ALPHA: f32 = 0.55;
const LOCK_BODY_WIDTH: f32 = 9.0;
const LOCK_BODY_HEIGHT: f32 = 6.0;
const LOCK_SHACKLE_WIDTH: f32 = 5.0;
const LOCK_SHACKLE_HEIGHT: f32 = 4.0;
const LOCK_STROKE: f32 = 1.5;
const EMPTY_TEXT_SIZE: f32 = 13.0;

#[derive(Debug, Clone, PartialEq)]
struct Tab {
    filter: SetFilter,
    label: String,
    counts: String,
    tooltip: String,
    color_index: Option<usize>,
    locked: bool,
    active: bool,
    divider_before: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum GridEmpty {
    NoMatch,
    DlcNotOwned { name: String, total: u32 },
}

fn achievement_noun(count: u32) -> &'static str {
    if count == 1 {
        "achievement"
    } else {
        "achievements"
    }
}

fn truncate_label(name: &str) -> String {
    if name.chars().count() <= MAX_NAME_CHARS {
        return name.to_owned();
    }
    let kept: String = name.chars().take(MAX_NAME_CHARS - 1).collect();
    format!("{}\u{2026}", kept.trim_end())
}

fn set_tooltip(set: &SetSummary, locked: bool) -> String {
    match (locked, set.has_rows) {
        (true, false) => format!(
            "{} \u{00B7} DLC not owned \u{00B7} {} {}",
            set.name,
            set.total,
            achievement_noun(set.total)
        ),
        (true, true) => format!(
            "{} \u{00B7} DLC not owned \u{00B7} {} of {} unlocked",
            set.name, set.unlocked, set.total
        ),
        (false, _) => format!(
            "{} \u{00B7} {} of {} unlocked",
            set.name, set.unlocked, set.total
        ),
    }
}

fn tabs(state: &GameViewState) -> Vec<Tab> {
    let sets = &state.derived.sets;
    let offline = state.cache_only;
    let (all_unlocked, all_total) = sets
        .iter()
        .filter(|s| s.has_rows)
        .fold((0, 0), |(u, t), s| (u + s.unlocked, t + s.total));

    let mut out = vec![Tab {
        filter: SetFilter::All,
        label: "All".to_owned(),
        counts: all_total.to_string(),
        tooltip: format!("All sets \u{00B7} {all_unlocked} of {all_total} unlocked"),
        color_index: None,
        locked: false,
        active: state.set_filter == SetFilter::All,
        divider_before: false,
    }];

    let owned = sets.iter().filter(|s| !s.is_locked_dlc(offline));
    let unowned = sets.iter().filter(|s| s.is_locked_dlc(offline));
    for set in owned.chain(unowned) {
        let filter = SetFilter::Set(set.id);
        let locked = set.is_locked_dlc(offline);
        let first_locked = locked && !out.iter().any(|t| t.locked);
        out.push(Tab {
            filter,
            label: truncate_label(&set.name),
            counts: format!("{}/{}", set.unlocked, set.total),
            tooltip: set_tooltip(set, locked),
            color_index: Some(set.color_index),
            locked,
            active: state.set_filter == filter,
            divider_before: out.len() == 1 || first_locked,
        });
    }
    out
}

fn grid_empty(
    filter: SetFilter,
    sets: &[SetSummary],
    visible_is_empty: bool,
    offline: bool,
) -> Option<GridEmpty> {
    if !visible_is_empty {
        return None;
    }
    let SetFilter::Set(id) = filter else {
        return None;
    };
    match sets.iter().find(|s| s.id == id) {
        Some(set) if !set.has_rows && set.is_locked_dlc(offline) => Some(GridEmpty::DlcNotOwned {
            name: set.name.clone(),
            total: set.total,
        }),
        _ => Some(GridEmpty::NoMatch),
    }
}

pub(super) fn empty_notice(
    state: &GameViewState,
    theme: AppTheme,
) -> Option<Element<'_, GameViewMessage>> {
    let empty = grid_empty(
        state.set_filter,
        &state.derived.sets,
        state.derived.visible_indices.is_empty(),
        state.cache_only,
    )?;
    let message = match empty {
        GridEmpty::NoMatch => "No achievements match".to_owned(),
        GridEmpty::DlcNotOwned { name, total } => format!(
            "{name} \u{2014} DLC not owned \u{00B7} {total} {}",
            achievement_noun(total)
        ),
    };
    Some(
        container(
            text(message)
                .size(EMPTY_TEXT_SIZE)
                .color(palette(theme).text_muted),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into(),
    )
}

pub(super) fn tab_strip(state: &GameViewState) -> Option<Element<'_, GameViewMessage>> {
    if !state.derived.set_ui_active() {
        return None;
    }
    let mut items = row![].align_y(Alignment::Center);
    for tab in tabs(state) {
        if tab.divider_before {
            items = items.push(divider());
        }
        items = items.push(tab_button(tab, state.set_filter));
    }

    let strip = scrollable(items)
        .direction(Direction::Horizontal(Scrollbar::hidden()))
        .style(|t: &iced::Theme, status| {
            let mut style = scrollable::default(t, status);
            style.container = container::Style::default();
            style
        });

    Some(
        container(strip)
            .width(Length::Fill)
            .height(Length::Fixed(STRIP_HEIGHT))
            .padding(Padding::default().left(STRIP_PAD_LEFT))
            .into(),
    )
}

fn divider() -> Element<'static, GameViewMessage> {
    container(
        container(Space::new())
            .width(Length::Fixed(1.0))
            .height(Length::Fixed(DIVIDER_HEIGHT))
            .style(|t: &iced::Theme| container::Style {
                background: Some(Background::Color(palette(theme_from_iced(t)).border)),
                ..container::Style::default()
            }),
    )
    .padding(
        Padding::default()
            .left(DIVIDER_MARGIN)
            .right(DIVIDER_MARGIN),
    )
    .into()
}

fn tab_tint(p: &ThemePalette, color_index: Option<usize>) -> Color {
    match color_index {
        Some(i) => set_color(p, i),
        None => p.accent,
    }
}

fn tab_button(tab: Tab, current: SetFilter) -> Element<'static, GameViewMessage> {
    let Tab {
        filter,
        label,
        counts,
        tooltip,
        color_index,
        locked,
        active,
        ..
    } = tab;
    let fade = if locked { LOCKED_ALPHA } else { 1.0 };

    let name_font = if active {
        Font {
            weight: iced::font::Weight::Semibold,
            ..Font::DEFAULT
        }
    } else {
        Font::DEFAULT
    };
    let mut content = row![
        text(label)
            .size(NAME_TEXT_SIZE)
            .font(name_font)
            .wrapping(text::Wrapping::None)
    ]
    .spacing(TAB_CONTENT_SPACING)
    .align_y(Alignment::Center);
    if locked {
        content = content.push(lock_glyph());
    }
    content = content.push(
        text(counts)
            .size(COUNT_TEXT_SIZE)
            .style(move |t: &iced::Theme| iced::widget::text::Style {
                color: Some(Color {
                    a: COUNT_ALPHA * fade,
                    ..palette(theme_from_iced(t)).text_dim
                }),
            }),
    );

    let label_box = container(content).padding(
        Padding::default()
            .left(TAB_PAD_X)
            .right(TAB_PAD_X)
            .top(TAB_PAD_TOP)
            .bottom(TAB_PAD_BOTTOM),
    );

    let underline = container(Space::new())
        .width(Length::Fill)
        .height(Length::Fixed(LINE_HEIGHT))
        .style(move |t: &iced::Theme| container::Style {
            background: active
                .then(|| Background::Color(tab_tint(palette(theme_from_iced(t)), color_index))),
            ..container::Style::default()
        });

    let body = column![label_box, underline];

    let btn = button(body)
        .on_press(GameViewMessage::SetFilterChanged(current.select(filter)))
        .padding(0)
        .style(move |t: &iced::Theme, status| {
            let p = palette(theme_from_iced(t));
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: None,
                border: Border::default(),
                text_color: Color {
                    a: fade,
                    ..if active || hovered {
                        p.text_primary
                    } else {
                        p.text_muted
                    }
                },
                ..button::Style::default()
            }
        });

    tooltip_box(btn, tooltip, iced::widget::tooltip::Position::Bottom)
}

fn lock_glyph() -> Element<'static, GameViewMessage> {
    let shackle = container(Space::new())
        .width(Length::Fixed(LOCK_SHACKLE_WIDTH))
        .height(Length::Fixed(LOCK_SHACKLE_HEIGHT))
        .style(|t: &iced::Theme| container::Style {
            border: Border {
                color: Color {
                    a: LOCKED_ALPHA,
                    ..palette(theme_from_iced(t)).text_muted
                },
                width: LOCK_STROKE,
                radius: (LOCK_SHACKLE_WIDTH / 2.0).into(),
            },
            ..container::Style::default()
        });
    let body = container(Space::new())
        .width(Length::Fixed(LOCK_BODY_WIDTH))
        .height(Length::Fixed(LOCK_BODY_HEIGHT))
        .style(|t: &iced::Theme| container::Style {
            background: Some(Background::Color(Color {
                a: LOCKED_ALPHA,
                ..palette(theme_from_iced(t)).text_muted
            })),
            border: Border {
                radius: 1.5.into(),
                ..Border::default()
            },
            ..container::Style::default()
        });
    column![shackle, body].align_x(Alignment::Center).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_view::types::{AchievementData, AchievementRow};

    fn row_in(id: &str, set_id: Option<i32>, achieved: bool) -> AchievementRow {
        let mut row = AchievementRow::from(AchievementData {
            set_id,
            id: id.to_owned(),
            display_name: id.to_owned(),
            description: String::new(),
            is_hidden: false,
            is_achieved: achieved,
            unlock_time: None,
            permission: 0,
            icon: None,
        });
        row.has_appeared = true;
        row
    }

    fn set(id: i32, order: i32, owned: bool, count: u32) -> steamlens_core::AchievementSet {
        named_set(id, order, owned, count, &format!("Set {id}"))
    }

    fn named_set(
        id: i32,
        order: i32,
        owned: bool,
        count: u32,
        name: &str,
    ) -> steamlens_core::AchievementSet {
        steamlens_core::AchievementSet {
            id,
            name: name.to_owned(),
            dlc_app_id: None,
            order,
            is_owned: owned,
            achievement_count: count,
        }
    }

    fn state_with(
        rows: &[(Option<i32>, bool)],
        sets: Vec<steamlens_core::AchievementSet>,
    ) -> GameViewState {
        let mut state = GameViewState::new(0);
        state.achievements = rows
            .iter()
            .enumerate()
            .map(|(i, (set_id, achieved))| row_in(&format!("a{i}"), *set_id, *achieved))
            .collect();
        state.sets = sets;
        state.recompute_derived();
        state
    }

    #[test]
    fn no_strip_below_the_gate() {
        for rows in [
            vec![],
            vec![(None, false), (None, true)],
            vec![(Some(1), false), (Some(1), true)],
        ] {
            let state = state_with(&rows, vec![set(1, 0, true, 0)]);
            assert!(tab_strip(&state).is_none());
        }
    }

    #[test]
    fn strip_present_for_two_non_empty_sets() {
        let state = state_with(&[(None, false), (Some(1), true)], vec![set(1, 0, true, 0)]);
        assert!(tab_strip(&state).is_some());
    }

    #[test]
    fn strip_present_when_a_second_set_has_only_schema_members() {
        let state = state_with(&[(None, false)], vec![set(7, 0, false, 12)]);
        assert!(tab_strip(&state).is_some());
    }

    #[test]
    fn below_the_gate_there_are_no_chips_and_the_pipeline_is_untouched() {
        let state = state_with(
            &[(Some(1), false), (Some(1), true)],
            vec![set(1, 0, true, 2)],
        );
        assert!(state.derived.sets.is_empty());
        assert!(super::super::grid::set_chip_lookup(&state).is_empty());
        let mut visible = state.derived.visible_indices.clone();
        visible.sort_unstable();
        assert_eq!(visible, vec![0, 1]);
    }

    #[test]
    fn tabs_start_with_all_then_base_then_sets_in_order() {
        let state = state_with(
            &[
                (None, true),
                (None, false),
                (Some(2), true),
                (Some(5), false),
            ],
            vec![set(2, 0, true, 1), set(5, 1, true, 1)],
        );
        let tabs = tabs(&state);
        let labels: Vec<&str> = tabs.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(labels, vec!["All", "Base Game", "Set 2", "Set 5"]);
        assert_eq!(tabs[0].counts, "4");
        assert_eq!(tabs[1].counts, "1/2");
        assert_eq!(
            tabs.iter().map(|t| t.color_index).collect::<Vec<_>>(),
            vec![None, Some(0), Some(1), Some(2)]
        );
        assert!(tabs[0].active && tabs.iter().skip(1).all(|t| !t.active));
    }

    #[test]
    fn a_divider_separates_all_from_the_sets_and_nothing_else_when_all_are_owned() {
        let state = state_with(
            &[(None, true), (Some(2), true), (Some(5), false)],
            vec![set(2, 0, true, 1), set(5, 1, true, 1)],
        );
        let dividers: Vec<bool> = tabs(&state).iter().map(|t| t.divider_before).collect();
        assert_eq!(dividers, vec![false, true, false, false]);
    }

    #[test]
    fn unowned_sets_follow_a_divider_after_the_owned_ones_online() {
        let state = state_with(
            &[(None, true), (Some(3), true)],
            vec![set(2, 0, false, 5), set(3, 1, true, 1), set(4, 2, false, 6)],
        );
        let tabs = tabs(&state);
        let ids: Vec<SetFilter> = tabs.iter().skip(1).map(|t| t.filter).collect();
        assert_eq!(
            ids,
            vec![
                SetFilter::Set(None),
                SetFilter::Set(Some(3)),
                SetFilter::Set(Some(2)),
                SetFilter::Set(Some(4)),
            ]
        );
        let locked: Vec<bool> = tabs.iter().map(|t| t.locked).collect();
        assert_eq!(locked, vec![false, false, false, true, true]);
        let dividers: Vec<bool> = tabs.iter().map(|t| t.divider_before).collect();
        assert_eq!(dividers, vec![false, true, false, true, false]);
    }

    #[test]
    fn active_tab_follows_the_filter() {
        let mut state = state_with(&[(None, true), (Some(2), false)], vec![set(2, 0, true, 1)]);
        state.set_filter = SetFilter::Set(Some(2));
        let active: Vec<bool> = tabs(&state).iter().map(|t| t.active).collect();
        assert_eq!(active, vec![false, false, true]);
    }

    #[test]
    fn unowned_rowless_set_is_locked_and_uses_schema_total() {
        let state = state_with(&[(None, true)], vec![set(7, 0, false, 12)]);
        let tabs = tabs(&state);
        assert_eq!(tabs[0].counts, "1");
        assert!(tabs[2].locked);
        assert_eq!(tabs[2].counts, "0/12");
        assert!(tabs[2].tooltip.contains("DLC not owned"));
        assert!(tabs[2].tooltip.contains("12 achievements"));
    }

    #[test]
    fn unowned_set_with_rows_keeps_row_counts_and_lock() {
        let state = state_with(
            &[(None, true), (Some(7), true), (Some(7), false)],
            vec![set(7, 0, false, 9)],
        );
        let tabs = tabs(&state);
        assert!(tabs[2].locked);
        assert_eq!(tabs[2].counts, "1/2");
        assert_eq!(tabs[0].counts, "3");
    }

    #[test]
    fn offline_mode_never_locks_reorders_or_claims_ownership() {
        let mut state = state_with(
            &[(None, true), (Some(3), true)],
            vec![set(2, 0, false, 5), set(3, 1, true, 1)],
        );
        state.cache_only = true;
        let tabs = tabs(&state);
        assert!(tabs.iter().all(|t| !t.locked));
        assert!(tabs.iter().all(|t| !t.tooltip.contains("not owned")));
        let ids: Vec<SetFilter> = tabs.iter().skip(1).map(|t| t.filter).collect();
        assert_eq!(
            ids,
            vec![
                SetFilter::Set(None),
                SetFilter::Set(Some(2)),
                SetFilter::Set(Some(3)),
            ]
        );
        assert_eq!(tabs.iter().filter(|t| t.divider_before).count(), 1);
    }

    #[test]
    fn long_names_truncate_with_an_ellipsis_and_short_names_do_not() {
        assert_eq!(truncate_label("Moonspell"), "Moonspell");
        let long = "Legions of the Forgotten Moonspell Expansion";
        let cut = truncate_label(long);
        assert!(cut.ends_with('\u{2026}'));
        assert!(cut.chars().count() <= MAX_NAME_CHARS);
        let state = state_with(
            &[(None, true), (Some(2), true)],
            vec![named_set(2, 0, true, 1, long)],
        );
        let tab = &tabs(&state)[2];
        assert_eq!(tab.label, cut);
        assert!(tab.tooltip.starts_with(long));
    }

    #[test]
    fn clicking_a_tab_selects_and_clicking_it_again_returns_to_all() {
        let mut state = state_with(&[(None, true), (Some(2), false)], vec![set(2, 0, true, 1)]);
        let filter = SetFilter::Set(Some(2));
        state.set_filter = state.set_filter.select(filter);
        assert_eq!(state.set_filter, filter);
        state.set_filter = state.set_filter.select(filter);
        assert_eq!(state.set_filter, SetFilter::All);
    }

    fn summaries(
        rows: &[(Option<i32>, bool)],
        sets: Vec<steamlens_core::AchievementSet>,
    ) -> Vec<SetSummary> {
        state_with(rows, sets).derived.sets
    }

    #[test]
    fn empty_state_for_an_unowned_set_without_rows() {
        let sets = summaries(&[(None, true)], vec![set(7, 0, false, 12)]);
        assert_eq!(
            grid_empty(SetFilter::Set(Some(7)), &sets, true, false),
            Some(GridEmpty::DlcNotOwned {
                name: "Set 7".to_owned(),
                total: 12
            })
        );
    }

    #[test]
    fn empty_state_is_generic_for_owned_or_offline_or_row_backed_sets() {
        let sets = summaries(
            &[(None, true), (Some(2), true)],
            vec![set(2, 0, true, 1), set(7, 1, false, 12)],
        );
        assert_eq!(
            grid_empty(SetFilter::Set(Some(2)), &sets, true, false),
            Some(GridEmpty::NoMatch)
        );
        assert_eq!(
            grid_empty(SetFilter::Set(Some(7)), &sets, true, true),
            Some(GridEmpty::NoMatch)
        );
    }

    #[test]
    fn no_empty_state_when_cards_are_visible_or_filter_is_all() {
        let sets = summaries(&[(None, true)], vec![set(7, 0, false, 12)]);
        assert_eq!(
            grid_empty(SetFilter::Set(Some(7)), &sets, false, false),
            None
        );
        assert_eq!(grid_empty(SetFilter::All, &sets, true, false), None);
    }

    #[test]
    fn unowned_set_with_rows_that_are_filtered_out_gets_the_generic_notice() {
        let sets = summaries(&[(None, true), (Some(7), true)], vec![set(7, 0, false, 9)]);
        assert_eq!(
            grid_empty(SetFilter::Set(Some(7)), &sets, true, false),
            Some(GridEmpty::NoMatch)
        );
    }

    #[test]
    fn selecting_a_rowless_set_yields_an_empty_visible_list_and_a_notice() {
        let mut state = state_with(&[(None, true), (None, false)], vec![set(7, 0, false, 3)]);
        state.set_filter = SetFilter::Set(Some(7));
        state.recompute_derived();
        assert_eq!(state.set_filter, SetFilter::Set(Some(7)));
        assert!(state.derived.visible_indices.is_empty());
        assert!(empty_notice(&state, AppTheme::Dark).is_some());
    }
}
