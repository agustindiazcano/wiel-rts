//! Command view (`V`): panning, selection, groups and orders.

use super::*;

/// Pixels around somebody that count as pointing at them, on a screen 1080 high.
const PICK: f32 = 34.0;
/// Pixels that the mouse can move during a click.
const CLICK: f32 = 8.0;
const DOUBLE: f32 = 0.35;
/// Groups of `Ctrl` + 1 to 5.
pub const GROUPS: usize = 5;
const DIGITS: [KeyCode; GROUPS] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5];

/// Who is in a group, one bit each. Whoever comes after the 128 first ones cannot be in any.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Group {
    units: u128,
    hosts: u128,
    alpha: bool,
}

/// What the cursor points at.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Pointed {
    Own(Body),
    /// Index in `humans`.
    Foe(usize),
    /// `Corpse::id`.
    Corpse(u32),
    Ground(Vec2),
}

impl Group {
    pub(super) fn forget_unit(&mut self, i: usize) {
        self.units &= !bit(i);
    }
}

fn bit(i: usize) -> u128 {
    if i < 128 { 1 << i } else { 0 }
}

impl AmoebaGame {
    pub fn is_selected(&self, body: Body) -> bool {
        match body {
            Body::Alpha => self.alpha_selected,
            Body::Unit(i) => self.units[i].selected,
            Body::Host(i) => matches!(self.humans[i].state, HumanState::Infected { selected: true, .. }),
        }
    }

    pub fn select(&mut self, body: Body, on: bool) {
        match body {
            Body::Alpha => self.alpha_selected = on,
            Body::Unit(i) => self.units[i].selected = on && self.units[i].alive,
            Body::Host(i) => if let HumanState::Infected { selected, .. } = &mut self.humans[i].state {
                *selected = on;
            },
        }
    }

    /// The `k`-th of ours that can take orders: the Alpha, the strains and the infected.
    fn own(&self, k: usize) -> Option<Body> {
        match k.checked_sub(1) {
            None => Some(Body::Alpha),
            Some(k) if k < self.units.len() => self.units[k].alive.then_some(Body::Unit(k)),
            Some(k) => {
                let h = k - self.units.len();
                self.humans.get(h).filter(|h| matches!(h.state, HumanState::Infected { .. })).map(|_| Body::Host(h))
            }
        }
    }

    fn all(&self) -> usize {
        1 + self.units.len() + self.humans.len()
    }

    pub fn select_all(&mut self, on: bool) {
        for k in 0..self.all() {
            if let Some(b) = self.own(k) {
                self.select(b, on);
            }
        }
    }

    /// Everybody of the same kind as `body`.
    pub fn select_like(&mut self, body: Body) {
        for k in 0..self.all() {
            let Some(b) = self.own(k) else { continue };
            let same = match (b, body) {
                (Body::Unit(a), Body::Unit(b)) => self.units[a].kind == self.units[b].kind,
                (Body::Host(_), Body::Host(_)) | (Body::Alpha, Body::Alpha) => true,
                _ => false,
            };
            if same {
                self.select(b, true);
            }
        }
    }

    pub fn selected_count(&self) -> usize {
        (0..self.all()).filter_map(|k| self.own(k)).filter(|&b| self.is_selected(b)).count()
    }

    /// Middle of the body of one of ours.
    fn middle(&self, body: Body) -> Vec3 {
        match body {
            Body::Alpha => Vec3::new(self.pos.x, self.feet + 0.4, self.pos.y),
            Body::Unit(i) => Vec3::new(self.units[i].pos.x, self.units[i].y + 0.8, self.units[i].pos.y),
            Body::Host(i) => Vec3::new(self.humans[i].pos.x, self.humans[i].y + 1.0, self.humans[i].pos.y),
        }
    }

    pub fn save_group(&mut self, g: usize) {
        let mut group = Group { alpha: self.alpha_selected, ..Group::default() };
        for i in (0..self.units.len()).filter(|&i| self.units[i].alive && self.units[i].selected) {
            group.units |= bit(i);
        }
        for i in (0..self.humans.len()).filter(|&i| self.is_selected(Body::Host(i))) {
            group.hosts |= bit(i);
        }
        self.groups[g] = group;
    }

    pub fn call_group(&mut self, g: usize) {
        let group = self.groups[g];
        for k in 0..self.all() {
            let Some(b) = self.own(k) else { continue };
            let on = match b {
                Body::Alpha => group.alpha,
                Body::Unit(i) => group.units & bit(i) != 0,
                Body::Host(i) => group.hosts & bit(i) != 0,
            };
            self.select(b, on);
        }
    }

    /// Order for one of ours. `None` leaves it to its instincts.
    pub fn command(&mut self, body: Body, order: Option<Order>) {
        // The body under control does what the player does.
        if !self.rts && self.body() == body {
            return;
        }
        match body {
            Body::Alpha => self.alpha_order = order,
            Body::Unit(i) => {
                let u = &mut self.units[i];
                u.order = order;
                u.capture_mode = match order {
                    Some(Order::Capture(_)) => true,
                    Some(Order::Attack(_)) => false,
                    _ => u.capture_mode,
                };
            }
            Body::Host(i) => if let HumanState::Infected { order: o, .. } = &mut self.humans[i].state {
                *o = order;
            },
        }
    }

