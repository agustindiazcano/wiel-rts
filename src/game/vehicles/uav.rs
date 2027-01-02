//! Unmanned military UAV remote-link system and AC-130 thermal weapons station.
//!
//! All types in this module are `Copy` or fixed-capacity so runtime updates,
//! controller transfers, sensor switching, and weapon cycling perform zero heap
//! allocations per frame.
//!
//! # Unmanned UAV Contract
//! A military UAV has **zero human pilot seats inside** (`UAV_HUMAN_PILOT_SEATS == 0`).
//! Its active [`Faction`] is derived dynamically from whoever holds its
//! `DroneController` box ([`ControllerHolder`]). When the controller sits inside the
//! drone's equipment bay or lies on the ground, the UAV is [`Faction::Neutral`] and
//! cannot be flown. Picking up or looting the controller box transfers control and
//! allegiance to the new holder.
//!
//! # AC-130 Thermal Weapons Station
//! Supports cycling between the 25 mm rotary autocannon, 40 mm Bofors cannon, and
//! 105 mm howitzer with per-battery fire intervals, blast radii, damage, and ammo
//! pools, alongside optical/thermal sensor modes, zoom levels, and pylon-turn orbit
//! tracking so left-side guns stay trained on the orbit center.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use super::seats::Faction;

/// Number of human pilot seats inside a military UAV (always zero).
pub const UAV_HUMAN_PILOT_SEATS: usize = 0;

/// Fixed capacity of [`UavLinkPool`].
pub const MAX_UAV_LINKS: usize = 64;

/// Discrete optics zoom multipliers shared by UAV and AC-130 sensor stations.
pub const SENSOR_ZOOM_LEVELS: [f32; 3] = [1.0, 2.5, 6.0];

/// Default UAV weapon capacities and fire intervals (seconds).
pub const UAV_LIGHT_GUN_MAX_AMMO: u16 = 240;
pub const UAV_LIGHT_GUN_COOLDOWN: f32 = 0.08;
pub const UAV_LIGHT_GUN_DAMAGE: f32 = 22.0;

pub const UAV_MISSILE_MAX_AMMO: u16 = 4;
pub const UAV_MISSILE_COOLDOWN: f32 = 2.5;
pub const UAV_MISSILE_DAMAGE: f32 = 280.0;
pub const UAV_MISSILE_BLAST_RADIUS: f32 = 7.5;

/// Default UAV remote-link range in meters.
pub const UAV_DEFAULT_SIGNAL_RANGE: f32 = 1_500.0;

/// Default AC-130 pylon-turn orbit parameters (meters / rad per second).
pub const AC130_DEFAULT_ORBIT_RADIUS: f32 = 320.0;
pub const AC130_DEFAULT_ORBIT_ALTITUDE: f32 = 240.0;
pub const AC130_DEFAULT_ORBIT_SPEED_RAD: f32 = 0.16;

/// Sensor camera feed mode for UAV and AC-130 gunner stations.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SensorViewMode {
    Optical,
    ThermalWhiteHot,
    ThermalBlackHot,
}

impl SensorViewMode {
    /// Cycles to the next sensor view mode in order.
    #[inline]
    pub const fn cycle_next(self) -> Self {
        match self {
            SensorViewMode::Optical => SensorViewMode::ThermalWhiteHot,
            SensorViewMode::ThermalWhiteHot => SensorViewMode::ThermalBlackHot,
            SensorViewMode::ThermalBlackHot => SensorViewMode::Optical,
        }
    }

    /// Returns `true` for either thermal imaging polarity.
    #[inline]
    pub const fn is_thermal(self) -> bool {
        !matches!(self, SensorViewMode::Optical)
    }

    /// Short uppercase label suitable for HUD readouts.
    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            SensorViewMode::Optical => "OPTICAL",
            SensorViewMode::ThermalWhiteHot => "THERMAL W-HOT",
            SensorViewMode::ThermalBlackHot => "THERMAL B-HOT",
        }
    }
}

