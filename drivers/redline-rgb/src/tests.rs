use super::*;
use core::num::{NonZeroU32, NonZeroU64};

struct Ready;
impl Progress for Ready {
    fn elapsed_ms(&self) -> u64 {
        0
    }
    fn cancelled(&self) -> bool {
        false
    }
}

fn budget() -> Budget<'static> {
    Budget::new(&Ready, NonZeroU32::new(100).unwrap())
}

fn apply(request: &[u8], devices: &mut [Option<Mock>; SLOTS]) -> core::result::Result<u8, Failure> {
    Session::open(devices)
        .map_err(|reason| Failure {
            reason,
            completed: 0,
            uncertain: 0,
        })?
        .apply(request, &budget())
}

struct Mock {
    binding: Binding,
    controller: [u8; 32],
    leds: u8,
    reads: usize,
    staged: usize,
    commits: usize,
    last_pixels: Option<[u8; 24]>,
    corrupt: bool,
    bad_crc: bool,
    timeout: bool,
    remove_at: usize,
    rebind: bool,
}

impl Endpoint for Mock {
    fn binding(&self) -> Binding {
        self.binding
    }
    fn identify_ready(&mut self, _: &Budget<'_>) -> Result<Identity> {
        self.reads += 1;
        if self.reads == self.remove_at {
            return Err(Error::Removed);
        }
        Ok(Identity {
            controller: self.controller,
            checksum: crc8(&self.controller) ^ u8::from(self.corrupt),
            led_count: self.leds,
        })
    }
    fn stage(&mut self, packet: Packet, _: &Budget<'_>) -> Result<u8> {
        assert_eq!(
            matches!(packet, Packet::Static(_)),
            self.staged.is_multiple_of(2)
        );
        if let Packet::Pixels(rgb) = packet {
            self.last_pixels = Some(rgb);
        }
        self.staged += 1;
        if self.rebind {
            self.binding.resource = NonZeroU64::new(99).unwrap();
        }
        Ok(packet.checksum() ^ u8::from(self.bad_crc))
    }
    fn commit_and_wait(&mut self, kind: Commit, _: &Budget<'_>) -> Result<()> {
        assert_eq!(kind == Commit::Static, self.commits.is_multiple_of(2));
        if self.timeout {
            return Err(Error::Timeout);
        }
        self.commits += 1;
        Ok(())
    }
}

fn fixture() -> [Option<Mock>; 4] {
    let mut controller = [0; 32];
    controller[..4].copy_from_slice(&[0x1c, 0x1b, 1, 0x0b]);
    controller[28] = 4;
    core::array::from_fn(|slot| {
        Some(Mock {
            binding: Binding {
                slot: slot as u8,
                generation: NonZeroU64::MIN,
                scope: Scope::ExclusiveLighting,
                resource: NonZeroU64::new(slot as u64 + 10).unwrap(),
            },
            controller,
            leds: 6,
            reads: 0,
            staged: 0,
            commits: 0,
            last_pixels: None,
            corrupt: false,
            bad_crc: false,
            timeout: false,
            remove_at: 0,
            rebind: false,
        })
    })
}

const COLORS: Colors = [[[1, 2, 3]; 6]; 4];

#[test]
fn every_mask_has_exact_scope() {
    for mask in 0..=u8::MAX {
        let mut devices = fixture();
        let mut raw = [0; FRAME_BYTES];
        raw[0] = 1;
        raw[1] = mask;
        if !(1..=15).contains(&mask) {
            assert!(encode(mask, &COLORS).is_err());
            assert_eq!(
                apply(&raw, &mut devices).unwrap_err().reason,
                Error::BadFrame
            );
            assert!(devices.iter().flatten().all(|d| d.reads == 0));
            continue;
        }
        let frame = encode(mask, &COLORS).unwrap();
        assert_eq!(apply(&frame, &mut devices), Ok(mask));
        for (slot, d) in devices.iter().flatten().enumerate() {
            if mask & (1 << slot) == 0 {
                assert_eq!((d.reads, d.staged, d.commits), (0, 0, 0));
                assert_eq!(&frame[4 + 18 * slot..22 + 18 * slot], &[0; 18]);
            } else {
                assert_eq!((d.staged, d.commits), (2, 2));
            }
        }
    }
}

