//! Naga profile model and stage packing, usable without a connected device.
//! The host bridge supplies file I/O. The DLL independently validates writes.
use super::wire::{valid_stages, DPI_SLOTS, MAX_DPI, MIN_DPI};
use crate::Result;

pub fn parse_dpi(text: &str) -> Result<u16> {
    let value: u16 = text
        .trim()
        .parse()
        .map_err(|_| "Enter a whole-number DPI")?;
    if !(MIN_DPI..=MAX_DPI).contains(&value) {
        return Err("DPI must be between 100 and 16000".into());
    }
    Ok(value)
}

#[derive(Clone, Copy)]
pub struct DpiProfiles {
    pub slots: [Option<u16>; DPI_SLOTS],
    pub count: usize,
    pub active: usize,
    pub startup: bool,
}

impl DpiProfiles {
    pub fn defaults(current: u16, startup: bool) -> Self {
        let mut slots = [800, 1800, 4500, 9000, 16000].map(Some);
        let active = slots
            .iter()
            .position(|&value| value == Some(current))
            .unwrap_or(2);
        slots[active] = Some(current);
        Self {
            slots,
            count: DPI_SLOTS,
            active,
            startup,
        }
    }

    pub fn parse(file: &str) -> Result<Self> {
        let mut lines = file.split('\n').map(|line| line.trim_end_matches('\r'));
        let active: usize = lines.next().ok_or("Missing active DPI profile")?.parse()?;
        let startup = match lines.next() {
            Some("1") => true,
            Some("0") => false,
            _ => return Err("Invalid DPI sign-in setting".into()),
        };
        let mut slots = [None; DPI_SLOTS];
        for slot in &mut slots {
            let text = lines.next().ok_or("Incomplete DPI profile list")?;
            if !text.is_empty() {
                let dpi = text
                    .split_once(',')
                    .map_or(text, |(horizontal, _)| horizontal);
                *slot = Some(parse_dpi(dpi)?);
            }
        }
        let count = match lines.find_map(|line| line.strip_prefix("count=")) {
            Some(count) => count
                .parse()
                .ok()
                .filter(|count| (1..=DPI_SLOTS).contains(count))
                .ok_or("DPI profile count must be between 1 and 5")?,
            None => DPI_SLOTS,
        };
        let profiles = Self {
            slots,
            count,
            active,
            startup,
        };
        profiles.current()?;
        Ok(profiles)
    }

    pub fn current(&self) -> Result<u16> {
        self.enabled_slots()
            .get(self.active)
            .copied()
            .flatten()
            .ok_or_else(|| "Enter a DPI value for the active profile".into())
    }

    pub(super) fn encode(&self) -> String {
        let mut lines = vec![self.active.to_string(), u8::from(self.startup).to_string()];
        lines.extend(
            self.slots
                .map(|slot| slot.map_or_else(String::new, |dpi| dpi.to_string())),
        );
        lines.push(format!("count={}", self.count));
        lines.join("\n")
    }

    pub(super) fn enabled_slots(&self) -> &[Option<u16>] {
        self.slots.get(..self.count).unwrap_or(&[])
    }

    // Readback provides axes, not a slot index. Never guess between two
    // identical stages or match a disabled stage retained in the preset.
    pub fn matching_slot(&self, [x, y]: [u16; 2]) -> Option<usize> {
        if x != y {
            return None;
        }
        let mut matches = self
            .enabled_slots()
            .iter()
            .enumerate()
            .filter_map(|(index, &dpi)| (dpi == Some(x)).then_some(index));
        let first = matches.next()?;
        matches.next().is_none().then_some(first)
    }

    pub fn shifted(mut self, forward: bool) -> Self {
        let count = self.enabled_slots().len();
        for distance in 1..count {
            let step = if forward { distance } else { count - distance };
            let candidate = (self.active + step) % count;
            if self.slots[candidate].is_some() {
                self.active = candidate;
                break;
            }
        }
        self
    }
}