/// Physical location / holder of a UAV's removable `DroneController` box.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum ControllerHolder {
    /// Stored inside the UAV's own equipment bay (unclaimed).
    InDroneBay,
    /// Carried by the player.
    Player,
    /// Carried by an allied soldier with roster ID.
    Ally(u16),
    /// Carried by an enemy soldier with roster ID.
    Enemy(u16),
    /// Dropped on the ground at world position `pos`.
    OnGround(Vec3),
}

impl ControllerHolder {
    /// Returns the [`Faction`] represented by this holder.
    #[inline]
    pub const fn faction(self) -> Faction {
        match self {
            ControllerHolder::InDroneBay | ControllerHolder::OnGround(_) => Faction::Neutral,
            ControllerHolder::Player | ControllerHolder::Ally(_) => Faction::Player,
            ControllerHolder::Enemy(_) => Faction::Enemy,
        }
    }

    /// Returns `true` when held by a live operator capable of activating remote link.
    #[inline]
    pub const fn is_live_operator(self) -> bool {
        matches!(
            self,
            ControllerHolder::Player | ControllerHolder::Ally(_) | ControllerHolder::Enemy(_)
        )
    }
}

/// Weapon fired from a remotely linked military UAV.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum UavWeapon {
    LightGun,
    GuidedMissile,
}

/// Descriptor returned when a UAV successfully fires a weapon.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct UavShotResult {
    pub weapon: UavWeapon,
    pub damage: f32,
    pub blast_radius: f32,
    pub ammo_remaining: u16,
}

/// Runtime remote-link state for a single unmanned military UAV.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct UavLink {
    pub vehicle_id: u32,
    pub holder: ControllerHolder,
    pub linked: bool,
    pub sensor_mode: SensorViewMode,
    pub zoom_index: u8,
    pub signal_range: f32,
    pub light_gun_ammo: u16,
    pub light_gun_cooldown: f32,
    pub missile_ammo: u16,
    pub missile_cooldown: f32,
}

impl UavLink {
    /// Creates a new unlinked UAV with its controller box stored inside the drone bay.
    #[inline]
    pub const fn new(vehicle_id: u32) -> Self {
        Self {
            vehicle_id,
            holder: ControllerHolder::InDroneBay,
            linked: false,
            sensor_mode: SensorViewMode::Optical,
            zoom_index: 0,
            signal_range: UAV_DEFAULT_SIGNAL_RANGE,
            light_gun_ammo: UAV_LIGHT_GUN_MAX_AMMO,
            light_gun_cooldown: 0.0,
            missile_ammo: UAV_MISSILE_MAX_AMMO,
            missile_cooldown: 0.0,
        }
    }

    /// Always returns `false`: military UAVs have zero human pilot seats inside.
    #[inline]
    pub const fn can_board_human(&self) -> bool {
        UAV_HUMAN_PILOT_SEATS > 0
    }

    /// Derives the UAV's active allegiance dynamically from its controller holder.
    #[inline]
    pub const fn effective_faction(&self) -> Faction {
        self.holder.faction()
    }

    /// Returns `true` when the remote link is active and held by a live operator.
    #[inline]
    pub const fn is_controlled(&self) -> bool {
        self.linked && self.holder.is_live_operator()
    }

    /// Picks up an unclaimed controller box from the drone bay or ground.
    ///
    /// Returns `false` if `new_holder` is not a live operator or if another operator
    /// already holds the box (use [`Self::transfer_controller`] to loot from a fallen holder).
    pub fn pickup_controller(&mut self, new_holder: ControllerHolder) -> bool {
        if !new_holder.is_live_operator() || self.holder.is_live_operator() {
            return false;
        }
        self.holder = new_holder;
        self.linked = false;
        true
    }

    /// Transfers/loots the controller box directly to a new live operator, resetting active link.
    pub fn transfer_controller(&mut self, new_holder: ControllerHolder) -> bool {
        if !new_holder.is_live_operator() {
            return false;
        }
        self.holder = new_holder;
        self.linked = false;
        true
    }