#[test]
fn malformed_input_never_reaches_a_device() {
    let frame = encode(1, &COLORS).unwrap();
    let mut devices = fixture();
    let mut padded = [0; FRAME_BYTES + 32];
    padded[..FRAME_BYTES].copy_from_slice(&frame);
    for n in (0..=padded.len()).filter(|&n| n != FRAME_BYTES) {
        assert_eq!(
            apply(&padded[..n], &mut devices).unwrap_err().reason,
            Error::BadFrame
        );
    }
    for pos in [0, 2, 3].into_iter().chain(22..FRAME_BYTES) {
        let mut bad = frame;
        bad[pos] ^= 0xff;
        assert!(apply(&bad, &mut devices).is_err());
    }
    assert!(devices
        .iter()
        .flatten()
        .all(|d| d.reads == 0 && d.staged == 0));
}

#[test]
fn all_targets_are_checked_before_staging() {
    let frame = encode(15, &COLORS).unwrap();
    for fault in 0..8 {
        let mut devices = fixture();
        let last = devices[3].as_mut().unwrap();
        match fault {
            0 => last.controller[0] = 0,
            1 => last.controller[2] = 0,
            2 => last.controller[28] = 1,
            3 => last.leds = 8,
            4 => last.binding.slot = 0,
            5 => last.corrupt = true,
            6 => last.binding.resource = NonZeroU64::new(10).unwrap(),
            _ => devices[3] = None,
        }
        assert_eq!(apply(&frame, &mut devices).unwrap_err().completed, 0);
        assert!(devices.iter().flatten().all(|d| d.staged == 0));
    }
    let mut devices = fixture();
    devices[3].as_mut().unwrap().binding.resource = NonZeroU64::new(10).unwrap();
    assert_eq!(
        apply(&encode(1, &COLORS).unwrap(), &mut devices)
            .unwrap_err()
            .reason,
        Error::Ambiguous
    );
    assert!(devices.iter().flatten().all(|d| d.reads == 0));
}

#[test]
fn failure_stops_the_frame_without_retry_or_fallback() {
    for reason in [Error::Removed, Error::Timeout, Error::Checksum] {
        let mut devices = fixture();
        let second = devices[1].as_mut().unwrap();
        match reason {
            Error::Removed => second.remove_at = 3,
            Error::Timeout => second.timeout = true,
            _ => second.bad_crc = true,
        }
        assert_eq!(
            apply(&encode(15, &COLORS).unwrap(), &mut devices),
            Err(Failure {
                reason,
                completed: 1,
                uncertain: 2,
            })
        );
        let second = devices[1].as_ref().unwrap();
        assert_eq!(second.staged, 1);
        assert_eq!(second.commits, usize::from(reason == Error::Removed));
        assert!(devices[2..].iter().flatten().all(|d| d.staged == 0));
    }
}

#[test]
fn partial_completion_only_acknowledges_selected_slots_before_each_failure() {
    for mask in 1u8..=15 {
        for index in 0..4 {
            let bit = 1 << index;
            if mask & bit == 0 {
                continue;
            }
            let mut devices = fixture();
            devices[index].as_mut().unwrap().timeout = true;
            assert_eq!(
                apply(&encode(mask, &COLORS).unwrap(), &mut devices),
                Err(Failure {
                    reason: Error::Timeout,
                    completed: mask & (bit - 1),
                    uncertain: bit,
                })
            );
            for (slot, device) in devices.iter().flatten().enumerate() {
                assert_eq!(device.staged > 0, slot <= index && mask & (1 << slot) != 0);
                assert_eq!(device.commits > 0, slot < index && mask & (1 << slot) != 0);
            }
        }
    }
}

#[test]
fn reference_effect_and_pixel_order() {
    assert_eq!(crc8(b"123456789"), 0xf4);
    let rgb = core::array::from_fn::<_, 18, _>(|i| (i + 1) as u8);
    assert_eq!(
        packets(&rgb),
        [
            Packet::Static([0x10, 0, 1, 0, 1, 2, 3, 255, 1, 2, 3, 255, 0, 0, 0, 0, 0, 0, 0, 0]),
            Packet::Pixels([
                1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255, 13, 14, 15, 255, 16, 17,
                18, 255
            ]),
        ]
    );
}

