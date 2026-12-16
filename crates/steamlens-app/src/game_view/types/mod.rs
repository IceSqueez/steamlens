mod apply;
mod display_order;
mod filters;
mod rarity;
mod rows;
mod scope;
mod set_filter;
mod set_summary;

pub use apply::{BulkOp, build_apply_payload, dirty_count, has_stat_errors};
#[cfg(test)]
pub use display_order::visible_achievement_ids;
pub use display_order::{VisibleQuery, visible_achievement_indices};
pub use filters::{AchievementFilter, AchievementSort};
pub use rarity::{RarityTier, assign_tiers_from_percentages, compute_tier_map};
pub use rows::{AchievementData, AchievementRow, AchievementStatus, StatData, StatRow, StatValue};
pub use scope::{TierCounts, bulk_counts, bulk_labels, scope_set, scoped_rows, scoped_tier_counts};
pub use set_filter::SetFilter;
pub use set_summary::{SetSummary, compute_set_summaries, set_ui_applies};
