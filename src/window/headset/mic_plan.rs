use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum LinkAction {
    Wait,
    ReadStatus,
    Start,
}

#[derive(Clone, Copy)]
pub(super) struct MicPlan {
    pub hide_led: bool,
    pub logo_control: bool,
    pub logo: crate::Color,
    pub suspended: bool,
    last_wireless: Option<bool>,
    failures: u8,
    retry: Option<Instant>,
}

impl MicPlan {
    pub const fn new(wanted: bool, logo: crate::Color) -> Self {
        Self {
            hide_led: wanted,
            logo_control: false,
            logo,
            suspended: false,
            last_wireless: None,
            failures: 0,
            retry: None,
        }
    }

    pub fn wanted(self) -> bool {
        self.hide_led || self.logo_control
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
        if !status.connected {
            self.last_wireless = None;
            self.reset();
            return LinkAction::Wait;
        }
        if self.last_wireless.replace(status.wireless).is_some_and(|old| old != status.wireless) {
            self.reset();
        }
        if !self.ready(busy, now) {
            LinkAction::Wait
        } else if battery_only {
            LinkAction::ReadStatus
        } else {
            LinkAction::Start
        }
    }

    fn ready(self, busy: bool, now: Instant) -> bool {
        self.wanted()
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
        } else if self.wanted() && !active {
            Some(5_000)
        } else if notifications || self.wanted() {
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
    fn saved_profile_restarts_on_either_link_only_after_a_full_read() {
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
        assert_eq!(plan.on_read(usb, true, false, now), ReadStatus);
        assert_eq!(plan.on_read(usb, false, true, now), Wait);
        assert_eq!(plan.on_read(usb, false, false, now), Start);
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
        plan.hide_led = false;
        assert_eq!(plan.on_read(wireless, false, false, now), Wait);
    }

    #[test]
    fn stress_reconnects_never_restart_after_opt_out_or_during_suspend() {
        use super::super::device::Status;
        use LinkAction::*;
        let mut plan = MicPlan::new(false, [1, 2, 3]);
        let mut now = Instant::now();
        for i in 0..10_000 {
            let status = Status { connected: true, wireless: i % 2 == 0, ..Default::default() };
            plan.hide_led = i % 3 == 0;
            plan.logo_control = i % 5 == 0;
            let wanted = i % 3 == 0 || i % 5 == 0;
            assert_eq!(plan.on_read(Status::default(), false, false, now), Wait);
            assert_eq!(plan.on_read(status, true, false, now), if wanted { ReadStatus } else { Wait });
            assert_eq!(plan.on_read(status, false, true, now), Wait);
            plan.suspended = true;
            assert_eq!(plan.timer(true, true, false), None);
            assert_eq!(plan.on_read(status, false, false, now), Wait);
            plan.suspended = false;
            assert_eq!(plan.on_read(status, false, false, now), if wanted { Start } else { Wait });
            for _ in 0..4 { plan.failed(now); }
            now += Duration::from_secs(60);
            assert_eq!(plan.on_read(status, false, false, now), Wait);
            assert!(plan.blocked());
        }
    }

    #[test]
    fn only_a_fresh_transport_or_disconnect_rearms_a_paused_link() {
        use super::super::device::Status;
        use LinkAction::*;
        let now = Instant::now();
        let mut plan = MicPlan::new(true, [4, 5, 6]);
        for wireless in [true, false, true] {
            let status = Status { connected: true, wireless, ..Default::default() };
            assert_eq!(plan.on_read(status, true, false, now), ReadStatus);
            assert_eq!(plan.on_read(status, false, false, now), Start);
            for _ in 0..4 { plan.failed(now); }
            assert!(plan.blocked());
            assert_eq!(plan.on_read(status, false, false, now), Wait);
        }
        assert_eq!(plan.on_read(Status::default(), false, false, now), Wait);
        assert!(!plan.blocked());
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
        plan.hide_led = false;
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
