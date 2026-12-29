//! The controls, played with keys and mouse as somebody would.

use super::avatar::{deep, BED_GAP, HEART_ROOM, SURFACE};
use super::view::HEART_TALL;
use super::*;
use crate::game::ids::MapId;
use crate::game::models::{set_ground_profile, GroundProfile};
use crate::game::nav::Nav;
use wiel_engine::camera::CameraMode;
use winit::event::MouseButton;

const SCREEN: Vec2 = Vec2::new(1920.0, 1080.0);
const DT: f32 = 1.0 / 60.0;

pub(super) struct Play {
    pub g: AmoebaGame,
    pub world: World,
    pub nav: Nav,
    ordnance: Ordnance,
    sound: Soundscape,
    pub camera: TacticalCamera,
    pub input: InputState,
    /// Seconds of a frame.
    pub dt: f32,
}

impl Play {
    /// The valley without people, animals nor opening.
    fn new() -> Self {
        set_ground_profile(GroundProfile::Amoeba);
        let world = World::generate(MapId::Amoeba);
        let mut g = AmoebaGame::default();
        g.start(false);
        g.humans.clear();
        g.wildlife.clear();
        Self::with(g, world)
    }

    pub fn with(g: AmoebaGame, world: World) -> Self {
        let mut p = Self { g, nav: Nav::new(&world), world, ordnance: Ordnance::default(), sound: Soundscape::new(), camera: TacticalCamera::new(16.0 / 9.0), input: InputState::new(), dt: DT };
        p.input.handle_cursor_moved(SCREEN.x * 0.5, SCREEN.y * 0.5);
        p.input.end_frame();
        p.run(1);
        p
    }

    pub fn run(&mut self, frames: usize) {
        for _ in 0..frames {
            self.nav.begin_frame();
            self.g.update(self.dt, &self.input, &mut self.camera, &mut self.world, &mut self.ordnance, &mut self.sound, SCREEN.x, SCREEN.y, &mut self.nav);
            while let Some(k) = self.g.knocks.pop() {
                match k {
                    Knock::Blow { at, radius } => self.world.blast_windows(at, radius, |_| {}),
                    Knock::Shot { from, dir, reach } => self.world.shoot_windows(from, dir, reach, |_| {}),
                }
            }
            self.camera.update(self.dt);
            self.input.end_frame();
        }
    }

    pub fn hold(&mut self, key: KeyCode, frames: usize) {
        self.input.handle_key(key, true);
        self.run(frames);
        self.input.handle_key(key, false);
    }

    pub fn tap(&mut self, key: KeyCode) {
        self.hold(key, 1);
        self.run(1);
    }

    pub fn click(&mut self, button: MouseButton) {
        self.input.handle_mouse_button(button, true);
        self.run(1);
        self.input.handle_mouse_button(button, false);
        self.run(1);
    }

    fn click_on(&mut self, button: MouseButton, at: Vec3) {
        let s = self.camera.world_to_screen01(at).expect("in sight") * SCREEN;
        self.input.handle_cursor_moved(s.x, s.y);
        self.click(button);
    }

    fn unit(&mut self, kind: UnitKind, at: Vec2) -> usize {
        let mut u = ChimeraUnit::new(kind, at);
        u.y = amoeba_height(at.x, at.y).max(0.0);
        self.g.units.push(u);
        self.g.units.len() - 1
    }

    fn person(&mut self, role: HumanRole, at: Vec2) -> usize {
        self.g.humans.push(Human::new(role, at, self.g.humans.len() + 1));
        self.g.humans.len() - 1
    }

    /// Open ground, dry and without walls around.
    fn clearing(&self) -> Vec2 {
        let free = |p: Vec2| {
            (0..24).all(|k| {
                let q = p + Vec2::from_angle(k as f32 * 2.4) * (k as f32 * 0.7);
                !deep(q) && lake_dist(q.x, q.y) > 1.05 && amoeba_height(q.x, q.y).abs() < 0.3 && self.world.settle(q, 0.8, 0.0).distance(q) < 1e-3
            })
        };
        (0..4000).map(|k| Vec2::from_angle(k as f32 * 2.4) * (k as f32).sqrt() * 1.6).find(|&p| free(p)).expect("some open ground")
    }

