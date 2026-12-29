use crate::Result;
use std::sync::OnceLock;

#[path = "../../hardware/headset/src/description_wire.rs"]
mod description_wire;
use description_wire::*;

#[cfg(any(test, not(windows)))]
#[path = "../../hardware/headset/src/audio_identity.rs"]
mod audio_identity;
#[cfg(any(test, not(windows)))]
#[path = "../../hardware/headset/src/identity.rs"]
mod identity;
#[cfg(any(test, not(windows)))]
#[path = "../../hardware/headset/src/metadata.rs"]
mod metadata;

#[cfg(windows)]
#[path = "../../hardware/headset/src/wire.rs"]
pub(crate) mod wire;

const INVALID: &str = "Incompatible headset description. Use the matching headset module.";
struct Cached {
    model: Model,
    data: Vec<u8>,
}

static MODEL_DATA: OnceLock<Cached> = OnceLock::new();

#[derive(Debug, PartialEq)]
pub struct Model {
    vendor: u16,
    usb: u16,
    receiver: u16,
    pub name: String,
    pub short: String,
    pub radio: String,
    pub presets: Vec<String>,
    pub max_sleep: u32,
    pub rates: Vec<u16>,
    pub controllers: Vec<String>,
}

impl Model {
    pub fn inventory(&self) -> [(u16, u16, String); 2] {
        [
            (
                self.vendor,
                self.usb,
                format!("{} USB (inventory only)", self.name),
            ),
            (
                self.vendor,
                self.receiver,
                format!("{} receiver (inventory only)", self.name),
            ),
        ]
    }

    fn decode(data: &[u8]) -> Result<Self> {
        let &[VERSION, count, a, b, c, d, e, f, ref tail @ ..] = data else {
            return Err(INVALID.into());
        };
        let [vendor, usb, receiver] = [[a, b], [c, d], [e, f]].map(u16::from_le_bytes);
        if vendor == 0
            || usb == 0
            || receiver == 0
            || usb == receiver
            || count as usize > MAX_PRESETS
        {
            return Err(INVALID.into());
        }
        let &[max_sleep @ 1..=255, n_rates @ 1..=8, n_apps @ 1..=16, ref tail @ ..] = tail else {
            return Err(INVALID.into());
        };
        let (raw, mut rest) = tail
            .split_at_checked(usize::from(n_rates) * 2)
            .ok_or(INVALID)?;
        let mut rates = Vec::new();
        for &value in raw.as_chunks::<2>().0 {
            let hz = u16::from_le_bytes(value);
            if hz == 0 || rates.contains(&hz) {
                return Err(INVALID.into());
            }
            rates.push(hz);
        }
        let mut label = |limit: usize| -> Result<String> {
            let (&n, tail) = rest.split_first().ok_or(INVALID)?;
            let (bytes, next) = tail.split_at_checked(n.into()).ok_or(INVALID)?;
            let value = std::str::from_utf8(bytes)?;
            if value.trim().is_empty() || value.len() > limit || value.chars().any(char::is_control)
            {
                return Err(INVALID.into());
            }
            rest = next;
            Ok(value.into())
        };
        let name = label(48)?;
        let short = label(28)?;
        let radio = label(20)?;
        let mut presets = Vec::with_capacity(count.into());
        for _ in 0..count {
            let value = label(40)?;
            if presets.contains(&value) {
                return Err(INVALID.into());
            }
            presets.push(value);
        }
        let mut controllers: Vec<String> = Vec::new();
        for _ in 0..n_apps {
            let value = label(64)?;
            if !value.ends_with(".exe")
                || value.contains(['/', '\\'])
                || controllers.iter().any(|v| v.eq_ignore_ascii_case(&value))
            {
                return Err(INVALID.into());
            }
            controllers.push(value);
        }
        if !rest.is_empty() {
            return Err(INVALID.into());
        }
        Ok(Self {
            vendor,
            usb,
            receiver,
            name,
            short,
            radio,
            presets,
            max_sleep: max_sleep.into(),
            rates,
            controllers,
        })
    }
}

