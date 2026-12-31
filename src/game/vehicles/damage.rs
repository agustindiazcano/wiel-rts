//! Damage and service of drivable ground vehicles. One unit of work is one hull point.
use super::*;
use crate::game::models::chassis;

#[derive(Clone, Copy, Debug, Default)]
pub struct Faults {
    pub flats: u32,
    pub engine: f32,
    tire_progress: f32,
    pub glass: u8,
    pub open: u8,
    glass_progress: f32,
}

const TIRE: f32 = 82.5;

impl Faults {
    pub(super) fn service(&mut self, mut work: f32) -> f32 {
        while self.flats != 0 {
            let need = TIRE - self.tire_progress;
            if work < need {
                self.tire_progress += work;
                return 0.0;
            }
            work -= need;
            self.tire_progress = 0.0;
            self.flats &= self.flats - 1;
        }
        while self.glass != 0 {
            let need = 27.5 - self.glass_progress;
            if work < need {
                self.glass_progress += work;
                return 0.0;
            }
            work -= need;
            self.glass_progress = 0.0;
            self.glass &= self.glass - 1;
        }
        let engine = self.engine.min(work);
        self.engine -= engine;
        work - engine
    }
}

impl Vehicle {
    pub fn work_left(&self) -> f32 {
        self.max_hp - self.hp + 27.5 * self.faults.glass.count_ones() as f32
            - self.faults.glass_progress
            + self.faults.engine
            + TIRE * self.faults.flats.count_ones() as f32
            - self.faults.tire_progress
    }

    pub fn mobility(&self) -> f32 {
        (1.0 - 0.6 * self.faults.engine / 110.0)
            * 0.61_f32.powi(self.faults.flats.count_ones() as i32)
    }

    pub(super) fn hurt_hull(&mut self, loss: f32, motor: bool) -> bool {
        if self.hp <= 0.0 || loss <= 0.0 {
            return false;
        }
        if motor {
            self.faults.engine = (self.faults.engine + loss * 1.4).min(110.0);
        }
        self.hp = (self.hp - loss).max(0.0);
        if self.hp > 0.0 {
            return false;
        }
        self.order = None;
        self.power = 0.0;
        self.faults.glass = 63;
        // Its tank goes off later, if it has fuel (`fire.rs`)
        self.ignite();
        true
    }

    pub fn strike(&mut self, at: Vec3, dir: Vec3, damage: f32) -> bool {
        use VehicleKind::*;
        if self.hp <= 0.0 || matches!(self.kind, Tank | MediumTank) {
            return false;
        }
        let inv = self.rotation().inverse();
        let p = (inv * (at - self.pos)) / self.look.1;
        let d = inv * dir;
        if let Some(c) = chassis::of(self.look.0).filter(|c| c.belt.is_none()) {
            for (i, a) in c.axles.iter().enumerate() {
                for s in [-1.0, 1.0] {
                    if a.x == 0.0 && s < 0.0 {
                        continue;
                    }
                    let diff = Vec3::new(s * a.x, a.y, a.z) - p;
                    if (diff - d * diff.dot(d).clamp(0.0, 0.85)).length() <= a.radius {
                        self.faults.flats |= 1 << (2 * i + (s > 0.0) as usize);
                        return false;
                    }
                }
            }
        }
        let loss = match self.kind {
            Apc => 0.0,
            Humvee => (damage - 48.0).max(0.0) * 0.24,
            _ => damage * 0.65,
        };
        self.hurt_hull(loss, p.z > self.spec().body.2 * 0.52 && p.y < 1.45)
    }
}

impl Vehicles {
    pub fn blast(&mut self, at: Vec3, radius: f32, damage: f32) {
        use VehicleKind::*;
        if radius <= 0.0 || damage <= 0.0 {
            return;
        }
        for v in self
            .list
            .iter_mut()
            .filter(|v| v.kind.rolls())
        {
            if v.hp > 0.0 {
                let p = v.rotation().inverse() * (at - v.pos);
                let (w, b, f) = v.spec().body;
                let closest = p.clamp(Vec3::new(-w, 0.0, b), Vec3::new(w, v.roof(), f));
                let hit = damage * (1.0 - p.distance(closest) / radius).max(0.0);
                let loss = match v.kind {
                    Tank | MediumTank => {
                        (hit - 120.0).max(0.0) * if p.z < b * 0.6 { 1.4 } else { 0.72 }
                    }
                    Apc => hit * 0.39,
                    Humvee => hit * 0.52,
                    _ => hit,
                };
                if loss > 50.0 && v.saloon() {
                    v.faults.glass = 63;
                }
                v.hurt_hull(loss, closest.z > f * 0.6);
                v.warm(loss / v.max_hp);
            }
            v.blast_impulse(at, radius, damage);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tire_engine_and_wreck() {
        let mut v = Vehicle::new(VehicleKind::Car, Vec2::ZERO, 0.0);
        let hub = &chassis::of(v.look.0).unwrap().axles[0];
        v.strike(v.pos + Vec3::new(1.07, hub.y, hub.z), -Vec3::X, 40.0);
        assert_eq!(v.faults.flats, 2);
        v.repair(55.0);
        assert!(v.mobility() < 0.7);
        v.repair(27.5);
        assert_eq!(v.mobility(), 1.0);
        v.strike(v.pos + Vec3::new(0.0, 0.8, 2.8), -Vec3::Z, 130.0);
        assert_eq!(v.faults.engine, 110.0);
        v.repair(v.work_left());
        assert!(!v.needs_repair());
        assert!(v.hurt_hull(300.0, false));
        assert!(!v.repair(500.0));
    }

    #[test]
    fn armor_resists_rifles_and_grenades() {
        let mut cars = Vehicles::default();
        for mesh in [MeshId::Tank, MeshId::Humvee, MeshId::Saloon] {
            cars.leave(mesh, Vec2::ZERO, 0.0);
        }
        for v in &mut cars.list {
            v.strike(v.pos + Vec3::Y, -Vec3::Z, 40.0);
        }
        assert_eq!(cars.list[0].hp, 900.0);
        assert_eq!(cars.list[1].hp, 360.0);
        let at = cars.list[0].pos;
        cars.blast(at, 5.0, 130.0);
        assert!(cars.list[0].hp > 890.0 && cars.list[1].hp > 290.0 && cars.list[2].hp < 100.0);
    }
}
