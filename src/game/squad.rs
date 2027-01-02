//! How the squad thinks. Each soldier has goals of its own and picks the most urgent one; over
//! them, a coordinator hands out targets and lets only some of them move while the rest fire.
//!
//! The split comes from the AI of F.E.A.R. (Orkin, GDC 2006): get to cover, advance from cover to
//! cover and cover each other are simple orders, and flanks and retreats come out of them. There is
//! no planner here: the list of goals is short, so an ordered list does the same job.

use glam::{Vec2, Vec3};

pub mod arsenal;
pub mod evade;
pub mod follow;
mod grenades;

use evade::Biters;

use crate::game::allies::{ALLY_ROOF, ALLY_ROOF_RANGE, Ally, Leader, Role};
use crate::game::ballistics::Zone;
use crate::game::cover::{self, Search, Spot};
use crate::game::models::terrain_height;
use crate::game::nav::Nav;
use crate::game::player::Stance;
use crate::game::senses;
use crate::game::weapons::WeaponKind;
use crate::game::world::World;
use crate::game::zombie::{ZombieKind, ZombieManager};

/// Seconds between two searches for a target, and between two decisions.
const LOOK: f32 = 0.18;
const THINK: f32 = 0.35;
/// Searches for cover of the whole squad in one frame.
const SEARCHES: u32 = 2;
/// How far from the player soldiers take cover: from bullets, and from what comes to bite.
const LEASH: f32 = 13.0;
const SHORT_LEASH: f32 = 10.0;
/// The same around a place they were ordered to.
const POST_LEASH: f32 = 4.0;
/// Seconds before the moving and covering teams exchange roles.
const BOUND: f32 = 2.8;
/// Faster than this the player is going somewhere, and the squad with them.
const PACE: f32 = 2.4;
/// What it costs, in meters, to go around something to get to cover.
const AROUND: f32 = 5.0;
/// Whoever is this close is fought standing, on the spot.
const CLOSE: f32 = 7.0;
/// How far a soldier gives ground from the player, and from a place they were ordered to.
const YIELD: f32 = 16.0;
const POST_YIELD: f32 = 7.0;
/// Whoever stands between the player and a chaser lets it come this close.
const GUARD_COMFORT: f32 = 3.0;
/// Seconds without hostiles after which the squad leaves its cover.
const CALM: f32 = 4.0;
/// And this long until they leave their cover.
const LULL: f32 = 20.0;
/// Seconds that somebody has to be on the open side of a cover for it to be left.
const FLANKED: f32 = 2.5;
/// Hostiles this close to the player that go after them are the first to be shot.
const CHASE: f32 = 15.0;
/// Seconds that a message stays on the screen.
pub const CALL_TIME: f32 = 4.5;

/// What a soldier is doing, from the least to the most urgent.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    /// Next to the player, or in the place it was sent to.
    Escort,
    /// Behind something, shooting between bursts of the enemy.
    Cover,
    /// Running from one cover to another that is closer.
    Advance,
    /// Running to cover.
    Dash,
    /// Between the player and whoever chases them.
    Guard,
    /// Giving ground to what only bites, without letting it out of its sights.
    Evade,
    /// Too close and with nowhere to go: it fights standing.
    Melee,
}

impl Goal {
    pub fn name(self) -> &'static str {
        match self {
            Goal::Escort => "escort",
            Goal::Cover => "cover",
            Goal::Advance => "advance",
            Goal::Dash => "dash",
            Goal::Guard => "guard",
            Goal::Evade => "evade",
            Goal::Melee => "melee",
        }
    }

    pub(crate) fn moves(self) -> bool {
        matches!(self, Goal::Advance | Goal::Dash)
    }
}

/// What one soldier has in mind.
#[derive(Copy, Clone, Debug)]
pub struct Brain {
    pub goal: Goal,
    pub spot: Option<Spot>,
    /// Hostile it shoots at, and where that one was: entries of the list change places.
    pub target: Option<usize>,
    target_at: Vec2,
    /// Player-designated priority target (focus fire order in RTS).
    pub focus: Option<usize>,
    pub focus_at: Vec2,
    look: f32,
    think: f32,
    /// How much fire it takes, from 0 to 1.
    pub pressure: f32,
    pub return_fire: f32,
    pub supporting: bool,
    /// Temporary shelter along the route. The destination stays in the order.
    interim: bool,
    /// Seconds in the present goal.
    since: f32,
    /// Time of the cycle of showing up and hiding behind cover.
    beat: f32,
    /// Seconds it stays up because it could not shoot from lower.
    rise: f32,
    /// The player chose its posture or its place behind cover.
    pub manual: bool,
    pub posted: bool,
    /// The place that the player chose for it. Whatever takes it away from there, it goes back while that order lasts.
    pub place: Option<Spot>,
    /// It was told to stay where it is.
    pub hold: bool,
    /// It may go up to a closer cover without an order.
    pub free: bool,
    /// Its cover does not hide it from the threat, and for how many seconds.
    flanked: bool,
    flank: f32,
    /// Where it stays while the player is in reach, with its height; `None` for whoever goes along step by step.
    pub post: Option<Vec3>,
    /// Where it was the last time its post was looked at.
    seen: Vec2,
    /// Called back to the player.
    pub summoned: bool,
    /// Something changed next to its cover.
    shaken: bool,
    /// Where it wants to be, when it is not where the order or the formation say.
    pub go: Option<Vec2>,
    pub up: bool,
    /// Leans to a side without a spot of cover, as at the edge of a door.
    pub lean: f32,
    /// Seconds until it may throw another grenade.
    toss: f32,
    /// Turned around and running from somebody on its heels.
    pub flees: bool,
}

impl Default for Brain {
    fn default() -> Self {
        Self {
            goal: Goal::Escort, spot: None, target: None, target_at: Vec2::ZERO, focus: None, focus_at: Vec2::ZERO, look: 0.0, think: 0.0, pressure: 0.0, return_fire: 0.0, supporting: false, interim: false, since: 0.0, beat: 0.0,
            rise: 0.0, manual: false, posted: false, place: None, hold: false, free: false, flanked: false, flank: 0.0, post: None, seen: Vec2::ZERO, summoned: false, shaken: false, go: None, up: false, lean: 0.0, toss: 3.0, flees: false,
        }
    }
}

