use super::{
    packets, validate, Binding, Commit, Endpoint, Error, Failure, Packet, Result, Scope,
    FRAME_BYTES, LEDS, SLOTS,
};
use core::num::NonZeroU32;

pub trait Progress {
    fn elapsed_ms(&self) -> u64;
    fn cancelled(&self) -> bool;
}

pub struct Budget<'a> {
    progress: &'a dyn Progress,
    limit_ms: NonZeroU32,
}

impl<'a> Budget<'a> {
    pub fn new(progress: &'a dyn Progress, limit_ms: NonZeroU32) -> Self {
        Self { progress, limit_ms }
    }

    pub fn remaining_ms(&self) -> Result<NonZeroU32> {
        if self.progress.cancelled() {
            return Err(Error::Cancelled);
        }
        let remaining = u64::from(self.limit_ms.get()).saturating_sub(self.progress.elapsed_ms());
        NonZeroU32::new(remaining as u32).ok_or(Error::Timeout)
    }
}

type Layout = [Option<Binding>; SLOTS];

pub struct Session<'a, E> {
    endpoints: &'a mut [Option<E>; SLOTS],
    layout: Layout,
    invalidated: bool,
}

impl<'a, E: Endpoint> Session<'a, E> {
    pub fn open(endpoints: &'a mut [Option<E>; SLOTS]) -> Result<Self> {
        let layout = endpoints
            .each_ref()
            .map(|entry| entry.as_ref().map(Endpoint::binding));
        if layout.iter().all(Option::is_none) {
            return Err(Error::Unbound);
        }
        for (index, candidate) in layout.iter().enumerate() {
            let Some(binding) = candidate else { continue };
            if binding.scope != Scope::ExclusiveLighting {
                return Err(Error::NotExclusive);
            }
            if usize::from(binding.slot) != index
                || layout[..index]
                    .iter()
                    .flatten()
                    .any(|other| other.resource == binding.resource)
            {
                return Err(Error::Ambiguous);
            }
        }
        Ok(Self {
            endpoints,
            layout,
            invalidated: false,
        })
    }

    fn check(&self, budget: &Budget<'_>) -> Result<()> {
        budget.remaining_ms()?;
        for (device, expected) in self.endpoints.iter().zip(self.layout.iter()) {
            if device.as_ref().map(Endpoint::binding) != *expected {
                return Err(Error::Ambiguous);
            }
        }
        Ok(())
    }

    fn transfer<T>(
        &mut self,
        slot: usize,
        budget: &Budget<'_>,
        operation: impl FnOnce(&mut E, &Budget<'_>) -> Result<T>,
    ) -> Result<T> {
        self.check(budget)?;
        let device = self.endpoints[slot].as_mut().ok_or(Error::Unbound)?;
        let value = operation(device, budget)?;
        self.check(budget)?;
        Ok(value)
    }

    fn identify(&mut self, slot: usize, budget: &Budget<'_>) -> Result<()> {
        self.transfer(slot, budget, E::identify_ready)?.verify()
    }

    pub fn apply(
        &mut self,
        request: &[u8],
        budget: &Budget<'_>,
    ) -> core::result::Result<u8, Failure> {
        let rejected = |reason| Failure {
            reason,
            completed: 0,
            uncertain: 0,
        };
        if self.invalidated {
            return Err(rejected(Error::Invalidated));
        }
        let frame: [u8; FRAME_BYTES] = request.try_into().map_err(|_| rejected(Error::BadFrame))?;
        let mask = validate(&frame).map_err(rejected)?;
        for (slot, expected) in self.layout.iter().enumerate() {
            if mask & (1 << slot) != 0 && expected.is_none() {
                return Err(rejected(Error::Unbound));
            }
        }
        budget.remaining_ms().map_err(rejected)?;
        let mut completed = 0;
        let mut uncertain = 0;
        self.invalidated = true;
        let result = (|| {
            for slot in 0..SLOTS {
                if mask & (1 << slot) != 0 {
                    self.identify(slot, budget)?;
                }
            }
            for (slot, rgb) in frame[4..].as_chunks::<{ LEDS * 3 }>().0.iter().enumerate() {
                let bit = 1 << slot;
                if mask & bit == 0 {
                    continue;
                }
                for packet in packets(rgb) {
                    self.identify(slot, budget)?;
                    let checksum = self.transfer(slot, budget, |device, budget| {
                        uncertain = bit;
                        device.stage(packet, budget)
                    })?;
                    if checksum != packet.checksum() {
                        return Err(Error::Checksum);
                    }
                    let kind = match packet {
                        Packet::Static(_) => Commit::Static,
                        Packet::Pixels(_) => Commit::Pixels,
                    };
                    self.transfer(slot, budget, |device, budget| {
                        device.commit_and_wait(kind, budget)
                    })?;
                }
                self.identify(slot, budget)?;
                completed |= bit;
                uncertain = 0;
            }
            Ok(completed)
        })();
        self.invalidated = result.is_err();
        result.map_err(|reason| Failure {
            reason,
            completed,
            uncertain,
        })
    }
}