#[test]
fn changed_binding_stops_before_commit() {
    let mut devices = fixture();
    devices[0].as_mut().unwrap().rebind = true;
    let result = apply(&encode(15, &COLORS).unwrap(), &mut devices);
    assert_eq!(
        result,
        Err(Failure {
            reason: Error::Ambiguous,
            completed: 0,
            uncertain: 1,
        })
    );
    assert!(devices.iter().flatten().all(|d| d.commits == 0));
    assert!(devices[1..].iter().flatten().all(|d| d.staged == 0));
}

#[test]
fn only_exclusive_lighting_resources_can_start_a_session() {
    for scope in [Scope::Shared, Scope::Unknown] {
        for slot in 0..SLOTS {
            let mut devices = fixture();
            devices[slot].as_mut().unwrap().binding.scope = scope;
            assert!(matches!(
                Session::open(&mut devices),
                Err(Error::NotExclusive)
            ));
            assert!(devices
                .iter()
                .flatten()
                .all(|d| d.reads == 0 && d.staged == 0));
        }
    }
    let mut empty: [Option<Mock>; SLOTS] = [None, None, None, None];
    assert!(matches!(Session::open(&mut empty), Err(Error::Unbound)));
}

#[test]
fn repeated_frames_update_only_requested_sticks_in_packet_order() {
    let mut devices = fixture();
    let mut session = Session::open(&mut devices).unwrap();
    let mut expected = [[0u8; 24]; SLOTS];
    for mask in (1u8..=15).rev() {
        let colors: Colors =
            core::array::from_fn(|slot| core::array::from_fn(|led| [mask, slot as u8, led as u8]));
        assert_eq!(
            session.apply(&encode(mask, &colors).unwrap(), &budget()),
            Ok(mask)
        );
        for (slot, pixels) in expected.iter_mut().enumerate() {
            if mask & (1 << slot) == 0 {
                continue;
            }
            for (led, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                pixel.copy_from_slice(&[mask, slot as u8, led as u8, 255]);
            }
        }
    }
    for (device, pixels) in devices.iter().zip(expected) {
        let device = device.as_ref().unwrap();
        assert_eq!(device.last_pixels, Some(pixels));
        assert_eq!((device.staged, device.commits), (16, 16));
    }
}

#[test]
fn rejected_requests_leave_a_healthy_session_usable() {
    let mut devices = fixture();
    devices[2] = None;
    let mut session = Session::open(&mut devices).unwrap();
    let all = encode(15, &COLORS).unwrap();
    let current = encode(11, &COLORS).unwrap();
    assert_eq!(
        session.apply(&all[1..], &budget()).unwrap_err().reason,
        Error::BadFrame
    );
    assert_eq!(
        session.apply(&all, &budget()).unwrap_err().reason,
        Error::Unbound
    );
    let expired = Timeline::new(Stop::Expired, 0);
    let cancelled = Timeline::new(Stop::Cancelled, 0);
    assert_eq!(
        session
            .apply(&current, &expired.limit())
            .unwrap_err()
            .reason,
        Error::Timeout
    );
    assert_eq!(
        session
            .apply(&current, &cancelled.limit())
            .unwrap_err()
            .reason,
        Error::Cancelled
    );
    assert_eq!(session.apply(&current, &budget()), Ok(11));
    assert!(devices
        .iter()
        .flatten()
        .all(|d| d.reads == 4 && d.commits == 2));
}

#[derive(Clone, Copy)]
enum Stop {
    Expired,
    Cancelled,
    Alias,
    NewGeneration,
    LostLease,
}

struct Timeline {
    stop: Stop,
    after: usize,
    calls: core::cell::Cell<usize>,
}

impl Timeline {
    fn new(stop: Stop, after: usize) -> Self {
        Self {
            stop,
            after,
            calls: core::cell::Cell::new(0),
        }
    }

    fn limit(&self) -> Budget<'_> {
        Budget::new(self, NonZeroU32::new(100).unwrap())
    }

    fn advanced(&self) -> bool {
        self.calls.get() >= self.after
    }

    fn transfer(&self, budget: &Budget<'_>) {
        let now = self.calls.get();
        assert_eq!(budget.remaining_ms().unwrap().get(), 100 - now as u32);
        self.calls.set(now + 1);
    }
}

impl Progress for Timeline {
    fn elapsed_ms(&self) -> u64 {
        if matches!(self.stop, Stop::Expired) && self.advanced() {
            100
        } else {
            self.calls.get() as u64
        }
    }
    fn cancelled(&self) -> bool {
        matches!(self.stop, Stop::Cancelled) && self.advanced()
    }
}