pub enum Reader {
    #[cfg(windows)]
    Library(super::Module),
    #[cfg(any(test, not(windows)))]
    Local,
}

impl Reader {
    #[cfg(windows)]
    pub(crate) fn open_module() -> Result<super::Module> {
        let module = super::Device::Headset.module()?;
        let mut id = [0; 8];
        if module.call(wire::IDENTIFY, &[], &mut id)? != id.len() || id != wire::ID {
            return Err(INVALID.into());
        }
        let mut bytes = [0; MODEL_BYTES];
        let len = module.call(MODEL, &[], &mut bytes)?;
        Self::accept(&bytes[..len])?;
        Ok(module)
    }

    pub fn open() -> Result<Self> {
        #[cfg(windows)]
        {
            #[cfg(test)]
            if std::env::var_os("REDLINE_TEST_MODULE_FIXTURE").is_none() {
                return Self::fixture();
            }
            Self::open_module().map(Self::Library)
        }
        #[cfg(not(windows))]
        Self::fixture()
    }

    #[cfg(any(test, not(windows)))]
    fn fixture() -> Result<Self> {
        let mut bytes = [0; MODEL_BYTES];
        let len = metadata::dispatch(MODEL, &[], &mut bytes)?;
        Self::accept(&bytes[..len])?;
        Ok(Self::Local)
    }

    fn accept(data: &[u8]) -> Result<()> {
        if MODEL_DATA.get().is_none() {
            let model = Model::decode(data)?;
            let _ = MODEL_DATA.set(Cached {
                model,
                data: data.to_vec(),
            });
        }
        if !MODEL_DATA.get().is_some_and(|cached| cached.data == data) {
            return Err("Headset module changed. Restart Redline before using it.".into());
        }
        Ok(())
    }

    fn call(&self, op: u32, data: &[u8], out: &mut [u8]) -> Result<usize> {
        match self {
            #[cfg(windows)]
            Self::Library(module) => module.call(op, data, out),
            #[cfg(any(test, not(windows)))]
            Self::Local => metadata::dispatch(op, data, out),
        }
    }

    pub fn endpoint(
        &self,
        name: &str,
        hardware: &str,
        interface: &str,
    ) -> Result<Option<Option<bool>>> {
        let size = 3 + name.len() + hardware.len() + interface.len();
        if size > MAX_QUERY || name.contains('\0') {
            return Err("Invalid headset endpoint data".into());
        }
        let mut input = Vec::with_capacity(size);
        input.extend((name.len() as u16).to_le_bytes());
        input.extend(name.as_bytes());
        input.extend(hardware.as_bytes());
        input.push(0);
        input.extend(interface.as_bytes());
        let mut output = [0];
        if self.call(ENDPOINT, &input, &mut output)? != 1 {
            return Err(INVALID.into());
        }
        match output[0] {
            OTHER => Ok(None),
            UNSPECIFIED => Ok(Some(None)),
            WIRED => Ok(Some(Some(false))),
            WIRELESS => Ok(Some(Some(true))),
            _ => Err(INVALID.into()),
        }
    }
}

pub fn model() -> Result<&'static Model> {
    if MODEL_DATA.get().is_none() {
        Reader::open()?;
    }
    MODEL_DATA
        .get()
        .map(|cached| &cached.model)
        .ok_or_else(|| INVALID.into())
}

pub fn preset(index: usize) -> Result<(f32, String)> {
    let reader = Reader::open()?;
    if index >= model()?.presets.len() {
        return Err("Unknown headset EQ preset".into());
    }
    let mut source = [0; PRESET_BYTES];
    let len = reader.call(PRESET, &[index as u8], &mut source)?;
    let [percent @ 1..=100, text @ ..] = &source[..len] else {
        return Err(INVALID.into());
    };
    Ok((
        f32::from(*percent) / 100.0,
        std::str::from_utf8(text)?.to_owned(),
    ))
}