    /// Drops the controller box at `ground_pos`, deactivating link and reverting UAV to `Neutral`.
    #[inline]
    pub fn drop_controller(&mut self, ground_pos: Vec3) {
        self.holder = ControllerHolder::OnGround(ground_pos);
        self.linked = false;
    }

    /// Returns the controller box to the UAV's internal equipment bay and reverts to `Neutral`.
    #[inline]
    pub fn return_to_bay(&mut self) {
        self.holder = ControllerHolder::InDroneBay;
        self.linked = false;
    }

    /// Activates remote link if held by a live operator.
    #[inline]
    pub fn activate_link(&mut self) -> bool {
        if self.holder.is_live_operator() {
            self.linked = true;
            true
        } else {
            self.linked = false;
            false
        }
    }

    /// Deactivates remote link without dropping the controller box.
    #[inline]
    pub fn deactivate_link(&mut self) {
        self.linked = false;
    }

    /// Returns `true` if `distance_m` is within the UAV's remote-link range.
    #[inline]
    pub fn is_in_range(&self, distance_m: f32) -> bool {
        distance_m >= 0.0 && distance_m <= self.signal_range
    }

    /// Cycles the UAV sensor camera mode (`Optical` / `ThermalWhiteHot` / `ThermalBlackHot`).
    #[inline]
    pub fn cycle_sensor(&mut self) -> SensorViewMode {
        self.sensor_mode = self.sensor_mode.cycle_next();
        self.sensor_mode
    }

    /// Cycles optics zoom between `1x`, `2.5x`, and `6x`.
    #[inline]
    pub fn cycle_zoom(&mut self) -> f32 {
        self.zoom_index = (self.zoom_index + 1) % (SENSOR_ZOOM_LEVELS.len() as u8);
        self.zoom_factor()
    }

    /// Returns the current optics zoom multiplier.
    #[inline]
    pub fn zoom_factor(&self) -> f32 {
        let idx = (self.zoom_index as usize).min(SENSOR_ZOOM_LEVELS.len() - 1);
        SENSOR_ZOOM_LEVELS[idx]
    }

    /// Advances weapon cooldown timers by `dt` seconds.
    #[inline]
    pub fn step(&mut self, dt: f32) {
        let dt = dt.max(0.0);
        self.light_gun_cooldown = (self.light_gun_cooldown - dt).max(0.0);
        self.missile_cooldown = (self.missile_cooldown - dt).max(0.0);
    }

    /// Returns `true` if the UAV is actively linked and its light gun can fire.
    #[inline]
    pub fn can_fire_light_gun(&self) -> bool {
        self.is_controlled() && self.light_gun_ammo > 0 && self.light_gun_cooldown <= 0.0
    }

    /// Fires the UAV's light gun if linked, loaded, and off cooldown.
    pub fn fire_light_gun(&mut self) -> Option<UavShotResult> {
        if !self.can_fire_light_gun() {
            return None;
        }
        self.light_gun_ammo -= 1;
        self.light_gun_cooldown = UAV_LIGHT_GUN_COOLDOWN;
        Some(UavShotResult {
            weapon: UavWeapon::LightGun,
            damage: UAV_LIGHT_GUN_DAMAGE,
            blast_radius: 0.0,
            ammo_remaining: self.light_gun_ammo,
        })
    }

    /// Returns `true` if the UAV is actively linked and a guided missile can launch.
    #[inline]
    pub fn can_fire_missile(&self) -> bool {
        self.is_controlled() && self.missile_ammo > 0 && self.missile_cooldown <= 0.0
    }

    /// Launches a guided missile if linked, loaded, and off cooldown.
    pub fn fire_missile(&mut self) -> Option<UavShotResult> {
        if !self.can_fire_missile() {
            return None;
        }
        self.missile_ammo -= 1;
        self.missile_cooldown = UAV_MISSILE_COOLDOWN;
        Some(UavShotResult {
            weapon: UavWeapon::GuidedMissile,
            damage: UAV_MISSILE_DAMAGE,
            blast_radius: UAV_MISSILE_BLAST_RADIUS,
            ammo_remaining: self.missile_ammo,
        })
    }

