use crate::Result;
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::{BOOL, GUID, HRESULT},
    Win32::{
        Foundation::PROPERTYKEY,
        Media::Audio::{eCapture, eRender, MMDeviceEnumerator, DEVICE_STATE_ACTIVE},
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
                StructuredStorage::{PropVariantClear, PROPVARIANT},
                CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
            },
            Variant::VT_LPWSTR,
        },
    },
};

pub(super) mod spatial;

const ENUMERATOR: GUID = GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6);
const VOLUME: GUID = GUID::from_u128(0x5cdf2c82_841e_4546_9722_0cf74078229a);
const SPEECH_CLASS: GUID = GUID::from_u128(0x96749377_3391_11d2_9ee3_00c04f797396);
const SPEECH_VOICE: GUID = GUID::from_u128(0x6c44df74_72b9_4992_a1ec_ef996e0422d4);
const FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

// Windows can expose the SE as a Slipstream Multi-Device Receiver. A
// generic receiver name is insufficient, especially for microphone writes.
// Prefer MMDevice's USB hardware ID, then its device interface path.
const USB_HARDWARE_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x80f111c3_b103_42e1_afb6_db7a6fa8be1f),
    pid: 0,
};
const USB_INTERFACE: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xb3f8fa53_0004_438e_9003_51a46e139bfc),
    pid: 2,
};

type Raw = *mut c_void;

// windows-sys exposes the Core Audio functions and types but omits the COM
// interfaces. Each table includes every earlier slot in the Windows SDK order.
#[repr(C)]
struct Unknown {
    query: usize,
    add_ref: usize,
    release: unsafe extern "system" fn(Raw) -> u32,
}

#[repr(C)]
struct Enumerator {
    unknown: Unknown,
    enumerate: unsafe extern "system" fn(Raw, i32, u32, *mut Raw) -> HRESULT,
}

#[repr(C)]
struct Collection {
    unknown: Unknown,
    count: unsafe extern "system" fn(Raw, *mut u32) -> HRESULT,
    item: unsafe extern "system" fn(Raw, u32, *mut Raw) -> HRESULT,
}

#[repr(C)]
struct Endpoint {
    unknown: Unknown,
    activate:
        unsafe extern "system" fn(Raw, *const GUID, u32, *const PROPVARIANT, *mut Raw) -> HRESULT,
    properties: unsafe extern "system" fn(Raw, u32, *mut Raw) -> HRESULT,
    id: unsafe extern "system" fn(Raw, *mut *mut u16) -> HRESULT,
}

#[repr(C)]
struct Properties {
    unknown: Unknown,
    count: usize,
    at: usize,
    get: unsafe extern "system" fn(Raw, *const PROPERTYKEY, *mut PROPVARIANT) -> HRESULT,
}

#[repr(C)]
struct Volume {
    unknown: Unknown,
    register: usize,
    unregister: usize,
    channels: usize,
    set_db: usize,
    set_scalar: unsafe extern "system" fn(Raw, f32, *const GUID) -> HRESULT,
    db: usize,
    scalar: unsafe extern "system" fn(Raw, *mut f32) -> HRESULT,
    channel_volume: [usize; 4],
    set_mute: unsafe extern "system" fn(Raw, BOOL, *const GUID) -> HRESULT,
    mute: unsafe extern "system" fn(Raw, *mut BOOL) -> HRESULT,
}

#[repr(C)]
struct SpeechVoice {
    unknown: Unknown,
    notify: [usize; 7],
    events: [usize; 3],
    output: [usize; 3],
    playback: [usize; 2],
    selected_voice: [usize; 2],
    speak: unsafe extern "system" fn(Raw, *const u16, u32, *mut u32) -> HRESULT,
}

pub(super) fn speak(message: &str) -> Result<()> {
    let _apartment = Apartment::enter()?;
    let voice = Com::create(|out| unsafe {
        CoCreateInstance(&SPEECH_CLASS, null_mut(), CLSCTX_ALL, &SPEECH_VOICE, out)
    })?;
    let text = super::wide(message);
    check(unsafe { (voice.table::<SpeechVoice>().speak)(voice.0, text.as_ptr(), 16, null_mut()) })
}

struct Com(Raw);

