//! Chance of the game: what is born, where a shot goes, how the smoke turns.

/// Different on each run, as a game has to be.
#[cfg(not(any(test, feature = "bench-seed")))]
pub fn dice() -> rand::rngs::ThreadRng {
    rand::thread_rng()
}

/// The same in each run of a test, whatever the others do, so that one that fails can be looked into. `WIEL_SEED`
/// tries another chance: `for k in $(seq 200); do WIEL_SEED=$k cargo test NAME; done`.
#[cfg(any(test, feature = "bench-seed"))]
pub fn dice() -> seeded::Dice {
    seeded::Dice
}

/// Something that the whole game shares, read and written as `name(|v| ..)`. Each test has its own, because another one
/// that runs at the same time would change it.
macro_rules! shared {
    ($(#[$note:meta])* $name:ident: $kind:ty = $first:expr) => {
        $(#[$note])*
        fn $name<R>(f: impl FnOnce(&$kind) -> R) -> R {
            #[cfg(not(test))]
            {
                static SHARED: $kind = $first;
                f(&SHARED)
            }
            #[cfg(test)]
            {
                thread_local!(static SHARED: $kind = const { $first });
                SHARED.with(f)
            }
        }
    };
}
pub(super) use shared;

/// Another chance for the thread that asks, for tests that play the same thing many times.
#[cfg(test)]
pub fn reseed(seed: u64) {
    seeded::reseed(seed);
}

#[cfg(any(test, feature = "bench-seed"))]
mod seeded {
    use std::cell::RefCell;

    use rand::rngs::StdRng;
    use rand::{Error, RngCore, SeedableRng};

    // Each test has its own thread.
    thread_local!(static CHANCE: RefCell<StdRng> = RefCell::new(StdRng::seed_from_u64(std::env::var("WIEL_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(0))));

    #[cfg(test)]
    pub fn reseed(seed: u64) {
        CHANCE.with_borrow_mut(|r| *r = StdRng::seed_from_u64(seed));
    }

    pub struct Dice;

    impl RngCore for Dice {
        fn next_u32(&mut self) -> u32 {
            CHANCE.with_borrow_mut(|r| r.next_u32())
        }

        fn next_u64(&mut self) -> u64 {
            CHANCE.with_borrow_mut(|r| r.next_u64())
        }

        fn fill_bytes(&mut self, to: &mut [u8]) {
            CHANCE.with_borrow_mut(|r| r.fill_bytes(to));
        }

        fn try_fill_bytes(&mut self, to: &mut [u8]) -> Result<(), Error> {
            self.fill_bytes(to);
            Ok(())
        }
    }
}