    /// Restocks the UAV's light gun and guided missiles.
    #[inline]
    pub fn rearm(&mut self) {
        self.light_gun_ammo = UAV_LIGHT_GUN_MAX_AMMO;
        self.missile_ammo = UAV_MISSILE_MAX_AMMO;
    }
}

/// Fixed-capacity zero-allocation pool of [`UavLink`] entries.
#[derive(Copy, Clone, Debug)]
pub struct UavLinkPool {
    slots: [Option<UavLink>; MAX_UAV_LINKS],
}

impl Default for UavLinkPool {
    fn default() -> Self {
        Self::new()
    }
}

impl UavLinkPool {
    /// Creates an empty pool with zero heap allocations.
    #[inline]
    pub const fn new() -> Self {
        Self {
            slots: [None; MAX_UAV_LINKS],
        }
    }

    /// Registers a new UAV by `vehicle_id`, returning its pool slot if space remains.
    pub fn register(&mut self, vehicle_id: u32) -> Option<usize> {
        if let Some(existing) = self.find_by_vehicle(vehicle_id) {
            return Some(existing);
        }
        for (idx, slot) in self.slots.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(UavLink::new(vehicle_id));
                return Some(idx);
            }
        }
        None
    }

    /// Removes the UAV entry at `slot`.
    #[inline]
    pub fn unregister(&mut self, slot: usize) {
        if let Some(entry) = self.slots.get_mut(slot) {
            *entry = None;
        }
    }

    /// Returns a shared reference to the UAV link at `slot`.
    #[inline]
    pub fn get(&self, slot: usize) -> Option<&UavLink> {
        self.slots.get(slot).and_then(Option::as_ref)
    }

    /// Returns a mutable reference to the UAV link at `slot`.
    #[inline]
    pub fn get_mut(&mut self, slot: usize) -> Option<&mut UavLink> {
        self.slots.get_mut(slot).and_then(Option::as_mut)
    }

    /// Finds the pool slot matching `vehicle_id`.
    pub fn find_by_vehicle(&self, vehicle_id: u32) -> Option<usize> {
        for (idx, slot) in self.slots.iter().enumerate() {
            if let Some(link) = slot {
                if link.vehicle_id == vehicle_id {
                    return Some(idx);
                }
            }
        }
        None
    }

    /// Returns a mutable reference to the UAV link matching `vehicle_id`.
    pub fn find_by_vehicle_mut(&mut self, vehicle_id: u32) -> Option<&mut UavLink> {
        let idx = self.find_by_vehicle(vehicle_id)?;
        self.get_mut(idx)
    }

    /// Advances cooldown timers on all active UAV links.
    pub fn step_all(&mut self, dt: f32) {
        for slot in &mut self.slots {
            if let Some(link) = slot {
                link.step(dt);
            }
        }
    }

    /// Returns the number of registered UAV links.
    pub fn active_count(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }
}

/// Selectable side-firing weapon batteries aboard an AC-130 gunship.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Ac130Battery {
    Autocannon25,
    Bofors40,
    Howitzer105,
}

impl Ac130Battery {
    /// Array index (`0..3`) for per-battery ammo and cooldown tables.
    #[inline]
    pub const fn index(self) -> usize {
        match self {
            Ac130Battery::Autocannon25 => 0,
            Ac130Battery::Bofors40 => 1,
            Ac130Battery::Howitzer105 => 2,
        }
    }

    /// Cycles through the three gunship batteries in caliber order.
    #[inline]
    pub const fn cycle_next(self) -> Self {
        match self {
            Ac130Battery::Autocannon25 => Ac130Battery::Bofors40,
            Ac130Battery::Bofors40 => Ac130Battery::Howitzer105,
            Ac130Battery::Howitzer105 => Ac130Battery::Autocannon25,
        }
    }

