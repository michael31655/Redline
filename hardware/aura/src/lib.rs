#[path = "../../backend.rs"]
mod backend;
#[path = "../../inventory.rs"]
mod inventory;
export_role!(b"aura____");
#[path = "identity.rs"]
mod aura_identity;
mod editor;
mod protocol;

use protocol::{Result, Profile};

fn dispatch(operation: u32, input: &[u8], output: &mut [u8]) -> Result<usize> {
    match (operation, input, output) {
        (33, [], out) => Ok(inventory::encode(&[aura_identity::INVENTORY], out)?),
        (0, [], [headers, r0, r1, r2]) => {
            let topology = protocol::aura_topology(&protocol::identify()?.0)?;
            *headers = topology.headers;
            [*r0, *r1, *r2] = topology.connected.map(u8::from);
            Ok(4)
        }
        (1, [present, h0, h1, h2, bytes @ ..], []) if bytes.len() == 21 && [*h0, *h1, *h2].into_iter().all(|count| count <= 120) => {
            let colors: Profile = std::array::from_fn(|index| {
                let offset = index * 3;
                (editor::supports(index) && present & (1 << index) != 0).then(|| [bytes[offset], bytes[offset + 1], bytes[offset + 2]])
            });
            if colors.iter().any(Option::is_some) {
                protocol::apply_aura(&protocol::identify()?.0, colors, [*h0, *h1, *h2])?;
            }
            Ok(0)
        }
        (2, [], data) if data.len() == 10 => {
            data.copy_from_slice(&protocol::firmware_snapshot()?);
            Ok(10)
        }
        (3, bytes, []) if bytes.len() == 13 => {
            let snapshot = bytes[..10].try_into()?;
            let color = bytes[10..].try_into()?;
            protocol::save_firmware(snapshot, color)?;
            Ok(0)
        }
        (4, [], data) if data.len() == 11 => {
            data.copy_from_slice(&protocol::shutdown_snapshot()?);
            Ok(11)
        }
        (5, bytes, []) if bytes.len() == 18 && (1..=3).contains(&bytes[11]) => {
            let token = bytes[..11].try_into()?;
            let colors = std::array::from_fn(|index| {
                let offset = 12 + index * 3;
                (bytes[11] & (1 << index) != 0)
                    .then(|| [bytes[offset], bytes[offset + 1], bytes[offset + 2]])
            });
            protocol::save_shutdown(token, colors)?;
            Ok(0)
        }
        (6, [], []) => {
            protocol::configure_dark_boot(None)?;
            Ok(0)
        }
        (6, identity, []) if identity.len() == 8 => {
            protocol::configure_dark_boot(Some(u64::from_le_bytes(identity.try_into()?)))?;
            Ok(0)
        }
        (7, [], data) if data.len() == 8 => {
            data.copy_from_slice(&protocol::identify()?.1.to_le_bytes());
            Ok(8)
        }
        (8, [], data) => editor::describe(data),
        (op @ (10 | 11), request, []) if request.len() == 14 => {
            let expected = u64::from_le_bytes(request[..8].try_into()?);
            let colors = [request[8..11].try_into()?, request[11..].try_into()?];
            protocol::static_boot(expected, colors, op == 11)?;
            Ok(0)
        }
        (9, [], data) if data.len() == 4 => {
            let topology = protocol::aura_topology(&protocol::identify()?.0)?;
            data.copy_from_slice(&editor::status(&topology));
            Ok(4)
        }
        _ => Err("Unsupported Aura command or invalid request length.".into()),
    }
}

export_backend!(dispatch);
