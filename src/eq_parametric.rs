pub const MAX_FILTERS: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Shape {
    Peak = 1,
    LowShelf,
    HighShelf,
}

impl Shape {
    pub fn code(self) -> &'static str {
        match self {
            Self::Peak => "PK",
            Self::LowShelf => "LSC",
            Self::HighShelf => "HSC",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    pub hz: f32,
    pub db: f32,
    pub q: f32,
    pub shape: Shape,
}

impl Filter {
    fn valid(self) -> bool {
        (10.0..=24_000.0).contains(&self.hz)
            && (-24.0..=24.0).contains(&self.db)
            && (0.05..=50.0).contains(&self.q)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Parametric {
    pub enabled: bool,
    pub preamp: f32,
    pub filters: [Option<Filter>; MAX_FILTERS],
}

impl Parametric {
    pub fn parse_config(input: &str) -> Result<Self, String> {
        let mut result = Self {
            enabled: true,
            ..Self::default()
        };
        let mut count = 0;
        let mut preamp = false;
        for (index, line) in input.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let (command, value) = line
                .split_once(':')
                .ok_or_else(|| format!("Invalid EQ line {}.", index + 1))?;
            let command = command.trim();
            let tokens: Vec<_> = value.split_whitespace().collect();
            let invalid = || format!("Unsupported EQ settings on line {}.", index + 1);
            if command.eq_ignore_ascii_case("Preamp") {
                if preamp || tokens.len() != 2 || !tokens[1].eq_ignore_ascii_case("dB") {
                    return Err(invalid());
                }
                result.preamp = parse_preamp(tokens[0]).ok_or_else(invalid)?;
                preamp = true;
                continue;
            }
            let mut words = command.split_whitespace();
            if !words
                .next()
                .is_some_and(|word| word.eq_ignore_ascii_case("Filter"))
                || words
                    .next()
                    .is_some_and(|number| number.parse::<u32>().is_err())
                || words.next().is_some()
            {
                return Err(invalid());
            }
            if tokens
                .first()
                .is_some_and(|token| token.eq_ignore_ascii_case("OFF"))
            {
                continue;
            }
            let [on, shape, fc, hz, hz_unit, gain, db, db_unit, quality, q] = tokens.as_slice()
            else {
                return Err(invalid());
            };
            if ![
                (*on, "ON"),
                (*fc, "Fc"),
                (*hz_unit, "Hz"),
                (*gain, "Gain"),
                (*db_unit, "dB"),
                (*quality, "Q"),
            ]
            .into_iter()
            .all(|(actual, expected)| actual.eq_ignore_ascii_case(expected))
            {
                return Err(invalid());
            }
            let shape = match shape.to_ascii_uppercase().as_str() {
                "PK" | "PEQ" => Shape::Peak,
                "LSC" => Shape::LowShelf,
                "HSC" => Shape::HighShelf,
                _ => return Err(invalid()),
            };
            let filter = Filter {
                hz: hz.parse().map_err(|_| invalid())?,
                db: db.parse().map_err(|_| invalid())?,
                q: q.parse().map_err(|_| invalid())?,
                shape,
            };
            if !filter.valid() {
                return Err(invalid());
            }
            *result
                .filters
                .get_mut(count)
                .ok_or("Redline supports up to 10 active EQ filters.")? = Some(filter);
            count += 1;
        }
        if count == 0 {
            return Err("The EQ file has no active filters.".into());
        }
        result.filters[..count].sort_by(|a, b| a.unwrap().hz.total_cmp(&b.unwrap().hz));
        Ok(result)
    }

    pub fn config(self) -> String {
        use std::fmt::Write;
        let mut text = format!("Preamp: {} dB\n", self.preamp);
        for (index, filter) in self.filters.into_iter().flatten().enumerate() {
            writeln!(
                text,
                "Filter {}: ON {} Fc {} Hz Gain {} dB Q {}",
                index + 1,
                filter.shape.code(),
                filter.hz,
                filter.db,
                filter.q
            )
            .unwrap();
        }
        text
    }

    pub fn encode(self) -> [u64; 21] {
        let mut words = [0; 21];
        words[0] = u64::from(self.preamp.to_bits()) | (1 << 32) | (u64::from(self.enabled) << 33);
        for (pair, filter) in words[1..].as_chunks_mut::<2>().0.iter_mut().zip(self.filters) {
            if let Some(filter) = filter {
                pair[0] = u64::from(filter.hz.to_bits()) | (u64::from(filter.db.to_bits()) << 32);
                pair[1] = u64::from(filter.q.to_bits()) | ((filter.shape as u64) << 32);
            }
        }
        words
    }

    pub fn decode(words: [u64; 21]) -> Option<Self> {
        if words[0] & (1 << 32) == 0 {
            return None;
        }
        let preamp = f32::from_bits(words[0] as u32);
        if !(-24.0..=24.0).contains(&preamp) {
            return None;
        }
        let mut setting = Self {
            preamp,
            enabled: words[0] & (1 << 33) != 0,
            ..Self::default()
        };
        for (slot, pair) in setting.filters.iter_mut().zip(words[1..].as_chunks::<2>().0) {
            let shape = match pair[1] >> 32 {
                0 => continue,
                1 => Shape::Peak,
                2 => Shape::LowShelf,
                3 => Shape::HighShelf,
                _ => return None,
            };
            let filter = Filter {
                hz: f32::from_bits(pair[0] as u32),
                db: f32::from_bits((pair[0] >> 32) as u32),
                q: f32::from_bits(pair[1] as u32),
                shape,
            };
            if !filter.valid() {
                return None;
            }
            *slot = Some(filter);
        }
        Some(setting)
    }
}

pub fn parse_preamp(value: &str) -> Option<f32> {
    value
        .parse()
        .ok()
        .filter(|value| (-24.0..=24.0).contains(value))
}

#[cfg(test)]
#[test]
fn parametric_config_preserves_filter_shape_precision_and_headroom() {
    let config = "Preamp: -6.5 dB\nFilter 1: ON PK Fc 432.125 Hz Gain 9 dB Q 1.42\nFilter 2: ON LSC Fc 105 Hz Gain 4.4 dB Q 0.7";
    let profile = Parametric::parse_config(config).unwrap();
    assert_eq!(profile.filters[0].unwrap().shape, Shape::LowShelf);
    assert_eq!(profile.filters[1].unwrap().hz, 432.125);
    assert_eq!(Parametric::decode(profile.encode()), Some(profile));
    assert_eq!(
        Parametric::parse_config(&profile.config()).unwrap(),
        profile
    );
    assert!(Parametric::parse_config("Include: config.txt").is_err());
    assert!(Parametric::parse_config(&config.replace("1.42", "NaN")).is_err());
}
