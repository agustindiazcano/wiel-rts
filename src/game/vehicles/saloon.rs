//! Serviceable four-door body fitted to the street chassis. Local +Z is the hood.
use super::*;

const PAINT: [f32; 4] = [0.09, 0.29, 0.42, 1.0];
const RUBBER: [f32; 4] = [0.032, 0.043, 0.05, 1.0];
const CHROME: [f32; 4] = [0.46, 0.51, 0.53, 1.0];

impl Vehicle {
    pub fn saloon(&self) -> bool {
        self.kind == VehicleKind::Car && self.look.0 == MeshId::Saloon
    }

    pub fn panel(&self, feet: Vec3) -> usize {
        let p = self.rotation().inverse() * (feet - self.pos) / self.look.1;
        if p.z.abs() > 1.4 {
            4 + (p.z < 0.0) as usize
        } else {
            2 * (p.z < 0.0) as usize + (p.x > 0.0) as usize
        }
    }

    fn hinge(&self, i: usize) -> Mat4 {
        if self.faults.open & (1 << i) == 0 {
            return Mat4::IDENTITY;
        }
        let s = if i % 2 == 0 { -1.0 } else { 1.0 };
        let (at, rot) = if i < 4 {
            (
                Vec3::new(s * 0.98, 0.0, if i < 2 { 1.18 } else { 0.0 }),
                Mat4::from_rotation_y(-s * 1.12),
            )
        } else {
            (
                Vec3::new(0.0, 1.01, -s * 1.22),
                Mat4::from_rotation_x(s * 1.15),
            )
        };
        Mat4::from_translation(at) * rot * Mat4::from_translation(-at)
    }

