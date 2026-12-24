use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime};

use super::{LimitAlert, LimitStatus, PlanUsage, UsageWindow, UNTIMED_ALERT_LASTS};

pub const RESUME_PROMPT: &str = "continue";
const RESUME_MARGIN: Duration = Duration::from_mins(1);
const FULL_PERCENT: u16 = 100;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum AutoResume {
    #[default]
    Off,
    On,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum QuotaHold {
    #[default]
    Free,
    Heard(LimitAlert),
    Waiting {
        resume_at: SystemTime,
    },
}

fn alert_frees_at(alert: LimitAlert) -> SystemTime {
    alert
        .resets_at
        .map_or_else(|| alert.heard_at + UNTIMED_ALERT_LASTS, SystemTime::from)
}

fn window_frees_at(window: &UsageWindow, now: SystemTime) -> Option<SystemTime> {
    let spent = window.limited || window.used >= FULL_PERCENT;
    if window.scope.is_some() || !spent {
        return None;
    }
    let reset = SystemTime::from(window.resets_at?);
    (reset > now).then_some(reset)
}

fn usage_frees_at(usage: &PlanUsage, now: SystemTime) -> Option<SystemTime> {
    let alert = usage
        .live_alert(now)
        .filter(|alert| alert.status == LimitStatus::Reached)
        .map(alert_frees_at);
    usage
        .windows
        .iter()
        .filter_map(|window| window_frees_at(window, now))
        .chain(alert)
        .max()
}

impl QuotaHold {
    pub fn heard(&mut self, alert: LimitAlert) {
        if alert.status == LimitStatus::Reached {
            *self = Self::Heard(alert);
        }
    }

    pub fn release(&mut self) {
        *self = Self::Free;
    }

    pub fn turn_ended(&mut self, failed: bool, usage: Option<&PlanUsage>, now: SystemTime) {
        let heard = match *self {
            Self::Heard(alert) => Some(alert_frees_at(alert)),
            Self::Free | Self::Waiting { .. } => None,
        };
        *self = Self::Free;
        if !failed {
            return;
        }
        let frees_at = heard
            .into_iter()
            .chain(usage.and_then(|usage| usage_frees_at(usage, now)))
            .max();
        if let Some(frees_at) = frees_at {
            *self = Self::Waiting {
                resume_at: frees_at.max(now) + RESUME_MARGIN,
            };
        }
    }

    #[must_use]
    pub const fn resume_at(&self) -> Option<SystemTime> {
        match self {
            Self::Waiting { resume_at } => Some(*resume_at),
            Self::Free | Self::Heard(_) => None,
        }
    }

    #[must_use]
    pub fn take_due(&mut self, usage: Option<&PlanUsage>, now: SystemTime) -> bool {
        let Self::Waiting { resume_at } = *self else {
            return false;
        };
        if now < resume_at {
            return false;
        }
        if let Some(frees_at) = usage.and_then(|usage| usage_frees_at(usage, now)) {
            *self = Self::Waiting {
                resume_at: frees_at + RESUME_MARGIN,
            };
            return false;
        }
        *self = Self::Free;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::{ResetTime, WindowSpan};
    use super::*;

    const HOUR: Duration = Duration::from_hours(1);
    const NOW: SystemTime = SystemTime::UNIX_EPOCH;

    fn reached(resets_at: Option<ResetTime>) -> LimitAlert {
        LimitAlert {
            status: LimitStatus::Reached,
            resets_at,
            heard_at: NOW,
        }
    }

    fn spent_window(resets_at: SystemTime) -> UsageWindow {
        let secs = resets_at
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        UsageWindow {
            span: WindowSpan::FiveHours,
            scope: None,
            used: FULL_PERCENT,
            resets_at: Some(ResetTime::from_epoch_secs(secs)),
            limited: false,
        }
    }

    fn usage_with(window: UsageWindow) -> PlanUsage {
        PlanUsage {
            windows: vec![window],
            ..PlanUsage::default()
        }
    }

    #[test]
    fn a_turn_that_fails_on_a_heard_limit_waits_until_it_resets() {
        let mut hold = QuotaHold::default();
        hold.heard(reached(Some(ResetTime::from_epoch_secs(3_600))));
        hold.turn_ended(true, None, NOW);
        assert_eq!(hold.resume_at(), Some(NOW + HOUR + RESUME_MARGIN));
    }

    #[test]
    fn a_limit_without_a_reset_time_is_tried_again_after_a_while() {
        let mut hold = QuotaHold::default();
        hold.heard(reached(None));
        hold.turn_ended(true, None, NOW);
        assert_eq!(
            hold.resume_at(),
            Some(NOW + UNTIMED_ALERT_LASTS + RESUME_MARGIN)
        );
    }

    #[test]
    fn a_warning_or_a_turn_that_finishes_never_waits() {
        let mut hold = QuotaHold::default();
        hold.heard(LimitAlert {
            status: LimitStatus::Warning,
            ..reached(None)
        });
        assert_eq!(hold, QuotaHold::Free);
        hold.heard(reached(None));
        hold.turn_ended(false, None, NOW);
        assert_eq!(hold, QuotaHold::Free);
    }

    #[test]
    fn a_failed_turn_waits_for_a_spent_window_even_without_an_alert() {
        let mut hold = QuotaHold::default();
        let usage = usage_with(spent_window(NOW + HOUR));
        hold.turn_ended(true, Some(&usage), NOW);
        assert_eq!(hold.resume_at(), Some(NOW + HOUR + RESUME_MARGIN));
        let mut other_failure = QuotaHold::default();
        other_failure.turn_ended(true, Some(&PlanUsage::default()), NOW);
        assert_eq!(other_failure, QuotaHold::Free);
    }

    #[test]
    fn a_spent_window_scoped_to_one_model_or_already_reset_does_not_hold() {
        let mut scoped = spent_window(NOW + HOUR);
        scoped.scope = Some("Opus".to_owned());
        assert_eq!(usage_frees_at(&usage_with(scoped), NOW), None);
        assert_eq!(
            usage_frees_at(&usage_with(spent_window(NOW)), NOW + HOUR),
            None
        );
    }

    #[test]
    fn the_resume_is_due_once_its_time_comes_and_waits_longer_if_usage_is_still_spent() {
        let mut hold = QuotaHold::default();
        hold.heard(reached(Some(ResetTime::from_epoch_secs(3_600))));
        hold.turn_ended(true, None, NOW);
        assert!(!hold.take_due(None, NOW + HOUR));
        let due = NOW + HOUR + RESUME_MARGIN;
        let still_spent = usage_with(spent_window(due + HOUR));
        assert!(!hold.take_due(Some(&still_spent), due));
        assert_eq!(hold.resume_at(), Some(due + HOUR + RESUME_MARGIN));
        let later = due + HOUR + RESUME_MARGIN;
        assert!(hold.take_due(Some(&still_spent), later));
        assert_eq!(hold, QuotaHold::Free);
        assert!(!hold.take_due(None, later));
    }

    #[test]
    fn auto_resume_is_off_until_chosen() {
        assert_eq!(AutoResume::default(), AutoResume::Off);
    }
}
