//! Autonomous squad weapon selection, emergency sidearm draw, ground scavenging, and ammo sharing.

use glam::{Vec2, Vec3};

use crate::game::allies::{Ally, Role};
use crate::game::items::{ItemKind, CARRY};
use crate::game::loot::Loot;
use crate::game::squad::{Goal, Say, Squad};
use crate::game::weapons::WeaponKind;

/// Seconds a quick weapon swap takes (far faster than a 2+ s rifle reload).
pub const SWAP_TIME: f32 = 0.36;
/// Distance below which a sniper/heavy switches to a close-quarters weapon, and above which they switch back.
const CQB_IN: f32 = 12.0;
const CQB_OUT: f32 = 16.5;
/// Distance at which an empty primary triggers an immediate sidearm draw instead of reloading.
const SIDEARM_PANIC: f32 = 13.5;
/// Reach for autonomous ground scavenging and squadmate ammo handoff.
const SCAVENGE_SCAN: f32 = 12.0;
const SCAVENGE_REACH: f32 = 2.6;
/// The same for whoever was told to be somewhere.
const POSTED_SCAN: f32 = 6.0;
/// Share of the magazine under which it has to be changed soon.
const RELOAD_SOON: f32 = 0.4;
const SHARE_SCAN: f32 = 12.0;
const SHARE_REACH: f32 = 3.2;
const SAME_FLOOR: f32 = 1.6;

/// Whether `w` currently has loaded rounds or at least one spare magazine in `ally`'s pack.
fn has_ammo(ally: &Ally, w: WeaponKind) -> bool {
    let loaded = if w == ally.weapon { ally.ammo } else { ally.kit.inventory.rounds(w) };
    loaded > 0 || ally.kit.inventory.pack.best_mag(w).is_some()
}

/// Best owned weapon matching `pred` that has ammo (or loaded rounds if `loaded_only`).
fn pick_owned(ally: &Ally, loaded_only: bool, pred: impl Fn(WeaponKind) -> bool) -> Option<WeaponKind> {
    const ORDER: [WeaponKind; 20] = [
        WeaponKind::M249, WeaponKind::AssaultRifle, WeaponKind::Smg, WeaponKind::Shotgun,
        WeaponKind::Sniper, WeaponKind::Mg42, WeaponKind::Bar, WeaponKind::Garand,
        WeaponKind::Thompson, WeaponKind::CarbineM1, WeaponKind::Springfield, WeaponKind::Kar98Scope,
        WeaponKind::TrenchGun, WeaponKind::Kar98, WeaponKind::Mp40, WeaponKind::Gatling,
        WeaponKind::Revolver, WeaponKind::Pistol, WeaponKind::Colt, WeaponKind::Luger,
    ];
    let inv = &ally.kit.inventory;
    ORDER.into_iter().find(|&w| {
        if !inv.is_owned(w) || !w.fires_bullets() || !pred(w) {
            return false;
        }
        if loaded_only {
            (if w == ally.weapon { ally.ammo } else { inv.rounds(w) }) > 0
        } else {
            has_ammo(ally, w)
        }
    })
}

/// Best close-quarters weapon in the soldier's backpack (shotgun/SMG/carbine/pistol).
fn pick_cqb(ally: &Ally) -> Option<WeaponKind> {
    const CQB: [WeaponKind; 10] = [
        WeaponKind::Shotgun, WeaponKind::TrenchGun, WeaponKind::Smg, WeaponKind::Thompson,
        WeaponKind::Mp40, WeaponKind::AssaultRifle, WeaponKind::CarbineM1,
        WeaponKind::Revolver, WeaponKind::Pistol, WeaponKind::Colt,
    ];
    let inv = &ally.kit.inventory;
    CQB.into_iter().find(|&w| w != ally.weapon && inv.is_owned(w) && has_ammo(ally, w))
}