    pub fn draw_saloon(&self, renderer: &mut Renderer, m: Mat4) {
        let mut put = |mesh: MeshId, frame: Mat4, pos: Vec3, size: Vec3, color: [f32; 4]| {
            let mat = m * frame * Mat4::from_translation(pos) * Mat4::from_scale(size);
            let tint = if self.hp <= 0.0 {
                [0.07, 0.06, 0.05, 1.0]
            } else {
                std::array::from_fn(|c| color[c] + ([0.07, 0.06, 0.05, 1.0][c] - color[c]) * self.blaze.char)
            };
            renderer.submit(
                mesh,
                InstanceRaw::new(mat, tint),
                mat.w_axis.truncate(),
                size.length() * 0.6,
            );
        };
        let fixed = Mat4::IDENTITY;
        let block = MeshId::RoomPlain;
        let v = Vec3::new;
        put(block, fixed, v(0., 0.41, 0.), v(1.61, 0.24, 5.47), RUBBER);
        put(block, fixed, v(0., 1.58, 0.), v(2.0, 0.09, 2.49), PAINT);
        put(block, fixed, v(0., 0.85, 1.02), v(1.83, 0.28, 0.35), RUBBER);
        put(
            block,
            fixed,
            v(0.42, 0.96, 0.74),
            v(0.36, 0.065, 0.08),
            CHROME,
        );
        // Steering rim, pedals and instrument binnacle.
        for i in 0..12 {
            let a = TAU * i as f32 / 12.0;
            let rim = Mat4::from_translation(v(0.42, 1.02, 0.72))
                * Mat4::from_rotation_x(-0.42)
                * Mat4::from_rotation_z(a);
            put(block, rim, v(0., 0.17, 0.), v(0.10, 0.035, 0.04), RUBBER);
        }
        put(
            block,
            fixed,
            v(0.42, 1.02, 0.72),
            v(0.32, 0.06, 0.05),
            RUBBER,
        );
        put(block, fixed, v(0.42, 1.01, 0.83), v(0.1, 0.1, 0.24), RUBBER);
        put(block, fixed, v(0., 0.69, 0.23), v(0.2, 0.34, 0.84), RUBBER);
        put(block, fixed, v(0., 0.91, 0.49), v(0.04, 0.2, 0.04), CHROME);
        put(
            block,
            fixed,
            v(0., 1.01, 0.49),
            v(0.075, 0.075, 0.075),
            RUBBER,
        );
        for s in [-1.0, 1.0] {
            let front = s > 0.0;
            let lid = if front { 4 } else { 5 };
            put(
                block,
                fixed,
                v(0., 0.72, s * 1.23),
                v(1.94, 0.51, 0.09),
                PAINT,
            );
            put(
                block,
                fixed,
                v(0., 0.70, s * 2.67),
                v(2.02, 0.49, 0.15),
                PAINT,
            );
            put(
                block,
                fixed,
                v(0., 0.49, s * 2.78),
                v(2.1, 0.15, 0.16),
                CHROME,
            );
            put(
                block,
                fixed,
                v(0., 0.79, s * 2.76),
                v(1.02, 0.22, 0.05),
                RUBBER,
            );
            for x in [-0.97, 0.97] {
                put(
                    block,
                    fixed,
                    v(x, 0.84, s * 1.96),
                    v(0.12, 0.23, 1.48),
                    PAINT,
                );
                put(
                    block,
                    fixed,
                    v(x, 1.26, s * 1.2),
                    v(0.09, 0.62, 0.08),
                    PAINT,
                );
                put(
                    block,
                    fixed,
                    v(x * 0.8, 0.81, s * 2.76),
                    v(0.39, 0.18, 0.06),
                    if front {
                        [0.88, 0.91, 0.83, 1.0]
                    } else if self.braking {
                        [1.0, 0.03, 0.01, 2.0]
                    } else {
                        [0.46, 0.02, 0.01, 1.0]
                    },
                );
            }
            // Front and rear corners leave room for the wheel wells.
            for side in [-1.0, 1.0] {
                put(
                    block,
                    fixed,
                    v(side * 0.96, 0.59, s * 2.31),
                    v(0.13, 0.31, 0.58),
                    PAINT,
                );
                put(
                    block,
                    fixed,
                    v(side * 0.98, 0.71, s * 1.95),
                    v(0.12, 0.04, 1.47),
                    CHROME,
                );
                put(
                    block,
                    fixed,
                    v(side * 0.98, 0.64, s * 1.22),
                    v(0.1, 0.19, 0.085),
                    PAINT,
                );
            }
            if front {
                for i in -4..=4 {
                    put(
                        block,
                        fixed,
                        v(i as f32 * 0.104, 0.79, 2.79),
                        v(0.02, 0.19, 0.02),
                        CHROME,
                    );
                }
                put(block, fixed, v(0., 0.69, 1.95), v(1.25, 0.35, 0.9), RUBBER);
                for x in -3..=3 {
                    put(
                        block,
                        fixed,
                        v(x as f32 * 0.15, 0.88, 1.95),
                        v(0.07, 0.05, 0.72),
                        CHROME,
                    );
                }
            }
            put(
                block,
                self.hinge(lid),
                v(0., 1., s * 1.98),
                v(2.04, 0.085, 1.52),
                PAINT,
            );
            if self.faults.glass & (1 << lid) == 0 {
                put(
                    MeshId::AmoebaPane,
                    fixed,
                    v(0., 1.285, s * 1.19),
                    v(1.91, 0.53, 1.),
                    [1.; 4],
                );
            }
        }
        for i in 0..4 {
            let s = if i % 2 == 0 { -1.0 } else { 1.0 };
            let z = if i < 2 { 0.59 } else { -0.59 };
            let door = self.hinge(i);
            put(
                block,
                door,
                v(s * 1.032, 0.71, z),
                v(0.025, 0.04, 1.16),
                CHROME,
            );
            put(
                block,
                door,
                v(s * 0.98, 1.53, z),
                v(0.064, 0.045, 1.14),
                RUBBER,
            );
            if i < 2 {
                put(
                    block,
                    door,
                    v(s * 1.105, 1.045, 1.01),
                    v(0.22, 0.13, 0.11),
                    RUBBER,
                );
                put(
                    block,
                    door,
                    v(s * 1.105, 1.045, 0.95),
                    v(0.19, 0.105, 0.012),
                    CHROME,
                );
            }
            put(block, door, v(s * 0.98, 0.69, z), v(0.1, 0.66, 1.16), PAINT);
            put(
                block,
                door,
                v(s * 1.04, 0.91, z - 0.35),
                v(0.04, 0.05, 0.22),
                CHROME,
            );
            put(
                block,
                door,
                v(s * 0.98, 1.28, z - 0.55),
                v(0.07, 0.56, 0.065),
                RUBBER,
            );
            if self.faults.glass & (1 << i) == 0 {
                let pane = door
                    * Mat4::from_translation(v(s * 0.98, 1.28, z))
                    * Mat4::from_rotation_y(FRAC_PI_2);
                put(
                    MeshId::AmoebaPane,
                    pane,
                    Vec3::ZERO,
                    v(1.1, 0.54, 1.),
                    [1.; 4],
                );
            }
            let fabric = [0.22, 0.16, 0.11, 1.];
            put(
                block,
                fixed,
                v(s * 0.46, 0.62, z),
                v(0.7, 0.2, 0.79),
                fabric,
            );
            put(
                block,
                fixed,
                v(s * 0.46, 0.91, z - 0.39),
                v(0.7, 0.69, 0.16),
                fabric,
            );
            put(
                block,
                fixed,
                v(s * 0.46, 1.31, z - 0.39),
                v(0.37, 0.19, 0.17),
                fabric,
            );
        }
    }
}

