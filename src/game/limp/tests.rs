use super::*;
use crate::game::ids::MapId;
use crate::game::models::terrain_height;
use crate::game::nav::Nav;
use crate::game::zombie::bodies::Held;
use crate::game::zombie::{ZombieKind, ZombieManager};

const DT: f32 = 1.0 / 60.0;

struct Field {
    world: World,
    nav: Nav,
    foes: ZombieManager,
    limp: Limp,
}

impl Field {
    /// `n` hostiles of a kind in rows on a map, with nobody to hunt.
    fn new(map: MapId, n: usize, kind: ZombieKind) -> Self {
        let world = World::generate(map);
        let nav = Nav::new(&world);
        let mut foes = ZombieManager::new();
        foes.reset();
        (foes.to_spawn, foes.hold) = (0, true);
        for k in 0..n {
            foes.settle(Vec2::new((k % 8) as f32 * 1.1 - 4.0, 4.0 + (k / 8) as f32 * 1.1), kind, 0);
        }
        Self { world, nav, foes, limp: Limp::default() }
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / DT).round() as usize {
            self.foes.update(DT, Vec2::ZERO, &[], &self.world, &mut self.nav, &mut Vec::new());
            self.foes.go_limp(&mut self.limp);
            self.limp.step(DT, &self.world);
        }
    }

    fn bodies(&self) -> usize {
        self.limp.pool.len()
    }
}

#[test]
fn the_dead_fall_and_the_rules_know_where_they_are() {
    let mut f = Field::new(MapId::EarthOutpost, 6, ZombieKind::Shambler);
    f.run(0.1);
    assert_eq!(f.bodies(), 0, "nobody has died");
    (0..6).for_each(|i| assert!(f.foes.hurt(i, 1e6)));
    f.run(4.0);
    assert_eq!(f.bodies(), 6);
    for i in 0..6 {
        let k = f.limp.pool.slot(f.foes.limp_of(i).expect("a ragdoll")).unwrap();
        let (hips, low, up) = f.limp.pool.lies(k);
        let ground = terrain_height(hips.x, hips.z);
        assert!(hips.y - ground < 0.6 && low > ground - 0.05 && up.length() > 0.4, "{i}: hips at {hips}, lowest {low}, ground {ground}");
        // Hands beside the hips find it.
        let (found, d) = f.foes.body_near(Vec3::new(hips.x, ground, hips.z), 1.0).expect("a body");
        assert!(found == i || d < 0.3, "{found} at {d}");
    }
    // They leave when their corpses do.
    f.run(crate::game::zombie::bodies::LINGER);
    assert_eq!((f.foes.limp_count(), f.bodies()), (0, 0));
}

#[test]
fn what_killed_somebody_pushes_the_body() {
    let mut gone = [0.0; 2];
    for (k, side) in [1.0f32, -1.0].into_iter().enumerate() {
        let mut f = Field::new(MapId::EarthOutpost, 1, ZombieKind::Shambler);
        let from = f.foes.position(0);
        f.foes.hurt(0, 1e6);
        let chest = f.foes.feet(0) + Vec3::Y * 1.3;
        (0..4).for_each(|_| f.limp.bullet(chest, Vec3::X * side, 34.0));
        f.run(3.0);
        let k2 = f.limp.pool.slot(f.foes.limp_of(0).unwrap()).unwrap();
        gone[k] = f.limp.pool.lies(k2).0.x - from.x;
    }
    assert!(gone[0] - gone[1] > 0.6, "pushed to both sides: {gone:?}");
}

#[test]
fn only_so_many_move_and_all_of_them_end_on_the_ground() {
    let mut f = Field::new(MapId::EarthOutpost, 40, ZombieKind::Runner);
    (0..40).for_each(|i| assert!(f.foes.hurt(i, 1e6)));
    f.run(DT);
    // The others fall as before, and get their body once they lie.
    assert_eq!((f.bodies(), f.limp.pool.moving()), (MOVING, MOVING));
    f.run(1.0);
    assert_eq!(f.bodies(), 40);
    f.limp.pool.most = MOVING_TOASTER;
    // A blast cannot move all of them, and leaves nobody in the air.
    f.limp.blast(Vec3::new(0.0, terrain_height(0.0, 6.0) + 0.3, 6.0), 8.0);
    f.run(0.3);
    assert!(f.limp.pool.moving() <= MOVING);
    f.run(12.0);
    assert_eq!(f.limp.pool.moving(), 0);
    for i in 0..f.foes.count_all() {
        let k = f.limp.pool.slot(f.foes.limp_of(i).unwrap()).unwrap();
        let (hips, _, _) = f.limp.pool.lies(k);
        assert!(hips.y - terrain_height(hips.x, hips.z) < 0.75, "{i} froze at {hips}");
    }
}

