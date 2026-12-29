//! Somebody alive as a ragdoll for a moment: a blast or a heavy blow throws them, they fly, land, lie there and get up
//! from the pose in which they lie. Hostiles, the squad and the player use the same one.
//!
//! Whoever owns it asks for a fall with [`Tumble::fall`] at any moment, and calls [`Tumble::follow`] once per frame,
//! where the bodies of the dead are followed too (`go_limp`). While [`Tumble::active`], the pool draws the body: its
//! owner does not draw it nor decides anything, and stands where [`Lies`] says. Whoever dies there keeps the body:
//! [`Tumble::die`].

use glam::Vec3;

use super::ballistics::{enter_capsule, Zone};
use super::limp::{Frames, Limp};
use super::ragdoll::{Form, Id};

/// Seconds on the ground at least, and what getting up takes.
const LEAST: f32 = 1.4;
pub const RISE: f32 = 0.85;
/// Past this they get up even if something still moves them, as long as they do not fly.
const MOST: f32 = 4.0;
/// Slower than this, in m/s, they have landed.
const LANDED: f32 = 0.9;

#[derive(Copy, Clone, Debug, Default)]
enum State {
    #[default]
    Up,
    /// It falls as soon as somebody follows it.
    Asked { push: Vec3 },
    Down { id: Id, time: f32 },
    Rising { id: Id, time: f32 },
}

/// Where somebody lies.
#[derive(Copy, Clone, Debug, Default)]
pub struct Lies {
    pub hips: Vec3,
    /// Height of its lowest point: that of the feet of whoever stood there.
    pub low: f32,
    /// Where it faces when it gets up.
    pub yaw: f32,
}

/// What happened to somebody in this frame.
#[derive(Copy, Clone, Debug)]
pub enum Now {
    /// Nothing: on its feet.
    Up,
    /// It was going to fall and there is no place for its body: it falls as it did before.
    NoRoom,
    /// In the air or on the ground. Its owner goes with its hips.
    Down(Lies),
    /// It begins to get up in this frame: its owner stands here from now on, out of anything solid.
    GetsUp(Lies),
    /// Getting up, from 0 to 1, which is what `form` gets.
    #[allow(dead_code)]
    Rising(f32),
    /// On its feet from now on: its owner draws it again.
    Done,
}

/// Points of the body, to shoot at it: head, neck, hips, right and left knee and foot.
type Points = [Vec3; 7];

#[derive(Copy, Clone, Debug, Default)]
pub struct Tumble {
    state: State,
    stay: f32,
    points: Points,
    size: f32,
}

impl Tumble {
    /// It falls with `push` as speed, in m/s, and lies for `stay` seconds at least (infinite: until [`Tumble::rise`]).
    /// Whoever is already down stays as it is: blasts and bullets move it by themselves (`Limp::blast`, `Limp::hit`).
    pub fn fall(&mut self, push: Vec3, stay: f32) {
        if !self.active() {
            (self.state, self.stay) = (State::Asked { push }, stay.max(LEAST));
        }
    }

    /// Whoever stayed down for good gets up as soon as it is still.
    #[allow(dead_code)]
    pub fn rise(&mut self) {
        self.stay = LEAST;
    }

    /// On the ground, in the air or getting up: it does not walk, attack nor shoot, and the pool draws it.
    pub fn active(&self) -> bool {
        matches!(self.state, State::Down { .. } | State::Rising { .. })
    }

    /// Asked to fall, in this frame.
    pub fn asked(&self) -> bool {
        matches!(self.state, State::Asked { .. })
    }

    /// Getting up.
    pub fn rising(&self) -> bool {
        matches!(self.state, State::Rising { .. })
    }

    /// Its body in the pool.
    pub fn id(&self) -> Option<Id> {
        match self.state {
            State::Down { id, .. } | State::Rising { id, .. } => Some(id),
            _ => None,
        }
    }

