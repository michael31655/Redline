use super::wire::*;
use hidapi::{HidApi, HidDevice};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Mutex,
};
#[path = "../../razer.rs"]
mod razer;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// A complete backup, edit and possible rollback must use the very same open
// interface. Never re-enumerate between these operations or expose pointers.
struct Session {
    id: u64,
    mouse: HidDevice,
    identified: bool,
}

static SESSIONS: Mutex<[Option<Session>; 8]> = Mutex::new([const { None }; 8]);
static NEXT: AtomicU64 = AtomicU64::new(1);

const VID: u16 = 0x1532;
const PID: u16 = 0x0067;

fn open() -> Result<HidDevice> {
    let api = HidApi::new()?;
    let mut found = api.device_list().filter(|d| {
        d.vendor_id() == VID
            && d.product_id() == PID
            && d.interface_number() == 0
            && (d.usage_page(), d.usage()) == (1, 2)
    });
    match (found.next(), found.next()) {
        (Some(info), None) => Ok(info.open_device(&api)?),
        (None, _) => Err("Naga Trinity disconnected".into()),
        _ => Err("Multiple Naga Trinity mice connected".into()),
    }
}

fn valid_batch(data: &[u8]) -> bool {
    let (entries, rest) = data.as_chunks::<10>();
    !entries.is_empty()
        && rest.is_empty()
        && data.len() <= MAX_BATCH
        && entries.iter().enumerate().all(|(i, e)| {
            (1..=2).contains(&e[0])
                && naga_assignable(e[1])
                && e[2] == 0
                && e[4] <= 5
                && !entries[..i].iter().any(|prev| prev[..2] == e[..2])
        })
}

pub fn dispatch(op: u32, input: &[u8], out: &mut [u8]) -> Result<usize> {
    if op == IDENTIFY && input.is_empty() && out.len() == 8 {
        out.copy_from_slice(MAGIC);
        return Ok(8);
    }
    if op == RAW_ID && input.is_empty() && out.len() == 4 {
        out[..2].copy_from_slice(&VID.to_le_bytes());
        out[2..].copy_from_slice(&PID.to_le_bytes());
        return Ok(4);
    }
    if op == PREVIEW {
        return super::art::render(input, out).map_err(Into::into);
    }
    if op == BUTTON_MAP {
        if !input.is_empty() {
            return Err("Unexpected mouse map payload".into());
        }
        let bytes = super::button_map::encode();
        out.get_mut(..bytes.len()).ok_or("Mouse map buffer too small")?.copy_from_slice(&bytes);
        return Ok(bytes.len());
    }
    let mut sessions = SESSIONS.lock().map_err(|_| "Naga session interrupted")?;
    if op == OPEN && input.is_empty() && out.len() == 8 {
        let slot = sessions
            .iter_mut()
            .find(|s| s.is_none())
            .ok_or("Too many active mouse sessions")?;
        let id = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| "Mouse session limit reached")?;
        *slot = Some(Session {
            id,
            mouse: open()?,
            identified: false,
        });
        out.copy_from_slice(&id.to_le_bytes());
        return Ok(8);
    }
    let (token, data) = input
        .split_first_chunk::<8>()
        .ok_or("Missing mouse session")?;
    let id = u64::from_le_bytes(*token);
    let slot = sessions
        .iter_mut()
        .find(|s| s.as_ref().is_some_and(|v| v.id == id))
        .ok_or("Unknown mouse session")?;
    if op == CLOSE && data.is_empty() && out.is_empty() {
        *slot = None;
        return Ok(0);
    }
    let session = slot.as_mut().ok_or("Closed mouse session")?;
    let mouse = &session.mouse;
    match (op, data, out.len()) {
        (SERIAL, [], SERIAL_BYTES) => {
            session.identified = false;
            let serial = naga_serial(mouse)?;
            out.get_mut(..serial.len())
                .ok_or("Mouse serial too long")?
                .copy_from_slice(serial.as_bytes());
            session.identified = true;
            return Ok(serial.len());
        }
        (DPI, [], 4) => {
            let [x, y] = read_dpi_locked(mouse)?;
            out[..2].copy_from_slice(&x.to_le_bytes());
            out[2..].copy_from_slice(&y.to_le_bytes());
        }
        (SET_DPI, [a, b, c, d], 0) => {
            let x = u16::from_le_bytes([*a, *b]);
            let y = u16::from_le_bytes([*c, *d]);
            if !valid_axes(x, y) {
                return Err("Invalid DPI".into());
            }
            let [xh, xl] = x.to_be_bytes();
            let [yh, yl] = y.to_be_bytes();
            razer::exchange(mouse, 0xff, 4, 5, &[0, xh, xl, yh, yl, 0, 0])?;
            if read_dpi_locked(mouse)? != [x, y] {
                return Err("DPI did not match on readback".into());
            }
        }
        (RGB, [r, g, b], 0) => {
            razer::exchange(mouse, 0x1f, 0x0f, 2, &[0, 0, 8, 0, 0, 0])?;
            razer::exchange(mouse, 0x1f, 0x0f, 3, &lighting([*r, *g, *b]))?;
        }
        (STAGES, [], 38) => out.copy_from_slice(&naga_stages(mouse)?),
        (BINDING, [s @ 1..=2, b], 10) if naga_assignable(*b) => {
            out.copy_from_slice(&naga_binding(mouse, *s, *b)?)
        }
        (SET_STAGES, _, 0) if session.identified && valid_stages(data) => {
            write_naga_stages(mouse, data.try_into()?)?
        }
        (SET_BINDINGS, _, 0) if session.identified && valid_batch(data) => {
            write_naga_bindings(mouse, data.as_chunks::<10>().0)?
        }
        _ => return Err("Invalid or unidentified Naga operation".into()),
    }
    Ok(out.len())
}

