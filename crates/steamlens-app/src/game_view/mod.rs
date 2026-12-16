mod header;
mod messages;
mod state;
pub mod stats_panel;
pub mod types;
mod update;
mod view;
pub mod widget;

pub use header::header_content;
pub use messages::{GameViewEvent, GameViewMessage};
pub(crate) use state::compute_tier_breakdown;
pub use state::{GameViewPhase, GameViewState, SeededGameView};
pub use update::{handle_steam_reply, update};
pub use view::{GameViewProps, achievement_search_id};

pub fn view<'a>(
    state: &'a GameViewState,
    props: view::GameViewProps<'a>,
) -> iced::Element<'a, GameViewMessage> {
    view::render(state, props)
}

pub fn subscription(_state: &GameViewState) -> iced::Subscription<GameViewMessage> {
    iced::Subscription::none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_context::{
        AnimationState, AppContext, CapsuleStore, ConnectivityState, GameCacheMemory,
        SteamSnapshot, UserState, WorkerState,
    };
    use crate::messaging::MessagingCenter;
    use crate::settings::Settings;
    use crate::steam_worker::SteamReply;
    use std::path::PathBuf;
    use steamlens_core::AchievementIcon;
    use types::{AchievementData, AchievementRow};

    fn make_test_ctx() -> AppContext {
        AppContext {
            worker: WorkerState { current: None },
            settings: Settings::default(),
            settings_dirty_since: None,
            messaging: MessagingCenter::new(),
            game_cache: GameCacheMemory::default(),
            user: UserState {
                steam_root: PathBuf::from("/tmp"),
                ..UserState::default()
            },
            connectivity: ConnectivityState {
                steam_running: Some(true),
                user_logged_in: Some(true),
            },
            no_ach_cache: crate::cache::NoAchievementsCache::new(),
            steam: SteamSnapshot::default(),
            capsules: CapsuleStore::default(),
            animation: AnimationState::new(),
        }
    }

    fn make_state_with_achievement(id: &str) -> GameViewState {
        let mut state = GameViewState::new(0);
        state.achievements = vec![AchievementRow::from(AchievementData {
            set_id: None,
            id: id.to_owned(),
            display_name: id.to_owned(),
            description: String::new(),
            is_hidden: false,
            is_achieved: false,
            unlock_time: None,
            permission: 0,
            icon: None,
        })];
        state
    }

    fn sample_icon() -> AchievementIcon {
        AchievementIcon {
            width: 2,
            height: 2,
            rgba: vec![255u8; 16],
        }
    }

    #[test]
    fn icon_updated_replaces_row_icon() {
        let mut state = make_state_with_achievement("ACH_FOO");
        assert!(state.achievements[0].data.icon.is_none());

        let reply = SteamReply::IconUpdated {
            name: "ACH_FOO".to_owned(),
            icon: sample_icon(),
        };
        let _task = handle_steam_reply(&mut state, reply, &mut make_test_ctx());

        let icon = state.achievements[0]
            .data
            .icon
            .as_ref()
            .expect("icon should be set");
        assert_eq!(icon.width, 2);
        assert_eq!(icon.height, 2);
        assert_eq!(icon.rgba.len(), 16);
    }

    #[test]
    fn icon_updated_unknown_name_is_noop() {
        let mut state = make_state_with_achievement("ACH_FOO");

        let reply = SteamReply::IconUpdated {
            name: "ACH_NONEXISTENT".to_owned(),
            icon: sample_icon(),
        };
        let _task = handle_steam_reply(&mut state, reply, &mut make_test_ctx());

        assert!(state.achievements[0].data.icon.is_none());
    }

    #[test]
    fn tick_animations_drains_reveal_queue_via_accumulator() {
        use std::collections::VecDeque;

        let mut state = GameViewState::new(0);
        for i in 1u8..=3 {
            let id = format!("ACH_{i}");
            state
                .achievements
                .push(types::AchievementRow::from(types::AchievementData {
                    set_id: None,
                    id: id.clone(),
                    display_name: id.clone(),
                    description: String::new(),
                    is_hidden: false,
                    is_achieved: false,
                    unlock_time: None,
                    permission: 0,
                    icon: None,
                }));
        }
        state.reveal_queue =
            VecDeque::from(["ACH_1".to_owned(), "ACH_2".to_owned(), "ACH_3".to_owned()]);
        state.phase = GameViewPhase::Ready;

        assert!(state.has_pending_reveals(), "precondition: queue not empty");

        // One 100ms frame = ceil(100 / 30) = 3 pops via accumulator.
        state.tick_animations(0.100);

        assert!(
            !state.has_pending_reveals(),
            "all 3 reveals must have popped in a single 100ms frame"
        );
        assert!(
            state.achievements.iter().all(|r| r.has_appeared),
            "all 3 achievements must be appeared after accumulator drains"
        );
    }

    fn two_set_state() -> GameViewState {
        let mut state = GameViewState::new(1);
        state.achievements = (0..4)
            .map(|i| {
                let mut row = AchievementRow::from(AchievementData {
                    set_id: if i < 2 { None } else { Some(5) },
                    id: format!("a{i}"),
                    display_name: format!("a{i}"),
                    description: String::new(),
                    is_hidden: false,
                    is_achieved: false,
                    unlock_time: None,
                    permission: 0,
                    icon: None,
                });
                row.has_appeared = true;
                row
            })
            .collect();
        state.sets = vec![steamlens_core::AchievementSet {
            id: 5,
            name: "Extra".to_owned(),
            dlc_app_id: None,
            order: 1,
            is_owned: true,
            achievement_count: 2,
        }];
        state.recompute_derived();
        state
    }

    #[test]
    fn set_filter_resets_on_reload() {
        let mut state = two_set_state();
        let mut ctx = make_test_ctx();
        let pick = types::SetFilter::Set(Some(5));
        let _ = update(
            &mut state,
            GameViewMessage::SetFilterChanged(pick),
            &mut ctx,
        );
        assert_eq!(state.derived.visible_indices.len(), 2);
        let _ = update(&mut state, GameViewMessage::ReloadRequested, &mut ctx);
        assert_eq!(state.set_filter, types::SetFilter::All);
    }
}
