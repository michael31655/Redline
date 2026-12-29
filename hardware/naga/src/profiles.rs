use super::{
    mouse_model, plan,
    wire::{DPI_SLOTS, PACK_STAGES},
    MouseModel,
};
use crate::Result;

pub fn parse_dpi(text: &str) -> Result<u16> {
    let value: u16 = text
        .trim()
        .parse()
        .map_err(|_| "Enter a whole-number DPI")?;
    if !crate::hardware::Device::Mouse.enabled() {
        return (1..=i16::MAX as u16)
            .contains(&value)
            .then_some(value)
            .ok_or_else(|| "Invalid stored DPI".into());
    }
    mouse_model()?.validate(value)
}

#[derive(Clone, Copy)]
pub struct DpiProfiles {
    pub slots: [Option<u16>; DPI_SLOTS],
    pub count: usize,
    pub active: usize,
    pub startup: bool,
}

impl DpiProfiles {
    #[cfg(test)]
    pub fn defaults(current: u16, startup: bool) -> Self {
        Self::from_model(mouse_model().unwrap(), Some(current), startup)
    }

    pub fn from_model(model: &MouseModel, current: Option<u16>, startup: bool) -> Self {
        let mut slots = std::array::from_fn(|i| (i < model.count).then_some(model.defaults[i]));
        let current = current
            .filter(|&dpi| model.validate(dpi).is_ok())
            .unwrap_or(model.defaults[model.initial]);
        let active = slots
            .iter()
            .position(|&value| value == Some(current))
            .unwrap_or(model.initial);
        slots[active] = Some(current);
        Self {
            slots,
            count: model.count,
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
        let limit = if crate::hardware::Device::Mouse.enabled() {
            mouse_model()?.count
        } else {
            DPI_SLOTS
        };
        let count = match lines.find_map(|line| line.strip_prefix("count=")) {
            Some(count) => count
                .parse()
                .ok()
                .filter(|count| (1..=limit).contains(count))
                .ok_or("Unsupported DPI profile count")?,
            None => limit,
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

    pub(super) fn validate_for(&self, model: &MouseModel) -> Result<()> {
        if !(1..=model.count).contains(&self.count) {
            return Err("Unsupported DPI profile count".into());
        }
        self.current()?;
        for &dpi in self.slots.iter().flatten() {
            model.validate(dpi)?;
        }
        Ok(())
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
    profiles.validate_for(mouse_model()?)?;
    let mut data = [0; 2 + DPI_SLOTS * 2];
    data[0] = profiles.count.try_into()?;
    data[1] = profiles.active.try_into()?;
    for (slot, bytes) in profiles
        .enabled_slots()
        .iter()
        .zip(data[2..].as_chunks_mut::<2>().0)
    {
        if let Some(dpi) = slot {
            bytes.copy_from_slice(&dpi.to_le_bytes());
        }
    }
    plan(PACK_STAGES, &data)
}

#[cfg(test)]
mod tests {
    use super::super::model::valid_stages;
    use super::{mouse_model, naga_dpi_stages, DpiProfiles};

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
    #[test]
    fn replacement_model_drives_defaults_limits_and_hidden_slot_validation() {
        let mut model = mouse_model().unwrap().clone();
        model.count = 3;
        model.initial = 1;
        model.min = 200;
        model.max = 6000;
        model.defaults = [400, 1500, 3000, 0, 0];
        let mut saved = DpiProfiles::from_model(&model, Some(1234), true);
        assert_eq!(saved.slots, [Some(400), Some(1234), Some(3000), None, None]);
        assert_eq!((saved.count, saved.active), (3, 1));
        assert_eq!(
            DpiProfiles::from_model(&model, Some(99), false)
                .current()
                .unwrap(),
            1500
        );
        assert!(saved.validate_for(&model).is_ok());
        saved.count = 4;
        assert!(saved.validate_for(&model).is_err());
        saved.count = 2;
        saved.slots[2] = Some(6001);
        assert!(saved.validate_for(&model).is_err());
    }
}
