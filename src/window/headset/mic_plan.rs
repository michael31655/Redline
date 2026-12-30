use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum LinkAction {
    Wait,
    ReadStatus,
    Start,
}

#[derive(Clone, Copy)]
pub(super) struct MicPlan {
    pub wanted: bool,
    pub logo: crate::Color,
    pub suspended: bool,
    failures: u8,
    retry: Option<Instant>,
}

impl MicPlan {
    pub const fn new(wanted: bool, logo: crate::Color) -> Self {
        Self {
            wanted,
            logo,
            suspended: false,
            failures: 0,
            retry: None,
        }
    }

    pub fn reset(&mut self) {
        self.failures = 0;
        self.retry = None;
    }

    pub fn failed(&mut self, now: Instant) {
        self.failures = self.failures.saturating_add(1);
        let delay = match self.failures {
            1 => 4,
            2 => 10,
            _ => 30,
        };
        self.retry = Some(now + Duration::from_secs(delay));
    }

    pub fn blocked(self) -> bool {
        self.failures >= 4
    }

    pub fn on_read(
        &mut self,
        status: super::device::Status,
        battery_only: bool,
        busy: bool,
        now: Instant,
    ) -> LinkAction {
        if !status.connected || !status.wireless {
            self.reset();
            LinkAction::Wait
        } else if !self.ready(busy, now) {
            LinkAction::Wait
        } else if battery_only {
            LinkAction::ReadStatus
        } else {
            LinkAction::Start
        }
    }

    fn ready(self, busy: bool, now: Instant) -> bool {
        self.wanted
            && !self.suspended
            && !busy
            && !self.blocked()
            && self.retry.is_none_or(|at| now >= at)
    }

    pub fn timer(self, device_page: bool, notifications: bool, active: bool) -> Option<u32> {
        if self.suspended {
            None
        } else if device_page {
            Some(4_000)
        } else if self.wanted && !active {
            Some(5_000)
        } else if notifications || self.wanted {
            Some(20_000)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_profile_restarts_on_wireless_only_after_a_full_read() {
        use super::super::device::Status;
        use LinkAction::*;
        let prefs = super::super::parse_preferences("0 0 #123456 1").unwrap();
        let mut plan = MicPlan::new(prefs.hide_led, prefs.logo);
        let now = Instant::now();
        let usb = Status {
            connected: true,
            ..Default::default()
        };
        let wireless = Status {
            wireless: true,
            ..usb
        };
        assert_eq!(plan.on_read(usb, false, false, now), Wait);
        assert_eq!(plan.on_read(wireless, true, false, now), ReadStatus);
        assert_eq!(plan.on_read(wireless, false, true, now), Wait);
        assert_eq!(plan.on_read(wireless, false, false, now), Start);
        assert_eq!(plan.logo, [18, 52, 86]);
        plan.failed(now);
        assert_eq!(plan.on_read(wireless, false, false, now), Wait);
        assert_eq!(plan.on_read(Status::default(), true, false, now), Wait);
        assert_eq!(plan.on_read(wireless, false, false, now), Start);
        plan.suspended = true;
        assert_eq!(plan.on_read(wireless, false, false, now), Wait);
        plan.suspended = false;
        plan.wanted = false;
        assert_eq!(plan.on_read(wireless, false, false, now), Wait);
    }

    #[test]
    fn usb_and_out_of_range_reset_backoff_without_taking_the_mute_button() {
        use super::super::device::Status;
        use LinkAction::*;
        let now = Instant::now();
        let wireless = Status { connected: true, wireless: true, ..Default::default() };
        let mut plan = MicPlan::new(true, [4, 5, 6]);
        for status in [Status { wireless: false, ..wireless }, Status { connected: false, ..wireless }] {
            for _ in 0..4 { plan.failed(now); }
            assert!(plan.blocked());
            assert_eq!(plan.on_read(status, false, false, now), Wait);
            assert!(!plan.blocked());
            assert_eq!(plan.on_read(wireless, true, false, now), ReadStatus);
            assert_eq!(plan.on_read(wireless, false, true, now), Wait);
            assert_eq!(plan.on_read(wireless, false, false, now), Start);
        }
    }

    #[test]
    fn tray_reconnect_survives_disabled_notifications_but_not_opt_out_or_suspend() {
        let now = Instant::now();
        let mut plan = MicPlan::new(true, [1, 2, 3]);
        assert_eq!(plan.timer(false, false, false), Some(5_000));
        assert!(plan.ready(false, now));
        assert!(!plan.ready(true, now));
        plan.suspended = true;
        assert!(!plan.ready(false, now));
        assert_eq!(plan.timer(true, true, false), None);
        plan.suspended = false;
        plan.wanted = false;
        assert!(!plan.ready(false, now));
        assert_eq!(plan.timer(false, false, false), None);
        assert_eq!(plan.timer(false, true, false), Some(20_000));
    }

    #[test]
    fn late_audio_endpoint_has_bounded_retries_then_waits_for_a_new_link() {
        let mut now = Instant::now();
        let mut plan = MicPlan::new(true, [1, 2, 3]);
        for seconds in [4, 10, 30] {
            plan.failed(now);
            assert!(!plan.ready(false, now));
            now += Duration::from_secs(seconds);
            assert!(plan.ready(false, now));
        }
        plan.failed(now);
        assert!(!plan.ready(false, now + Duration::from_secs(600)));
        plan.reset();
        assert!(plan.ready(false, now));
    }
}