    /// Seconds between consecutive shots for this battery.
    #[inline]
    pub const fn fire_interval(self) -> f32 {
        match self {
            Ac130Battery::Autocannon25 => 0.09,
            Ac130Battery::Bofors40 => 0.45,
            Ac130Battery::Howitzer105 => 3.8,
        }
    }

    /// High-explosive splash radius in meters.
    #[inline]
    pub const fn blast_radius(self) -> f32 {
        match self {
            Ac130Battery::Autocannon25 => 1.8,
            Ac130Battery::Bofors40 => 5.5,
            Ac130Battery::Howitzer105 => 14.0,
        }
    }

    /// Peak direct/center blast damage.
    #[inline]
    pub const fn damage(self) -> f32 {
        match self {
            Ac130Battery::Autocannon25 => 38.0,
            Ac130Battery::Bofors40 => 145.0,
            Ac130Battery::Howitzer105 => 520.0,
        }
    }

    /// Muzzle velocity in meters per second.
    #[inline]
    pub const fn muzzle_speed(self) -> f32 {
        match self {
            Ac130Battery::Autocannon25 => 1_100.0,
            Ac130Battery::Bofors40 => 880.0,
            Ac130Battery::Howitzer105 => 500.0,
        }
    }

    /// Standard onboard ammunition load for this battery.
    #[inline]
    pub const fn default_ammo(self) -> u16 {
        match self {
            Ac130Battery::Autocannon25 => 1_800,
            Ac130Battery::Bofors40 => 256,
            Ac130Battery::Howitzer105 => 60,
        }
    }

    /// Short uppercase label suitable for HUD readouts.
    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            Ac130Battery::Autocannon25 => "25MM AUTOCANNON",
            Ac130Battery::Bofors40 => "40MM BOFORS",
            Ac130Battery::Howitzer105 => "105MM HOWITZER",
        }
    }
}

/// Descriptor returned when an AC-130 battery fires.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Ac130ShotResult {
    pub battery: Ac130Battery,
    pub damage: f32,
    pub blast_radius: f32,
    pub muzzle_speed: f32,
    pub ammo_remaining: u16,
}

/// Runtime state for the AC-130 gunship thermal weapons officer station.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Ac130StationState {
    pub active_battery: Ac130Battery,
    pub sensor_mode: SensorViewMode,
    pub zoom_index: u8,
    pub ammo: [u16; 3],
    pub cooldown: [f32; 3],
    pub orbit_center: Vec3,
    pub orbit_radius: f32,
    pub orbit_altitude: f32,
    pub orbit_angle: f32,
    /// Gunner reticle offset `(dx, dz)` relative to `orbit_center` on the target plane.
    pub aim_offset: Vec2,
}

impl Ac130StationState {
    /// Initializes an AC-130 weapons station orbiting `orbit_center` on white-hot thermal.
    #[inline]
    pub const fn new(orbit_center: Vec3) -> Self {
        Self {
            active_battery: Ac130Battery::Autocannon25,
            sensor_mode: SensorViewMode::ThermalWhiteHot,
            zoom_index: 0,
            ammo: [
                Ac130Battery::Autocannon25.default_ammo(),
                Ac130Battery::Bofors40.default_ammo(),
                Ac130Battery::Howitzer105.default_ammo(),
            ],
            cooldown: [0.0; 3],
            orbit_center,
            orbit_radius: AC130_DEFAULT_ORBIT_RADIUS,
            orbit_altitude: AC130_DEFAULT_ORBIT_ALTITUDE,
            orbit_angle: 0.0,
            aim_offset: Vec2::ZERO,
        }
    }

    /// Cycles the active weapon battery (`25 mm -> 40 mm -> 105 mm -> 25 mm`).
    #[inline]
    pub fn cycle_battery(&mut self) -> Ac130Battery {
        self.active_battery = self.active_battery.cycle_next();
        self.active_battery
    }

