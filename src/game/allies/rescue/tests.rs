use super::*;
use crate::game::allies::AllyShot;
use crate::game::ids::{MapId, MeshId};
use crate::game::zombie::ZombieKind;

const DT: f32 = 0.02;

struct Field {
    world: World,
    nav: Nav,
    zombies: ZombieManager,
    squad: AllyManager,
    shots: Vec<AllyShot>,
}

impl Field {
    /// Open ground with a soldier of each of `roles` side by side.
    fn new(roles: &[Role]) -> Self {
        let mut world = World::generate(MapId::EarthOutpost);
        world.props.retain(|p| p.center.length() > 45.0);
        world.index_colliders();
        let nav = Nav::new(&world);
        let mut zombies = ZombieManager::new();
        zombies.reset();
        (zombies.to_spawn, zombies.hold) = (0, true);
        let mut squad = AllyManager::new();
        for (k, &role) in roles.iter().enumerate() {
            squad.post(role, Vec2::new(k as f32 * 2.0, 0.0), 0.0);
        }
        Self { world, nav, zombies, squad, shots: Vec::new() }
    }

    /// Lets `seconds` go by, with the hostiles still, or until `done`.
    fn until(&mut self, seconds: f32, done: impl Fn(&AllyManager) -> bool) -> bool {
        let leader = Leader { pos: Vec2::new(0.0, -4.0), y: 0.0, health: 1.0, load: 0.0 };
        self.zombies.rebuild_grid();
        for _ in 0..(seconds / DT) as usize {
            self.squad.update(DT, leader, &self.world, &self.zombies, &mut self.nav, &mut self.shots);
            if done(&self.squad) {
                return true;
            }
        }
        false
    }

    fn fell(&mut self, i: usize, at: Vec2) {
        self.squad.allies[i].pos = at;
        self.squad.hurt(i, 1e4);
    }
}

#[test]
fn a_heart_stops_and_a_medic_starts_it_again() {
    let mut f = Field::new(&[Role::Rifleman, Role::Medic]);
    f.fell(0, Vec2::new(4.0, 3.0));
    // Further trauma while downed stops the heart so the medic can revive them with the defibrillator.
    f.squad.hurt(0, 60.0);
    assert!(f.until(1.0, |s| matches!(s.allies[0].vital, Vital::Arrest(_))));
    let doses = f.squad.allies[1].kit.inventory.pack.count(ItemKind::Adrenaline);
    assert!(!f.squad.allies[0].heal(70.0), "a medkit does not start a heart");
    assert!(f.until(8.0, |s| matches!(s.allies[0].vital, Vital::Down(_))), "no shock");
    assert!(f.until(4.0, |s| s.allies[0].is_up()), "no adrenaline");
    let pack = &f.squad.allies[1].kit.inventory.pack;
    assert_eq!((doses, pack.count(ItemKind::Adrenaline), pack.count(ItemKind::Defibrillator)), (DOSES, DOSES - 1, 1));
    assert!(f.squad.allies[0].rush > RUSH - 1.0);
    f.squad.restock();
    assert_eq!(f.squad.allies[1].kit.inventory.pack.count(ItemKind::Adrenaline), DOSES);
}

#[test]
fn without_the_tools_a_medic_takes_longer() {
    let time = |bare: bool| {
        let mut f = Field::new(&[Role::Rifleman, Role::Medic]);
        if bare {
            f.squad.allies[1].kit.inventory.pack = Pack::default();
        }
        f.fell(0, Vec2::new(1.0, 1.0));
        f.squad.allies[0].vital = Vital::Arrest(ARREST);
        let mut t = 0.0;
        while !f.squad.allies[0].is_up() {
            f.until(DT * 1.5, |_| false);
            t += DT;
            assert!(t < 30.0, "never");
        }
        t
    };
    let (with, without) = (time(false), time(true));
    assert!(with < 6.0 && without > with + 5.0, "{with} s against {without} s");
}

