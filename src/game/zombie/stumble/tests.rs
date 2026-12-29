use super::*;
use crate::game::ids::MapId;
use crate::game::nav::Nav;
use crate::game::zombie::{ZombieKind, Zone};

const DT: f32 = 1.0 / 60.0;

struct Field {
    world: World,
    nav: Nav,
    foes: ZombieManager,
    limp: Limp,
}

impl Field {
    /// One of each kind in a row, too healthy to die, with nobody to hunt.
    fn new(map: MapId, kinds: &[ZombieKind], at: Vec2) -> Self {
        let world = World::generate(map);
        let nav = Nav::new(&world);
        let mut foes = ZombieManager::new();
        foes.set_map(&world);
        foes.reset();
        (foes.to_spawn, foes.hold) = (0, true);
        for (k, kind) in kinds.iter().enumerate() {
            foes.settle(at + Vec2::X * k as f32 * 3.0, *kind, 0);
            (foes.hp[k], foes.max_hp[k]) = (1e5, 1e5);
        }
        foes.rebuild_grid();
        Self { world, nav, foes, limp: Limp::default() }
    }

    fn blow(&mut self, at: Vec3) {
        self.foes.blast(at, 5.0, 130.0, &self.world, &mut Vec::new());
        self.limp.blast(at, 5.0);
    }

    fn frame(&mut self) {
        self.foes.update(DT, Vec2::ZERO, &[], &self.world, &mut self.nav, &mut Vec::new());
        self.foes.go_limp(&mut self.limp);
        self.limp.step(DT, &self.world);
    }
}

#[test]
fn a_thrown_hostile_survives_and_gets_up_where_it_lay() {
    for kind in [ZombieKind::Shambler, ZombieKind::Soldier] {
        let mut f = Field::new(MapId::EarthOutpost, &[kind], Vec2::new(0.0, 6.0));
        let was = f.foes.feet(0);
        f.blow(was + Vec3::new(-1.6, 0.3, 0.0));
        f.frame();
        assert!(f.foes.flesh[0].tumble.active(), "{kind:?} does not fly");
        let (mut frames, mut lay, mut high) = (0, Vec2::ZERO, 0.0f32);
        while f.foes.flesh[0].tumble.active() {
            if !f.foes.flesh[0].tumble.rising() {
                (lay, high) = (f.foes.position(0), high.max(f.foes.lift[0]));
                // It is hit where it is.
                let chest = f.foes.aim_point(0, Zone::Torso);
                let hit = f.foes.trace(chest + Vec3::Y * 3.0, Vec3::NEG_Y, 6.0);
                assert!(hit.is_some_and(|h| h.0 == 0), "missed at {chest}");
            }
            f.frame();
            frames += 1;
            assert!(frames < 400, "{kind:?} stays down");
        }
        let now = f.foes.feet(0);
        assert!((60..330).contains(&frames) && high > 0.2 && lay.x > was.x + 1.0, "{kind:?}: {frames} frames, {high} m high, from {was} to {lay}");
        assert!(f.foes.is_alive(0) && now.distance(Vec3::new(lay.x, now.y, lay.y)) < 0.5 && f.foes.lift[0] == 0.0, "{kind:?}: lay at {lay}, is at {now}");
        assert_eq!(f.foes.flesh[0].crawl, 0.0);
        f.frame();
        assert_eq!(f.limp.pool.len(), 0);
    }
}

#[test]
fn dying_in_the_air_keeps_one_body() {
    let mut f = Field::new(MapId::EarthOutpost, &[ZombieKind::Shambler], Vec2::new(0.0, 6.0));
    f.blow(f.foes.feet(0) + Vec3::new(-1.4, 0.3, 0.0));
    (0..14).for_each(|_| f.frame());
    let id = f.foes.flesh[0].tumble.id().expect("in the air");
    let (chest, was) = (f.foes.aim_point(0, Zone::Torso), f.foes.position(0));
    assert!(f.foes.hurt(0, 1e6));
    f.limp.bullet(chest, Vec3::X, 60.0);
    (0..200).for_each(|_| f.frame());
    assert!(!f.foes.flesh[0].tumble.active());
    assert_eq!((f.foes.limp_of(0), f.limp.pool.len()), (Some(id), 1));
    assert!(f.foes.position(0).distance(was) < 8.0);
}

#[test]
fn the_heavy_ones_only_step_back() {
    let mut f = Field::new(MapId::EarthOutpost, &[ZombieKind::Runner, ZombieKind::Juggernaut], Vec2::new(-1.5, 6.0));
    let mid = (f.foes.feet(0) + f.foes.feet(1)) * 0.5;
    f.blow(mid + Vec3::Y * 0.3);
    f.frame();
    assert!(f.foes.is_down(0) && !f.foes.is_down(1) && f.foes.stagger[1] > 0.0);
}

#[test]
fn a_car_throws_who_lives_and_pushes_who_lies() {
    use crate::game::world::hull::{Hull, Owner};
    let mut f = Field::new(MapId::EarthOutpost, &[ZombieKind::Shambler], Vec2::new(0.0, 6.0));
    f.foes.ram(Vec2::new(0.0, 5.0), 0.0, Vec2::Y, 1.7, 9.0);
    f.frame();
    assert!(f.foes.flesh[0].tumble.active());
    f.foes.hurt(0, 1e6);
    (0..260).for_each(|_| f.frame());
    assert_eq!(f.limp.pool.moving(), 0);
    let k = f.limp.pool.slot(f.foes.limp_of(0).expect("a ragdoll")).unwrap();
    let was = f.limp.pool.lies(k).0;
    // Over it at 8 m/s, back to where it came from
    for k in 0..90 {
        let at = Vec3::new(was.x, terrain_height(was.x, was.z), was.z + 6.0 - k as f32 * 8.0 * DT);
        f.world.hulls.clear();
        f.world.hulls.push(Hull::new(Owner::Vehicle(0), at, std::f32::consts::PI, (1.0, -2.3, 2.3), 1.5, Vec2::Y * -8.0));
        f.frame();
    }
    let now = f.limp.pool.lies(k).0;
    assert!(now.z < was.z - 1.0, "from {was} to {now}");
}

#[test]
fn a_wall_protects_from_the_blast() {
    let world = World::generate(MapId::SnowTown);
    let b = &world.town.as_ref().unwrap().buildings[0];
    // Along the wall of the back, where there are few openings.
    let z = b.lo.y;
    let hurt = |x: f32, foe: f32, from: f32| {
        let mut f = Field::new(MapId::SnowTown, &[ZombieKind::Shambler], Vec2::new(x, foe));
        let feet = f.foes.feet(0);
        f.blow(Vec3::new(x, feet.y + 0.3, from));
        f.frame();
        (1e5 - f.foes.hp[0], f.foes.is_down(0))
    };
    let xs: Vec<f32> = (1..6).map(|k| b.lo.x + (b.hi.x - b.lo.x) * k as f32 / 6.0).collect();
    let safe = xs.iter().filter(|x| {
        let (behind, down) = hurt(**x, z - 0.9, z + 0.9);
        let (open, _) = hurt(**x, z - 0.9, z - 2.7);
        !down && behind < open * 0.3
    });
    assert!(safe.count() >= 3);
}
