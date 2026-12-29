use hidapi::HidApi;

#[path = "../../razer.rs"]
mod razer;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn matches_interface(vendor: u16, product: u16, interface: i32, page: u16, usage: u16) -> bool {
    let (vid, pid, _) = super::model::INVENTORY;
    (vendor, product, interface, page, usage) == (vid, pid, 0, 1, 2)
}

struct Report {
    transaction: u8,
    class: u8,
    command: u8,
    payload: [u8; 9],
}

fn request(operation: u32, [r, g, b, _]: [u8; 4]) -> Result<Option<Report>> {
    match operation {
        0 => Ok(None),
        1 => Ok(Some(Report {
            transaction: 0x3f,
            class: 0x0f,
            command: 2,
            payload: [1, 0, 1, 0, 0, 1, r, g, b],
        })),
        _ => Err("Unknown Firefly module operation.".into()),
    }
}

fn unique_interface<T>(mut interfaces: impl Iterator<Item = T>) -> Result<T> {
    let Some(device) = interfaces.next() else {
        return Err("Firefly V2 disconnected.".into());
    };
    if interfaces.next().is_some() {
        return Err("More than one Firefly V2 matched.".into());
    }
    Ok(device)
}

pub fn call(operation: u32, color: [u8; 4]) -> Result<()> {
    let report = request(operation, color)?;
    let api = HidApi::new()?;
    let interfaces = api.device_list().filter(|device| {
        matches_interface(
            device.vendor_id(),
            device.product_id(),
            device.interface_number(),
            device.usage_page(),
            device.usage(),
        )
    });
    let device = unique_interface(interfaces)?;
    let device = device.open_device(&api)?;
    if let Some(report) = report {
        razer::exchange(
            &device,
            report.transaction,
            report.class,
            report.command,
            &report.payload,
        )?;
    }
    Ok(())
}

#[test]
fn firefly_interface_excludes_other_collections_and_the_naga() {
    assert!(matches_interface(0x1532, 0x0c04, 0, 1, 2));
    for (vid, pid, interface, page, usage) in [
        (0x1532, 0x0067, 0, 1, 2),
        (0, 0x0c04, 0, 1, 2),
        (0x1532, 0x0c04, 1, 1, 2),
        (0x1532, 0x0c04, 0, 2, 2),
        (0x1532, 0x0c04, 0, 1, 1),
    ] {
        assert!(!matches_interface(vid, pid, interface, page, usage));
    }
}

#[test]
fn saved_solid_color_and_black_keep_the_original_rgb_offsets() {
    for rgb in [[17, 83, 209], [0; 3], [255; 3]] {
        let [r, g, b] = rgb;
        let report = request(1, [r, g, b, 0]).unwrap().unwrap();
        let packet = razer::razer_report(
            report.transaction,
            report.class,
            report.command,
            &report.payload,
        );
        assert_eq!(
            &packet[..18],
            &[0, 0, 0x3f, 0, 0, 0, 9, 0x0f, 2, 1, 0, 1, 0, 0, 1, r, g, b]
        );
        assert!(packet[18..89].iter().all(|v| *v == 0));
        assert_eq!(packet[89], 9 ^ 0x0f ^ 2 ^ 1 ^ r ^ g ^ b);
        assert_eq!(packet[90], 0);
    }
}

#[test]
fn mousepad_rejects_ambiguous_matches_and_reselects_after_disconnect() {
    assert!(unique_interface([1, 2].into_iter()).is_err());
    assert_eq!(unique_interface([3].into_iter()).unwrap(), 3);
    assert!(unique_interface(std::iter::empty::<u8>()).is_err());
    assert_eq!(unique_interface([4].into_iter()).unwrap(), 4);
}

#[test]
fn probe_never_constructs_a_write_and_unknown_operations_fail() {
    assert!(request(0, [255; 4]).unwrap().is_none());
    assert!(request(2, [0; 4]).is_err());
    assert!(request(u32::MAX, [1; 4]).is_err());
}
