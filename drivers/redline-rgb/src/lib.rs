//! Hardware-independent core for a dedicated, volatile RAM lighting endpoint.
//! No OS handles, raw bus addresses, arbitrary transfers, or firmware commands.
#![no_std]
#![forbid(unsafe_code)]

pub const SLOTS: usize = 4;
pub const LEDS: usize = 6;
pub const FRAME_BYTES: usize = 4 + SLOTS * LEDS * 3;
pub type Colors = [[[u8; 3]; LEDS]; SLOTS];

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Error {
    BadFrame,
    Unbound,
    Ambiguous,
    WrongDevice,
    Busy,
    Checksum,
    Timeout,
    Removed,
}

type Result<T> = core::result::Result<T, Error>;

/// Sole user request: version, nonempty DIMM mask, two reserved bytes,
/// then six RGB triples per slot. Never transmit another slot's colors.
pub fn encode(mask: u8, colors: &Colors) -> Result<[u8; FRAME_BYTES]> {
    if !(1..=15).contains(&mask) {
        return Err(Error::BadFrame);
    }
    let mut bytes = [0; FRAME_BYTES];
    bytes[..2].copy_from_slice(&[1, mask]);
    for (slot, dest) in bytes[4..]
        .as_chunks_mut::<{ LEDS * 3 }>()
        .0
        .iter_mut()
        .enumerate()
    {
        if mask & (1 << slot) != 0 {
            dest.copy_from_slice(colors[slot].as_flattened());
        }
    }
    Ok(bytes)
}

fn validate(bytes: &[u8]) -> Result<u8> {
    let [1, mask @ 1..=15, 0, 0, rgb @ ..] = bytes else {
        return Err(Error::BadFrame);
    };
    if bytes.len() != FRAME_BYTES {
        return Err(Error::BadFrame);
    }
    for (slot, data) in rgb.as_chunks::<{ LEDS * 3 }>().0.iter().enumerate() {
        if mask & (1 << slot) == 0 && data.iter().any(|&n| n != 0) {
            return Err(Error::BadFrame);
        }
    }
    Ok(*mask)
}

/// Trusted, driver-owned discovery result, never deserialized from an app.
/// The binding must come from an exclusive, device-specific OS resource.
/// An unverified or shared resource is not a binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    pub slot: u8,
    pub resource: core::num::NonZeroU64,
}

pub struct Identity {
    pub controller: [u8; 32],
    pub checksum: u8,
    pub led_count: u8,
}

impl Identity {
    fn verify(&self) -> Result<()> {
        if crc8(&self.controller) != self.checksum {
            return Err(Error::Checksum);
        }
        // Exact normal-mode controller used by the six-LED Vengeance RS.
        if self.controller[..4] != [0x1c, 0x1b, 0x01, 0x0b]
            || self.controller[28] != 4
            || usize::from(self.led_count) != LEDS
        {
            return Err(Error::WrongDevice);
        }
        Ok(())
    }
}

/// Only fixed, volatile lighting packets are representable. The device
/// checksum must match before the corresponding commit is issued.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Packet {
    Static([u8; 20]),
    Pixels([u8; 24]),
}