    fn put(&mut self, at: Vec2) {
        self.g.pos = at;
        self.g.feet = amoeba_height(at.x, at.y);
        self.run(2);
    }
}

#[test]
fn the_evolution_menu_keeps_commands_from_reaching_the_swarm() {
    let mut p = Play::new();
    p.tap(KeyCode::KeyV);
    p.tap(KeyCode::KeyB);
    p.tap(KeyCode::F1);
    p.tap(KeyCode::KeyV);
    assert!(p.g.menu_open && p.g.rts && p.g.selected_count() == 0);
    p.tap(KeyCode::KeyB);
    p.tap(KeyCode::F1);
    assert_eq!(p.g.selected_count(), 1);
}

#[test]
fn jumping_across_a_barn_sill_breaks_it_and_allows_a_return() {
    let mut p = Play::new();
    p.put(BARN + Vec2::X * 7.6);
    p.camera.fps_yaw = -std::f32::consts::FRAC_PI_2;
    p.input.handle_key(KeyCode::KeyW, true);
    p.input.handle_key(KeyCode::Space, true);
    p.g.update(DT, &p.input, &mut p.camera, &mut p.world, &mut p.ordnance, &mut p.sound, SCREEN.x, SCREEN.y, &mut p.nav);
    assert!(p.g.pos.x < BARN.x + 6.5);
    let Some(Knock::Blow { at, radius }) = p.g.knocks.pop() else { panic!("missing glass impact") };
    p.world.blast_windows(at, radius, |_| {});
    assert!(p.world.closest_window(at, 0.5, true).is_some());
    p.input.handle_key(KeyCode::Space, false);
    p.input.end_frame();
    p.camera.fps_yaw = std::f32::consts::FRAC_PI_2;
    p.tap(KeyCode::Space);
    assert!(p.g.pos.x > BARN.x + 6.5);
}

#[test]
fn the_alpha_swims_between_the_bed_and_the_surface_and_jumps_out() {
    let mut p = Play::new();
    p.g.pos = LAKE;
    assert!(p.g.swimming());
    let bed = amoeba_height(LAKE.x, LAKE.y) + BED_GAP;
    p.hold(KeyCode::ControlLeft, 360);
    assert!((p.g.swim_y - (amoeba_height(p.g.pos.x, p.g.pos.y) + BED_GAP)).abs() < 0.05, "{} and the bed {bed}", p.g.swim_y);
    assert!(p.g.swim_y < -6.0);
    p.hold(KeyCode::Space, 420);
    assert!((p.g.swim_y - SURFACE).abs() < 0.02, "{}", p.g.swim_y);
    p.run(30);
    // From the surface a jump, and back into the water.
    p.input.handle_key(KeyCode::Space, true);
    p.run(8);
    assert!(p.g.controlled_world_pos().y > 0.3 && !p.g.swimming());
    p.input.handle_key(KeyCode::Space, false);
    p.run(120);
    assert!(p.g.swimming());
}

#[test]
fn looking_down_dives_and_the_shore_is_walked_out_of() {
    let mut p = Play::new();
    p.g.pos = LAKE;
    p.tap(KeyCode::KeyC);
    p.camera.fps_pitch = -0.9;
    p.hold(KeyCode::KeyW, 60);
    assert!(p.g.swim_y < -2.0, "{}", p.g.swim_y);
    // Straight to the farm, level.
    p.camera.fps_pitch = 0.0;
    let d = BARN - LAKE;
    p.camera.fps_yaw = d.x.atan2(d.y);
    for _ in 0..1200 {
        p.hold(KeyCode::KeyW, 1);
        let at = p.g.controlled_world_pos();
        assert!(at.y >= amoeba_height(at.x, at.z) - 0.02, "under the ground: {at}");
        if lake_dist(at.x, at.z) > 1.03 {
            break;
        }
    }
    assert!(!p.g.swimming() && lake_dist(p.g.pos.x, p.g.pos.y) > 1.0);
}