struct Timed<'a> {
    clock: &'a Timeline,
    device: Mock,
}

impl Endpoint for Timed<'_> {
    fn binding(&self) -> Binding {
        let mut binding = self.device.binding();
        if self.clock.advanced() && binding.slot == 3 {
            match self.clock.stop {
                Stop::Alias => binding.resource = NonZeroU64::new(10).unwrap(),
                Stop::NewGeneration => binding.generation = NonZeroU64::new(2).unwrap(),
                Stop::LostLease => binding.scope = Scope::Shared,
                _ => {}
            }
        }
        binding
    }

    fn identify_ready(&mut self, budget: &Budget<'_>) -> Result<Identity> {
        self.clock.transfer(budget);
        self.device.identify_ready(budget)
    }

    fn stage(&mut self, packet: Packet, budget: &Budget<'_>) -> Result<u8> {
        self.clock.transfer(budget);
        self.device.stage(packet, budget)
    }

    fn commit_and_wait(&mut self, kind: Commit, budget: &Budget<'_>) -> Result<()> {
        self.clock.transfer(budget);
        self.device.commit_and_wait(kind, budget)
    }
}

fn timed(clock: &Timeline) -> [Option<Timed<'_>>; SLOTS] {
    fixture().map(|slot| slot.map(|device| Timed { device, clock }))
}

#[test]
fn every_transfer_boundary_stops_on_cancellation_or_expiry() {
    for (stop, reason) in [
        (Stop::Cancelled, Error::Cancelled),
        (Stop::Expired, Error::Timeout),
    ] {
        for mask in 1u8..=15 {
            let selected = mask.count_ones() as usize;
            let frame = encode(mask, &COLORS).unwrap();
            for after in 1..=selected * 8 {
                let clock = Timeline::new(stop, after);
                let mut devices = timed(&clock);
                let mut session = Session::open(&mut devices).unwrap();
                let failure = session.apply(&frame, &clock.limit()).unwrap_err();
                assert_eq!(failure.reason, reason);
                assert_eq!(clock.calls.get(), after);
                let mut completed = 0;
                let mut uncertain = 0;
                let mut start = selected;
                for slot in 0..SLOTS {
                    let bit = 1 << slot;
                    if mask & bit == 0 {
                        continue;
                    }
                    if after > start + 7 {
                        completed |= bit;
                    } else if after >= start + 2 {
                        uncertain = bit;
                    }
                    start += 7;
                }
                assert_eq!(failure.completed, completed);
                assert_eq!(failure.uncertain, uncertain);
                assert_eq!(
                    session.apply(&frame, &budget()).unwrap_err().reason,
                    Error::Invalidated
                );
                assert_eq!(clock.calls.get(), after);
            }
        }
    }
}

#[test]
fn a_changed_unselected_resource_prevents_the_next_transfer() {
    let frame = encode(1, &COLORS).unwrap();
    for stop in [Stop::Alias, Stop::NewGeneration, Stop::LostLease] {
        let clock = Timeline::new(stop, 3);
        let mut devices = timed(&clock);
        let mut session = Session::open(&mut devices).unwrap();
        assert_eq!(
            session.apply(&frame, &clock.limit()),
            Err(Failure {
                reason: Error::Ambiguous,
                completed: 0,
                uncertain: 1,
            })
        );
        assert_eq!(clock.calls.get(), 3);
        assert!(devices.iter().flatten().all(|d| d.device.commits == 0));
        assert!(devices[1..]
            .iter()
            .flatten()
            .all(|d| d.device.reads == 0 && d.device.staged == 0));
    }
}

#[test]
fn same_resource_id_after_reconnect_is_not_the_same_lease() {
    let clock = Timeline::new(Stop::NewGeneration, 9);
    let mut devices = timed(&clock);
    let mut session = Session::open(&mut devices).unwrap();
    let frame = encode(8, &COLORS).unwrap();
    assert_eq!(session.apply(&frame, &clock.limit()), Ok(8));
    clock.calls.set(9);
    assert_eq!(
        session.apply(&frame, &clock.limit()),
        Err(Failure {
            reason: Error::Ambiguous,
            completed: 0,
            uncertain: 0,
        })
    );
    assert_eq!(clock.calls.get(), 9);
}