fn lighting(color: [u8; 3]) -> [u8; 14] {
    let mut args = [0; 14];
    args[4] = 2;
    for led in args[5..].as_chunks_mut::<3>().0 {
        led.copy_from_slice(&color);
    }
    args
}

fn read_dpi_locked(mouse: &HidDevice) -> Result<[u16; 2]> {
    let report = razer::exchange(mouse, 0xff, 4, 0x85, &[0; 7])?;
    let x = u16::from_be_bytes([report[10], report[11]]);
    let y = u16::from_be_bytes([report[12], report[13]]);
    if !valid_axes(x, y) {
        return Err("Mouse returned an invalid DPI".into());
    }
    Ok([x, y])
}

fn naga_stages(mouse: &HidDevice) -> Result<[u8; 38]> {
    let mut args = [0; 38];
    args[0] = 1;
    let response = razer::exchange(mouse, 0x1f, 4, 0x86, &args)?;
    let mut stages = [0; 38];
    stages.copy_from_slice(&response[9..47]);
    if !(1..=DPI_SLOTS as u8).contains(&stages[2]) || !(1..=stages[2]).contains(&stages[1]) {
        return Err("Unrecognized Naga DPI stage response".into());
    }
    Ok(stages)
}

fn naga_binding(mouse: &HidDevice, slot: u8, source: u8) -> Result<[u8; 10]> {
    let mut query = [0; 10];
    query[..2].copy_from_slice(&[slot, source]);
    let response = razer::exchange(mouse, 0x1f, 2, 0x8c, &query)?;
    let mut data: [u8; 10] = response[9..19].try_into()?;
    if data[..2] != query[..2] || data[4] > 5 {
        return Err("Unrecognized Naga button mapping response".into());
    }
    // The read report echoes a layer marker here. Set reports use zero.
    data[2] = 0;
    Ok(data)
}

fn naga_set(mouse: &HidDevice, transaction: u8, class: u8, command: u8, args: &[u8]) -> Result<()> {
    mouse.send_feature_report(&razer::razer_report(transaction, class, command, args))?;
    std::thread::sleep(std::time::Duration::from_millis(30));
    Ok(())
}