#[test]
fn the_three_views_and_the_cursor() {
    let mut p = Play::new();
    let open = p.clearing();
    p.put(open);
    assert_eq!((p.g.view, p.camera.mode), (View::Third, CameraMode::Tactical3rd));
    assert!(p.g.wants_cursor_lock() && p.camera.eye_position().distance(p.g.controlled_world_pos()) > 2.0);
    p.tap(KeyCode::KeyC);
    assert_eq!((p.g.view, p.camera.mode, p.camera.cinematic), (View::First, CameraMode::FirstPerson, None));
    assert!(p.g.body_hidden() && p.g.wants_cursor_lock());
    let yaw = p.camera.fps_yaw;
    p.input.handle_raw_mouse_motion(200.0, 0.0);
    p.run(1);
    assert!(p.camera.fps_yaw < yaw - 0.1);
    p.tap(KeyCode::KeyV);
    assert!(p.g.rts && !p.g.wants_cursor_lock() && !p.g.body_hidden());
    assert!(p.camera.eye_position().y > 10.0);
    p.tap(KeyCode::KeyV);
    assert_eq!((p.g.rts, p.camera.mode), (false, CameraMode::FirstPerson));
    p.tap(KeyCode::KeyB);
    assert!(p.g.menu_open && !p.g.wants_cursor_lock());
    p.tap(KeyCode::KeyB);
    p.tap(KeyCode::KeyC);
    assert_eq!(p.g.view, View::Third);
    p.g.outcome = Outcome::Victory;
    assert!(!p.g.wants_cursor_lock());
}

#[test]
fn between_the_surface_and_the_nest_the_view_jumps() {
    let mut p = Play::new();
    p.g.biomass = 100.0;
    let open = p.clearing();
    p.put(open);
    p.tap(KeyCode::KeyN);
    assert!(p.g.nest_built);
    p.hold(KeyCode::Tab, 1);
    assert_eq!(p.g.layer, Layer::Nest);
    for _ in 0..40 {
        let eye = p.camera.eye_position();
        assert!(cavern_holds(eye), "{eye}");
        p.input.handle_raw_mouse_motion(60.0, 9.0);
        p.hold(KeyCode::KeyS, 1);
    }
    p.hold(KeyCode::Tab, 1);
    assert_eq!(p.g.layer, Layer::Surface);
    assert!(p.camera.eye_position().y > -1.0);
}

/// Neither the body, walking against the Heart from every side, nor any of the three views gets into it.
#[test]
fn the_heart_is_solid_for_the_body_and_the_views() {
    let mesh = crate::game::models::build(MeshId::ChimeraHeart as usize);
    let far = mesh.vertices.iter().map(|v| Vec2::new(v.position[0], v.position[2]).length() * 0.58).fold(0.0, f32::max);
    let tall = mesh.vertices.iter().map(|v| v.position[1] * 0.58 + 0.45).fold(0.0, f32::max);
    println!("the Heart is {far:.2} m wide around and {tall:.2} m tall");
    let mut p = Play::new();
    p.g.biomass = 100.0;
    let open = p.clearing();
    p.put(open);
    p.tap(KeyCode::KeyN);
    p.tap(KeyCode::Tab);
    let outside = |q: Vec3| q.y > NEST_POS.y + HEART_TALL || Vec2::new(q.x - NEST_POS.x, q.z - NEST_POS.z).length() > HEART_ROOM - 0.02;
    for view in 0..2 {
        for k in 0..24 {
            let side = Vec2::from_angle(k as f32 * TAU / 24.0);
            p.g.nest_pos = Vec2::new(NEST_POS.x, NEST_POS.z) + side * 6.0;
            p.camera.fps_yaw = (-side.x).atan2(-side.y);
            for turn in 0..20 {
                if turn > 12 {
                    p.input.handle_raw_mouse_motion(140.0, if turn % 2 == 0 { 60.0 } else { -60.0 });
                }
                p.hold(KeyCode::KeyW, 2);
                assert!(outside(Vec3::new(p.g.nest_pos.x, NEST_POS.y, p.g.nest_pos.y)), "{}", p.g.nest_pos);
                assert!(outside(p.camera.eye_position()), "view {view}: {}", p.camera.eye_position());
            }
        }
        p.tap(KeyCode::KeyC);
    }
    p.tap(KeyCode::KeyV);
    for key in [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD] {
        for _ in 0..120 {
            p.input.handle_key(KeyCode::KeyQ, true);
            p.hold(key, 2);
            assert!(outside(p.camera.eye_position()), "from above: {}", p.camera.eye_position());
        }
    }
}

