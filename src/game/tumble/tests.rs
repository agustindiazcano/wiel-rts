use super::*;
use crate::game::ids::MapId;
use crate::game::models::terrain_height;
use crate::game::soldier::{dummy, Outfit, FRAME};
use crate::game::world::World;

const DT: f32 = 1.0 / 60.0;

struct Someone {
    at: Vec3,
    yaw: f32,
    tumble: Tumble,
}

impl Someone {
    fn new(x: f32, z: f32) -> Self {
        Self { at: Vec3::new(x, terrain_height(x, z), z), yaw: 0.0, tumble: Tumble::default() }
    }

    fn form(&self) -> Form {
        Form::soldier(dummy(self.at, self.yaw, &FRAME), Outfit::Marine, [1.0; 4])
    }

    fn follow(&mut self, limp: &mut Limp) -> Now {
        let form = self.form();
        let now = self.tumble.follow(limp, |_, _| form);
        if let Now::GetsUp(l) = now {
            (self.at, self.yaw) = (Vec3::new(l.hips.x, terrain_height(l.hips.x, l.hips.z), l.hips.z), l.yaw);
        }
        now
    }
}

#[test]
fn somebody_thrown_lands_lies_and_gets_up_there() {
    let world = World::generate(MapId::EarthOutpost);
    let mut limp = Limp::default();
    let mut who = Someone::new(0.0, 5.0);
    who.tumble.fall(Vec3::new(6.0, 3.0, 0.0), 0.0);
    assert!(!who.tumble.active() && who.tumble.asked());
    let (mut high, mut up, mut last) = (0.0f32, None, Vec3::ZERO);
    for frame in 0..600 {
        let now = who.follow(&mut limp);
        match now {
            Now::Down(l) => {
                high = high.max(l.low - terrain_height(l.hips.x, l.hips.z));
                last = l.hips;
                assert!(frame < 330, "it does not get up");
                // Where the body is, it is hit
                let from = who.tumble.aim(Zone::Torso) + Vec3::new(0.3, 6.0, 0.2);
                let dir = (who.tumble.aim(Zone::Torso) - from).normalize();
                assert!(who.tumble.trace(from, dir).is_some());
            }
            Now::GetsUp(l) => assert!(l.hips.distance(last) < 0.2 && l.hips.x > 1.5, "{l:?}"),
            Now::Rising(_) => assert!(who.tumble.active()),
            Now::Done => {
                up = Some(frame);
                break;
            }
            Now::Up | Now::NoRoom => panic!("{now:?}"),
        }
        limp.step(DT, &world);
    }
    let frames = up.expect("up");
    assert!((100..380).contains(&frames) && high > 0.25, "{frames} frames, {high} m high");
    limp.step(DT, &world);
    assert_eq!(limp.pool.len(), 0);
}

#[test]
fn who_dies_in_the_air_or_getting_up_keeps_one_body() {
    let world = World::generate(MapId::EarthOutpost);
    for rising in [false, true] {
        let mut limp = Limp::default();
        let mut who = Someone::new(0.0, 5.0);
        who.tumble.fall(Vec3::new(3.0, 3.0, 0.0), 0.0);
        let mut left = 40;
        for _ in 0..600 {
            who.follow(&mut limp);
            limp.step(DT, &world);
            left -= (!rising || who.tumble.rising()) as i32;
            if left == 0 {
                break;
            }
        }
        assert_eq!((left, who.tumble.rising()), (0, rising));
        let mut id = who.tumble.die(&mut limp);
        let was = id.expect("a body");
        for _ in 0..400 {
            limp.follow(&mut id, 0.0, Vec3::ZERO, false, |_, _| unreachable!("another body"));
            limp.step(DT, &world);
        }
        let i = limp.pool.slot(was).expect("the same body");
        let (hips, ..) = limp.pool.lies(i);
        assert!(limp.pool.len() == 1 && hips.y - terrain_height(hips.x, hips.z) < 0.6, "rising {rising}: hips at {hips}");
    }
}

/// The living go before the dead, and leave them some places.
#[test]
fn the_living_have_priority() {
    let world = World::generate(MapId::EarthOutpost);
    let mut limp = Limp::default();
    limp.pool.most = 8;
    let mut dead: Vec<_> = (0..8).map(|k| Some(limp.pool.add(Someone::new(k as f32 * 1.2 - 5.0, 8.0).form(), Some(Vec3::ZERO)).unwrap())).collect();
    let mut list: Vec<_> = (0..8).map(|k| Someone::new(k as f32 * 1.2 - 5.0, 4.0)).collect();
    let mut refused = 0;
    for frame in 0..90 {
        for d in &mut dead {
            limp.follow(d, 1.0, Vec3::ZERO, false, |_, _| unreachable!());
        }
        for w in &mut list {
            if frame == 60 {
                w.tumble.fall(Vec3::Y * 3.0, 0.0);
            }
            refused += matches!(w.follow(&mut limp), Now::NoRoom) as u32;
        }
        limp.step(DT, &world);
        assert!(limp.pool.moving() <= 8);
    }
    assert_eq!((limp.pool.living(), refused), (6, 2));
}
