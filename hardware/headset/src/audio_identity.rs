//! Model-specific audio interface and display-name fallback. Compiled
//! into the Windows bridge, without COM, device handles or API calls.
use crate::headset_identity::{CORSAIR, USB_HEADSET, WIRELESS_RECEIVER};

pub(super) fn matches_endpoint(name: &str) -> bool {
    let normal = name.to_ascii_lowercase();
    normal
        .match_indices("corsair virtuoso se")
        .any(|(index, model)| {
            let separator = |c: char| !c.is_ascii_alphanumeric();
            normal[..index].chars().next_back().is_none_or(separator)
                && normal[index + model.len()..]
                    .chars()
                    .next()
                    .is_none_or(separator)
        })
}

pub(super) fn transport_name(name: &str) -> Option<bool> {
    let name = name.to_ascii_lowercase();
    if name.contains("virtuoso se usb") {
        Some(false)
    } else if name.contains("virtuoso se wireless") {
        Some(true)
    } else {
        None
    }
}

pub(super) fn usb_transport(id: &str) -> Option<bool> {
    let normal = id.to_ascii_uppercase();
    let usb = normal
        .strip_prefix("{1}.")
        .unwrap_or(&normal)
        .strip_prefix("USB\\")?;
    let interface = usb.split('\\').next()?;
    let mut fields = interface.split('&');
    let field = |token: &str, prefix: &str| {
        let digits = token.strip_prefix(prefix)?;
        if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u16::from_str_radix(digits, 16).ok()
    };
    if field(fields.next()?, "VID_")? != CORSAIR {
        return None;
    }
    let wireless = match field(fields.next()?, "PID_")? {
        USB_HEADSET => false,
        WIRELESS_RECEIVER => true,
        _ => return None,
    };
    let mut audio = false;
    for token in fields {
        if token == "MI_00" && !audio {
            audio = true;
        } else if token.starts_with("VID_") || token.starts_with("PID_") || token.starts_with("MI_")
        {
            return None;
        }
    }
    audio.then_some(wireless)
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
        r"USB\VID_1B1C&PID_0A3E&MI_01&MI_00",
        r"USB\VID_1B1C&PID_0A3E&PID_0A3D&MI_00",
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
    assert!(!matches_endpoint("Microphone (CORSAIR VIRTUOSO SE2)"));
    assert!(!matches_endpoint("Microphone (NotCorsair Virtuoso SE)"));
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