impl Packet {
    pub fn checksum(&self) -> u8 {
        match self {
            Self::Static(b) => crc8(b),
            Self::Pixels(b) => crc8(b),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Commit {
    Static,
    Pixels,
}

/// Internal adapter for an already authorized, model-verified endpoint.
/// Only simulation implements this trait until a scoped OS transport exists.
/// A real adapter must enforce finite timeouts, cancellation, exclusive
/// ownership and stable identity throughout the request, including commit.
pub trait Endpoint {
    fn binding(&self) -> Binding;
    fn identify_ready(&mut self) -> Result<Identity>;
    fn stage(&mut self, packet: Packet) -> Result<u8>;
    fn commit_and_wait(&mut self, kind: Commit) -> Result<()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failure {
    pub reason: Error,
    /// Fully acknowledged DIMMs only. A failing DIMM may be partially changed.
    pub completed: u8,
}

type Layout = [Option<Binding>; SLOTS];

fn unchanged(device: &impl Endpoint, expected: Option<Binding>) -> Result<()> {
    if Some(device.binding()) != expected {
        return Err(Error::Ambiguous);
    }
    Ok(())
}

fn preflight<E: Endpoint>(mask: u8, endpoints: &mut [Option<E>; SLOTS]) -> Result<Layout> {
    let layout = endpoints
        .each_ref()
        .map(|entry| entry.as_ref().map(Endpoint::binding));
    // Detect aliasing even if one of the slots is outside the request.
    // Read metadata only on unselected slots. Never scan a hardware bus.
    for (index, candidate) in layout.iter().enumerate() {
        if let Some(binding) = candidate {
            if usize::from(binding.slot) != index
                || layout[..index]
                    .iter()
                    .flatten()
                    .any(|other| other.resource == binding.resource)
            {
                return Err(Error::Ambiguous);
            }
        } else if mask & (1 << index) != 0 {
            return Err(Error::Unbound);
        }
    }
    for (slot, device) in endpoints.iter_mut().enumerate() {
        if mask & (1 << slot) != 0 {
            let device = device.as_mut().ok_or(Error::Unbound)?;
            unchanged(device, layout[slot])?;
            device.identify_ready()?.verify()?;
            unchanged(device, layout[slot])?;
        }
    }
    Ok(layout)
}

/// Serialized by the caller. No implicit retries or cross-device fallback.
pub fn apply<E: Endpoint>(
    request: &[u8],
    endpoints: &mut [Option<E>; SLOTS],
) -> core::result::Result<u8, Failure> {
    let mut completed = 0;
    let result = (|| {
        let mask = validate(request)?;
        let layout = preflight(mask, endpoints)?;
        for (slot, (device, rgb)) in endpoints
            .iter_mut()
            .zip(request[4..].as_chunks::<{ LEDS * 3 }>().0.iter())
            .enumerate()
        {
            if mask & (1 << slot) == 0 {
                continue;
            }
            let device = device.as_mut().ok_or(Error::Unbound)?;
            for packet in packets(rgb) {
                unchanged(device, layout[slot])?;
                device.identify_ready()?.verify()?;
                unchanged(device, layout[slot])?;
                if device.stage(packet)? != packet.checksum() {
                    return Err(Error::Checksum);
                }
                let kind = match packet {
                    Packet::Static(_) => Commit::Static,
                    Packet::Pixels(_) => Commit::Pixels,
                };
                unchanged(device, layout[slot])?;
                device.commit_and_wait(kind)?;
                unchanged(device, layout[slot])?;
            }
            device.identify_ready()?.verify()?;
            unchanged(device, layout[slot])?;
            completed |= 1 << slot;
        }
        Ok(completed)
    })();
    result.map_err(|reason| Failure { reason, completed })
}

// Binho AN0016 §5.4 static effect and RGB + full opacity, in DIMM order.
fn packets(rgb: &[u8; LEDS * 3]) -> [Packet; 2] {
    let mut effect = [0u8; 20];
    effect[0] = 0x10;
    effect[2] = 1;
    for chunk in effect[4..12].as_chunks_mut::<4>().0.iter_mut() {
        chunk[..3].copy_from_slice(&rgb[..3]);
        chunk[3] = 0xff;
    }
    let mut pixels = [0xff; 24];
    for (pixel, color) in pixels
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(rgb.as_chunks::<3>().0)
    {
        pixel[..3].copy_from_slice(color);
    }
    [Packet::Static(effect), Packet::Pixels(pixels)]
}

fn crc8(bytes: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &byte in bytes {
        crc ^= byte;
        for _ in 0..8 {
            crc = (crc << 1) ^ if crc & 0x80 != 0 { 7 } else { 0 };
        }
    }
    crc
}

#[cfg(test)]
mod tests;