fn cavern_holds(eye: Vec3) -> bool {
    crate::game::models::amoeba::cavern_eye(eye).distance(eye) < 0.02
}

#[test]
fn every_body_can_be_driven_and_the_alpha_comes_back() {
    let mut p = Play::new();
    let open = p.clearing();
    p.put(open);
    for kind in [UnitKind::Leaper, UnitKind::Abductor, UnitKind::Spitter, UnitKind::Brute] {
        p.unit(kind, open);
    }
    let host = p.person(HumanRole::Police, open);
    p.g.turn_human(host, true);
    for want in [Body::Unit(0), Body::Unit(1), Body::Unit(2), Body::Unit(3), Body::Host(0)] {
        p.tap(KeyCode::KeyT);
        assert_eq!(p.g.body(), want);
        let place = |g: &AmoebaGame| { let at = g.controlled_world_pos(); Vec2::new(at.x, at.z) };
        let from = place(&p.g);
        for view in [View::First, View::Third] {
            p.g.view = view;
            p.hold(KeyCode::KeyW, 20);
        }
        assert!(place(&p.g).distance(from) > 1.0, "{want:?} does not walk");
        p.run(10);
        p.click(MouseButton::Left);
        assert!(p.g.strike > 0.5, "{want:?} does not strike");
        p.run(60);
    }
    p.tap(KeyCode::KeyR);
    assert_eq!(p.g.body(), Body::Alpha);
    p.g.take(Body::Unit(2));
    p.g.units[2].alive = false;
    p.run(1);
    assert_eq!(p.g.body(), Body::Alpha);
}

#[test]
fn each_strain_has_its_own_attack() {
    let mut p = Play::new();
    p.g.biomass = 100.0;
    let open = p.clearing();
    p.put(open);
    assert!(p.g.dig_tunnel(open + Vec2::new(11.0, 0.0), &mut p.sound));
    let ahead = Vec2::new(0.0, 4.0);
    let drive = |p: &mut Play, kind: UnitKind, foe: Vec2| {
        let u = p.unit(kind, open);
        let h = p.person(HumanRole::Civilian, open + foe);
        p.g.take(Body::Unit(u));
        p.g.fresh_look = false;
        (p.camera.fps_yaw, p.camera.fps_pitch) = (0.0, -0.12);
        (u, h)
    };
    let (u, h) = drive(&mut p, UnitKind::Leaper, ahead);
    p.click(MouseButton::Right);
    p.run(30);
    assert!(p.g.units[u].pos.y > open.y + 1.5 && p.g.humans[h].hp < HumanRole::Civilian.max_hp());

    let (_, h) = drive(&mut p, UnitKind::Brute, ahead);
    p.click(MouseButton::Right);
    p.run(40);
    assert_eq!(p.g.humans[h].state, HumanState::Dead);

    let clouds = p.g.spores.len();
    drive(&mut p, UnitKind::Spitter, Vec2::new(0.0, 9.0));
    p.click(MouseButton::Right);
    assert!(p.g.spores.len() > clouds);

    p.g.humans.clear();
    let (u, h) = drive(&mut p, UnitKind::Abductor, Vec2::new(0.0, 1.8));
    p.click(MouseButton::Right);
    assert_eq!((p.g.units[u].carrying, p.g.humans[h].state), (Some(h), HumanState::Grabbed(Some(u))));
    p.camera.fps_yaw = std::f32::consts::FRAC_PI_2;
    p.hold(KeyCode::KeyW, 200);
    assert!(matches!(p.g.humans[h].state, HumanState::Cocooned { .. }), "{:?}", p.g.humans[h].state);
}

