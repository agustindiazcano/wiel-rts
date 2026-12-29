//! The living picture behind the main menu, in the manner of the old shooters: one of the maps, at
//! its hour, with the squad waiting and a camera that drifts slowly through a few shots and fades
//! through black between them. Nothing here moves the battle: the menu keeps it paused.
use glam::{Quat, Vec2, Vec3};
use wiel_engine::types::TimeOfDay;

use crate::game::ids::MapId;

/// A slow move of the camera around the squad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    /// Where the eye starts, around the leader: (turn from where the squad looks, height, distance).
    pub from: (f32, f32, f32),
    /// Where it ends, after `seconds`.
    pub to: (f32, f32, f32),
    /// What it looks at, from the leader: (height, to the left of the picture, ahead of the squad).
    pub look: (f32, f32, f32),
    pub seconds: f32,
}

/// A map, its light and the shots taken there.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    pub map: MapId,
    pub time: TimeOfDay,
    /// Small line in a corner: where and when.
    pub caption: &'static str,
    pub shots: &'static [Shot],
}

const fn shot(from: (f32, f32, f32), to: (f32, f32, f32), look: (f32, f32, f32), seconds: f32) -> Shot {
    Shot { from, to, look, seconds }
}

/// Every picture, in the order they take turns. The first one opens the game when it is measured.
pub const SCENES: &[Scene] = &[
    Scene {
        map: MapId::WallStreet,
        time: TimeOfDay::Sunset,
        caption: "WALL STREET - SUNSET",
        shots: &[
            // The squad from the front, the camera sliding slowly across them
            shot((0.12, 1.45, 6.6), (0.52, 1.60, 7.0), (1.50, 2.3, 0.0), 26.0),
            // Low, close to the leader, rising
            shot((-0.55, 0.85, 4.4), (-0.30, 1.25, 4.9), (1.60, 1.6, 0.0), 22.0),
            // From behind, over their shoulders, to the street they guard
            shot((2.75, 2.10, 6.2), (3.05, 2.45, 7.4), (1.40, 1.2, 9.0), 24.0),
        ],
    },
    Scene {
        map: MapId::EarthOutpost,
        time: TimeOfDay::Sunset,
        caption: "EARTH OUTPOST - SUNSET",
        shots: &[
            shot((0.20, 1.50, 7.0), (0.55, 1.70, 7.6), (1.50, 2.4, 0.0), 26.0),
            shot((2.80, 2.40, 7.0), (3.20, 2.80, 8.2), (1.30, 1.0, 12.0), 24.0),
        ],
    },
    Scene {
        map: MapId::Jungle,
        time: TimeOfDay::Day,
        caption: "JUNGLE - MORNING",
        shots: &[
            shot((0.15, 1.35, 6.2), (0.50, 1.55, 6.8), (1.50, 2.2, 0.0), 26.0),
            shot((-0.60, 0.80, 4.2), (-0.35, 1.15, 4.8), (1.60, 1.5, 0.0), 22.0),
        ],
    },
    Scene {
        map: MapId::Antarctica,
        time: TimeOfDay::Day,
        caption: "ANTARCTICA - NOON",
        shots: &[
            shot((0.20, 1.55, 7.2), (0.60, 1.75, 7.8), (1.50, 2.4, 0.0), 26.0),
            shot((2.85, 2.30, 6.8), (3.15, 2.70, 8.0), (1.30, 1.0, 12.0), 24.0),
        ],
    },
    Scene {
        map: MapId::Desert,
        time: TimeOfDay::Sunset,
        caption: "RED MESA - DUSK",
        shots: &[
            shot((0.18, 1.45, 6.8), (0.55, 1.65, 7.4), (1.50, 2.3, 0.0), 26.0),
            shot((2.80, 2.20, 6.6), (3.10, 2.60, 7.8), (1.30, 1.0, 12.0), 24.0),
        ],
    },
];

/// Seconds of black when the picture opens, and around each cut.
const OPENING: f32 = 2.2;
const FADE_IN: f32 = 1.3;
const FADE_OUT: f32 = 1.0;

fn ease(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn mix((a, b, c): (f32, f32, f32), (x, y, z): (f32, f32, f32), k: f32) -> (f32, f32, f32) {
    (a + (x - a) * k, b + (y - b) * k, c + (z - c) * k)
}

/// Which picture is on, which shot and how far into it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Backdrop {
    pub scene: usize,
    pub shot: usize,
    /// Seconds into the shot.
    pub at: f32,
    /// Seconds since the picture opened.
    pub time: f32,
    /// The pointer, smoothed, from -0.5 to 0.5 on each axis: the camera leans a little after it.
    pub lean: Vec2,
}

impl Backdrop {
    pub fn new(scene: usize) -> Self {
        Self { scene: scene % SCENES.len(), ..Self::default() }
    }

