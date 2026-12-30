#![no_std]
#![forbid(unsafe_code)]

mod session;
pub use session::{Budget, Progress, Session};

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
    Cancelled,
    NotExclusive,
    Invalidated,
    Removed,
}

type Result<T> = core::result::Result<T, Error>;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Unknown,
    Shared,
    ExclusiveLighting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    pub slot: u8,
    pub resource: core::num::NonZeroU64,
    pub generation: core::num::NonZeroU64,
    pub scope: Scope,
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
        if self.controller[..4] != [0x1c, 0x1b, 0x01, 0x0b]
            || self.controller[28] != 4
            || usize::from(self.led_count) != LEDS
        {
            return Err(Error::WrongDevice);
        }
        Ok(())
    }
}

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

pub trait Endpoint {
    fn binding(&self) -> Binding;
    fn identify_ready(&mut self, budget: &Budget<'_>) -> Result<Identity>;
    fn stage(&mut self, packet: Packet, budget: &Budget<'_>) -> Result<u8>;
    fn commit_and_wait(&mut self, kind: Commit, budget: &Budget<'_>) -> Result<()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failure {
    pub reason: Error,
    pub completed: u8,
    pub uncertain: u8,
}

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
