use crate::wire::Sample;

#[path = "../../cooling_plan.rs"]
mod format;
pub use format::{validate_plan, valid_curve, Plan, FIXED_PERCENT};

pub const FIXED_RPM: u8 = 5;
pub const CUSTOM: u8 = 3;
pub const UNHEALTHY: &str = "Cooling stopped. Check pump, coolant and fan readings.";

impl Plan {
    pub fn preview(self, fan: usize) -> ([(u8, u16); 3], u16) {
        let curve = match self.presets[fan] {
            0 => [(25, 35), (35, 55), (45, 100)],
            1 => [(25, 40), (35, 70), (45, 100)],
            2 => [(25, 60), (35, 85), (45, 100)],
            FIXED_PERCENT => [
                (15, self.fixed_percent),
                (40, self.fixed_percent),
                (65, self.fixed_percent),
            ],
            FIXED_RPM => {
                return (
                    [
                        (15, self.fixed_rpm),
                        (40, self.fixed_rpm),
                        (65, self.fixed_rpm),
                    ],
                    self.fixed_rpm.max(2000),
                )
            }
            6 => [(15, 0), (30, 0), (45, 100)],
            7 => [(25, 35), (40, 65), (55, 100)],
            _ => self.custom,
        };
        (curve.map(|(temp, speed)| (temp, u16::from(speed))), 100)
    }

    pub fn to_bytes(self) -> Vec<u8> {
        format::plan_values(self).into_iter().flat_map(u16::to_le_bytes).collect()
    }
}

pub fn demands(plan: Plan, sample: Sample, previous: [u8; 6]) -> Result<[Option<u8>; 6], &'static str> {
    let temp = sample[7]
        .filter(|t| (50..=800).contains(t))
        .ok_or(UNHEALTHY)?;
    if sample[6].unwrap_or(0) < 300 || sample[..6].iter().all(Option::is_none) {
        return Err(UNHEALTHY);
    }
    Ok(std::array::from_fn(|index| {
        let rpm = sample[index]?;
        let preset = plan.presets[index];
        let requested = if preset == FIXED_RPM {
            let error = i32::from(plan.fixed_rpm) - i32::from(rpm);
            (i32::from(previous[index]) + (error / 40).clamp(-8, 8)).clamp(30, 100) as u8
        } else {
            let (points, _) = plan.preview(index);
            let segment = usize::from(temp > u16::from(points[1].0) * 10);
            let (t0, a) = points[segment];
            let (t1, b) = points[segment + 1];
            let span = u16::from(t1 - t0) * 10;
            let delta = temp.saturating_sub(u16::from(t0) * 10).min(span);
            (a + (b - a) * delta / span) as u8
        };
        let floor = if preset == 6 && temp <= 300 { 0 } else { 30 };
        let thermal = (temp.saturating_sub(400) * 2).min(100) as u8;
        Some(requested.max(floor).max(thermal))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_targets_render_as_flat_lines_in_their_own_units() {
        let mut plan = Plan { fixed_percent: 40, fixed_rpm: 2500, ..Plan::default() };
        plan.presets[0] = FIXED_PERCENT;
        plan.presets[1] = FIXED_RPM;
        assert_eq!(plan.preview(0), ([(15, 40), (40, 40), (65, 40)], 100));
        assert_eq!(
            plan.preview(1),
            ([(15, 2500), (40, 2500), (65, 2500)], 2500)
        );
    }

    #[test]
    fn duty_responds_to_coolant_and_sensor_failure() {
        let plan = Plan { presets: [1, FIXED_RPM, FIXED_PERCENT, 6, 3, 2], ..Plan::default() };
        let mut sample = [Some(800); 8];
        sample[7] = Some(300);
        assert_eq!(
            demands(plan, sample, [50; 6]).unwrap(),
            [Some(55), Some(55), Some(40), Some(0), Some(52), Some(72)]
        );
        sample[7] = Some(450);
        assert_eq!(demands(plan, sample, [50; 6]).unwrap(), [Some(100); 6]);
        sample[6] = Some(0);
        assert!(demands(plan, sample, [50; 6]).is_err());
        sample[7] = None;
        assert!(demands(plan, sample, [50; 6]).is_err());
    }

    #[test]
    fn plan_serialization_matches_the_plan_file_value_order() {
        let long = {
            let mut bytes = Vec::new();
            for value in [1u16, 2, 3, 4, 5, 6, 25, 40, 35, 65, 45, 100, 40, 1500] {
                bytes.extend(value.to_le_bytes());
            }
            bytes
        };
        let plan = Plan::from_bytes(&long).unwrap();
        assert_eq!(plan.presets, [1, 2, 3, 4, 5, 6]);
        assert_eq!(plan.custom, [(25, 40), (35, 65), (45, 100)]);
        assert_eq!(plan.fixed_percent, 40);
        assert_eq!(plan.fixed_rpm, 1500);
        let short = {
            let mut bytes = Vec::new();
            for value in [1u16, 1, 1, 1, 1, 1, 25, 40, 35, 65, 45, 100] {
                bytes.extend(value.to_le_bytes());
            }
            bytes
        };
        let short = Plan::from_bytes(&short).unwrap();
        assert_eq!((short.fixed_percent, short.fixed_rpm), (40, 1000));
        assert!(Plan::from_bytes(&[0; 26]).is_err());
        assert!(Plan::from_bytes(&[0xff; 24]).is_err());
    }

    #[test]
    fn to_bytes_round_trips_through_from_bytes() {
        let plan = Plan {
            presets: [0, 5, 3, 4, 6, 7],
            custom: [(15, 30), (40, 60), (65, 100)],
            fixed_percent: 55,
            fixed_rpm: 4321,
        };
        assert_eq!(Plan::from_bytes(&plan.to_bytes()).unwrap().presets, plan.presets);
        assert_eq!(Plan::from_bytes(&plan.to_bytes()).unwrap().custom, plan.custom);
        assert_eq!(plan.to_bytes().len(), 28);
        let default = Plan::default();
        let restored = Plan::from_bytes(&default.to_bytes()).unwrap();
        assert_eq!(restored.presets, default.presets);
        assert_eq!(restored.custom, default.custom);
        assert_eq!(restored.fixed_rpm, default.fixed_rpm);
    }
}