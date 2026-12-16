use super::rows::AchievementRow;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SetFilter {
    #[default]
    All,
    Set(Option<i32>),
}

impl SetFilter {
    pub fn select(self, clicked: SetFilter) -> SetFilter {
        if self == clicked {
            SetFilter::All
        } else {
            clicked
        }
    }

    pub fn matches(self, row: &AchievementRow) -> bool {
        match self {
            SetFilter::All => true,
            SetFilter::Set(id) => row.data.set_id == id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicking_the_active_set_returns_to_all() {
        let active = SetFilter::Set(Some(2));
        assert_eq!(active.select(active), SetFilter::All);
        assert_eq!(
            SetFilter::Set(None).select(SetFilter::Set(None)),
            SetFilter::All
        );
    }

    #[test]
    fn clicking_another_set_selects_it() {
        assert_eq!(
            SetFilter::All.select(SetFilter::Set(Some(2))),
            SetFilter::Set(Some(2))
        );
        assert_eq!(
            SetFilter::Set(Some(1)).select(SetFilter::Set(None)),
            SetFilter::Set(None)
        );
    }

    #[test]
    fn clicking_all_keeps_all() {
        assert_eq!(SetFilter::All.select(SetFilter::All), SetFilter::All);
        assert_eq!(
            SetFilter::Set(Some(1)).select(SetFilter::All),
            SetFilter::All
        );
    }
}