#[test]
fn reject_malformed_headset_model() {
    let mut data = [0; MODEL_BYTES];
    let n = metadata::dispatch(MODEL, &[], &mut data).unwrap();
    let model = Model::decode(&data[..n]).unwrap();
    assert_eq!(model.max_sleep, 90);
    assert_eq!(model.rates, [125, 250, 500, 1000]);
    assert_eq!(model.controllers.len(), 8);
    for i in 0..n {
        assert!(Model::decode(&data[..i]).is_err());
    }
    for (idx, value) in [
        (0, 0),
        (1, 9),
        (1, 2),
        (6, data[4]),
        (8, 0),
        (9, 0),
        (10, 17),
        (11, 0),
        (19, 0),
        (20, 0xff),
        (20, 10),
    ] {
        let mut bad = data;
        bad[idx] = value;
        assert!(Model::decode(&bad[..n]).is_err(), "invalid field {idx}");
    }
    assert!(Model::decode(&data[..n + 1]).is_err());
    Reader::accept(&data[..n]).unwrap();
    data[8] = 89;
    assert!(Model::decode(&data[..n]).is_ok());
    assert!(Reader::accept(&data[..n]).is_err());
    assert_eq!(MODEL_DATA.get().unwrap().model.max_sleep, 90);
}

#[cfg(test)]
pub(crate) fn verify_metadata() {
    let model = model().unwrap();
    assert_eq!(model.name, "Corsair Virtuoso SE");
    assert_eq!(model.radio, "Slipstream");
    assert_eq!(
        model.inventory().map(|(vid, pid, _)| (vid, pid)),
        [(0x1b1c, 0x0a3d), (0x1b1c, 0x0a3e)]
    );
    let reader = Reader::open().unwrap();
    let named = "Microphone (CORSAIR VIRTUOSO SE Wireless Gaming Headset)";
    let generic = "CORSAIR Slipstream Multi-Device Receiver";
    let radio = r"\\?\usb#vid_1b1c&pid_0a3e&mi_00#receiver";
    let usb = r"USB\VID_1B1C&PID_0A3D&MI_00";
    assert_eq!(
        reader.endpoint(generic, "", radio).unwrap(),
        Some(Some(true))
    );
    assert_eq!(reader.endpoint(named, "", "").unwrap(), Some(Some(true)));
    assert_eq!(
        reader.endpoint("Corsair Virtuoso SE", "", "").unwrap(),
        Some(None)
    );
    assert_eq!(
        reader.endpoint(generic, usb, "").unwrap(),
        Some(Some(false))
    );
    assert_eq!(reader.endpoint(generic, "", "").unwrap(), None);
    for (a, b) in [
        (usb, radio),
        (radio, usb),
        ("USB\\VID_1B1C&PID_0A3E&MI_01", radio),
        (radio, "USB\\VID_0000&PID_0A3D&MI_00"),
    ] {
        assert_eq!(reader.endpoint(named, a, b).unwrap(), None);
        assert_eq!(
            reader.endpoint(named, &format!("{a}\0{b}"), "").unwrap(),
            None
        );
    }
    assert!(reader.endpoint("invalid\0name", "", "").is_err());
    assert!(reader.endpoint("", &"x".repeat(MAX_QUERY), "").is_err());
    assert_eq!(
        model.presets,
        [
            "RTINGS parametric",
            "RTINGS fixed bands",
            "RTINGS gentle correction"
        ]
    );
    let (amount, source) = preset(0).unwrap();
    assert_eq!(amount, 1.0);
    assert_eq!(source, include_str!("../../assets/autoeq-virtuoso-se.txt"));
    assert_eq!(
        preset(1).unwrap(),
        (
            1.0,
            include_str!("../../assets/autoeq-virtuoso-se-fixed.txt").into()
        )
    );
    assert_eq!(preset(2).unwrap(), (0.65, source));
    assert!(preset(3).is_err());
}

#[test]
fn headset_model_and_endpoint_contract() {
    verify_metadata();
}
