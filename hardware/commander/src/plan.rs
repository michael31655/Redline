// Fan-curve plan, ported from `src/window/cooling.rs` (Plan/preview) and
// `sensors/drive.rs` (validate_plan/demands). Serialization mirrors the
// existing plan-file value order: six presets, six curve values, and the
// optional fixed-percent/fixed-RPM pair (12 or 14 little-endian u16s).
use crate::wire::Sample;

pub const FIXED_PERCENT: u8 = 4;
pub const FIXED_RPM: u8 = 5;
pub const CUSTOM: u8 = 3;
pub const UNHEALTHY: &str = "Cooling stopped. Check pump, coolant and fan readings.";

pub type Curve = [(u8, u8); 3];

#[derive(Clone, Copy)]
pub struct Plan {
    pub presets: [u8; 6],
    pub custom: Curve,
    pub fixed_percent: u8,
    pub fixed_rpm: u16,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            presets: [1; 6],
            custom: [(25, 40), (35, 65), (45, 100)],
            fixed_percent: 40,
            fixed_rpm: 1000,
        }
    }
}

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

    // 14 little-endian u16 values in plan-file order: six presets, six curve
    // values (temperature, speed pairs), then the fixed-percent/fixed-RPM pair.
    // Round-trips with `from_bytes` for any valid plan.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut values: Vec<u16> = Vec::with_capacity(14);
        values.extend(self.presets.iter().map(|&preset| u16::from(preset)));
        for &(temperature, speed) in &self.custom {
            values.push(u16::from(temperature));
            values.push(u16::from(speed));
        }
        values.push(u16::from(self.fixed_percent));
        values.push(self.fixed_rpm);
        values.iter().flat_map(|value| value.to_le_bytes()).collect()
    }

    // 12 or 14 little-endian u16 values, same order as the plan file.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.len() % 2 != 0 || !matches!(bytes.len(), 24 | 28) {
            return Err("Invalid fan-curve plan length.");
        }
        let values: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        if values[..12].iter().any(|&value| value > u8::MAX as u16) {
            return Err("Fan-curve plan values are out of range.");
        }
        let mut plan = Plan::default();
        for (preset, &value) in plan.presets.iter_mut().zip(&values[..6]) {
            *preset = value as u8;
        }
        let curve = &values[6..12];
        let custom = [
            (curve[0] as u8, curve[1] as u8),
            (curve[2] as u8, curve[3] as u8),
            (curve[4] as u8, curve[5] as u8),
        ];
        if values.len() == 14 {
            plan.fixed_percent = u8::try_from(values[12])
                .ok()
                .filter(|&value| value <= 100)
                .ok_or("Fixed fan speed is out of range.")?;
            plan.fixed_rpm = values[13];
        }
        plan.custom = custom;
        if !plan
            .presets
            .iter()
            .all(|&preset| u8::from(preset) < 8)
            || !(1..=6000).contains(&plan.fixed_rpm)
            || !valid_curve(custom)
        {
            return Err("Invalid fan-curve plan.");
        }
        Ok(plan)
    }
}

pub fn valid_curve(points: Curve) -> bool {
    points.iter().all(|&(temperature, speed)| {
        (15..=65).contains(&temperature) && (30..=100).contains(&speed)
    }) && points
        .windows(2)
        .all(|pair| pair[0].0 < pair[1].0 && pair[0].1 <= pair[1].1)
}

pub fn validate_plan(plan: Plan) -> Result<(), &'static str> {
    if plan.presets.contains(&FIXED_PERCENT) && plan.fixed_percent < 30 {
        return Err("Use at least 30% for fixed speed, or choose Zero RPM.");
    }
    Ok(())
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
        // Only an explicit Zero RPM preset may stop a cool fan. Ramp all
        // presets to full speed over the last five degrees of the safety band.
        let floor = if preset == 6 && temp <= 300 { 0 } else { 30 };
        let thermal = (temp.saturating_sub(400) * 2).min(100) as u8;
        Some(requested.max(floor).max(thermal))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duty_responds_to_coolant_and_sensor_failure() {
        let mut plan = Plan::default();
        plan.presets = [1, FIXED_RPM, FIXED_PERCENT, 6, 3, 2];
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
        // 12-value form keeps the fixed defaults.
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
        let mut plan = Plan::default();
        plan.presets = [0, 5, 3, 4, 6, 7];
        plan.custom = [(15, 30), (40, 60), (65, 100)];
        plan.fixed_percent = 55;
        plan.fixed_rpm = 4321;
        assert_eq!(Plan::from_bytes(&plan.to_bytes()).unwrap().presets, plan.presets);
        assert_eq!(Plan::from_bytes(&plan.to_bytes()).unwrap().custom, plan.custom);
        // The 14-value form carries the fixed pair; the default plan round-trips.
        assert_eq!(plan.to_bytes().len(), 28);
        let default = Plan::default();
        let restored = Plan::from_bytes(&default.to_bytes()).unwrap();
        assert_eq!(restored.presets, default.presets);
        assert_eq!(restored.custom, default.custom);
        assert_eq!(restored.fixed_rpm, default.fixed_rpm);
    }
}