/// Decides whether `ally` should switch to another weapon in their backpack right now.
pub fn choose_weapon(ally: &Ally, foe_dist: f32) -> Option<WeaponKind> {
    if !ally.ready() || ally.swap > 0.0 {
        return None;
    }
    let cur = ally.weapon;
    let cur_can_reload = ally.kit.inventory.pack.best_mag(cur).is_some();

    // 1. Emergency sidearm draw: primary mag just ran dry while a hostile is dangerously close.
    if ally.ammo == 0 && foe_dist < SIDEARM_PANIC {
        if let Some(sidearm) = pick_owned(ally, true, |w| w != cur && w.is_handgun()) {
            return Some(sidearm);
        }
    }

    // 2. Dry weapon fallback: out of rounds AND out of spare magazines -> switch to any weapon with ammo.
    if ally.ammo == 0 && !cur_can_reload {
        if let Some(other) = pick_owned(ally, false, |w| w != cur) {
            return Some(other);
        }
    }

    // 3. Sniper / heavy close-quarters switch: enemy closed inside CQB range.
    if (cur.is_scoped() || cur.is_heavy()) && foe_dist < CQB_IN {
        if let Some(cqb) = pick_cqb(ally) {
            return Some(cqb);
        }
    }

    // 4. Return to primary weapon once the close threat is gone or when calm.
    if cur.is_handgun() && foe_dist > CQB_OUT && ally.reload <= 0.0 {
        if let Some(primary) = pick_owned(ally, false, |w| !w.is_handgun()) {
            return Some(primary);
        }
    }

    None
}

/// Switches `ally` to `next`, preserving the previous weapon's remaining rounds in `Pack`.
pub fn swap_to(ally: &mut Ally, next: WeaponKind) {
    if ally.weapon == next || !ally.kit.inventory.is_owned(next) {
        return;
    }
    ally.stow();
    ally.kit.inventory.equip(next);
    ally.weapon = next;
    ally.ammo = ally.kit.inventory.active_ammo();
    ally.reload = 0.0;
    ally.swap = SWAP_TIME;
    ally.fire_cooldown = ally.fire_cooldown.max(SWAP_TIME);
}

/// Primary weapon this soldier wants magazines for (prefers their non-handgun primary if owned).
fn primary_weapon(ally: &Ally) -> WeaponKind {
    if !ally.weapon.is_handgun() {
        return ally.weapon;
    }
    WeaponKind::ALL
        .into_iter()
        .find(|&w| !w.is_handgun() && w.fires_bullets() && ally.kit.inventory.is_owned(w))
        .unwrap_or(ally.weapon)
}

/// Few rounds left for `w`: under two magazines in all, or one that has to be changed soon with
/// nothing but another two behind it.
fn runs_low(ally: &Ally, w: WeaponKind) -> bool {
    let mag = w.stats().mag.max(1);
    let loaded = if w == ally.weapon { ally.ammo } else { ally.kit.inventory.rounds(w) };
    let spare = ally.kit.inventory.pack.count(ItemKind::mag_of(w));
    spare <= 1 || spare <= 2 && loaded as f32 <= mag as f32 * RELOAD_SOON
}