    /// Order for everybody selected. Those who only go somewhere keep a distance from each other.
    pub fn command_selected(&mut self, order: Option<Order>) -> usize {
        let mut n = 0;
        if let Some(Order::Dig(p)) = order {
            // One is enough to open a tunnel: the closest.
            let one = (0..self.all()).filter_map(|k| self.own(k)).filter(|&b| self.is_selected(b)).min_by(|&a, &b| {
                let far = |b| { let m = self.middle(b); Vec2::new(m.x, m.z).distance(p) };
                far(a).total_cmp(&far(b))
            });
            if let Some(b) = one {
                self.command(b, order);
            }
            return one.is_some() as usize;
        }
        for k in 0..self.all() {
            let Some(b) = self.own(k).filter(|&b| self.is_selected(b)) else { continue };
            let place = match order {
                // A sunflower: the first one goes to the point, and the others around it.
                Some(Order::Move(p)) => Some(Order::Move((p + Vec2::from_angle(n as f32 * 2.4) * 1.7 * (n as f32).sqrt()).clamp(Vec2::splat(-ARENA + 2.0), Vec2::splat(ARENA - 2.0)))),
                _ => order,
            };
            self.command(b, place);
            n += 1;
        }
        n
    }

    /// Who or what is under the cursor.
    pub fn pointed(&self, camera: &TacticalCamera, mouse: Vec2, screen: Vec2) -> Option<Pointed> {
        let reach = PICK * screen.y / 1080.0;
        let far = |p: Vec3| camera.world_to_screen01(p).map(|s| (Vec2::new(s.x, s.y) * screen).distance(mouse)).filter(|d| *d < reach);
        let mut best: Option<(f32, Pointed)> = None;
        let mut see = |p: Vec3, what: Pointed| {
            if let Some(d) = far(p).filter(|d| best.map_or(true, |b| *d < b.0)) {
                best = Some((d, what));
            }
        };
        if self.layer == Layer::Surface {
            for b in (0..self.all()).filter_map(|k| self.own(k)) {
                see(self.middle(b), Pointed::Own(b));
            }
            for (i, h) in self.humans.iter().enumerate().filter(|(_, h)| h.state == HumanState::Alive) {
                see(Vec3::new(h.pos.x, h.y + 1.0, h.pos.y), Pointed::Foe(i));
            }
            for c in &self.corpses {
                see(c.pos + Vec3::Y * 0.3, Pointed::Corpse(c.id));
            }
        }
        if let Some((_, what)) = best {
            return Some(what);
        }
        let ray = camera.screen_to_ray(mouse.x, mouse.y, screen.x, screen.y);
        if ray.dir.y > -1e-3 {
            return None;
        }
        // The relief is gentle: the plane at the height of the last hit gets there in a few steps.
        let mut at = Vec2::ZERO;
        let mut level = if self.layer == Layer::Nest { NEST_POS.y } else { 0.0 };
        for _ in 0..5 {
            let hit = ray.origin + ray.dir * ((level - ray.origin.y) / ray.dir.y);
            at = Vec2::new(hit.x, hit.z);
            if self.layer == Layer::Surface {
                level = amoeba_height(at.x, at.y).max(0.0);
            }
        }
        Some(Pointed::Ground(at.clamp(Vec2::splat(-ARENA + 2.0), Vec2::splat(ARENA - 2.0))))
    }