    /// The picture of a new launch: any of them, or always the first when a script measures it.
    pub fn first() -> Self {
        if cfg!(test) || std::env::args().any(|a| a == "--script" || a == "--headless") {
            return Self::new(0);
        }
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos() as usize ^ d.as_secs() as usize);
        Self::new(seed)
    }

    /// The one after this, for the next time the main menu opens.
    pub fn next(self) -> Self {
        Self::new(self.scene + 1)
    }

    pub fn scene(&self) -> &'static Scene {
        &SCENES[self.scene % SCENES.len()]
    }

    fn current(&self) -> &'static Shot {
        let shots = self.scene().shots;
        &shots[self.shot % shots.len()]
    }

    /// Time goes on; `pointer` is the mouse over the screen, from 0 to 1.
    pub fn step(&mut self, dt: f32, pointer: Vec2) {
        let dt = dt.clamp(0.0, 0.1);
        self.time += dt;
        self.at += dt;
        let long = self.current().seconds;
        if self.at >= long {
            self.at -= long;
            self.shot = (self.shot + 1) % self.scene().shots.len();
        }
        let toward = (pointer - Vec2::splat(0.5)).clamp(Vec2::splat(-0.5), Vec2::splat(0.5));
        self.lean += (toward - self.lean) * (1.0 - (-dt * 1.4).exp());
    }

    /// How black the picture is: at the opening and around each cut, never over the menu itself.
    pub fn fade(&self) -> f32 {
        let s = self.current();
        let opening = 1.0 - self.time / OPENING;
        let cut_in = 1.0 - self.at / FADE_IN;
        let cut_out = (self.at - (s.seconds - FADE_OUT)) / FADE_OUT;
        ease(opening.max(cut_in).max(cut_out))
    }

    /// Eye and target of the camera, around the leader at `focus`, whose squad looks along `yaw`.
    pub fn pose(&self, focus: Vec3, yaw: f32) -> (Vec3, Vec3) {
        let s = self.current();
        let (turn, up, back) = mix(s.from, s.to, ease(self.at / s.seconds));
        let mut eye = focus + Quat::from_rotation_y(yaw + turn) * Vec3::new(0.0, up, back);
        let ahead = Quat::from_rotation_y(yaw) * Vec3::Z;
        let side = (focus - eye).cross(Vec3::Y).normalize_or(Vec3::X);
        let (high, left, far) = s.look;
        let mut target = focus + Vec3::Y * high - side * left + ahead * far;

        // A held camera: it breathes, a few centimetres and never in step
        let t = self.time;
        eye += Vec3::new(
            0.045 * (t * 0.41).sin() + 0.018 * (t * 1.13 + 0.7).sin(),
            0.030 * (t * 0.57 + 1.9).sin() + 0.010 * (t * 1.37).sin(),
            0.035 * (t * 0.33 + 0.4).sin(),
        );
        target += Vec3::new(0.060 * (t * 0.23 + 2.1).sin(), 0.040 * (t * 0.31).sin(), 0.060 * (t * 0.27 + 0.9).sin());

        // And leans after the pointer, the eye more than the target, so that the depth shows
        eye += side * (self.lean.x * 0.40) - Vec3::Y * (self.lean.y * 0.22);
        target += side * (self.lean.x * 0.12) - Vec3::Y * (self.lean.y * 0.06);
        (eye, target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_has_shots_long_enough_for_its_fades() {
        for scene in SCENES {
            assert!(!scene.shots.is_empty(), "{}", scene.caption);
            for s in scene.shots {
                assert!(s.seconds > OPENING + FADE_IN + FADE_OUT, "{}", scene.caption);
                assert!(s.from.2 > 2.0 && s.to.2 > 2.0, "{}: the eye is inside the squad", scene.caption);
            }
        }
    }

    #[test]
    fn it_opens_from_black_and_cuts_through_black() {
        let mut b = Backdrop::new(0);
        assert!(b.fade() > 0.99);
        for _ in 0..200 {
            b.step(0.05, Vec2::splat(0.5));
        }
        assert!(b.fade() < 0.01 && b.shot == 0);
        let long = SCENES[0].shots[0].seconds;
        while b.shot == 0 {
            b.step(0.05, Vec2::splat(0.5));
            if b.shot == 0 && b.at > long - 0.06 {
                assert!(b.fade() > 0.95, "the cut is not hidden");
            }
        }
        assert!(b.fade() > 0.9 && b.shot == 1);
    }

    #[test]
    fn the_camera_drifts_slowly_and_the_scenes_take_turns() {
        let mut b = Backdrop::new(0);
        let (focus, yaw) = (Vec3::new(10.0, 0.0, -4.0), 0.7);
        let mut last = b.pose(focus, yaw).0;
        for _ in 0..400 {
            b.step(1.0 / 60.0, Vec2::new(0.9, 0.2));
            let (eye, target) = b.pose(focus, yaw);
            // Never faster than a slow walk, nor through the leader
            assert!((eye - last).length() * 60.0 < 1.2);
            assert!((eye - focus).length() > 2.0 && (target - eye).length() > 1.0);
            last = eye;
        }
        let order: Vec<usize> = std::iter::successors(Some(Backdrop::new(0)), |b| Some(b.next())).take(SCENES.len() + 1).map(|b| b.scene).collect();
        assert_eq!(order.first(), order.last());
    }
}
