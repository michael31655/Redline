use super::*;
use core::num::NonZeroU64;

struct Mock {
    binding: Binding,
    controller: [u8; 32],
    leds: u8,
    reads: usize,
    staged: usize,
    commits: usize,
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
    fn identify_ready(&mut self) -> Result<Identity> {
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
    fn stage(&mut self, packet: Packet) -> Result<u8> {
        assert_eq!(matches!(packet, Packet::Static(_)), self.staged == 0);
        self.staged += 1;
        if self.rebind {
            self.binding.resource = NonZeroU64::new(99).unwrap();
        }
        Ok(packet.checksum() ^ u8::from(self.bad_crc))
    }
    fn commit_and_wait(&mut self, kind: Commit) -> Result<()> {
        assert_eq!(kind == Commit::Static, self.commits == 0);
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
                resource: NonZeroU64::new(slot as u64 + 10).unwrap(),
            },
            controller,
            leds: 6,
            reads: 0,
            staged: 0,
            commits: 0,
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
                completed: 1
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
            completed: 0
        })
    );
    assert!(devices.iter().flatten().all(|d| d.commits == 0));
    assert!(devices[1..].iter().flatten().all(|d| d.staged == 0));
}
