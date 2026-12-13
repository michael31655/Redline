use super::{connected_endpoint_id, is_guid};
use crate::Result;
use std::ptr::null;
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::window::headset) enum State {
    Off,
    Sonic,
    Other,
    WindowsSettings,
}

fn playback_id() -> Result<String> {
    let id = connected_endpoint_id(false)?.ok_or("Connect the Virtuoso SE playback device first.")?;
    let guid = id
        .strip_prefix("{0.0.0.00000000}.")
        .filter(|guid| is_guid(guid));
    if guid.is_none() {
        return Err("Windows returned an unfamiliar playback endpoint ID.".into());
    }
    Ok(id)
}

pub(in crate::window::headset) fn state() -> Result<State> {
    let id = playback_id()?;
    #[cfg(target_arch = "x86_64")]
    if let Ok(Some(state)) = native::access(&id, None) {
        return Ok(state);
    }
    let _ = id;
    Ok(State::WindowsSettings)
}

pub(in crate::window::headset) fn set(target: bool) -> Result<State> {
    let id = playback_id()?;
    #[cfg(target_arch = "x86_64")]
    if let Some(state) = native::access(&id, Some(target))? {
        return Ok(state);
    }
    let _ = (target, id);
    Ok(State::WindowsSettings)
}

pub(in crate::window::headset) fn open_settings(owner: HWND) -> Result<()> {
    let id = playback_id()?;
    let uri = super::super::wide(&format!("ms-settings:sound-properties?endpointId={id}"));
    let result = unsafe {
        ShellExecuteW(
            owner,
            windows_sys::core::w!("open"),
            uri.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if result as usize <= 32 {
        return Err("Windows could not open the Virtuoso SE playback settings.".into());
    }
    Ok(())
}

#[cfg(target_arch = "x86_64")]
mod native {
    use super::{
        super::{check, Apartment, Com, Raw, Unknown},
        State,
    };
    use crate::Result;
    use std::ptr::null_mut;
    use windows_sys::{
        core::{w, GUID, HRESULT},
        Win32::System::{
            Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER},
            Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY},
        },
    };

    const POLICY_CLASS: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const POLICY: GUID = GUID::from_u128(0xe8478600_a74b_4b3a_a96b_1fc3e796fc46);
    const SONIC: GUID = GUID::from_u128(0xb53d940c_b846_4831_9f76_d102b9b725a0);
    const NO_ENCODER: GUID = GUID::from_u128(0);

    // This is the endpoint policy interface used by Windows Settings. The
    // spatial methods and native layouts below were verified from Microsoft's
    // public AudioSes and AudioHandlers symbols on x64 build 26300.
    #[repr(C)]
    struct Policy {
        unknown: Unknown,
        earlier_methods: [usize; 31],
        get: unsafe extern "system" fn(
            Raw,
            *const u16,
            i32,
            *mut Raw,
            *mut *mut Settings,
            *mut u32,
            *mut *mut Encoder,
        ) -> HRESULT,
        set: unsafe extern "system" fn(Raw, *const u16, *const Settings, Raw) -> HRESULT,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Settings {
        enabled: u32,
        encoder_format: u32,
        encoder_selected: u32,
        selected_encoder: GUID,
        preferred_encoder: GUID,
        preserved: [u32; 4],
        format_selected: u32,
        preserved_tail: u32,
        encoder_flag: u32,
    }

    #[repr(C, packed(1))]
    #[derive(Clone, Copy)]
    struct Encoder {
        text_fields: [u8; 0x300],
        guid: GUID,
        available: u32,
        format: u32,
        flag: u32,
        trailing_fields: [u8; 0x26],
    }

    const _: () = {
        assert!(std::mem::size_of::<Settings>() == 0x48);
        assert!(std::mem::offset_of!(Settings, selected_encoder) == 0x0c);
        assert!(std::mem::offset_of!(Settings, encoder_flag) == 0x44);
        assert!(std::mem::size_of::<Encoder>() == 0x342);
        assert!(std::mem::offset_of!(Policy, get) == 0x110);
        assert!(std::mem::offset_of!(Policy, set) == 0x118);
    };

    fn same_guid(a: GUID, b: GUID) -> bool {
        a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
    }

    impl Settings {
        fn state(&self) -> State {
            match self.enabled {
                0 => State::Off,
                1 if same_guid(self.selected_encoder, SONIC) => State::Sonic,
                _ => State::Other,
            }
        }

        fn turn_on(&mut self, encoder: &Encoder) {
            self.enabled = 1;
            self.encoder_format = encoder.format;
            self.encoder_selected = 1;
            self.selected_encoder = SONIC;
            self.preferred_encoder = SONIC;
            self.format_selected = 1;
            self.encoder_flag = u32::from(encoder.flag != 0);
        }

        fn turn_off(&mut self) {
            self.enabled = 0;
            self.selected_encoder = NO_ENCODER;
            self.encoder_flag = 0;
        }
    }

    fn supported_build() -> bool {
        let mut build = [0u16; 16];
        let mut length = std::mem::size_of_val(&build) as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
                w!("CurrentBuildNumber"),
                RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY,
                null_mut(),
                build.as_mut_ptr().cast(),
                &mut length,
            )
        };
        status == 0 && build[5] == 0 && build[..5].iter().copied().eq("26300".encode_utf16())
    }

    fn read(policy: &Com, id: &[u16]) -> Result<(Settings, Option<Encoder>)> {
        let mut wave = null_mut();
        let mut settings = null_mut();
        let mut count = 0;
        let mut encoders = null_mut();
        let code = unsafe {
            (policy.table::<Policy>().get)(
                policy.0,
                id.as_ptr(),
                0,
                &mut wave,
                &mut settings,
                &mut count,
                &mut encoders,
            )
        };
        let result = check(code).and_then(|()| {
            if settings.is_null() || count > 64 || (count != 0 && encoders.is_null()) {
                return Err("Windows did not return valid spatial sound settings.".into());
            }
            let sonic = if count == 0 {
                None
            } else {
                // Every descriptor has the stride checked above. The OS
                // allocates these as one contiguous COM-task allocation.
                unsafe { std::slice::from_raw_parts(encoders, count as usize) }
                    .iter()
                    .find(|item| item.available != 0 && same_guid(item.guid, SONIC))
                    .copied()
            };
            Ok((unsafe { *settings }, sonic))
        });
        unsafe {
            CoTaskMemFree(wave);
            CoTaskMemFree(settings.cast());
            CoTaskMemFree(encoders.cast());
        }
        result
    }

    pub(super) fn access(id: &str, target: Option<bool>) -> Result<Option<State>> {
        if !supported_build() {
            return Ok(None);
        }
        let _com = Apartment::enter()?;
        let policy = Com::create(|out| unsafe {
            CoCreateInstance(&POLICY_CLASS, null_mut(), CLSCTX_INPROC_SERVER, &POLICY, out)
        })?;
        let id = super::super::super::wide(id);
        let (mut settings, sonic) = read(&policy, &id)?;
        let before = settings.state();
        let Some(target) = target else {
            return Ok(if sonic.is_some() || before == State::Sonic {
                Some(before)
            } else {
                None
            });
        };
        if target {
            if before == State::Sonic {
                return Ok(Some(before));
            }
            let Some(sonic) = sonic else {
                return Ok(None);
            };
            settings.turn_on(&sonic);
        } else {
            // A change in Windows Settings may have selected another
            // provider since Redline displayed the switch.
            if before != State::Sonic {
                return Ok(Some(before));
            }
            settings.turn_off();
        }
        check(unsafe {
            (policy.table::<Policy>().set)(policy.0, id.as_ptr(), &settings, null_mut())
        })?;
        let (observed, _) = read(&policy, &id)?;
        let state = observed.state();
        if (target && state != State::Sonic) || (!target && state != State::Off) {
            return Err("Windows did not confirm the spatial sound change.".into());
        }
        Ok(Some(state))
    }

    #[cfg(test)]
    #[test]
    #[ignore = "queries the connected Virtuoso SE and does not change Windows audio settings"]
    fn live_spatial_readback() -> Result<()> {
        assert!(supported_build(), "expected the verified x64 Windows build");
        let id = super::playback_id()?;
        let state = access(&id, None)?;
        assert!(state.is_some(), "Windows did not offer Sonic for the playback endpoint");
        eprintln!("Virtuoso SE spatial sound: {state:?}");
        Ok(())
    }
}