    /// Lets go of the body, which leaves the pool.
    pub fn end(&mut self) {
        self.state = State::Up;
    }

    /// Whoever died keeps the body, that falls again if it was getting up. It goes to the `limp` of its owner.
    pub fn die(&mut self, limp: &mut Limp) -> Option<Id> {
        let id = self.id();
        self.end();
        limp.pool.drop_again(limp.pool.slot(id?)?);
        id
    }

    /// Once per frame. `form` gives the bones of its owner where it stands now: with `None`, those with which it begins
    /// to fall; with `Some(k)`, getting up, from crouched (0) to on its feet (1).
    pub fn follow(&mut self, limp: &mut Limp, form: impl FnOnce(&Frames, Option<f32>) -> Form) -> Now {
        let dt = limp.dt;
        match self.state {
            State::Up => Now::Up,
            State::Asked { push } => {
                self.state = State::Up;
                let Some(id) = limp.throw(|frames| form(frames, None), push) else { return Now::NoRoom };
                self.state = State::Down { id, time: 0.0 };
                self.look(limp, id)
            }
            State::Down { id, time } => {
                let Some(i) = limp.pool.slot(id) else { return self.lost() };
                limp.pool.keep_alive(i);
                let (time, speed) = (time + dt, limp.pool.speed(i));
                self.state = State::Down { id, time };
                if time >= self.stay && (speed < LANDED || time > MOST && speed < 4.0 * LANDED) {
                    self.state = State::Rising { id, time: 0.0 };
                    let Now::Down(lies) = self.look(limp, id) else { return self.lost() };
                    return Now::GetsUp(lies);
                }
                self.look(limp, id)
            }
            State::Rising { id, time } => {
                let Some(i) = limp.pool.slot(id) else { return self.lost() };
                if time > 0.0 && limp.pool.is_moving(i) {
                    // Something threw it down again.
                    self.state = State::Down { id, time: 0.0 };
                    limp.pool.keep_alive(i);
                    return self.look(limp, id);
                }
                let time = time + dt.max(1e-4);
                if time >= RISE {
                    return self.lost();
                }
                self.state = State::Rising { id, time };
                limp.pool.keep_alive(i);
                let k = time / RISE;
                let to = form(&limp.frames, Some(k));
                limp.pool.raise(i, &to, smooth(k * 1.15));
                self.look(limp, id);
                Now::Rising(k)
            }
        }
    }

    fn lost(&mut self) -> Now {
        self.end();
        Now::Done
    }

    fn look(&mut self, limp: &Limp, id: Id) -> Now {
        let Some(i) = limp.pool.slot(id) else { return self.lost() };
        (self.points, self.size) = limp.pool.outline(i);
        Now::Down(limp.pool.lies_facing(i))
    }

    /// Where a ray meets its body while it is `active`: the zone and the distance.
    pub fn trace(&self, origin: Vec3, dir: Vec3) -> Option<(Zone, f32)> {
        let [head, neck, hips, rk, lk, rf, lf] = self.points;
        let parts = [
            (Zone::Head, head, head, 0.17), (Zone::Torso, neck, hips, 0.22),
            (Zone::Legs, hips, rk, 0.12), (Zone::Legs, hips, lk, 0.12), (Zone::Legs, rk, rf, 0.10), (Zone::Legs, lk, lf, 0.10),
        ];
        let hits = parts.into_iter().filter_map(|(zone, a, b, r)| enter_capsule(origin, dir, a, b, r * self.size).map(|t| (zone, t)));
        hits.min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Where to aim to hit a zone of its body while it is `active`.
    pub fn aim(&self, zone: Zone) -> Vec3 {
        let [head, neck, hips, rk, lk, ..] = self.points;
        match zone {
            Zone::Head => head,
            Zone::Torso => (neck + hips) * 0.5,
            Zone::Legs => (rk + lk) * 0.5,
        }
    }
}

fn smooth(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

#[cfg(test)]
mod tests;