    pub(super) fn update_rts_controls(&mut self, dt: f32, input: &InputState, camera: &TacticalCamera, screen: Vec2) {
        let key = |a, b| (input.is_key_down(a) || input.is_key_down(b)) as i32 as f32;
        let ctrl = input.is_key_down(KeyCode::ControlLeft) || input.is_key_down(KeyCode::ControlRight);
        let shift = input.is_key_down(KeyCode::ShiftLeft) || input.is_key_down(KeyCode::ShiftRight);

        // Q and E turn the view, the wheel comes closer, and the keys slide it as it is seen.
        self.rts_yaw += ((input.is_key_down(KeyCode::KeyQ) as i32 - input.is_key_down(KeyCode::KeyE) as i32) as f32) * 1.6 * dt;
        let fwd = Vec2::new(self.rts_yaw.sin(), self.rts_yaw.cos());
        let right = Vec2::new(-fwd.y, fwd.x);
        let pan = fwd * (key(KeyCode::KeyW, KeyCode::ArrowUp) - key(KeyCode::KeyS, KeyCode::ArrowDown))
            + right * (key(KeyCode::KeyD, KeyCode::ArrowRight) - key(KeyCode::KeyA, KeyCode::ArrowLeft));
        let pace = self.rts_zoom.clamp(14.0, 150.0) * if shift { 1.7 } else { 0.95 };
        if self.layer == Layer::Nest {
            let center = Vec2::new(NEST_POS.x, NEST_POS.z);
            self.rts_focus = center + (self.rts_focus + pan.normalize_or_zero() * pace * 0.45 * dt - center).clamp_length_max(NEST_RADIUS - 3.5);
        } else {
            self.rts_focus = (self.rts_focus + pan.normalize_or_zero() * pace * dt).clamp(Vec2::splat(-ARENA), Vec2::splat(ARENA));
        }
        if input.scroll_delta.abs() > 0.01 {
            self.rts_zoom = (self.rts_zoom * 0.88f32.powf(input.scroll_delta)).clamp(14.0, 150.0);
        }
        if input.is_key_just_pressed(KeyCode::Space) {
            let first = (0..self.all()).filter_map(|k| self.own(k)).find(|&b| self.is_selected(b)).unwrap_or(Body::Alpha);
            let m = self.middle(first);
            if self.layer == Layer::Surface {
                self.rts_focus = Vec2::new(m.x, m.z);
            }
        }

        if input.is_key_just_pressed(KeyCode::F1) {
            self.select_all(true);
        }
        if input.is_key_just_pressed(KeyCode::F2) {
            self.select_all(false);
        }
        // With the evolution menu open the numbers are its rows.
        if !self.menu_open {
            for (g, &k) in DIGITS.iter().enumerate() {
                if input.is_key_just_pressed(k) {
                    if ctrl {
                        self.save_group(g);
                        self.push_notice("GROUP SAVED");
                    } else {
                        self.call_group(g);
                    }
                }
            }
        }

        // Selection: a click, two clicks for the same kind, or a box.
        self.since_click += dt;
        if input.left_just_pressed {
            self.drag_start = Some(input.mouse_pos);
        }
        if !input.left_down {
            if let Some(start) = self.drag_start.take() {
                self.pick(start, input.mouse_pos, shift, camera, screen);
            }
        }

        if self.right_click {
            if let Some(what) = self.pointed(camera, input.mouse_pos, screen) {
                self.order_at(what, self.capture_order || shift);
            }
        }
        if input.is_key_just_pressed(KeyCode::KeyN) && self.layer == Layer::Surface {
            if let Some(Pointed::Ground(p)) = self.pointed(camera, input.mouse_pos, screen) {
                let sent = self.command_selected(Some(Order::Dig(p)));
                self.push_notice(if sent > 0 { "ORDER: DIG A TUNNEL MOUTH" } else { "SELECT WHO DIGS FIRST" });
            }
        }
        if input.is_key_just_pressed(KeyCode::KeyG) {
            self.capture_order = !self.capture_order;
            self.push_notice(if self.capture_order { "RIGHT CLICK ON PEOPLE: CAPTURE ALIVE" } else { "RIGHT CLICK ON PEOPLE: ATTACK" });
        }
        if input.is_key_just_pressed(KeyCode::KeyH) {
            let around = self.pos;
            self.command_selected(Some(Order::Move(around)));
            self.push_notice("ORDER: REGROUP AROUND THE ALPHA");
        }
        if input.is_key_just_pressed(KeyCode::KeyX) {
            self.command_selected(None);
            self.push_notice("ORDER: STOP");
        }
    }

    /// Selection from `start` to `end`, in pixels.
    fn pick(&mut self, start: Vec2, end: Vec2, add: bool, camera: &TacticalCamera, screen: Vec2) {
        if start.distance(end) < CLICK {
            let hit = match self.pointed(camera, end, screen) {
                Some(Pointed::Own(b)) => Some(b),
                _ => None,
            };
            let twice = self.since_click < DOUBLE;
            self.since_click = 0.0;
            match hit {
                Some(b) if twice => self.select_like(b),
                Some(b) if add => self.select(b, !self.is_selected(b)),
                _ if add => {}
                hit => {
                    self.select_all(false);
                    if let Some(b) = hit {
                        self.select(b, true);
                    }
                }
            }
            return;
        }
        let (lo, hi) = (start.min(end), start.max(end));
        for k in 0..self.all() {
            let Some(b) = self.own(k) else { continue };
            let inside = camera.world_to_screen01(self.middle(b)).is_some_and(|s| {
                let p = Vec2::new(s.x, s.y) * screen;
                p.cmpge(lo).all() && p.cmple(hi).all()
            });
            if inside || !add {
                self.select(b, inside);
            }
        }
    }

    /// What a right click on something means.
    pub fn order_at(&mut self, what: Pointed, alive: bool) {
        let (order, text) = match what {
            Pointed::Ground(p) => (Order::Move(p), "ORDER: MOVE"),
            Pointed::Own(b) => {
                let m = self.middle(b);
                (Order::Move(Vec2::new(m.x, m.z)), "ORDER: REGROUP")
            }
            Pointed::Corpse(id) => (Order::Eat(id), "ORDER: EAT THE CORPSE"),
            Pointed::Foe(i) if alive => (Order::Capture(i), "ORDER: CAPTURE ALIVE"),
            Pointed::Foe(i) => (Order::Attack(i), "ORDER: ATTACK"),
        };
        if self.command_selected(Some(order)) > 0 {
            self.push_notice(text);
        }
    }
}