pub(super) fn naga_dpi_stages(profiles: DpiProfiles) -> Result<[u8; 38]> {
    profiles.current()?;
    let mut stages = [0; 38];
    stages[0] = 1;
    for (index, dpi) in profiles.enabled_slots().iter().enumerate() {
        let Some(dpi) = dpi else { continue };
        let stage = stages[2] + 1;
        stages[2] = stage;
        if index == profiles.active {
            stages[1] = stage;
        }
        let start = 3 + usize::from(stage - 1) * 7;
        let [hi, lo] = dpi.to_be_bytes();
        stages[start..start + 5].copy_from_slice(&[stage, hi, lo, hi, lo]);
    }
    if !valid_stages(&stages) {
        return Err("Invalid Naga DPI stages".into());
    }
    Ok(stages)
}

#[cfg(test)]
mod tests {
    use super::{naga_dpi_stages, valid_stages, DpiProfiles};

    #[test]
    fn stages_compact_holes_and_use_the_configured_slot_on_both_axes() {
        let mut profiles = DpiProfiles {
            slots: [Some(100), None, Some(1234), Some(16000), Some(400)],
            count: 4,
            active: 2,
            startup: false,
        };
        let data = naga_dpi_stages(profiles).unwrap();
        assert!(valid_stages(&data));
        assert_eq!(&data[..3], &[1, 2, 3]);
        for (stage, dpi) in [100u16, 1234, 16000].into_iter().enumerate() {
            let start = 3 + stage * 7;
            let [hi, lo] = dpi.to_be_bytes();
            assert_eq!(
                &data[start..start + 7],
                &[stage as u8 + 1, hi, lo, hi, lo, 0, 0]
            );
        }
        assert!(data[24..].iter().all(|b| *b == 0));
        profiles.slots[0] = Some(99);
        assert!(naga_dpi_stages(profiles).is_err());
        profiles.active = 4;
        assert!(naga_dpi_stages(profiles).is_err());
    }

    #[test]
    fn readback_identifies_only_unique_enabled_dpi_stages() {
        let mut profiles = DpiProfiles::defaults(4500, false);
        profiles.count = 3;
        profiles.slots[1] = None;
        assert_eq!(profiles.matching_slot([4500; 2]), Some(2));
        assert_eq!(profiles.matching_slot([9000; 2]), None);
        assert_eq!(profiles.matching_slot([800, 4500]), None);
        profiles.slots[4] = Some(800);
        assert_eq!(profiles.matching_slot([800; 2]), Some(0));
        profiles.slots[1] = Some(800);
        assert_eq!(profiles.matching_slot([800; 2]), None);
    }

    #[test]
    fn dpi_cycle_wraps_and_skips_unconfigured_slots() {
        let start = DpiProfiles {
            slots: [Some(800), None, Some(1800), None, Some(4500)],
            count: 5,
            active: 0,
            startup: false,
        };
        let next = start.shifted(true);
        assert_eq!(next.current().unwrap(), 1800);
        let last = next.shifted(true);
        assert_eq!(last.current().unwrap(), 4500);
        assert_eq!(last.shifted(true).active, start.active);
        assert_eq!(start.shifted(false).active, last.active);
        assert_eq!(last.shifted(false).active, next.active);
    }

    #[test]
    fn dpi_count_round_trips_without_erasing_hidden_slots() {
        let old = DpiProfiles::parse("0\r\n0\r\n800\r\n1800\r\n4500\r\n9000\r\n16000").unwrap();
        assert_eq!(old.count, 5);
        for count in 1..=5 {
            let reduced = DpiProfiles { count, ..old };
            let restored = DpiProfiles::parse(&reduced.encode()).unwrap();
            assert_eq!(restored.count, count);
            assert_eq!(restored.slots, old.slots);
            assert_eq!(restored.shifted(false).active, count - 1);
            assert_eq!(restored.shifted(false).shifted(true).active, 0);
        }
    }
}