    /// Selects a specific weapon battery directly.
    #[inline]
    pub fn select_battery(&mut self, battery: Ac130Battery) {
        self.active_battery = battery;
    }

    /// Cycles optics mode (`ThermalWhiteHot -> ThermalBlackHot -> Optical`).
    #[inline]
    pub fn cycle_sensor(&mut self) -> SensorViewMode {
        self.sensor_mode = self.sensor_mode.cycle_next();
        self.sensor_mode
    }

    /// Cycles zoom magnification (`1x -> 2.5x -> 6x -> 1x`).
    #[inline]
    pub fn cycle_zoom(&mut self) -> f32 {
        self.zoom_index = (self.zoom_index + 1) % (SENSOR_ZOOM_LEVELS.len() as u8);
        self.zoom_factor()
    }

    /// Returns the current optics zoom multiplier.
    #[inline]
    pub fn zoom_factor(&self) -> f32 {
        let idx = (self.zoom_index as usize).min(SENSOR_ZOOM_LEVELS.len() - 1);
        SENSOR_ZOOM_LEVELS[idx]
    }

    /// Remaining rounds for `battery`.
    #[inline]
    pub const fn ammo_for(&self, battery: Ac130Battery) -> u16 {
        self.ammo[battery.index()]
    }

    /// Remaining cooldown seconds for `battery`.
    #[inline]
    pub const fn cooldown_for(&self, battery: Ac130Battery) -> f32 {
        self.cooldown[battery.index()]
    }

    /// Returns `true` if the currently selected battery has ammo and is off cooldown.
    #[inline]
    pub fn can_fire(&self) -> bool {
        let idx = self.active_battery.index();
        self.ammo[idx] > 0 && self.cooldown[idx] <= 0.0
    }

    /// Advances all three battery cooldown timers by `dt` seconds.
    #[inline]
    pub fn step(&mut self, dt: f32) {
        let dt = dt.max(0.0);
        for cd in &mut self.cooldown {
            *cd = (*cd - dt).max(0.0);
        }
    }

    /// Fires the active battery if loaded and off cooldown.
    pub fn fire(&mut self) -> Option<Ac130ShotResult> {
        let battery = self.active_battery;
        let idx = battery.index();
        if self.ammo[idx] == 0 || self.cooldown[idx] > 0.0 {
            return None;
        }
        self.ammo[idx] -= 1;
        self.cooldown[idx] = battery.fire_interval();
        Some(Ac130ShotResult {
            battery,
            damage: battery.damage(),
            blast_radius: battery.blast_radius(),
            muzzle_speed: battery.muzzle_speed(),
            ammo_remaining: self.ammo[idx],
        })
    }

    /// Restocks all three AC-130 batteries to their default loads.
    #[inline]
    pub fn reload_all(&mut self) {
        self.ammo = [
            Ac130Battery::Autocannon25.default_ammo(),
            Ac130Battery::Bofors40.default_ammo(),
            Ac130Battery::Howitzer105.default_ammo(),
        ];
    }

    /// Advances the pylon-turn orbit angle counterclockwise around `orbit_center`.
    #[inline]
    pub fn advance_orbit(&mut self, dt: f32, angular_speed: f32) {
        self.orbit_angle = (self.orbit_angle + angular_speed * dt.max(0.0)).rem_euclid(TAU);
    }

    /// Computes the gunship's position along its circular pylon-turn orbit.
    #[inline]
    pub fn aircraft_pos(&self) -> Vec3 {
        let (sin_a, cos_a) = self.orbit_angle.sin_cos();
        Vec3::new(
            self.orbit_center.x + cos_a * self.orbit_radius,
            self.orbit_center.y + self.orbit_altitude,
            self.orbit_center.z + sin_a * self.orbit_radius,
        )
    }