#[test]
fn clicks_boxes_and_groups_select() {
    let mut p = Play::new();
    let open = p.clearing();
    p.put(open + Vec2::new(0.0, -6.0));
    let a = p.unit(UnitKind::Leaper, open + Vec2::new(-3.0, 0.0));
    let b = p.unit(UnitKind::Leaper, open + Vec2::new(3.0, 0.0));
    let c = p.unit(UnitKind::Brute, open + Vec2::new(0.0, 4.0));
    p.tap(KeyCode::KeyV);
    p.g.rts_focus = open;
    p.run(60);
    let at = |p: &Play, i: usize| Vec3::new(p.g.units[i].pos.x, p.g.units[i].y + 0.8, p.g.units[i].pos.y);
    let marked = |p: &Play| [a, b, c].map(|i| p.g.units[i].selected);

    p.tap(KeyCode::F2);
    let q = at(&p, a);
    p.click_on(MouseButton::Left, q);
    assert_eq!(marked(&p), [true, false, false]);
    p.run(30);
    p.input.handle_key(KeyCode::ShiftLeft, true);
    let q = at(&p, c);
    p.click_on(MouseButton::Left, q);
    assert_eq!(marked(&p), [true, false, true]);
    p.run(30);
    let q = at(&p, a);
    p.click_on(MouseButton::Left, q);
    assert_eq!(marked(&p), [false, false, true]);
    p.input.handle_key(KeyCode::ShiftLeft, false);
    // Group 2 is the brute.
    p.input.handle_key(KeyCode::ControlLeft, true);
    p.tap(KeyCode::Digit2);
    p.input.handle_key(KeyCode::ControlLeft, false);
    p.run(30);
    let q = at(&p, a);
    p.click_on(MouseButton::Left, q);
    p.click_on(MouseButton::Left, q);
    assert_eq!(marked(&p), [true, true, false], "two clicks take the kind");
    p.tap(KeyCode::Digit2);
    assert_eq!(marked(&p), [false, false, true]);
    // A box around everything.
    p.input.handle_cursor_moved(20.0, 20.0);
    p.input.handle_mouse_button(MouseButton::Left, true);
    p.run(1);
    p.input.handle_cursor_moved(SCREEN.x - 20.0, SCREEN.y - 20.0);
    p.run(1);
    p.input.handle_mouse_button(MouseButton::Left, false);
    p.run(1);
    assert_eq!(marked(&p), [true; 3]);
    p.tap(KeyCode::F2);
    assert_eq!(p.g.selected_count(), 0);
    p.tap(KeyCode::F1);
    assert_eq!(p.g.selected_count(), 4);
}

#[test]
fn a_right_click_means_what_it_points_at() {
    let mut p = Play::new();
    let open = p.clearing();
    p.put(open + Vec2::new(0.0, -7.0));
    let u = p.unit(UnitKind::Leaper, open);
    let foe = p.person(HumanRole::Civilian, open + Vec2::new(6.0, 0.0));
    let place = Vec3::new(open.x - 6.0, 0.0, open.y);
    p.g.leave_corpse(CorpseKind::Animal(WildlifeKind::Cow), place, 0.0);
    let id = p.g.corpses[0].id;
    p.g.set_command(true);
    p.g.rts_focus = open;
    p.run(1);
    let what = |p: &Play, at: Vec3| p.g.pointed(&p.camera, p.camera.world_to_screen01(at).unwrap() * SCREEN, SCREEN);
    let h = p.g.humans[foe].pos;
    assert_eq!(what(&p, Vec3::new(h.x, p.g.humans[foe].y + 1.0, h.y)), Some(Pointed::Foe(foe)));
    assert_eq!(what(&p, place + Vec3::Y * 0.3), Some(Pointed::Corpse(id)));
    let far = Vec3::new(open.x, amoeba_height(open.x, open.y + 9.0), open.y + 9.0);
    match what(&p, far) {
        Some(Pointed::Ground(q)) => assert!(q.distance(Vec2::new(far.x, far.z)) < 0.3),
        other => panic!("{other:?}"),
    }
    p.g.select(Body::Unit(u), true);
    for (what, alive, want) in [
        (Pointed::Foe(foe), false, Order::Attack(foe)),
        (Pointed::Foe(foe), true, Order::Capture(foe)),
        (Pointed::Corpse(id), false, Order::Eat(id)),
        (Pointed::Ground(open), false, Order::Move(open)),
    ] {
        p.g.order_at(what, alive);
        assert_eq!(p.g.units[u].order, Some(want));
    }
}