impl Com {
    fn create(call: impl FnOnce(*mut Raw) -> HRESULT) -> Result<Self> {
        let mut value = null_mut();
        check(call(&mut value))?;
        if value.is_null() {
            return Err("Windows returned an empty audio interface.".into());
        }
        Ok(Self(value))
    }

    unsafe fn table<T>(&self) -> &T {
        unsafe { &**self.0.cast::<*const T>() }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        unsafe { (self.table::<Unknown>().release)(self.0) };
    }
}

struct Apartment;

impl Apartment {
    fn enter() -> Result<Self> {
        check(unsafe { CoInitializeEx(null(), COINIT_MULTITHREADED as u32) })?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Level {
    pub percent: u8,
    pub muted: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Changes {
    pub percent: Option<u8>,
    pub muted: Option<bool>,
}

impl Changes {
    pub fn between(previous: Level, updated: Level) -> Option<Self> {
        (previous != updated).then_some(Self {
            percent: (previous.percent != updated.percent).then_some(updated.percent),
            muted: (previous.muted != updated.muted).then_some(updated.muted),
        })
    }
}

fn check(code: HRESULT) -> Result<()> {
    if code < 0 {
        return Err(format!("Windows audio returned {code:#010x}.").into());
    }
    Ok(())
}

fn property_text(properties: &Com, key: &PROPERTYKEY) -> Result<String> {
    let mut value = PROPVARIANT::default();
    let result = unsafe {
        let status =
            (properties.table::<Properties>().get)(properties.0, key, &mut value);
        let result = check(status).map(|_| {
            let field = value.Anonymous.Anonymous;
            if field.vt != VT_LPWSTR || field.Anonymous.pwszVal.is_null() {
                return String::new();
            }
            let pointer = field.Anonymous.pwszVal;
            let length = (0..1024)
                .find(|offset| *pointer.add(*offset) == 0)
                .unwrap_or(1024);
            String::from_utf16_lossy(std::slice::from_raw_parts(pointer, length))
        });
        PropVariantClear(&mut value);
        result
    };
    result
}

fn matches_endpoint(name: &str) -> bool {
    name.to_ascii_lowercase().contains("corsair virtuoso se")
}

fn transport_name(name: &str) -> Option<bool> {
    let name = name.to_ascii_lowercase();
    if name.contains("virtuoso se usb") {
        Some(false)
    } else if name.contains("virtuoso se wireless") {
        Some(true)
    } else {
        None
    }
}

fn usb_transport(id: &str) -> Option<bool> {
    let normal = id.to_ascii_uppercase();
    let usb = normal.strip_prefix("{1}.").unwrap_or(&normal).strip_prefix("USB\\")?;
    let interface = usb.split('\\').next()?;
    let mut fields = interface.split('&');
    if fields.next()? != "VID_1B1C" {
        return None;
    }
    let wireless = match fields.next()? {
        "PID_0A3D" => false,
        "PID_0A3E" => true,
        _ => return None,
    };
    fields.any(|field| field == "MI_00").then_some(wireless)
}

fn identify_endpoint(endpoint: &Com) -> Result<Option<Option<bool>>> {
    let properties = Com::create(|out| unsafe {
        (endpoint.table::<Endpoint>().properties)(endpoint.0, STGM_READ, out)
    })?;
    for key in [&USB_HARDWARE_ID, &USB_INTERFACE] {
        let id = property_text(&properties, key).unwrap_or_default();
        if let Some(wireless) = usb_transport(&id) {
            return Ok(Some(Some(wireless)));
        }
        if id.to_ascii_uppercase().contains("VID_") {
            // A conflicting hardware identity overrides a matching display name.
            return Ok(None);
        }
    }
    let name = property_text(&properties, &FRIENDLY_NAME)?;
    Ok(matches_endpoint(&name).then(|| transport_name(&name)))
}

fn endpoint(capture: bool) -> Result<Option<Com>> {
    select_endpoint(capture, None)
}

fn select_endpoint(capture: bool, required_wireless: Option<bool>) -> Result<Option<Com>> {
    let manager = Com::create(|out| unsafe {
        CoCreateInstance(
            &MMDeviceEnumerator,
            null_mut(),
            CLSCTX_ALL,
            &ENUMERATOR,
            out,
        )
    })?;
    let flow = if capture { eCapture } else { eRender };
    let list = Com::create(|out| unsafe {
        (manager.table::<Enumerator>().enumerate)(manager.0, flow, DEVICE_STATE_ACTIVE, out)
    })?;
    let mut count = 0;
    check(unsafe { (list.table::<Collection>().count)(list.0, &mut count) })?;
    let mut found = Vec::new();
    for index in 0..count {
        let entry =
            Com::create(|out| unsafe { (list.table::<Collection>().item)(list.0, index, out) })?;
        if let Ok(Some(transport)) = identify_endpoint(&entry) {
            found.push((entry, transport));
        }
    }
    if let Some(wireless) = required_wireless {
        found.retain(|(_, transport)| *transport == Some(wireless));
        if found.len() > 1 {
            return Err("Multiple wireless headset microphones are connected.".into());
        }
    }
    if found.len() <= 1 {
        return Ok(found.pop().map(|(endpoint, _)| endpoint));
    }
    // Avoid consuming button reports on a second connection in software mode.
    let wireless = match super::mic_light::snapshot() {
        Some(status) => status.wireless,
        None => super::device::wireless()?,
    };
    let mut matching = found
        .into_iter()
        .filter_map(|(endpoint, transport)| (transport == Some(wireless)).then_some(endpoint));
    let result = matching.next().ok_or(
        "Windows did not expose an audio endpoint for the headset’s current connection mode.",
    )?;
    if matching.next().is_some() {
        return Err(
            "Windows exposes multiple headset endpoints for the same connection mode.".into(),
        );
    }
    Ok(Some(result))
}

// Hold the exact wireless capture interface for this session. Never fall
// back to the default microphone or retarget a button press after a hotplug.
pub(super) struct WirelessMic {
    volume: Com,
    _apartment: Apartment,
}

impl WirelessMic {
    pub fn open() -> Result<Self> {
        let apartment = Apartment::enter()?;
        let entry = select_endpoint(true, Some(true))?
            .ok_or("Connect the Virtuoso SE wireless microphone first.")?;
        Ok(Self { volume: activate(&entry)?, _apartment: apartment })
    }

    pub fn muted(&self) -> Result<bool> {
        let mut value = 0;
        check(unsafe { (self.volume.table::<Volume>().mute)(self.volume.0, &mut value) })?;
        Ok(value != 0)
    }

    pub fn set(&self, muted: bool) -> Result<()> {
        check(unsafe { (self.volume.table::<Volume>().set_mute)(self.volume.0, i32::from(muted), null()) })?;
        if self.muted()? != muted {
            return Err("Windows did not confirm the microphone mute state.".into());
        }
        Ok(())
    }
}

fn activate(entry: &Com) -> Result<Com> {
    Com::create(|out| unsafe {
        (entry.table::<Endpoint>().activate)(entry.0, &VOLUME, CLSCTX_ALL, null(), out)
    })
}

pub(super) fn endpoint_guid(capture: bool) -> Result<String> {
    connected_endpoint_guid(capture)?.ok_or_else(|| {
        if capture {
            "Connect the Virtuoso SE microphone first."
        } else {
            "Connect the Virtuoso SE playback device first."
        }
        .into()
    })
}

pub(super) fn connected_endpoint_guid(capture: bool) -> Result<Option<String>> {
    let Some(id) = connected_endpoint_id(capture)? else {
        return Ok(None);
    };
    let (_, guid) = id
        .rsplit_once('.')
        .ok_or("Windows returned an unknown headset endpoint ID.")?;
    if !is_guid(guid) {
        return Err("Windows returned an invalid headset endpoint GUID.".into());
    }
    Ok(Some(guid.to_ascii_lowercase()))
}

fn connected_endpoint_id(capture: bool) -> Result<Option<String>> {
    let _apartment = Apartment::enter()?;
    let Some(entry) = endpoint(capture)? else {
        return Ok(None);
    };
    let mut id = null_mut();
    check(unsafe { (entry.table::<Endpoint>().id)(entry.0, &mut id) })?;
    if id.is_null() {
        return Err("Windows returned an empty headset endpoint ID.".into());
    }
    let id = unsafe {
        let len = (0..1024)
            .find(|offset| *id.add(*offset) == 0)
            .unwrap_or(1024);
        let value = String::from_utf16_lossy(std::slice::from_raw_parts(id, len));
        CoTaskMemFree(id.cast());
        value
    };
    Ok(Some(id))
}

pub(super) fn is_guid(value: &str) -> bool {
    value.len() == 38
        && value
            .as_bytes()
            .iter()
            .enumerate()
            .all(|(offset, byte)| match offset {
                0 => *byte == b'{',
                37 => *byte == b'}',
                9 | 14 | 19 | 24 => *byte == b'-',
                _ => byte.is_ascii_hexdigit(),
            })
}

pub(super) fn access(capture: bool, new: Option<Changes>) -> Result<Option<Level>> {
    let _apartment = Apartment::enter()?;
    let Some(entry) = endpoint(capture)? else {
        return if new.is_some() {
            Err("The headset audio endpoint is unavailable.".into())
        } else {
            Ok(None)
        };
    };
    let endpoint = activate(&entry)?;
    let volume = unsafe { endpoint.table::<Volume>() };
    let read = || -> Result<(f32, BOOL)> {
        let mut scalar = 0.0;
        let mut muted = 0;
        check(unsafe { (volume.scalar)(endpoint.0, &mut scalar) })?;
        check(unsafe { (volume.mute)(endpoint.0, &mut muted) })?;
        Ok((scalar, muted))
    };
    if let Some(new) = new {
        let (before, mute) = read()?;
        let scalar = new
            .percent
            .map(|value| f32::from(value) / 100.0)
            .filter(|value| (before - value).abs() > 0.004);
        if let Some(scalar) = scalar {
            check(unsafe { (volume.set_scalar)(endpoint.0, scalar, null()) })?;
        }
        if let Some(muted) = new.muted.filter(|&value| value != (mute != 0)) {
            if let Err(error) =
                check(unsafe { (volume.set_mute)(endpoint.0, i32::from(muted), null()) })
            {
                if scalar.is_some() {
                    let _ = unsafe { (volume.set_scalar)(endpoint.0, before, null()) };
                }
                return Err(error);
            }
        }
    }
    let (scalar, muted) = read()?;
    Ok(Some(Level {
        percent: (scalar.clamp(0.0, 1.0) * 100.0).round() as u8,
        muted: muted != 0,
    }))
}

#[test]
fn slipstream_mic_matches_the_exact_se_receiver_and_audio_interface() {
    assert_eq!(
        usb_transport(r"USB\VID_1B1C&PID_0A3E&REV_0000&MI_00"),
        Some(true)
    );
    assert_eq!(
        usb_transport(r"{1}.usb\vid_1b1c&pid_0a3e&mi_00\instance"),
        Some(true)
    );
    assert_eq!(usb_transport(r"USB\VID_1B1C&PID_0A3D&MI_00"), Some(false));
    for id in [
        r"USB\VID_1B1C&PID_0A3E0&MI_00",
        r"USB\VID_1B1C&PID_0A3E&MI_01",
        r"USB\VID_1B1C&PID_0A3F&MI_00",
        r"USB\VID_0000&PID_0A3E&MI_00",
        r"HID\VID_1B1C&PID_0A3E&MI_00",
        "CORSAIR Slipstream Multi-Device Receiver",
    ] {
        assert_eq!(usb_transport(id), None);
    }
}

#[cfg(test)]
#[test]
fn headset_name_matches_only_the_target_model() {
    assert!(matches_endpoint(
        "Headset Earphone (CORSAIR VIRTUOSO SE Wireless Gaming Headset)"
    ));
    assert!(!matches_endpoint("Microphone (CORSAIR VIRTUOSO XT)"));
    assert!(!matches_endpoint(
        "Speakers (Realtek High Definition Audio)"
    ));
    assert_eq!(
        transport_name("Headset Microphone (CORSAIR VIRTUOSO SE USB Gaming Headset)"),
        Some(false)
    );
    assert_eq!(
        transport_name("Headset Earphone (CORSAIR VIRTUOSO SE Wireless Gaming Headset)"),
        Some(true)
    );
}

#[cfg(test)]
#[test]
#[ignore = "checks the Windows speech install without speaking any words"]
fn native_voice_is_available() -> Result<()> {
    speak("")
}