    /// Computes the pylon-turn ground aim point for left-side guns.
    ///
    /// In a classic left-hand pylon turn, the aircraft banks inward toward the orbit
    /// center so the side-mounted guns stay trained on the target without constant
    /// azimuth slewing. `bank_angle_rad` adjusts the radial depression offset relative
    /// to the gunship's altitude above the target plane, while `aim_offset` shifts the
    /// tracked point around `orbit_center`.
    pub fn pylon_aim_point(&self, aircraft_pos: Vec3, bank_angle_rad: f32) -> Vec3 {
        let target = Vec3::new(
            self.orbit_center.x + self.aim_offset.x,
            self.orbit_center.y,
            self.orbit_center.z + self.aim_offset.y,
        );
        let to_target = Vec2::new(target.x - aircraft_pos.x, target.z - aircraft_pos.z);
        let horiz_dist = to_target.length();
        let height = (aircraft_pos.y - target.y).max(1.0);
        if horiz_dist < 1.0e-3 || bank_angle_rad.abs() < 1.0e-4 {
            return target;
        }
        // Ideal left-wing depression angle places the boresight directly on target.
        let ideal_bank = height.atan2(horiz_dist);
        let clamped_bank = bank_angle_rad.clamp(0.1, 1.35);
        let projected_dist = (height / clamped_bank.tan()).clamp(0.0, horiz_dist * 3.0);
        // Blend cleanly toward exact center lock when bank matches the pylon geometry.
        let dir = to_target / horiz_dist;
        let bank_err = (clamped_bank - ideal_bank).abs();
        if bank_err < 1.0e-3 {
            target
        } else {
            let hit = Vec2::new(aircraft_pos.x, aircraft_pos.z) + dir * projected_dist;
            Vec3::new(hit.x, target.y, hit.y)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uav_unmanned_contract_and_faction_transfer() {
        let mut uav = UavLink::new(42);
        assert!(!uav.can_board_human());
        assert_eq!(uav.holder, ControllerHolder::InDroneBay);
        assert_eq!(uav.effective_faction(), Faction::Neutral);
        assert!(!uav.activate_link());
        assert!(!uav.is_controlled());

        // Player picks up controller box from drone bay and activates remote link.
        assert!(uav.pickup_controller(ControllerHolder::Player));
        assert_eq!(uav.effective_faction(), Faction::Player);
        assert!(!uav.is_controlled());
        assert!(uav.activate_link());
        assert!(uav.is_controlled());

        // Cannot steal an already-held box via simple pickup.
        assert!(!uav.pickup_controller(ControllerHolder::Enemy(7)));
        assert_eq!(uav.effective_faction(), Faction::Player);

        // Dropping the box severs link and reverts UAV to Neutral.
        let drop_pos = Vec3::new(12.0, 0.0, -8.0);
        uav.drop_controller(drop_pos);
        assert_eq!(uav.holder, ControllerHolder::OnGround(drop_pos));
        assert_eq!(uav.effective_faction(), Faction::Neutral);
        assert!(!uav.is_controlled());
        assert!(uav.fire_light_gun().is_none());

        // Enemy picks up controller from ground and takes over the UAV.
        assert!(uav.pickup_controller(ControllerHolder::Enemy(7)));
        assert_eq!(uav.effective_faction(), Faction::Enemy);
        assert!(uav.activate_link());
        assert!(uav.is_controlled());
        let shot = uav.fire_light_gun().expect("linked enemy UAV should fire");
        assert_eq!(shot.weapon, UavWeapon::LightGun);
        assert_eq!(shot.ammo_remaining, UAV_LIGHT_GUN_MAX_AMMO - 1);

        // Guided missile launch respects cooldown.
        assert!(uav.fire_missile().is_some());
        assert!(uav.fire_missile().is_none());
        uav.step(UAV_MISSILE_COOLDOWN);
        assert!(uav.fire_missile().is_some());
    }

    #[test]
    fn uav_pool_registers_and_steps_without_alloc() {
        let mut pool = UavLinkPool::new();
        let s0 = pool.register(100).expect("slot 0");
        let s1 = pool.register(200).expect("slot 1");
        assert_eq!(pool.register(100), Some(s0));
        assert_eq!(pool.active_count(), 2);

        let u0 = pool.get_mut(s0).expect("uav 0");
        u0.pickup_controller(ControllerHolder::Ally(3));
        u0.activate_link();
        assert!(u0.fire_light_gun().is_some());
        assert!(!u0.can_fire_light_gun());

        pool.step_all(UAV_LIGHT_GUN_COOLDOWN);
        assert!(pool.get(s0).expect("uav 0").can_fire_light_gun());

        pool.unregister(s1);
        assert_eq!(pool.active_count(), 1);
        assert!(pool.find_by_vehicle(200).is_none());
    }

    #[test]
    fn ac130_cycles_batteries_cooldowns_ammo_and_optics() {
        let center = Vec3::new(100.0, 0.0, 50.0);
        let mut st = Ac130StationState::new(center);

        // Optics & zoom defaults and cycling.
        assert_eq!(st.sensor_mode, SensorViewMode::ThermalWhiteHot);
        assert_eq!(st.cycle_sensor(), SensorViewMode::ThermalBlackHot);
        assert_eq!(st.cycle_sensor(), SensorViewMode::Optical);
        assert_eq!(st.cycle_sensor(), SensorViewMode::ThermalWhiteHot);

        assert!((st.zoom_factor() - 1.0).abs() < 1.0e-5);
        assert!((st.cycle_zoom() - 2.5).abs() < 1.0e-5);
        assert!((st.cycle_zoom() - 6.0).abs() < 1.0e-5);
        assert!((st.cycle_zoom() - 1.0).abs() < 1.0e-5);

        // 25 mm autocannon cooldown & ammo.
        assert_eq!(st.active_battery, Ac130Battery::Autocannon25);
        let r25 = st.fire().expect("25mm shot");
        assert_eq!(r25.battery, Ac130Battery::Autocannon25);
        assert_eq!(r25.ammo_remaining, Ac130Battery::Autocannon25.default_ammo() - 1);
        assert!(st.fire().is_none());
        st.step(0.05);
        assert!(st.fire().is_none());
        st.step(0.05);
        assert!(st.fire().is_some());

        // Cycle to 40 mm Bofors.
        assert_eq!(st.cycle_battery(), Ac130Battery::Bofors40);
        let r40 = st.fire().expect("40mm shot");
        assert_eq!(r40.battery, Ac130Battery::Bofors40);
        assert!(r40.blast_radius > r25.blast_radius);
        assert!(st.fire().is_none());
        st.step(0.45);
        assert!(st.fire().is_some());

        // Cycle to 105 mm Howitzer and verify empty-ammo rejection.
        assert_eq!(st.cycle_battery(), Ac130Battery::Howitzer105);
        st.ammo[Ac130Battery::Howitzer105.index()] = 1;
        let r105 = st.fire().expect("last 105mm shell");
        assert_eq!(r105.ammo_remaining, 0);
        assert!(r105.damage > r40.damage);
        st.step(3.8);
        assert!(!st.can_fire());
        assert!(st.fire().is_none());

        // Cycle wraps back to 25 mm.
        assert_eq!(st.cycle_battery(), Ac130Battery::Autocannon25);
    }

    #[test]
    fn ac130_pylon_orbit_aim_tracks_center() {
        let center = Vec3::new(200.0, 10.0, -100.0);
        let mut st = Ac130StationState::new(center);
        let pos = st.aircraft_pos();
        let ideal_bank = st.orbit_altitude.atan2(st.orbit_radius);

        let aim = st.pylon_aim_point(pos, ideal_bank);
        assert!((aim - center).length() < 1.0e-3);

        // Orbiting around keeps the ideal pylon aim point locked on center.
        st.advance_orbit(1.5, AC130_DEFAULT_ORBIT_SPEED_RAD);
        let pos2 = st.aircraft_pos();
        assert!((pos2 - pos).length() > 1.0);
        let aim2 = st.pylon_aim_point(pos2, ideal_bank);
        assert!((aim2 - center).length() < 1.0e-3);
    }
}