#[test]
fn a_blast_and_a_bullet_wake_those_on_the_ground() {
    let mut f = Field::new(MapId::EarthOutpost, 4, ZombieKind::Shambler);
    (0..4).for_each(|i| assert!(f.foes.hurt(i, 1e6)));
    f.run(11.0);
    assert_eq!(f.limp.pool.moving(), 0);
    let k = f.limp.pool.slot(f.foes.limp_of(1).unwrap()).unwrap();
    let at = f.limp.pool.middle_of(k).unwrap();
    assert!(f.limp.shoot(at + Vec3::Y * 5.0, Vec3::NEG_Y, 20.0, 30.0).is_some_and(|p| p.y > at.y - 0.05));
    assert_eq!(f.limp.pool.moving(), 1);
    f.limp.blast(at, 5.0);
    f.run(0.2);
    assert_eq!(f.limp.pool.moving(), 4);
    assert!(f.limp.pool.middle_of(k).unwrap().y > at.y + 0.3, "it did not fly");
}

#[test]
fn a_body_is_dragged_slung_and_thrown() {
    let mut f = Field::new(MapId::EarthOutpost, 1, ZombieKind::Shambler);
    f.foes.hurt(0, 1e6);
    f.run(3.0);
    f.foes.held = Some(Held { index: 0, slung: None, unseen: false });
    let mut feet = f.foes.feet(0);
    for _ in 0..180 {
        feet.x += 1.5 * DT;
        feet.y = terrain_height(feet.x, feet.z);
        f.foes.drag_body(feet, &f.world);
        f.run(DT);
    }
    let k = f.limp.pool.slot(f.foes.limp_of(0).unwrap()).unwrap();
    let neck = f.limp.pool.neck(k);
    assert!(Vec2::new(neck.x - feet.x, neck.z - feet.z).length() < 1.1, "the hands are at {feet} and the neck at {neck}");
    assert!((0.1..1.0).contains(&(neck.y - feet.y)), "{neck}");
    // On the shoulder it has no ragdoll, and leaves it with one.
    f.foes.sling_body(feet, 0.0, false);
    f.run(0.1);
    assert_eq!(f.bodies(), 0);
    f.foes.release_body(Vec3::new(0.0, 2.0, 7.0));
    f.run(0.2);
    let (_, v, _) = f.foes.body_in_flight().expect("in the air");
    assert!(f.bodies() == 1 && v.z > 4.0, "{v}");
    f.run(4.0);
    assert!(f.foes.body_in_flight().is_none());
    assert!(f.foes.position(0).y - feet.z > 1.5, "from {feet} to {}", f.foes.position(0));
}

/// On the first floor of a building nobody ends in the street nor inside the slab.
#[test]
fn they_stay_on_the_floors_of_town() {
    let world = World::generate(MapId::Town);
    let storey = crate::game::models::town::STOREY;
    // A place of the first floor with room around.
    let free = |x: f32, z: f32| {
        let p = Vec2::new(x, z);
        (world.rest(Vec3::new(x, storey, z)) - storey).abs() < 0.05 && world.settle(p, 0.9, storey).distance(p) < 0.01
    };
    let spots: Vec<Vec2> = (-60..60).flat_map(|i| (-60..60).map(move |j| Vec2::new(i as f32, j as f32))).filter(|p| free(p.x, p.y)).step_by(9).take(12).collect();
    assert!(spots.len() > 4, "only {} places", spots.len());
    let mut limp = Limp::default();
    let mut ids = Vec::new();
    for p in &spots {
        let bones = crate::game::soldier::dummy(Vec3::new(p.x, storey, p.y), p.x, &FRAME);
        ids.push(limp.pool.add(Form::soldier(bones, Outfit::Marine, [1.0; 4]), Some(Vec3::new(0.6, 0.0, 0.0))).unwrap());
    }
    for _ in 0..600 {
        ids.iter().for_each(|id| limp.pool.keep(limp.pool.slot(*id).unwrap()));
        limp.step(DT, &world);
    }
    for (id, p) in ids.iter().zip(&spots) {
        let (hips, low, _) = limp.pool.lies(limp.pool.slot(*id).unwrap());
        assert!(low > storey - 0.05 && hips.y < storey + 1.2, "from {p}: hips at {hips}, lowest {low}");
    }
}

