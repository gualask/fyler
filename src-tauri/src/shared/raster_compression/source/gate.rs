//! The memory budget that images being decoded share.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

use super::limits::MAX_RASTER_DECODE_BYTES;

/// How many images are decoded at once, however small they are.
pub(crate) const MAX_CONCURRENT_DECODES: usize = 4;

/// The bytes a pixel counts for: an eight-bit image decodes to no more than these.
const BYTES_PER_PIXEL: u64 = 4;

static IMAGE_DECODE_GATE: DecodeGate = DecodeGate::new();

/// Waits for the turn to read a source image, before any of its bytes are read. Never call it while
/// holding an entry or a permit.
pub(crate) fn enter_image_decode() -> DecodeEntry<'static> {
    IMAGE_DECODE_GATE.enter()
}

/// Lets images be decoded together as long as they weigh no more than the largest one accepted.
///
/// A source enters, reads its size, and is admitted when it fits beside the images already there.
/// Only one source at a time is between the two steps, so at most one holds its encoded bytes
/// while it waits, and a large image is not overtaken by smaller ones.
struct DecodeGate {
    entrance: Mutex<()>,
    load: Mutex<DecodeLoad>,
    freed: Condvar,
}

struct DecodeLoad {
    images: usize,
    bytes: u64,
}

impl DecodeLoad {
    fn fits(&self, bytes: u64) -> bool {
        self.images == 0
            || (self.images < MAX_CONCURRENT_DECODES
                && self.bytes.saturating_add(bytes) <= MAX_RASTER_DECODE_BYTES)
    }
}

impl DecodeGate {
    const fn new() -> Self {
        Self {
            entrance: Mutex::new(()),
            load: Mutex::new(DecodeLoad {
                images: 0,
                bytes: 0,
            }),
            freed: Condvar::new(),
        }
    }

    fn enter(&self) -> DecodeEntry<'_> {
        DecodeEntry {
            gate: self,
            _turn: lock(&self.entrance),
        }
    }
}

/// The turn to read a source image: the next source waits until this one is admitted or dropped.
pub(crate) struct DecodeEntry<'gate> {
    gate: &'gate DecodeGate,
    _turn: MutexGuard<'gate, ()>,
}

impl<'gate> DecodeEntry<'gate> {
    /// Waits until an image of this size can be decoded.
    pub(crate) fn admit(self, width: u32, height: u32) -> DecodePermit<'gate> {
        self.admit_decoded(width, height, 0)
    }

    /// Waits until an image that decodes to more bytes than its size suggests can be decoded.
    pub(super) fn admit_decoded(
        self,
        width: u32,
        height: u32,
        decoded_bytes: u64,
    ) -> DecodePermit<'gate> {
        let bytes = (u64::from(width) * u64::from(height))
            .saturating_mul(BYTES_PER_PIXEL)
            .max(decoded_bytes);
        let mut load = self
            .gate
            .freed
            .wait_while(lock(&self.gate.load), |load| !load.fits(bytes))
            .unwrap_or_else(PoisonError::into_inner);
        load.images += 1;
        load.bytes += bytes;
        DecodePermit {
            gate: self.gate,
            bytes,
        }
    }
}

/// The share of the budget an image takes, given back when dropped.
pub(crate) struct DecodePermit<'gate> {
    gate: &'gate DecodeGate,
    bytes: u64,
}

impl Drop for DecodePermit<'_> {
    fn drop(&mut self) {
        let mut load = lock(&self.gate.load);
        load.images -= 1;
        load.bytes -= self.bytes;
        self.gate.freed.notify_one();
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::{DecodeGate, MAX_CONCURRENT_DECODES};

    const STILL_WAITING: Duration = Duration::from_millis(50);
    const ADMITTED: Duration = Duration::from_secs(10);

    /// Asserts that an image waits while `held` is there, and is admitted once `release` ran.
    fn assert_waits_for<T>(gate: &DecodeGate, size: (u32, u32), held: T, release: impl FnOnce(T)) {
        std::thread::scope(|scope| {
            let (admitted, admission) = mpsc::channel();
            scope.spawn(move || {
                let _permit = gate.enter().admit(size.0, size.1);
                let _ = admitted.send(());
            });

            let early = admission.recv_timeout(STILL_WAITING);
            release(held);
            assert!(
                early.is_err(),
                "admitted beside images it does not fit with"
            );
            assert!(admission.recv_timeout(ADMITTED).is_ok(), "never admitted");
        });
    }

    #[test]
    fn small_images_are_admitted_together_up_to_the_limit() {
        let gate = DecodeGate::new();
        let permits: Vec<_> = (0..MAX_CONCURRENT_DECODES)
            .map(|_| gate.enter().admit(100, 100))
            .collect();

        assert_waits_for(&gate, (100, 100), permits, |mut permits| {
            permits.pop();
        });
    }

    #[test]
    fn an_image_waits_until_it_fits_in_the_budget() {
        let gate = DecodeGate::new();
        let large = gate.enter().admit(8_000, 6_000);
        let _small = gate.enter().admit(4_000, 3_000);

        assert_waits_for(&gate, (4_000, 3_000), large, drop);
    }

    #[test]
    fn the_largest_image_is_decoded_alone() {
        let gate = DecodeGate::new();
        let largest = gate.enter().admit(8_192, 8_192);

        assert_waits_for(&gate, (1, 1), largest, drop);
    }

    #[test]
    fn an_image_over_the_budget_is_admitted_when_nothing_else_is_decoded() {
        let gate = DecodeGate::new();

        let permit = gate.enter().admit_decoded(8_192, 8_192, u64::MAX);

        assert_waits_for(&gate, (1, 1), permit, drop);
    }

    #[test]
    fn a_source_that_fails_before_admission_lets_the_next_one_in() {
        let gate = DecodeGate::new();

        assert_waits_for(&gate, (100, 100), gate.enter(), drop);
    }
}