#[test]
fn out_of_the_line_of_fire_the_wounded_stay_safe_and_rescuable() {
    let check = |watched: bool| {
        let mut f = Field::new(&[Role::Rifleman]);
        if watched {
            f.zombies.settle(Vec2::new(0.0, 30.0), ZombieKind::Soldier, 0);
        }
        f.fell(0, Vec2::ZERO);
        f.until(10.0, |_| false);
        (matches!(f.squad.allies[0].vital, Vital::Down(_)), f.squad.allies[0].safe)
    };
    let (open, safe) = (check(true), check(false));
    assert!(open.0 && !open.1 && safe.0 && safe.1, "{open:?} and {safe:?}");
}

#[test]
fn a_marine_takes_the_wounded_behind_cover() {
    let mut f = Field::new(&[Role::Rifleman, Role::Rifleman, Role::Smg]);
    // A wall on one side, and somebody who shoots down the middle.
    crate::game::world::push_prop(&mut f.world.props, MeshId::Box, Vec2::new(8.0, 4.0), 0.0, Vec3::ONE, [1.0; 4], Some(Vec3::new(5.0, 2.4, 0.6)), true);
    f.world.index_colliders();
    f.nav.rebuild(&f.world);
    f.zombies.settle(Vec2::new(4.0, 34.0), ZombieKind::Soldier, 0);
    let start = Vec2::new(2.0, 6.0);
    f.fell(0, start);
    assert!(f.until(8.0, |s| s.allies[0].carried.is_some()), "nobody went");
    let dragged = f.squad.allies.iter().filter_map(|a| a.errand).all(|e| !e.slung);
    assert!(dragged, "it is close: no need to lift them");
    assert!(f.until(20.0, |s| s.allies[0].carried.is_none()), "never let go");
    let at = f.squad.allies[0].pos;
    assert!(at.distance(start) > 2.0 && !f.zombies.threatens(f.squad.allies[0].feet(), &f.world), "left at {at}");
    assert!(f.squad.allies.iter().all(|a| a.errand.is_none()));
}

#[test]
fn far_from_help_the_wounded_go_over_the_shoulder_to_the_ambulance() {
    let mut f = Field::new(&[Role::Rifleman, Role::Gunner]);
    f.zombies.settle(Vec2::new(0.0, 32.0), ZombieKind::Soldier, 0);
    let bed = Bed { door: Vec2::new(-6.0, -24.0), y: 0.0, vehicle: Some(0) };
    f.squad.beds.push(bed);
    f.fell(0, Vec2::new(0.0, 3.0));
    assert!(f.until(8.0, |s| s.allies[0].carried.is_some_and(|c| c.slung.is_some())), "not lifted");
    assert!(f.until(20.0, |s| !s.loads.is_empty()), "never got there");
    assert_eq!(f.squad.loads[0], (0, bed));
}

#[test]
fn if_the_one_who_carries_falls_both_are_on_the_ground() {
    let mut f = Field::new(&[Role::Rifleman, Role::Gunner]);
    f.zombies.settle(Vec2::new(0.0, 32.0), ZombieKind::Soldier, 0);
    f.squad.beds.push(Bed { door: Vec2::new(0.0, -30.0), y: 0.0, vehicle: Some(0) });
    f.fell(0, Vec2::new(0.0, 3.0));
    assert!(f.until(8.0, |s| s.allies[0].carried.is_some()));
    f.squad.hurt(1, 1e4);
    f.until(0.2, |_| false);
    assert!(f.squad.allies[0].carried.is_none() && f.squad.allies[1].errand.is_none());
    assert!(f.squad.allies[0].stand.is_none());
}

#[test]
fn links_follow_who_changes_place_in_the_list() {
    let mut f = Field::new(&[Role::Rifleman; 4]);
    f.squad.hold(2, Carrier::Ally(3));
    f.squad.allies[3].errand = Some(Errand { patient: 2, to: None, slung: false, left: 9.0 });
    f.squad.forget(0);
    // The last one took the place of the first.
    assert_eq!(f.squad.allies[0].errand.map(|e| e.patient), Some(2));
    assert_eq!(f.squad.allies[2].carried.map(|c| c.by), Some(Carrier::Ally(0)));
    f.squad.forget(0);
    assert!(f.squad.allies.iter().all(|a| a.carried.is_none() && a.errand.is_none()));
}