impl Vehicle {
    pub fn shoot_pane(
        &mut self,
        from: Vec3,
        dir: Vec3,
        range: f32,
    ) -> Option<crate::game::kits::Crash> {
        if !self.saloon() || self.hp == 0.0 {
            return None;
        }
        let m = Mat4::from_scale_rotation_translation(
            Vec3::splat(self.look.1),
            self.rotation(),
            self.pos,
        );
        let mut best = range;
        let mut result = None;
        for i in 0..6 {
            if self.faults.glass & (1 << i) != 0 {
                continue;
            }
            let s = if i % 2 == 0 { -1.0 } else { 1.0 };
            let (frame, half) = if i < 4 {
                (
                    m * self.hinge(i)
                        * Mat4::from_translation(Vec3::new(
                            s * 0.98,
                            1.28,
                            if i < 2 { 0.59 } else { -0.59 },
                        ))
                        * Mat4::from_rotation_y(FRAC_PI_2),
                    0.55,
                )
            } else {
                (
                    m * Mat4::from_translation(Vec3::new(0., 1.285, -s * 1.19)),
                    0.955,
                )
            };
            let inv = frame.inverse();
            let o = inv.transform_point3(from);
            let d = inv.transform_vector3(dir);
            if d.z.abs() < 0.0001 {
                continue;
            }
            let t = -o.z / d.z;
            let hit = o + d * t;
            if t > 0.0 && t < best && hit.x.abs() < half && hit.y.abs() < 0.27 {
                best = t;
                result = Some((
                    i,
                    crate::game::kits::Crash {
                        at: from + dir * t,
                        sides: [
                            frame.transform_vector3(Vec3::X * half),
                            frame.transform_vector3(Vec3::Y * 0.27),
                        ],
                    },
                ));
            }
        }
        let (i, crash) = result?;
        self.faults.glass |= 1 << i;
        Some(crash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_independent_panels_and_repairable_glass() {
        let mut v = Vehicle::new(VehicleKind::Car, Vec2::ZERO, 0.0);
        for i in 0..6 {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let pos = if i < 4 {
                Vec3::new(side * 2.0, 0.0, if i < 2 { 0.6 } else { -0.6 })
            } else {
                Vec3::new(0.0, 0.0, -side * 3.4)
            };
            assert_eq!(v.panel(v.pos + pos), i);
            v.faults.open |= 1 << i;
            assert_ne!(v.hinge(i), Mat4::IDENTITY);
        }
        v.faults.open = 0;
        let from = v.pos + Vec3::new(3.0, 1.3, 0.59);
        assert!(v.shoot_pane(from, -Vec3::X, 3.0).is_some());
        assert!(v.shoot_pane(from, -Vec3::X, 3.0).is_none());
        assert_eq!(v.work_left(), 27.5);
        assert!(v.repair(27.5));
        assert!(v.shoot_pane(from, -Vec3::X, 3.0).is_some());
    }
}