#[test]
fn creatures_fall_too_and_the_giants_in_their_own_way() {
    let mut f = Field::new(MapId::EarthOutpost, 0, ZombieKind::Shambler);
    f.foes.settle(Vec2::new(0.0, 5.0), ZombieKind::Raptor, 0);
    f.foes.settle_xeno(Vec2::new(3.0, 5.0), ZombieKind::Shambler, 0);
    f.foes.settle(Vec2::new(-3.0, 5.0), ZombieKind::Rex, 0);
    (0..3).for_each(|i| assert!(f.foes.hurt(i, 1e6)));
    f.run(0.5);
    assert_eq!([0, 1, 2].map(|i| f.foes.limp_of(i).is_some()), [true, true, false]);
    // Turned off, nobody has one.
    f.limp.set_on(false);
    f.run(0.1);
    assert!(f.bodies() == 0 && f.foes.limp_of(0).is_none());
}

/// Every creature that has a ragdoll ends lying on the ground, neither in it nor on its feet, and comes to rest.
#[test]
fn every_creature_comes_to_rest() {
    use ZombieKind::*;
    for (kind, alien) in [(Shambler, true), (Runner, true), (Brute, true), (Raptor, false), (Android, false), (Juggernaut, false), (Amalgam, false), (Scarab, false), (Mantis, false)] {
        let mut f = Field::new(MapId::EarthOutpost, 0, Shambler);
        if alien { f.foes.settle_xeno(Vec2::new(0.0, 5.0), kind, 0) } else { f.foes.settle(Vec2::new(0.0, 5.0), kind, 0) }
        f.run(0.05);
        assert!(f.foes.hurt(0, 1e6));
        f.run(0.1);
        let k = f.limp.pool.slot(f.foes.limp_of(0).expect("a ragdoll")).unwrap();
        let start = f.limp.pool.lies(k).0;
        f.run(9.0);
        let (hips, low, _) = f.limp.pool.lies(k);
        let ground = terrain_height(hips.x, hips.z);
        assert!(!f.limp.pool.is_moving(k), "{kind:?} does not stop");
        assert!((-0.1..0.35).contains(&(low - ground)) && hips.y - ground < 0.75 * f.limp.pool.outline(k).1.max(1.0) && hips.distance(start) < 3.0, "{kind:?}: hips at {hips}, lowest {low}, ground {ground}");
    }
}

/// From the middle of a flight of stairs they go down it, never through it.
#[test]
fn they_do_not_go_through_the_stairs_of_town() {
    let world = World::generate(MapId::Town);
    let storey = crate::game::models::town::STOREY;
    let height = |p: Vec2| world.rest(Vec3::new(p.x, storey * 0.6, p.y));
    let grid = (-240..240).flat_map(|i| (-240..240).map(move |j| Vec2::new(i as f32, j as f32) * 0.25));
    let spots: Vec<Vec2> = grid.filter(|&p| (storey * 0.45..storey * 0.6).contains(&height(p)) && world.settle(p, 0.3, height(p)).distance(p) < 0.01).step_by(5).take(12).collect();
    assert!(spots.len() > 4, "only {} places", spots.len());
    let mut limp = Limp::default();
    let add = |p: &Vec2| limp.pool.add(Form::soldier(crate::game::soldier::dummy(Vec3::new(p.x, height(*p), p.y), p.y, &FRAME), Outfit::Marine, [1.0; 4]), Some(Vec3::ZERO)).unwrap();
    let ids: Vec<_> = spots.iter().map(add).collect();
    for _ in 0..600 {
        ids.iter().for_each(|id| limp.pool.keep(limp.pool.slot(*id).unwrap()));
        limp.step(DT, &world);
    }
    for (id, p) in ids.iter().zip(&spots) {
        let (hips, _, _) = limp.pool.lies(limp.pool.slot(*id).unwrap());
        let under = world.ground_of_bodies(hips);
        assert!((-0.02..0.7).contains(&(hips.y - under)) && hips.y < storey, "from {p}: hips at {hips} over {under}");
    }
}

/// Neither those who begin to fall nor those who move ask for memory.
#[test]
fn many_dead_at_once_do_not_allocate() {
    use crate::alloc_meter::{enter, tally, Phase};
    let mut f = Field::new(MapId::EarthOutpost, 40, ZombieKind::Shambler);
    f.run(0.1);
    (0..40).for_each(|i| assert!(f.foes.hurt(i, 1e6)));
    let mut asked = 0;
    for frame in 0..120 {
        f.foes.update(DT, Vec2::ZERO, &[], &f.world, &mut f.nav, &mut Vec::new());
        if frame == 60 {
            f.limp.blast(Vec3::new(0.0, terrain_height(0.0, 6.0) + 0.3, 6.0), 8.0);
        }
        enter(Phase::Submit);
        let before = tally()[Phase::Submit as usize].count;
        f.foes.go_limp(&mut f.limp);
        f.limp.step(DT, &f.world);
        asked += tally()[Phase::Submit as usize].count - before;
        enter(Phase::Outside);
    }
    assert_eq!(asked, 0);
}