fn write_naga_stages(mouse: &HidDevice, stages: &[u8; 38]) -> Result<()> {
    let count = usize::from(stages[2]);
    let end = 3 + count * 7;
    if naga_stages(mouse)?[1..end] != stages[1..end] {
        naga_set(mouse, 0x3f, 4, 6, &stages[..end - 1])?;
        if naga_stages(mouse)?[1..end] != stages[1..end] {
            return Err("Naga did not verify the written DPI stages".into());
        }
    }
    Ok(())
}

fn write_naga_bindings(mouse: &HidDevice, bindings: &[[u8; 10]]) -> Result<()> {
    for entry in bindings {
        let end = 5 + usize::from(entry[4]);
        if naga_binding(mouse, entry[0], entry[1])?[..end] == entry[..end] {
            continue;
        }
        let mut result = Err("Naga did not verify a button mapping".into());
        for _ in 0..3 {
            result = naga_set(mouse, 0x1f, 2, 0x0c, entry).and_then(|_| {
                let actual = naga_binding(mouse, entry[0], entry[1])?;
                if actual[..end] != entry[..end] {
                    return Err("Naga did not verify a button mapping".into());
                }
                Ok(())
            });
            if result.is_ok() {
                break;
            }
        }
        result?;
    }
    Ok(())
}

fn naga_serial(mouse: &HidDevice) -> Result<String> {
    mouse.get_serial_number_string()?
        .filter(|serial| !serial.trim().is_empty() && !serial.contains(['\r', '\n']))
        .ok_or_else(|| "Windows did not report a stable mouse serial. Onboard writes are unavailable for this connection.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_and_rejection_need_no_device() {
        let mut response = [0; 8];
        assert_eq!(dispatch(IDENTIFY, &[], &mut response).unwrap(), 8);
        assert_eq!(&response, MAGIC);
        let mut identity = [0; 4];
        assert_eq!(dispatch(RAW_ID, &[], &mut identity).unwrap(), 4);
        assert_eq!(identity, [0x32, 0x15, 0x67, 0]);
        let mut map = [0; 2048];
        let len = dispatch(BUTTON_MAP, &[], &mut map).unwrap();
        assert_eq!(&map[..len], super::super::button_map::encode());
        assert!(dispatch(BUTTON_MAP, &[], &mut map[..len - 1]).is_err());
        assert!(dispatch(BUTTON_MAP, &[0; 8], &mut map).is_err());
        assert!(dispatch(OPEN, &[], &mut []).is_err());
        for op in CLOSE..=SET_BINDINGS {
            assert!(dispatch(op, &[0; 8], &mut []).is_err());
        }
    }
    #[test]
    fn validate_entire_binding_batch_before_writing() {
        let mut data = [0; 20];
        data[..5].copy_from_slice(&[1, 3, 0, 6, 1]);
        data[10..15].copy_from_slice(&[2, 3, 0, 6, 1]);
        assert!(valid_batch(&data));
        assert!(!valid_batch(&data[..19]));
        for (i, value) in [(10, 1), (10, 3), (11, 1), (12, 1), (14, 6)] {
            let mut bad = data;
            bad[i] = value;
            assert!(!valid_batch(&bad));
        }
    }
    #[test]
    fn all_enabled_axes_must_be_safe() {
        let mut s = [0; 38];
        s[..8].copy_from_slice(&[1, 1, 1, 1, 0, 100, 0x3e, 0x80]);
        assert!(valid_stages(&s));
        for (index, value) in [(0, 0), (1, 2), (2, 2), (2, 6), (5, 99), (7, 129)] {
            let mut bad = s;
            bad[index] = value;
            assert!(!valid_stages(&bad));
        }
    }
    #[test]
    fn lighting_targets_three_zones() {
        let args = lighting([11, 22, 33]);
        assert_eq!(args, [0, 0, 0, 0, 2, 11, 22, 33, 11, 22, 33, 11, 22, 33]);
        let report = razer::razer_report(0x1f, 0x0f, 3, &args);
        assert_eq!(report[3..90].iter().fold(0, |x, y| x ^ y), 0);
    }
}