/// Autonomous ground scavenging and squadmate magazine sharing.
///
/// `sees` says whether nothing hides a point from another: they only know of what they see.
pub fn update_logistics(allies: &mut [Ally], squad: &mut Squad, loot: &mut Loot, sees: impl Fn(Vec3, Vec3) -> bool) {
    // 1. Squadmate ammo sharing: if someone has 0 spare mags for their primary, a nearby teammate with >= 2 shares one.
    for i in 0..allies.len() {
        if !allies[i].ready() || matches!(allies[i].brain.goal, Goal::Evade | Goal::Melee) {
            continue;
        }
        let need_w = primary_weapon(&allies[i]);
        let need_mag = ItemKind::mag_of(need_w);
        let has_mags = allies[i].kit.inventory.pack.count(need_mag);
        if has_mags > 0 || allies[i].kit.inventory.pack.spot_for(need_mag).is_none() {
            continue;
        }
        let need_pos = allies[i].pos;
        let need_y = allies[i].feet().y;
        let role = allies[i].role;
        if allies[i].ammo * 3 < need_w.stats().mag {
            squad.say(role, Say::NeedAmmo);
        }
        // Find closest ready teammate with >= 2 spare mags of the same caliber.
        let donor = (0..allies.len())
            .filter(|&j| {
                j != i
                    && allies[j].ready()
                    && !matches!(allies[j].brain.goal, Goal::Evade | Goal::Melee)
                    && (allies[j].feet().y - need_y).abs() < SAME_FLOOR
                    && allies[j].kit.inventory.pack.count(need_mag) >= 2
            })
            .map(|j| (j, allies[j].pos.distance(need_pos)))
            .filter(|&(_, d)| d < SHARE_SCAN)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((j, dist)) = donor {
            if dist <= SHARE_REACH {
                if let Some(slot) = allies[j].kit.inventory.pack.find(need_mag) {
                    let item = allies[j].kit.inventory.pack.remove(slot);
                    if allies[i].kit.inventory.pack.add(item) {
                        allies[j].handoff = 0.42;
                        let donor_role = allies[j].role;
                        squad.say(donor_role, Say::HereAmmo);
                    } else {
                        allies[j].kit.inventory.pack.add(item);
                    }
                }
            } else if !allies[j].brain.hold && allies[j].order_pos.is_none() && allies[j].scavenge_go.is_none() {
                allies[j].scavenge_go = Some(need_pos);
            }
        }
    }

    // 2. Ground scavenging: out of immediate danger, allies pick up needed mags, weapons, grenades, or medkits.
    for ally in allies.iter_mut() {
        if !ally.ready()
            || ally.brain.hold
            || ally.work.is_some()
            || matches!(ally.brain.goal, Goal::Evade | Goal::Melee | Goal::Guard)
            || ally.brain.pressure > 0.35
        {
            ally.scavenge_go = None;
            continue;
        }
        let primary = primary_weapon(ally);
        let want_mag = ItemKind::mag_of(primary);
        let need_ammo = runs_low(ally, primary);
        let dry = ally.ammo == 0 && !ally.kit.inventory.can_reload();
        let need_grenade = ally.kit.inventory.grenades() == 0;
        let need_med = ally.role == Role::Medic && ally.kit.inventory.pack.count(ItemKind::Medkit) < 2;
        if !(need_ammo || dry || need_grenade || need_med) {
            ally.scavenge_go = None;
            continue;
        }
        let feet = ally.feet();
        let eye = feet + Vec3::Y * (1.6 - 0.5 * ally.crouch - 1.1 * ally.prone);
        // Whoever was sent somewhere goes there first, and then does not go far from it.
        let posted = ally.order_pos.map(|p| p.distance(ally.pos));
        let reach = if posted.is_some() { POSTED_SCAN } else { SCAVENGE_SCAN };
        let best = loot
            .list
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                !s.pack.is_empty()
                    && (s.pos.y - feet.y).abs() < SAME_FLOOR
                    && Vec2::new(s.pos.x, s.pos.z).distance(ally.pos) < reach
                    && sees(eye, s.pos + Vec3::Y * 0.3)
            })
            .filter_map(|(idx, s)| {
                let useful = s.pack.items().iter().any(|it| {
                    (need_ammo && it.kind == want_mag)
                        || (need_grenade && it.kind == ItemKind::Grenade)
                        || (need_med && matches!(it.kind, ItemKind::Medkit | ItemKind::Bandage))
                        || (dry && matches!(it.kind, ItemKind::Weapon(w) if w.fires_bullets() && it.count > 0))
                });
                useful.then(|| (idx, Vec2::new(s.pos.x, s.pos.z).distance(ally.pos), Vec2::new(s.pos.x, s.pos.z)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));

        let Some((stash_idx, dist, stash_xz)) = best else {
            ally.scavenge_go = None;
            continue;
        };

        if dist <= SCAVENGE_REACH {
            ally.scavenge_go = None;
            let stash = &mut loot.list[stash_idx];
            let mut taken = 0usize;
            let mut k = 0;
            while k < stash.pack.items().len() && taken < 4 {
                let it = stash.pack.items()[k];
                let want = (need_ammo && it.kind == want_mag)
                    || (dry && matches!(it.kind, ItemKind::Mag(w) if ally.kit.inventory.is_owned(w) && w.fires_bullets()))
                    || (need_grenade && it.kind == ItemKind::Grenade)
                    || (need_med && matches!(it.kind, ItemKind::Medkit | ItemKind::Bandage))
                    || (dry && matches!(it.kind, ItemKind::Weapon(w) if w.fires_bullets() && it.count > 0));
                if want
                    && ally.kit.inventory.pack.weight() + it.weight() <= CARRY
                    && ally.kit.inventory.pack.spot_for(it.kind).is_some()
                {
                    let removed = stash.pack.remove(k);
                    ally.kit.inventory.pack.add(removed);
                    taken += 1;
                } else {
                    k += 1;
                }
            }
            if taken > 0 {
                ally.scavenge_anim = 0.48;
                squad.say(ally.role, Say::Resupplied);
            }
        } else if (posted.is_none_or(|d| d < 1.0) || ally.scavenge_go.is_some()) && (squad.calm > 1.2 || dry) {
            ally.scavenge_go = Some(stash_xz);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::items::Item;

    #[test]
    fn sniper_switches_to_pistol_at_close_range_and_back_at_long_range() {
        let mut ally = Ally::new(Role::Rifleman, Vec2::ZERO, 0.0, 0.0);
        ally.kit.inventory = crate::game::weapons::Inventory::with(WeaponKind::Sniper);
        ally.weapon = WeaponKind::Sniper;
        ally.ammo = WeaponKind::Sniper.stats().mag;
        // Close threat -> switches to backup pistol
        let next = choose_weapon(&ally, 7.0);
        assert!(next.is_some_and(|w| w.is_handgun()), "expected handgun, got {next:?}");
        swap_to(&mut ally, next.unwrap());
        ally.swap = 0.0;
        // Threat far away -> switches back to sniper
        let back = choose_weapon(&ally, 24.0);
        assert_eq!(back, Some(WeaponKind::Sniper));
    }

    #[test]
    fn empty_primary_under_close_threat_draws_sidearm_instead_of_reloading() {
        let mut ally = Ally::new(Role::Rifleman, Vec2::ZERO, 0.0, 0.0);
        ally.ammo = 0;
        let next = choose_weapon(&ally, 8.0);
        assert!(next.is_some_and(|w| w.is_handgun()), "expected emergency sidearm, got {next:?}");
    }

    #[test]
    fn squadmates_share_magazines_and_scavenge_ground_loot() {
        let mut a0 = Ally::new(Role::Rifleman, Vec2::ZERO, 0.0, 0.0);
        let a1 = Ally::new(Role::Rifleman, Vec2::new(2.0, 0.0), 0.0, 0.0);
        let mag = ItemKind::mag_of(WeaponKind::AssaultRifle);
        while let Some(k) = a0.kit.inventory.pack.find(mag) {
            a0.kit.inventory.pack.remove(k);
        }
        assert_eq!(a0.kit.inventory.pack.count(mag), 0);
        let mut allies = [a0, a1];
        let mut squad = Squad::default();
        let mut loot = Loot::default();
        update_logistics(&mut allies, &mut squad, &mut loot, |_, _| true);
        assert_eq!(allies[0].kit.inventory.pack.count(mag), 1, "teammate did not share a magazine");

        // Now test ground scavenging when low on ammo
        let mut pack = crate::game::items::Pack::default();
        pack.add(Item::new(mag));
        loot.push(Vec3::new(1.0, 0.0, 0.0), "ON THE GROUND", false, pack);
        // Not what is behind a wall
        update_logistics(&mut allies, &mut squad, &mut loot, |_, _| false);
        assert_eq!(allies[0].kit.inventory.pack.count(mag), 1);
        update_logistics(&mut allies, &mut squad, &mut loot, |_, _| true);
        assert_eq!(allies[0].kit.inventory.pack.count(mag), 2, "ally did not scavenge ground magazine");
    }
}
