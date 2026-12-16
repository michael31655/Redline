use crate::{hardware::{Device, Module}, Color, Result};
use std::{
    cell::RefCell,
    ffi::CString,
    sync::mpsc,
    time::{Duration, Instant},
};

pub type Sample = [Option<u16>; 8];
pub type Reading = std::result::Result<Sample, String>;

#[derive(Clone)]
pub struct Controller {
    pub path: CString,
    pub pump: bool,
}

pub(super) struct Source {
    pub controller: Option<Controller>,
    pub key: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PumpLighting {
    pub firmware: [u8; 3],
    pub ports: [usize; 7],
}

// Keep the DLL loaded until its worker has joined. This slot belongs to the
// host message thread and outlives the Cooling UI when it closes to the tray.
thread_local! {
    static ACTIVE: RefCell<Option<Module>> = const { RefCell::new(None) };
}

const INVALID: &str = "Commander returned an invalid reply.";

fn read_field<'a>(input: &mut &'a [u8]) -> Result<&'a [u8]> {
    let (length, rest) = input.split_first_chunk::<4>().ok_or(INVALID)?;
    let (field, rest) = rest.split_at_checked(u32::from_le_bytes(*length) as usize).ok_or(INVALID)?;
    *input = rest;
    Ok(field)
}

fn read_sources(input: &[u8]) -> Result<Vec<Source>> {
    let (count, mut rest) = input.split_first_chunk::<4>().ok_or(INVALID)?;
    let count = u32::from_le_bytes(*count) as usize;
    if count > rest.len() / 10 {
        return Err(INVALID.into());
    }
    let mut sources = Vec::with_capacity(count);
    for _ in 0..count {
        let path = CString::new(read_field(&mut rest)?)?;
        let key = std::str::from_utf8(read_field(&mut rest)?)?.to_owned();
        let ([supported, pump], tail) = rest.split_first_chunk::<2>().ok_or(INVALID)?;
        if *supported > 1 || *pump > *supported || key.is_empty() {
            return Err(INVALID.into());
        }
        rest = tail;
        let controller = (*supported == 1).then_some(Controller { path, pump: *pump == 1 });
        sources.push(Source { controller, key });
    }
    if !rest.is_empty() {
        return Err(INVALID.into());
    }
    Ok(sources)
}

pub fn detect(device: Device) -> Result<Vec<Source>> {
    let module = device.commander_transport()?;
    let mut reply = [0; 16_384];
    let count = module.call(26, &[], &mut reply)?;
    read_sources(&reply[..count])
}

fn read_sample(bytes: &[u8]) -> Result<Sample> {
    if bytes.len() != 16 {
        return Err(INVALID.into());
    }
    Ok(std::array::from_fn(|channel| {
        let byte = channel * 2;
        let value = u16::from_le_bytes([bytes[byte], bytes[byte + 1]]);
        (value != u16::MAX).then_some(value)
    }))
}

fn read_lighting(bytes: &[u8]) -> Result<PumpLighting> {
    let (firmware, ports) = bytes.split_first_chunk::<3>().ok_or(INVALID)?;
    if ports.len() != 14 {
        return Err(INVALID.into());
    }
    Ok(PumpLighting {
        firmware: *firmware,
        ports: std::array::from_fn(|port| {
            let byte = port * 2;
            usize::from(u16::from_le_bytes([ports[byte], ports[byte + 1]]))
        }),
    })
}

fn path_input(path: &CString) -> Vec<u8> {
    let path = path.as_bytes_with_nul();
    let mut input = (path.len() as u32).to_le_bytes().to_vec();
    input.extend_from_slice(path);
    input
}

