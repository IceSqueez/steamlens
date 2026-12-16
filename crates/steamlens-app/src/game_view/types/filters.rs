#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AchievementFilter {
    All,
    Unlocked,
    Locked,
}

impl AchievementFilter {
    pub fn label(self) -> &'static str {
        match self {
            AchievementFilter::All => "All",
            AchievementFilter::Unlocked => "Unlocked",
            AchievementFilter::Locked => "Locked",
        }
    }
}

impl std::fmt::Display for AchievementFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AchievementSort {
    UnlockChance,
    RarityAndName,
    Name,
    BySet,
}

impl AchievementSort {
    pub fn label(self) -> &'static str {
        match self {
            AchievementSort::UnlockChance => "Unlock Chance",
            AchievementSort::RarityAndName => "Rarity & Name",
            AchievementSort::Name => "Name",
            AchievementSort::BySet => "By Set",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            AchievementSort::UnlockChance => "Unlock chance",
            AchievementSort::RarityAndName => "Rarity & name",
            AchievementSort::Name => "A - Z",
            AchievementSort::BySet => "By set",
        }
    }

    pub fn tooltip(self) -> &'static str {
        match self {
            AchievementSort::UnlockChance => "Sort by unlock chance (rarest first)",
            AchievementSort::RarityAndName => "Sort by rarity tier, then name",
            AchievementSort::Name => "Sort by name (A to Z)",
            AchievementSort::BySet => "Group by set, then by unlock chance",
        }
    }

    pub const ALL: &'static [AchievementSort] = &[
        AchievementSort::Name,
        AchievementSort::UnlockChance,
        AchievementSort::RarityAndName,
        AchievementSort::BySet,
    ];

    pub fn offered(set_ui: bool) -> impl Iterator<Item = AchievementSort> {
        Self::ALL
            .iter()
            .copied()
            .filter(move |sort| set_ui || *sort != AchievementSort::BySet)
    }

    pub fn effective(self, set_ui: bool) -> AchievementSort {
        if self == AchievementSort::BySet && !set_ui {
            AchievementSort::UnlockChance
        } else {
            self
        }
    }
}

impl std::fmt::Display for AchievementSort {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn by_set_is_offered_only_when_the_set_ui_applies() {
        assert!(AchievementSort::offered(true).any(|s| s == AchievementSort::BySet));
        assert!(AchievementSort::offered(false).all(|s| s != AchievementSort::BySet));
        assert_eq!(AchievementSort::offered(false).count(), 3);
    }

    #[test]
    fn by_set_falls_back_to_the_default_order_below_the_gate() {
        assert_eq!(
            AchievementSort::BySet.effective(false),
            AchievementSort::UnlockChance
        );
        assert_eq!(
            AchievementSort::BySet.effective(true),
            AchievementSort::BySet
        );
        assert_eq!(
            AchievementSort::Name.effective(false),
            AchievementSort::Name
        );
    }
}