impl Brain {
    /// It could not shoot in the posture it had.
    pub fn blocked(&mut self) {
        self.rise = 1.6;
    }

    pub fn leave_cover(&mut self) {
        self.interim = false;
        self.supporting = false;
        (self.spot, self.posted, self.go) = (None, false, None);
        if self.goal != Goal::Guard {
            self.goal = Goal::Escort;
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Say {
    Contact,
    Moving,
    Suppressing,
    Reloading,
    CoveringYou,
    BehindYou,
    TakingFire,
    FallingBack,
    FragOut,
    Grenade,
    Stacking,
    Stacked,
    Breaching,
    RoomClear,
    NoCover,
    Advancing,
    ManDown,
    OnMyWay,
    Clear,
    Quiet,
    Spotted,
    Dragging,
    Carrying,
    Aboard,
    Shock,
    Raised,
    Pinned,
    NeedAmmo,
    HereAmmo,
    Resupplied,
    Abducted,
    Cocooned,
}

impl Say {
    const COUNT: usize = 32;

    /// The font of the HUD has no apostrophe.
    pub fn text(self) -> &'static str {
        match self {
            Say::Contact => "CONTACT!",
            Say::Moving => "MOVING TO COVER!",
            Say::Suppressing => "GO! KEEPING THEM DOWN!",
            Say::Reloading => "RELOADING, COVER ME!",
            Say::CoveringYou => "GOT YOU COVERED!",
            Say::BehindYou => "BEHIND YOU! KEEP MOVING, WE HOLD THEM!",
            Say::TakingFire => "TAKING FIRE!",
            Say::FallingBack => "TOO CLOSE! FALLING BACK!",
            Say::FragOut => "FRAG OUT!",
            Say::Grenade => "GRENADE! GET AWAY!",
            Say::Stacking => "STACK UP ON THAT DOOR!",
            Say::Stacked => "IN POSITION, READY TO GO",
            Say::Breaching => "FLASHBANG OUT! GO, GO, GO!",
            Say::RoomClear => "ROOM CLEAR!",
            Say::NoCover => "NOWHERE TO GO!",
            Say::Advancing => "MOVING UP!",
            Say::ManDown => "MAN DOWN! MEDIC!",
            Say::OnMyWay => "ON MY WAY!",
            Say::Clear => "ALL CLEAR.",
            Say::Quiet => "GOING QUIET.",
            Say::Spotted => "THEY SAW US! WEAPONS FREE!",
            Say::Dragging => "I GOT YOU! HANG ON!",
            Say::Carrying => "WOUNDED ON MY BACK! COVER US!",
            Say::Aboard => "WOUNDED ABOARD!",
            Say::Shock => "STAND CLEAR! WE HAVE A PULSE!",
            Say::Raised => "ON YOUR FEET MARINE!",
            Say::Pinned => "GET IT OFF ME! HELP!",
            Say::NeedAmmo => "LOW ON AMMO! NEED A MAG!",
            Say::HereAmmo => "CATCH! MAG OUT!",
            Say::Resupplied => "GRABBED SUPPLIES!",
            Say::Abducted => "THEY ARE DRAGGING HIM AWAY! STOP THEM!",
            Say::Cocooned => "MARINE COCOONED! GET HIM OUT!",
        }
    }

    /// Seconds before anybody says the same again.
    fn rest(self) -> f32 {
        match self {
            Say::Contact | Say::Clear => 14.0,
            Say::Reloading | Say::CoveringYou | Say::NeedAmmo | Say::HereAmmo | Say::Resupplied => 9.0,
            Say::Pinned | Say::Abducted | Say::Cocooned => 2.5,
            Say::Quiet | Say::ManDown | Say::Dragging | Say::Carrying | Say::Aboard | Say::Shock | Say::Stacking | Say::Stacked | Say::Breaching | Say::RoomClear => 1.0,
            _ => 7.0,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Call {
    pub who: Role,
    pub say: Say,
    pub age: f32,
}

/// What the whole squad knows.
#[derive(Clone, Debug)]
pub struct Squad {
    /// Last messages, the newest first.
    pub calls: [Option<Call>; 4],
    /// Messages of this update, until they are heard.
    pub fresh: u32,
    pub sequence: u32,
    rest: [f32; Say::COUNT],
    /// Seconds since somebody last had a target.
    pub calm: f32,
    /// The hostile that worries them most, and whether they shoot back.
    pub threat: Option<Vec2>,
    pub armed: bool,
    /// Somebody chases the player.
    pub chased: Option<Vec2>,
    chase_look: f32,
    /// Seconds until somebody else moves up.
    advance: f32,
    bound: f32,
    /// Seconds until anybody throws another grenade, and where one of the enemy is about to blow up.
    toss: f32,
    pub grenade: Option<Vec2>,
    searches: u32,
    starved: bool,
    /// Where the player was, and how fast they go.
    leader_was: Vec2,
    pace: f32,
    /// Unseen: nobody shoots until they are found.
    pub stealth: bool,
    pub found: bool,
    /// What those without an order do when the player goes away, and how far is away.
    pub follow: follow::Follow,
    /// The player chose it, instead of the map.
    pub chosen: bool,
    pub reach: f32,
    /// Changes of the map already looked at.
    heeded: u32,
    taken: [Vec2; 32],
}

impl Default for Squad {
    fn default() -> Self {
        Self {
            calls: [None; 4], fresh: 0, sequence: 0, rest: [0.0; Say::COUNT], calm: 60.0, threat: None, armed: false, chased: None, chase_look: 0.0,
            advance: 6.0, bound: 0.0, toss: 4.0, grenade: None, searches: 0, starved: false, leader_was: Vec2::ZERO, pace: 0.0, stealth: false, found: false, follow: follow::Follow::default(), chosen: false, reach: follow::REACHES[1], heeded: 0, taken: [Vec2::INFINITY; 32],
        }
    }
}

/// Weapons that gain most from a rest on the ground.
fn is_steady(w: WeaponKind) -> bool {
    w.is_heavy() || w.is_scoped()
}

impl Squad {
    pub fn say(&mut self, who: Role, say: Say) -> bool {
        if self.rest[say as usize] > 0.0 {
            return false;
        }
        self.rest[say as usize] = say.rest();
        self.calls.rotate_right(1);
        self.calls[0] = Some(Call { who, say, age: 0.0 });
        self.fresh += 1;
        self.sequence = self.sequence.wrapping_add(1);
        true
    }

    /// The player goes at a walk, or stands.
    pub fn leader_strolls(&self) -> bool {
        self.pace < crate::game::gait::WALK * 1.25
    }

    /// Whether the squad keeps its fire.
    pub fn holds_fire(&self) -> bool {
        self.stealth && !self.found
    }

    /// Before the soldiers move: what everybody knows, a target for each one, and what they do.
    pub fn plan(&mut self, dt: f32, allies: &mut [Ally], leader: Leader, world: &World, zombies: &ZombieManager, nav: &Nav, beach: Option<f32>) {
        self.fresh = 0;
        self.searches = SEARCHES;
        self.calm += dt;
        self.advance -= dt;
        self.bound = (self.bound + dt) % (2.0 * BOUND);
        self.toss -= dt;
        let pace = leader.pos.distance(self.leader_was) / dt.max(1e-3);
        self.leader_was = leader.pos;
        // A jump is not a run: maps and tests move the player at once.
        self.pace += (if pace < 20.0 { pace } else { 0.0 } - self.pace) * (1.0 - (-3.0 * dt).exp());
        self.rest.iter_mut().for_each(|t| *t = (*t - dt).max(0.0));
        for c in &mut self.calls {
            if let Some(call) = c {
                call.age += dt;
                if call.age > CALL_TIME {
                    *c = None;
                }
            }
        }
        let found = self.stealth && zombies.alarmed;
        if found && !self.found {
            if let Some(a) = allies.iter().find(|a| a.ready()) {
                self.say(a.role, Say::Spotted);
            }
        }
        self.found = found;
        self.chase_look -= dt;
        if self.chase_look <= 0.0 {
            self.chase_look = 0.15;
            self.watch_leader(allies, leader, zombies);
        }
        for i in 0..allies.len() {
            self.aim(i, dt, allies, leader, world, zombies, beach);
        }
        self.weigh_threat(allies, leader, zombies);
        self.heed_changes(allies, world);
        self.hold_posts(allies, leader, world, nav);
        // When the player is swimming or diving, followers (Close or Bounds) leave land posts to swim along.
        let leader_swimming = world
            .water_sample(leader.pos)
            .is_some_and(|w| w.swimmable && w.depth >= 0.85 && leader.y < w.surface_y - 0.50);
        if self.follow != follow::Follow::Stay {
            for a in allies.iter_mut() {
                if a.ready() && a.order_pos.is_none() && (leader_swimming || a.stance.is_swimming()) {
                    a.brain.post = None;
                    a.brain.leave_cover();
                }
            }
        }
        for i in 0..allies.len() {
            self.decide(i, dt, allies, leader, world, zombies, nav);
            self.consider_grenade(i, dt, allies, leader, world, zombies);
        }
    }

    /// Who goes after the player.
    fn watch_leader(&mut self, allies: &[Ally], leader: Leader, zombies: &ZombieManager) {
        let mut close: Option<(f32, Vec2)> = None;
        if leader.health > 0.0 {
            zombies.for_each_within(leader.pos, CHASE, |i, d| {
                if zombies.kind_of(i) != ZombieKind::Soldier && zombies.known(i) && zombies.level_at(i, Vec3::new(leader.pos.x, leader.y, leader.pos.y)) && chases(zombies, i, leader.pos, d) && close.is_none_or(|c| d < c.0) {
                    close = Some((d, zombies.position(i)));
                }
            });
        }
        let was = self.chased.is_some();
        self.chased = close.map(|c| c.1);
        if self.chased.is_some() && !was && !self.holds_fire() {
            if let Some(a) = allies.iter().filter(|a| a.ready()).min_by(|a, b| a.pos.distance_squared(leader.pos).total_cmp(&b.pos.distance_squared(leader.pos))) {
                self.say(a.role, if close.is_some_and(|c| c.0 < 7.0) { Say::BehindYou } else { Say::CoveringYou });
            }
        }
    }

    /// Chooses whom soldier `i` shoots at.
    fn aim(&mut self, i: usize, dt: f32, allies: &mut [Ally], leader: Leader, world: &World, zombies: &ZombieManager, beach: Option<f32>) {
        let a = &allies[i];
        let mut b = a.brain;
        b.look -= dt;
        // Clear stale focus-fire target if dead or moved away from its slot.
        if let Some(f) = b.focus {
            if !zombies.is_alive(f) || zombies.position(f).distance_squared(b.focus_at) > 9.0 {
                b.focus = None;
            } else {
                b.focus_at = zombies.position(f);
            }
        }
        // Bodies move little in a frame: farther than that, somebody else took its place in the list.
        let same = b.target.filter(|&t| zombies.is_alive(t) && zombies.position(t).distance_squared(b.target_at) < 1.0);
        if b.target.is_some() && same.is_none() {
            b.look = 0.0;
        }
        b.target = same;
        if !a.ready() {
            b.target = None;
        } else if b.look <= 0.0 {
            // With nobody in sight it looks around more often.
            b.look = if same.is_some() { LOOK } else { LOOK * 0.4 };
            let s = senses::soldier(a.weapon);
            let mut sight = beach.unwrap_or(s.sight);
            // From high up they see farther.
            let above = world.city.is_some() && (a.lift > ALLY_ROOF || world.indoors(a.feet()));
            if above {
                // From a roof the whole street is in reach.
                sight = sight.hypot(a.lift * 1.5).min(ALLY_ROOF_RANGE.max(s.sight));
            } else if a.lift > 2.5 {
                sight *= 1.3;
            }
            let eye = a.feet() + Vec3::Y * (1.5 - 0.42 * a.crouch - 1.1 * a.prone);
            let ahead = a.forward_xz();
            // In a fight everybody calls out what they see, so nobody only looks ahead.
            let warned = self.calm < 3.0;
            const TRIED: usize = 5;
            let mut best = [(f32::INFINITY, usize::MAX); TRIED];
            zombies.for_each_within(a.pos, sight, |h, d| {
                let at = zombies.position(h);
                // Behind the smoke of a grenade there is nobody, unless they touch.
                if d > 3.0 && zombies.hazy(a.pos, at) {
                    return;
                }
                let heard = d < 11.0 && zombies.velocity(h).length_squared() > 0.5;
                if !(warned || heard || above || beach.is_some() || senses::in_view(&s, ahead, at - a.pos, d)) {
                    return;
                }
                let mut score = d;
                // Spread the fire, but not when they are on top of somebody.
                let shared = allies.iter().enumerate().filter(|(k, o)| *k != i && o.brain.target == Some(h)).count().min(3);
                score += 4.0 * shared as f32;
                let near = at.distance(leader.pos);
                if near < CHASE && chases(zombies, h, leader.pos, near) {
                    score -= 14.0 * (1.0 - near / CHASE) + 4.0;
                }
                if d < CLOSE {
                    score -= 12.0;
                }
                if zombies.is_pinning(h) || zombies.is_abducting(h) {
                    // Highest priority: rescue a pinned or abducted teammate immediately!
                    score -= 32.0;
                }
                if zombies.kind_of(h) == ZombieKind::Soldier {
                    score -= 4.0;
                }
                if Some(h) == same {
                    score -= 3.0;
                }
                if Some(h) == b.focus {
                    score -= 60.0;
                }
                if score < best[TRIED - 1].0 {
                    let at = best.partition_point(|n| n.0 <= score);
                    best.copy_within(at..TRIED - 1, at + 1);
                    best[at] = (score, h);
                }
            });
            b.target = best.iter().map(|n| n.1).filter(|&h| h != usize::MAX).find(|&h| {
                // Somebody kneeling behind cover also counts what they will see when they get up.
                let tall = a.feet() + Vec3::Y * 1.5;
                let eye = if b.spot.is_some() { tall } else { eye };
                world.in_sight(eye, zombies.aim_point(h, Zone::Torso)) || world.in_sight(eye, zombies.aim_point(h, Zone::Head))
            });
        }
        if let Some(t) = b.target {
            b.target_at = zombies.position(t);
            if self.calm > CALM && !self.holds_fire() {
                self.say(a.role, Say::Contact);
            }
            self.calm = 0.0;
        }
        allies[i].brain = b;
    }

    /// The closest target of all is what they hide from. Armed ones come first.
    fn weigh_threat(&mut self, allies: &[Ally], leader: Leader, zombies: &ZombieManager) {
        let mut best: Option<(f32, Vec2, bool)> = None;
        for t in allies.iter().filter_map(|a| a.brain.target) {
            let (at, armed) = (zombies.position(t), zombies.kind_of(t) == ZombieKind::Soldier);
            let d = at.distance(leader.pos) - if armed { 40.0 } else { 0.0 };
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, at, armed));
            }
        }
        if let Some((_, at, armed)) = best {
            (self.threat, self.armed) = (Some(at), armed);
        } else if self.calm > CALM {
            if self.threat.take().is_some() && !self.stealth && zombies.remaining_in_wave() == 0 {
                if let Some(a) = allies.iter().find(|a| a.ready()) {
                    self.say(a.role, Say::Clear);
                }
            }
        }
    }

    /// What soldier `i` does now, and in which posture.
    #[allow(clippy::too_many_arguments)]
    fn decide(&mut self, i: usize, dt: f32, allies: &mut [Ally], leader: Leader, world: &World, zombies: &ZombieManager, nav: &Nav) {
        let mut b = allies[i].brain;
        // Only an order keeps somebody in a place.
        b.hold &= allies[i].order_pos.is_some();
        b.place = b.place.filter(|_| allies[i].order_pos.is_some());
        b.return_fire = (b.return_fire - dt).max(0.0);
        b.pressure = (b.pressure - dt * 0.35).max(0.0);
        b.since += dt;
        b.beat += dt;
        b.flank = if b.flanked { b.flank + dt } else { 0.0 };
        b.rise = (b.rise - dt).max(0.0);
        b.think -= dt;
        let a = &allies[i];
        if !a.ready() || a.stance.is_swimming() || a.urgent_surface {
            b.supporting = false;
            (b.goal, b.spot, b.go, b.posted) = (Goal::Escort, None, None, false);
            allies[i].brain = b;
            return;
        }
        let anchor = a.anchor().unwrap_or(leader.pos);
        let foe_dist = b.target.map_or(f32::INFINITY, |t| zombies.position(t).distance(a.pos));
        let was = b.goal;
        let comfort = if b.goal == Goal::Guard { GUARD_COMFORT } else { evade::comfort(a.weapon) };
        let biters = Biters::around(zombies, a.feet(), a.lift, comfort + 4.0);
        // Somebody on its heels (or closing in while we sit in cover) does not wait for the next decision.
        let blast = self.grenade.is_some_and(|g| g.distance_squared(a.pos) < grenades::NEAR * grenades::NEAR);
        let rush_cover = matches!(b.goal, Goal::Cover | Goal::Dash | Goal::Advance) && biters.is_some_and(|c| evade::wants(&c, comfort, false));
        if (blast || rush_cover || biters.is_some_and(|c| evade::breaks(&c, false))) && !matches!(b.goal, Goal::Evade | Goal::Melee) {
            b.think = 0.0;
        }
        if b.think <= 0.0 {
            b.think = THINK;
            self.starved = false;
            let close = biters.filter(|c| evade::wants(c, comfort, b.goal == Goal::Evade));
            let risk = zombies.danger_at(a.feet(), world);
            self.choose(i, &mut b, allies, leader, anchor, close, risk, world, nav);
            // No search left in this frame: the first ones do not take the turn of the rest.
            if self.starved {
                b.think = 0.0;
            }
        }
        if b.goal != was {
            b.since = 0.0;
        }
        let a = &allies[i];

        // Where to go
        b.go = match b.goal {
            Goal::Dash | Goal::Advance | Goal::Cover => b.spot.map(|s| s.at),
            Goal::Guard => self.chased.map(|c| {
                // Shoulder to shoulder in front of whoever comes, without blocking the way of the player.
                let out = (c - leader.pos).normalize_or(Vec2::Y);
                let side = out.perp() * 1.7 * 1f32.copysign(out.perp().dot(a.pos - leader.pos));
                leader.pos + out * 2.2 + side
            }),
            // Chosen with the goal, and walked until the next decision
            Goal::Evade => b.go,
            _ => None,
        };
        b.flees = b.goal == Goal::Evade && (blast || a.breath.can_sprint() && biters.is_some_and(|c| evade::breaks(&c, b.flees)));
        if b.goal.moves() && b.spot.is_some_and(|s| s.at.distance_squared(a.pos) < 0.3) {
            (b.goal, b.since, b.beat) = (Goal::Cover, 0.0, 0.0);
        }

        // Behind cover: up to shoot, down to reload, when low HP under fire, or when bullets come close.
        if let Some(s) = b.spot.filter(|_| b.goal == Goal::Cover) {
            let hurt_duck = a.hp < a.max_hp * 0.40 && b.pressure > 0.28;
            let hidden = hurt_duck || self.armed && (b.pressure > 0.65 || !b.supporting && {
                // A share of the time up; the less, the more fire it takes.
                let cycle = 3.4;
                let up = 2.4 - 1.2 * b.pressure;
                (b.beat + i as f32 * 0.9) % cycle > up
            });
            b.up = a.may_fire() && b.target.is_some() && a.reload <= 0.0 && !hidden && !self.holds_fire();
            if !s.is_low() && b.up {
                b.go = Some(s.peek);
            }
        } else {
            b.up = false;
        }

        let speed = a.velocity().length();
        allies[i].brain = b;
        if allies[i].tied() && allies[i].pos.distance(leader.pos) > super::allies::LEFT_BEHIND && !self.stealth {
            allies[i].brain.manual = false;
        }
        if !allies[i].brain.manual {
            let stance = self.posture(&allies[i], &b, speed, foe_dist, leader, world, zombies);
            allies[i].stance = stance;
        }
        let a = &allies[i];
        if a.reload > 0.0 && a.reload_progress() < 0.1 && foe_dist < 40.0 {
            let role = a.role;
            if self.say(role, Say::Reloading) {
                if let Some(o) = allies.iter().enumerate().find(|(k, o)| *k != i && o.ready() && o.brain.target.is_some()) {
                    let role = o.1.role;
                    self.say(role, Say::CoveringYou);
                }
            }
        }
    }

    /// The most urgent goal that applies to soldier `i`.
    #[allow(clippy::too_many_arguments)]
    fn choose(&mut self, i: usize, b: &mut Brain, allies: &[Ally], leader: Leader, anchor: Vec2, biters: Option<Biters>, risk: f32, world: &World, nav: &Nav) {
        let a = &allies[i];
        if a.stance.is_swimming() || a.urgent_surface {
            b.leave_cover();
            return;
        }
        let ordered = a.order_pos.is_some();
        // Sent there or told to stay: it does not go far from it.
        let fixed = ordered || b.post.is_some() && self.follow == follow::Follow::Stay;
        let shaken = std::mem::take(&mut b.shaken);
        if b.spot.is_some_and(|s| s.is_vehicle() && !s.stands(world)) {
            b.leave_cover();
            b.place = None;
        }
        let was_supporting = b.supporting;
        b.supporting = false;
        // 0. A grenade of the enemy at its feet.
        if let Some(at) = self.grenade.filter(|g| g.distance_squared(a.pos) < grenades::NEAR * grenades::NEAR) {
            let away = Biters { nearest: 0.5, away: (a.pos - at).normalize_or(Vec2::Y) };
            b.go = evade::way_out(&away, a.feet(), a.pos, YIELD, nav);
            // Its cover waits for it: it goes back when the grenade is gone.
            b.goal = Goal::Evade;
            self.say(a.role, Say::Grenade);
            return;
        }
        // 1. Something that only bites is coming: it gives ground and goes on shooting, and only stands
        // to fight when it was told to stay or has nowhere to go.
        if let Some(c) = biters.filter(|_| !self.holds_fire()) {
            let leash = if fixed { POST_YIELD } else { YIELD };
            b.go = if b.hold { None } else { evade::way_out(&c, a.feet(), anchor, leash, nav) };
            if b.go.is_some() || c.nearest < CLOSE * 0.65 {
                if !b.hold {
                    (b.spot, b.posted) = (None, false);
                }
                if b.go.is_some() && b.goal != Goal::Evade {
                    self.say(a.role, Say::FallingBack);
                }
                b.goal = if b.go.is_some() { Goal::Evade } else { Goal::Melee };
                return;
            }
        }
        if matches!(b.goal, Goal::Melee | Goal::Evade) {
            b.goal = if b.spot.is_some() { Goal::Dash } else { Goal::Escort };
        }
        if b.hold {
            // With the cover it had, if any.
            b.goal = match b.spot {
                Some(_) if b.goal == Goal::Cover => Goal::Cover,
                Some(_) => Goal::Dash,
                None => Goal::Escort,
            };
            return;
        }
        // 1b. Self-preservation: if exposed (not in cover) and facing high danger or badly hurt,
        // prioritize taking nearby cover or falling back instead of suiciding in the open,
        // while keeping at least one healthy teammate laying down covering fire.
        // Whoever runs to the place that the player chose is already on the way to safety.
        let hurt = a.hp < a.max_hp * 0.50;
        let endangered = b.spot.is_none() && !b.goal.moves() && !b.posted && !b.hold && !self.holds_fire() && (risk >= 2.6 || (hurt && (risk >= 1.2 || b.pressure > 0.35)));
        if endangered {
            let up = allies.iter().filter(|o| o.ready()).count();
            let movers = allies.iter().enumerate().filter(|(k, o)| *k != i && o.ready() && o.brain.goal.moves()).count();
            let may_move = hurt || up <= 1 || movers + 1 < up;
            if let Some(threat) = self.threat.filter(|_| may_move) {
                if a.lift == 0.0 && !b.manual && !world.indoors(a.feet()) && !world.town.as_ref().is_some_and(|t| t.inside(a.feet()).is_some()) {
                    if let Some(s) = self.search(i, allies, threat, a.pos, 11.0, 0.0, world, nav) {
                        (b.spot, b.goal, b.posted, b.interim, b.since) = (Some(s), Goal::Dash, false, ordered, 0.0);
                        return;
                    }
                }
                // No cover reachable: fall back tactically when heavily outnumbered or critically hurt
                if risk >= 3.2 || (a.hp < a.max_hp * 0.35 && risk >= 1.6) {
                    let away = Biters { nearest: 4.0, away: (a.pos - threat).normalize_or(Vec2::Y) };
                    if let Some(to) = evade::way_out(&away, a.feet(), anchor, YIELD, nav) {
                        b.go = Some(to);
                        (b.goal, b.spot, b.posted) = (Goal::Evade, None, false);
                        self.say(a.role, Say::FallingBack);
                        return;
                    }
                }
            }
        }
        // 2. The player is being chased: the two that are closest go.
        if let Some(chaser) = self.chased.filter(|_| !fixed && !self.holds_fire()) {
            // At the same distance, the first of the list.
            let rank = |k: usize| (allies[k].pos.distance_squared(leader.pos), k);
            let closer = allies.iter().enumerate().filter(|(k, o)| *k != i && o.ready() && o.order_pos.is_none() && o.role != Role::Medic && rank(*k) < rank(i)).count();
            if a.role != Role::Medic && closer < 2 && chaser.distance(leader.pos) < CHASE {
                (b.goal, b.spot) = (Goal::Guard, None);
                return;
            }
        }
        if b.goal == Goal::Guard {
            b.goal = Goal::Escort;
        }
        // Finish the last bound to assigned armor instead of stopping behind
        // a beach obstacle or trading this corner for a second temporary one.
        if b.posted && b.goal == Goal::Dash && b.spot.is_some_and(|s| s.is_tank() && s.at.distance_squared(a.pos) < 144.0) {
            return;
        }
        // Alternate by rank within this order, even for nonconsecutive selections.
        let exposed = self.armed && self.calm < CALM && !self.holds_fire();
        let en_route = ordered && !a.run && anchor.distance(a.pos) > 2.0;
        let pinned = exposed && b.pressure > 0.65;
        if exposed && en_route && !pinned && b.target.is_some() && a.may_fire() && a.ammo > 0 && a.reload <= 0.0 {
            let mut rank = 0;
            let mut count = 0;
            for (j, other) in allies.iter().enumerate() {
                if other.ready() && other.order_pos.is_some() && other.order_center == a.order_center && !other.run && !other.brain.hold {
                    rank += usize::from(j < i);
                    count += 1;
                }
            }
            b.supporting = count > 1 && rank % 2 == usize::from(self.bound >= BOUND);
            if b.supporting && !was_supporting {
                self.say(a.role, Say::Suppressing);
            }
        }
        if b.interim {
            if exposed && ordered && !a.run && b.since < 5.0 && (b.goal.moves() || pinned || b.supporting || b.since < 0.85) {
                return;
            }
            let support = b.supporting;
            b.leave_cover();
            b.supporting = support;
        }
        // A short bound ends at reachable cover ahead. Under fire, accept shelter
        // beside or behind the soldier. Do not change the final waypoint.
        if exposed && ordered && !a.run && !b.manual && a.lift == 0.0 && a.order_y == 0.0
            && b.goal != Goal::Cover && (pinned || en_route && !b.supporting)
            && !world.indoors(a.feet()) && !world.town.as_ref().is_some_and(|t| t.inside(a.feet()).is_some())
        {
            if let Some(threat) = self.threat {
                let step = (anchor - a.pos).clamp_length_max(6.0);
                let (center, radius) = if pinned { (a.pos, 8.0) } else { (a.pos + step, 4.0) };
                if let Some(s) = self.search(i, allies, threat, center, radius, 0.0, world, nav) {
                    if pinned || s.at.distance(anchor) + 1.5 < a.pos.distance(anchor) {
                        (b.spot, b.goal, b.posted, b.interim, b.since) = (Some(s), Goal::Advance, false, true, 0.0);
                        return;
                    }
                }
            }
        }
        // Back to the place that the player chose, if it still protects.
        if b.spot.is_none() {
            if let Some(s) = b.place {
                if s.stands(world) {
                    (b.spot, b.goal, b.posted, b.since) = (Some(s), Goal::Dash, true, 0.0);
                    return;
                }
                b.place = None;
            }
        }
        let leash = if fixed { POST_LEASH } else if self.armed { LEASH } else { SHORT_LEASH };
        // 3. The place it has goes on being useful.
        b.flanked = false;
        if let Some(s) = b.spot {
            // When the player leaves, so do they.
            let far = if !fixed && b.post.is_some() {
                s.at.distance(leader.pos) > self.reach
            } else {
                s.at.distance(anchor) > if fixed { POST_LEASH + 3.0 } else if self.pace > PACE || !self.armed { SHORT_LEASH } else { LEASH + 3.0 }
            };
            let late = b.goal.moves() && b.since > 6.0;
            let flanked = self.threat.is_some_and(|t| b.goal == Goal::Cover && {
                let eye = Vec3::new(t.x, terrain_height(t.x, t.y) + 1.45, t.y);
                cover::shelter(world, eye, Vec3::new(s.at.x, terrain_height(s.at.x, s.at.y) + a.lift, s.at.y), cover::body_height(1.0, 0.0)) < 0.25
            });
            b.flanked = flanked;
            let gone = shaken && !flanked && !s.stands(world);
            // A place that the player chose is left only when bullets come from its open side, or when nothing is left of it.
            if b.posted && !gone && !(flanked && self.armed && (b.pressure > 0.3 || shaken)) {
                return;
            }
            // Riflemen behind something are out of sight for a while: the fight is not over yet.
            let lull = if a.tied() && self.pace > 1.0 { CALM } else { LULL };
            if gone || far || late || self.calm > lull {
                if gone {
                    b.place = None;
                }
                b.leave_cover();
            } else if flanked && (shaken || b.flank > if b.pressure > 0.3 { FLANKED * 0.2 } else { FLANKED }) {
                // Whoever comes closest changes all the time: only when it lasts, and only towards something better.
                let threat = self.threat.unwrap_or(anchor);
                // A step along the same side is the same place.
                match self.search(i, allies, threat, anchor, leash, 0.0, world, nav).filter(|n| n.at.distance(s.at) > 1.3) {
                    Some(s) => (b.spot, b.goal, b.posted, b.place, b.flanked) = (Some(s), Goal::Dash, false, None, false),
                    None if self.starved => b.shaken = shaken,
                    None if shaken => {
                        b.leave_cover();
                        b.place = None;
                    }
                    None => b.flank = 0.0,
                }
                return;
            }
        }
        // 4. Cover, for whoever has none. Unseen, nobody runs around.
        let Some(threat) = self.threat.filter(|_| self.calm < CALM && !self.holds_fire()) else { return };
        let in_town = world.town.as_ref().is_some_and(|t| t.inside(a.feet()).is_some());
        if (!in_town && a.lift != 0.0) || world.city.is_some() && world.indoors(a.feet()) || a.brain.manual {
            return;
        }
        let up = allies.iter().filter(|o| o.ready()).count();
        let movers = allies.iter().enumerate().filter(|(k, o)| *k != i && o.ready() && o.brain.goal.moves()).count();
        let near_tank = self.armed && world.sherman().is_some_and(|h| h.gap(a.pos) < 9.0 && h.gap(anchor) < 10.0);
        if a.tied() && self.pace > PACE && !near_tank && !(self.armed && b.pressure > 0.5) {
            return;
        }
        // At least one keeps on firing while the others run.
        let room = movers < (up / 2).max(1);
        if b.spot.is_none() {
            let close = threat.distance(a.pos) < CLOSE + 1.0;
            let settled = !ordered || a.pos.distance(anchor) < 2.0;
            if close || !settled || !(room || b.pressure > 0.6) {
                return;
            }
            let found = if in_town {
                self.search_window(i, allies, threat, anchor, leash, world)
            } else {
                self.search(i, allies, threat, anchor, leash, 0.0, world, nav)
            };
            match found {
                Some(s) => {
                    (b.spot, b.goal) = (Some(s), Goal::Dash);
                    if self.armed && s.at.distance(a.pos) > 3.0 && self.say(a.role, Say::Moving) {
                        if let Some(o) = allies.iter().enumerate().find(|(k, o)| *k != i && o.ready() && o.brain.target.is_some() && !o.brain.goal.moves()) {
                            self.say(o.1.role, Say::Suppressing);
                        }
                    }
                }
                None if b.pressure > 0.5 => {
                    self.say(a.role, Say::NoCover);
                }
                None => {}
            }
            return;
        }
        if in_town {
            return;
        }
        // 5. Free to do it, in cover against riflemen, and nobody else on the move: one goes up to a closer one.
        let steady = b.goal == Goal::Cover && b.since > 3.5 && b.pressure < 0.3 && a.reload <= 0.0;
        if steady && self.armed && b.free && !fixed && movers == 0 && self.advance <= 0.0 && up > 2 && !is_steady(a.weapon) && a.role != Role::Medic && threat.distance(a.pos) > 16.0 {
            self.advance = 5.0;
            if let Some(s) = self.search(i, allies, threat, anchor, LEASH, 3.5, world, nav) {
                (b.spot, b.goal) = (Some(s), Goal::Advance);
                self.say(a.role, Say::Advancing);
            }
        }
    }

    fn search_window(&mut self, i: usize, allies: &[Ally], threat: Vec2, anchor: Vec2, leash: f32, world: &World) -> Option<Spot> {
        if self.searches == 0 {
            self.starved = true;
            return None;
        }
        self.searches -= 1;
        let mut n = 0;
        for at in allies.iter().enumerate().filter(|(k, _)| *k != i).flat_map(|(_, o)| [o.brain.spot.map(|s| s.at), o.brain.post.map(|p| Vec2::new(p.x, p.z))]).flatten() {
            if n < self.taken.len() {
                self.taken[n] = at;
                n += 1;
            }
        }
        cover::find_window(world, allies[i].feet(), threat, anchor, leash, &self.taken[..n])
    }

    #[allow(clippy::too_many_arguments)]
    fn search(&mut self, i: usize, allies: &[Ally], threat: Vec2, anchor: Vec2, leash: f32, advance: f32, world: &World, nav: &Nav) -> Option<Spot> {
        if self.searches == 0 {
            self.starved = true;
            return None;
        }
        self.searches -= 1;
        let mut n = 0;
        for at in allies.iter().enumerate().filter(|(k, _)| *k != i).flat_map(|(_, o)| [o.brain.spot.map(|s| s.at), o.brain.post.map(|p| Vec2::new(p.x, p.z))]).flatten() {
            if n < self.taken.len() {
                self.taken[n] = at;
                n += 1;
            }
        }
        let from = allies[i].pos;
        let s = Search { from, threat, anchor, leash, gap: CLOSE + 1.0, low_only: false, advance, foe: false };
        // Better what is reached in a straight run.
        let destination = allies[i].order_pos.filter(|&goal| goal != anchor && allies[i].brain.pressure < 0.65);
        // Not out of the reach of the player, or it would come back at once.
        let tie = allies[i].brain.post.filter(|_| self.follow == follow::Follow::Bounds).map(|_| (self.leader_was, self.reach - 1.0));
        cover::find(world, &s, &self.taken[..n], |at| {
            if tie.is_some_and(|(p, reach)| at.distance(p) > reach) || destination.is_some_and(|goal| at.distance(goal) + 1.5 >= from.distance(goal)) {
                f32::INFINITY
            } else if nav.clear(from, at) {
                0.0
            } else {
                AROUND
            }
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn posture(&self, a: &Ally, b: &Brain, speed: f32, foe: f32, leader: Leader, world: &World, zombies: &ZombieManager) -> Stance {
        if a.stance.is_swimming() {
            return a.stance;
        }
        let lower = |s: Stance| if b.rise > 0.0 { if s == Stance::Prone { Stance::Crouched } else { Stance::Standing } } else { s };
        if self.holds_fire() {
            // Quiet, but it does not stay behind.
            let late = a.strays(leader.pos, 18.0);
            return if a.run || late { Stance::Standing } else { Stance::Crouched };
        }
        if b.supporting && b.goal != Goal::Cover {
            return lower(Stance::Crouched);
        }
        match b.goal {
            Goal::Melee | Goal::Evade | Goal::Guard | Goal::Dash | Goal::Advance => Stance::Standing,
            Goal::Cover => match b.spot {
                Some(s) if b.up => lower(s.fire()),
                // Nothing to hide from yet: ready to shoot
                Some(s) if self.armed || a.reload > 0.0 || b.target.is_none() => if s.is_low() { s.hide() } else { Stance::Crouched },
                Some(s) => lower(s.fire()),
                None => Stance::Standing,
            },
            Goal::Escort => {
                let Some(t) = b.target else {
                    return if self.calm < CALM && speed < 0.6 && b.pressure > 0.2 { Stance::Crouched } else { Stance::Standing };
                };
                // On the move, or with somebody coming, on its feet. Nobody kneels while the player leaves.
                let left = a.tied() && self.pace > 1.0 || a.strays(leader.pos, 9.0);
                if left || speed > 1.2 || foe < CLOSE + 2.0 {
                    return Stance::Standing;
                }
                let sees = || world.in_sight(a.feet() + Vec3::Y * 0.36, zombies.aim_point(t, Zone::Torso));
                let lie = a.lift == 0.0 && (is_steady(a.weapon) && foe > 20.0 || self.armed && b.pressure > 0.55);
                lower(if lie && (a.stance == Stance::Prone || sees()) { Stance::Prone } else { Stance::Crouched })
            }
        }
    }

    /// Bullets that pass close to a soldier keep them down.
    pub fn feel(&mut self, allies: &mut [Ally], muzzle: Vec3, end: Vec3) {
        let (a, b) = (Vec2::new(muzzle.x, muzzle.z), Vec2::new(end.x, end.z));
        let d = b - a;
        for ally in allies.iter_mut().filter(|a| a.ready()) {
            let t = ((ally.pos - a).dot(d) / d.length_squared().max(1e-3)).clamp(0.0, 1.0);
            if (a + d * t).distance_squared(ally.pos) < 2.2 * 2.2 {
                let b = &mut ally.brain;
                b.return_fire = 4.0;
                b.pressure = (b.pressure + 0.12).min(1.0);
                // Shot at from behind: everybody looks around, and hides from where it came.
                if self.calm > 1.0 {
                    (self.calm, self.threat, self.armed) = (1.0, Some(a), true);
                }
                if b.pressure > 0.7 && self.rest[Say::TakingFire as usize] <= 0.0 {
                    let role = ally.role;
                    self.say(role, Say::TakingFire);
                }
            }
        }
    }

    /// Somebody of the squad fell.
    pub fn mourn(&mut self, allies: &[Ally], i: usize) {
        if let Some(o) = allies.iter().enumerate().find(|(k, o)| *k != i && o.ready()) {
            self.say(o.1.role, Say::ManDown);
        }
        if allies.iter().enumerate().any(|(k, o)| k != i && o.ready() && o.role == Role::Medic) {
            self.say(Role::Medic, Say::OnMyWay);
        }
    }
}

/// Whether hostile `i`, `d` meters from `p`, goes toward it.
fn chases(zombies: &ZombieManager, i: usize, p: Vec2, d: f32) -> bool {
    let v = zombies.velocity(i);
    d < 3.0 || v.length_squared() > 0.6 && v.normalize_or_zero().dot((p - zombies.position(i)) / d.max(0.01)) > 0.7
}

/// Sends the soldiers that an order took to the places behind cover around it. `threat`: where the
/// enemy is, or where they came from. Returns how many got one.
pub fn man_cover(allies: &mut [Ally], world: &World, goal: Vec2, threat: Vec2) -> usize {
    let n = allies.iter().filter(|a| a.selected && a.ready()).count();
    let mut taken = [Vec2::INFINITY; 32];
    let mut got = 0;
    let mut assigned = [usize::MAX; 32];
    let mut next = 0;
    for _ in 0..n {
        let Some(spot) = order_spot(world, goal, threat, n, &taken[..got.min(taken.len())]) else { break };
        // Nearby soldiers get the tank corners even when the rest of the
        // selected landing platoon is still coming up from the water.
        let mut available = allies.iter().enumerate().skip(next).filter(|(i, a)| {
            a.selected && a.ready() && !assigned[..got.min(assigned.len())].contains(i)
        });
        let nearest = spot.is_tank() && got < assigned.len();
        let pick = if nearest {
            available.min_by(|(_, a), (_, b)| {
                a.pos.distance_squared(spot.at).total_cmp(&b.pos.distance_squared(spot.at))
            })
        } else {
            available.next()
        };
        let Some((i, _)) = pick else { break };
        let a = &mut allies[i];
        if nearest {
            assigned[got] = i;
        } else {
            next = i + 1;
        }
        if got < taken.len() {
            taken[got] = spot.at;
        }
        got += 1;
        let run = a.run;
        a.order(spot.at, goal);
        a.run = run;
        // The posture that the player gave them lasts on the way and behind the cover.
        (a.brain.spot, a.brain.place, a.brain.posted, a.brain.goal) = (Some(spot), Some(spot), true, Goal::Dash);
    }
    got
}

/// The next place behind cover around `goal` for an order to `n` soldiers. In a town, only out in the street: floors and
/// windows have orders of their own.
pub fn order_spot(world: &World, goal: Vec2, threat: Vec2, n: usize, taken: &[Vec2]) -> Option<Spot> {
    let s = Search { from: goal, threat, anchor: goal, leash: order_reach(n), gap: 6.0, low_only: false, advance: 0.0, foe: false };
    let indoors = |at: Vec2| world.town.as_ref().is_some_and(|t| t.inside(Vec3::new(at.x, terrain_height(at.x, at.y), at.y)).is_some());
    cover::find(world, &s, taken, |at| if indoors(at) { f32::INFINITY } else { 0.0 })
}

/// Place of number `k` of `n` in the formation of an order to `goal`: rows across `face`, or along the axes of the map.
pub fn formation(goal: Vec2, k: usize, n: usize, face: Option<Vec2>) -> Vec2 {
    const SPACING: f32 = 1.75;
    if n <= 1 {
        return goal;
    }
    let cols = (n as f32).sqrt().ceil().max(1.0) as usize;
    let rows = n.div_ceil(cols);
    let x = ((k % cols) as f32 - (cols - 1) as f32 * 0.5) * SPACING;
    let y = ((k / cols) as f32 - (rows - 1) as f32 * 0.5) * SPACING;
    // The first row is the closest one to where they look.
    goal + face.map_or(Vec2::new(x, y), |f| f.perp() * x - f * y)
}

/// The same, where whoever goes there ends: with a side to look at, never inside a wall.
pub fn formation_place(world: &World, goal: Vec2, k: usize, n: usize, face: Option<Vec2>) -> Vec2 {
    let at = formation(goal, k, n, face);
    if face.is_some() { world.resolve_circle(at, 0.5) } else { at }
}

/// How far from the place of an order `n` soldiers look for cover.
pub fn order_reach(n: usize) -> f32 {
    2.0 + 0.35 * n as f32
}