#[test]
fn a_medic_leaves_alone_who_is_being_carried() {
    let mut f = Field::new(&[Role::Rifleman, Role::Medic]);
    f.fell(0, Vec2::new(3.0, 2.0));
    f.squad.hold(0, Carrier::Player);
    f.until(4.0, |_| false);
    assert!(f.squad.allies[0].wounded());
    f.squad.release(0, Vec3::ZERO);
    assert!(f.until(6.0, |s| s.allies[0].is_up()));
}

#[test]
fn rescuers_do_not_suicide_into_a_killzone_and_rescue_once_cleared() {
    let mut f = Field::new(&[Role::Rifleman, Role::Rifleman]);
    f.fell(0, Vec2::new(0.0, 4.0));
    f.squad.allies[1].pos = Vec2::new(-5.0, 4.0);
    // Three armed enemy soldiers covering the wounded marine in clear sight -> lethal killzone
    for k in 0..3 {
        f.zombies.settle(Vec2::new(8.0 + k as f32 * 2.0, 4.0 + k as f32), ZombieKind::Soldier, 0);
    }
    f.until(2.5, |s| s.allies[1].errand.is_some());
    assert!(
        f.squad.allies[1].errand.is_none(),
        "rescuer should not volunteer to suicide into 3 armed enemies covering the wounded"
    );
    // Clear the killzone and add a medical vehicle -> now the rescuer should volunteer
    f.zombies.reset();
    f.squad.beds.push(Bed { door: Vec2::new(-10.0, 4.0), y: 0.0, vehicle: None });
    assert!(
        f.until(2.5, |s| s.allies[1].errand.is_some_and(|e| e.patient == 0)),
        "once the killzone is cleared, the rescuer should volunteer"
    );
}

#[test]
fn medic_requests_smoke_for_hot_rescue_and_smoke_reduces_danger() {
    let mut f = Field::new(&[Role::Rifleman, Role::Medic, Role::Rifleman]);
    let spot = Vec2::new(0.0, 4.0);
    f.fell(0, spot);
    f.squad.allies[1].pos = Vec2::new(-14.0, 4.0);
    f.squad.allies[2].pos = Vec2::new(-5.0, 4.0);
    for k in 0..3 {
        f.zombies.settle(Vec2::new(10.0 + k as f32 * 2.0, 4.0 + k as f32), ZombieKind::Soldier, 0);
    }
    let spot3 = Vec3::new(spot.x, 0.0, spot.y);
    let hot_risk = f.zombies.danger_at(spot3, &f.world);
    assert!(hot_risk >= 2.5, "killzone should be hot: {hot_risk}");

    // Step once: medic queues a smoke request and the rifleman stays out of the killzone
    f.until(0.5, |s| !s.smoke_requests.is_empty());
    assert!(!f.squad.smoke_requests.is_empty(), "medic should request smoke before a hot rescue");
    assert!(f.squad.allies[2].errand.is_none(), "rescuer should not rush in before smoke lands");

    // Once smoke covers the casualty, ranged risk drops sharply and the rescuer volunteers
    f.zombies.haze.push(crate::game::zombie::Haze { at: spot, radius: 7.0 });
    let smoked_risk = f.zombies.danger_at(spot3, &f.world);
    assert!(smoked_risk < hot_risk * 0.5, "smoke should cut ranged danger ({smoked_risk} vs {hot_risk})");
    f.squad.beds.push(Bed { door: Vec2::new(-10.0, 4.0), y: 0.0, vehicle: None });
    assert!(
        f.until(2.5, |s| s.allies[2].errand.is_some_and(|e| e.patient == 0)),
        "once smoked, the rescuer should volunteer for the rescue"
    );
}
