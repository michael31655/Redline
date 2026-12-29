pub const FIXED_PERCENT: u8 = 4;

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
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, &'static str> {
        if !matches!(bytes.len(), 24 | 28) {
            return Err("Invalid fan-curve plan length.");
        }
        let mut values = [0u16; 14];
        for (value, pair) in values.iter_mut().zip(bytes.as_chunks::<2>().0) {
            *value = u16::from_le_bytes(*pair);
        }
        Self::from_values(&values[..bytes.len() / 2])
    }

    pub fn from_values(values: &[u16]) -> Result<Self, &'static str> {
        if !matches!(values.len(), 12 | 14) {
            return Err("Invalid fan-curve plan length.");
        }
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
            .all(|&preset| preset < 8)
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

pub fn plan_values(plan: Plan) -> [u16; 14] {
    let mut values = [0u16; 14];
    for (slot, preset) in values.iter_mut().zip(plan.presets) {
        *slot = u16::from(preset);
    }
    for index in 0..3 {
        values[6 + 2 * index] = u16::from(plan.custom[index].0);
        values[7 + 2 * index] = u16::from(plan.custom[index].1);
    }
    values[12] = u16::from(plan.fixed_percent);
    values[13] = plan.fixed_rpm;
    values
}
