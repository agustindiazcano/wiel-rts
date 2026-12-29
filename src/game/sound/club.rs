//! The music of bars and discos: a sequencer that plays its instruments a little ahead of time, so
//! that the frame rate does not move the beat. It keeps the time of the lights and the dancers.
use super::*;
use crate::game::models::rooms::Venue;

/// Seconds between asking for a note and hearing it, at most.
const AHEAD: f32 = 0.12;

#[derive(Default)]
pub(super) struct Player {
    /// Next sixteenth to play.
    next: Option<i64>,
    /// 1 inside: the score and the street give way.
    pub(super) within: f32,
}

/// What sounds on sixteenth `k`: instrument, volume and pitch.
fn notes(v: Venue, k: i64) -> [Option<(Sfx, f32, f32)>; 5] {
    let (step, bar) = (k.rem_euclid(16), k.div_euclid(16).rem_euclid(4) as usize);
    // Four chords, as steps of a scale over the first
    let root = match v {
        Venue::Bar => [1.0f32, 1.3348, 0.8909, 1.1892],
        Venue::Disco => [1.0, 0.7937, 1.1892, 0.8909],
        Venue::Club => [1.0, 1.0, 0.7937, 0.8909],
    }[bar];
    let on = |steps: &[i64], sfx: Sfx, gain: f32, pitch: f32| steps.contains(&step).then_some((sfx, gain, pitch));
    match v {
        Venue::Bar => [on(&[0, 10], Sfx::Kick, 0.30, 0.9), on(&[4, 7, 12, 15], Sfx::Hat, 0.22, 0.8), None, on(&[0, 3, 8, 11], Sfx::Bass, 0.42, root), on(&[4, 14], Sfx::Stab, 0.24, root)],
        Venue::Disco => [on(&[0, 4, 8, 12], Sfx::Kick, 0.80, 1.0), on(&[2, 6, 10, 14], Sfx::Hat, 0.34, 1.0), on(&[4, 12], Sfx::Clap, 0.42, 1.0), on(&[2, 3, 6, 7, 10, 11, 14], Sfx::Bass, 0.50, root), on(&[0, 3, 6, 11], Sfx::Stab, 0.30, root * 2.0)],
        Venue::Club => [on(&[0, 4, 8, 12], Sfx::Kick, 0.80, 0.94), on(&[1, 5, 9, 13], Sfx::Hat, 0.20, 1.2), on(&[3, 6, 11, 14], Sfx::Clap, 0.40, 0.92), on(&[0, 3, 6, 8, 11, 14], Sfx::Bass, 0.55, root * 0.8909), on(&[2, 10], Sfx::Stab, 0.24, root * 1.7818)],
    }
}

impl Soundscape {
    /// `from`: the music at hand, where it comes from, whether the player is in the same room, and
    /// whether the door is open.
    pub(super) fn club(&mut self, from: Option<(Venue, Vec3, bool, bool)>, clock: f32, level: f32, dt: f32) {
        let within = from.is_some_and(|f| f.2) && level > 0.0;
        self.club.within += (within as u32 as f32 - self.club.within) * (3.0 * dt).min(1.0);
        let Some((v, at, _, open)) = from.filter(|_| level > 0.0) else {
            self.club.next = None;
            return;
        };
        let rate = v.tempo() * 4.0;
        let now = clock * rate;
        let first = now.ceil() as i64;
        // After a pause or a jump of the clock it goes on from here
        let mut k = self.club.next.filter(|&n| n >= first && n <= first + 4).unwrap_or(first);
        let offset = at - self.listener;
        let near = if within { 0.75 } else { 1.0 / (1.0 + offset.length_squared() / 60.0) };
        let cutoff = if within { RATE * 0.5 } else if open { 1500.0 } else { 260.0 };
        while (k as f32 - now) / rate < AHEAD {
            for (sfx, gain, pitch) in notes(v, k).into_iter().flatten() {
                let gain = gain * near * level;
                if gain > INAUDIBLE {
                    self.audio.play(Play { sound: sfx as usize, bus: SHOTS, gain: pan(offset, self.right).map(|g| g * gain), pitch, cutoff, delay: ((k as f32 - now) / rate).max(0.0) });
                }
            }
            k += 1;
        }
        self.club.next = Some(k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_place_has_a_beat_that_repeats() {
        for v in Venue::ALL {
            let on_beat = (0..64).filter(|k| notes(v, *k).iter().flatten().count() > 0).count();
            assert!(on_beat > 20, "{v:?}: {on_beat}");
            assert!((0..64).all(|k| notes(v, k) == notes(v, k + 64)));
            assert!((0..64).all(|k| notes(v, k).iter().flatten().all(|n| (0.4..4.0).contains(&n.2) && n.1 < 1.0)));
        }
    }
}