fn append_plan(bytes: &mut Vec<u8>, plan: [u16; 14]) {
    bytes.extend_from_slice(&28u32.to_le_bytes());
    for value in plan {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
}

impl Controller {
    fn input(&self) -> Vec<u8> {
        let mut input = path_input(&self.path);
        input.push(u8::from(self.pump));
        input
    }

    pub fn pump_lighting(&self) -> Result<PumpLighting> {
        let module = Device::Pump.commander_transport()?;
        let mut output = [0; 17];
        let len = module.call(2, &self.input(), &mut output)?;
        read_lighting(&output[..len])
    }

    pub fn monitor(&self) -> Monitor {
        let input = self.input();
        let (sender, readings) = mpsc::sync_channel(1);
        let (stop, shutdown) = mpsc::channel();
        std::thread::spawn(move || {
            let module = match Device::Cooling.module() {
                Ok(module) => module,
                Err(error) => {
                    let _ = sender.send(Err(error.to_string()));
                    return;
                }
            };
            let mut reply = [0; 16];
            while matches!(shutdown.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                let start = Instant::now();
                let sample = module.call(3, &input, &mut reply)
                    .and_then(|count| read_sample(&reply[..count]))
                    .map_err(|error| error.to_string());
                let interval = Duration::from_secs(if sample.is_ok() { 2 } else { 6 });
                if sender.send(sample).is_err() {
                    break;
                }
                if !matches!(shutdown.recv_timeout(interval.saturating_sub(start.elapsed())), Err(mpsc::RecvTimeoutError::Timeout)) {
                    break;
                }
            }
        });
        Monitor { readings, _stop: stop }
    }
}

pub struct Monitor {
    pub readings: mpsc::Receiver<Reading>,
    _stop: mpsc::Sender<()>,
}

pub fn active() -> bool {
    ACTIVE.with_borrow(Option::is_some)
}

pub fn matches(controller: &Controller) -> bool {
    ACTIVE.with_borrow(|active| active.as_ref().is_some_and(|module| {
        let mut reply = [0; 1];
        module.call(12, &path_input(&controller.path), &mut reply).is_ok_and(|len| len == 1 && reply[0] == 1)
    }))
}

pub fn finished() -> bool {
    ACTIVE.with_borrow(|active| active.as_ref().is_some_and(|module| {
        let mut reply = [0; 2];
        module.call(11, &[], &mut reply).is_ok_and(|len| len == 2 && reply[1] == 1)
    }))
}

pub fn latest() -> Option<Reading> {
    ACTIVE.with_borrow(|active| {
        let module = active.as_ref()?;
        let mut reply = [0; 17];
        match module.call(7, &[], &mut reply) {
            Ok(1) if reply[0] == 0 => None,
            Ok(17) if reply[0] == 1 => Some(read_sample(&reply[1..]).map_err(|error| error.to_string())),
            Ok(_) => Some(Err(INVALID.into())),
            Err(error) => Some(Err(error.to_string())),
        }
    })
}

pub fn start(controller: &Controller, plan: [u16; 14], pump_enabled: bool, frame: &[Color], color: Option<Color>) -> Result<()> {
    if active() {
        return Err("Redline is already controlling a cooler.".into());
    }
    let module = Device::Cooling.module()?;
    let mut input = controller.input();
    input.push(u8::from(pump_enabled));
    append_plan(&mut input, plan);
    input.extend_from_slice(&(u32::try_from(frame.len())? * 3).to_le_bytes());
    input.extend(frame.iter().flatten());
    input.push(u8::from(color.is_some()));
    input.extend(color.into_iter().flatten());
    module.call(4, &input, &mut [])?;
    ACTIVE.with(|slot| slot.replace(Some(module)));
    Ok(())
}

pub fn stop() -> Result<()> {
    if let Some(module) = ACTIVE.with(|slot| slot.take()) {
        // The module joins the worker and restores firmware before unloading.
        module.call(5, &[], &mut [])?;
    }
    Ok(())
}

pub fn update_plan(controller: &Controller, plan: [u16; 14]) -> Result<()> {
    ACTIVE.with_borrow(|active| {
        let module = active.as_ref().ok_or("Fan control has stopped.")?;
        let mut input = controller.input();
        append_plan(&mut input, plan);
        module.call(6, &input, &mut [])?;
        Ok(())
    })
}

pub fn pump_hardware() -> Option<PumpLighting> {
    if !Device::Pump.enabled() {
        return None;
    }
    ACTIVE.with_borrow(|active| {
        let module = active.as_ref()?;
        let mut reply = [0; 18];
        let count = module.call(13, &[], &mut reply).ok()?;
        if count == reply.len() && reply[0] == 1 {
            read_lighting(&reply[1..]).ok()
        } else {
            None
        }
    })
}

pub fn set_pump_frame(frame: Vec<Color>) -> Result<u32> {
    if !Device::Pump.enabled() {
        return Err("The pump lighting module was omitted during setup.".into());
    }
    let topology = pump_hardware().ok_or("Start Redline cooling control and wait for the pump LED topology.")?;
    crate::hardware::aio::verify_frame(topology.firmware, topology.ports, frame.len())?;
    ACTIVE.with_borrow(|active| {
        let module = active.as_ref().ok_or("Start Redline cooling control to send pump lighting.")?;
        let input: Vec<u8> = frame.into_iter().flatten().collect();
        let mut reply = [0; 4];
        if module.call(8, &input, &mut reply)? != reply.len() {
            return Err(INVALID.into());
        }
        Ok(u32::from_le_bytes(reply))
    })
}

pub fn pump_result(revision: u32) -> Option<Result<()>> {
    ACTIVE.with_borrow(|active| {
        let module = active.as_ref()?;
        let mut reply = [0; 1];
        match module.call(9, &revision.to_le_bytes(), &mut reply) {
            Ok(1) if reply[0] == 0 => None,
            Ok(1) if reply[0] == 1 => Some(Ok(())),
            Ok(_) => Some(Err(INVALID.into())),
            Err(error) => Some(Err(error)),
        }
    })
}

pub fn set_color(color: Option<Color>) {
    ACTIVE.with_borrow(|active| {
        if let Some(module) = active {
            let mut input = [0; 4];
            let len = if let Some(color) = color {
                input[0] = 1;
                input[1..].copy_from_slice(&color);
                4
            } else {
                1
            };
            if let Err(error) = module.call(10, &input[..len], &mut []) {
                crate::settings::log("cooler-lighting", &error.to_string());
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_key_and_controller_flags_round_trip_from_module_reply() {
        let mut wire = 1u32.to_le_bytes().to_vec();
        for field in [b"device-path".as_slice(), b"0C32-2"] {
            wire.extend_from_slice(&(field.len() as u32).to_le_bytes());
            wire.extend_from_slice(field);
        }
        wire.extend_from_slice(&[1, 1]);
        let sources = read_sources(&wire).unwrap();
        assert_eq!(sources[0].key, "0C32-2");
        let device = sources[0].controller.as_ref().unwrap();
        assert_eq!(device.input(), b"\x0c\0\0\0device-path\0\x01");
        assert!(read_sources(&wire[..wire.len() - 1]).is_err());
    }
}
