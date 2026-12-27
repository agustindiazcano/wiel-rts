//! Rust FFI wrapper (with pure-Rust fallback) for the C17 XPBD soft-tissue kernel (`wk_soft_step`).

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct WkSoftParams {
    pub dt: f32,
    pub stiffness: f32,
    pub damping: f32,
    pub max_stretch: f32,
    pub gravity_scale: f32,
    pub inertia_transfer: f32,
    pub wind_x: f32,
    pub wind_y: f32,
    pub wind_z: f32,
    pub substeps: i32,
}

#[cfg(feature = "c-kernels")]
extern "C" {
    fn wk_soft_step(
        n: i32,
        px: *mut f32,
        py: *mut f32,
        pz: *mut f32,
        vx: *mut f32,
        vy: *mut f32,
        vz: *mut f32,
        inv_mass: *const f32,
        rest_len: *const f32,
        p: *const WkSoftParams,
    );
}

pub struct SoftChain {
    pub px: Vec<f32>,
    pub py: Vec<f32>,
    pub pz: Vec<f32>,
    pub vx: Vec<f32>,
    pub vy: Vec<f32>,
    pub vz: Vec<f32>,
    pub inv_mass: Vec<f32>,
    pub rest_len: Vec<f32>,
}

impl SoftChain {
    pub fn new(anchor: [f32; 3], count: usize, seg_len: f32, mass_kg: f32) -> Self {
        let n = count.max(2);
        let inv_m = 1.0 / mass_kg.max(0.05);
        let mut px = Vec::with_capacity(n);
        let mut py = Vec::with_capacity(n);
        let mut pz = Vec::with_capacity(n);
        let mut inv_mass = Vec::with_capacity(n);
        let mut rest_len = Vec::with_capacity(n);
        for i in 0..n {
            px.push(anchor[0]);
            py.push(anchor[1] - i as f32 * seg_len);
            pz.push(anchor[2]);
            inv_mass.push(if i == 0 { 0.0 } else { inv_m });
            rest_len.push(if i == 0 { 0.0 } else { seg_len });
        }
        Self {
            px,
            py,
            pz,
            vx: vec![0.0; n],
            vy: vec![0.0; n],
            vz: vec![0.0; n],
            inv_mass,
            rest_len,
        }
    }

    pub fn set_anchor(&mut self, pos: [f32; 3]) {
        if !self.px.is_empty() {
            self.px[0] = pos[0];
            self.py[0] = pos[1];
            self.pz[0] = pos[2];
        }
    }

    pub fn step(&mut self, params: &WkSoftParams) {
        #[cfg(feature = "c-kernels")]
        unsafe {
            wk_soft_step(
                self.px.len() as i32,
                self.px.as_mut_ptr(),
                self.py.as_mut_ptr(),
                self.pz.as_mut_ptr(),
                self.vx.as_mut_ptr(),
                self.vy.as_mut_ptr(),
                self.vz.as_mut_ptr(),
                self.inv_mass.as_ptr(),
                self.rest_len.as_ptr(),
                params as *const WkSoftParams,
            );
        }
        #[cfg(not(feature = "c-kernels"))]
        {
            step_rust(self, params);
        }
    }

    pub fn tip(&self) -> [f32; 3] {
        let i = self.px.len() - 1;
        [self.px[i], self.py[i], self.pz[i]]
    }
}

#[cfg(not(feature = "c-kernels"))]
fn step_rust(c: &mut SoftChain, p: &WkSoftParams) {
    let n = c.px.len();
    if n <= 1 || p.dt <= 0.0 {
        return;
    }
    let sub = p.substeps.max(1);
    let h = p.dt / sub as f32;
    let damp = (1.0 - p.damping * h * 6.0).clamp(0.05, 1.0);
    let grav_y = -9.81 * p.gravity_scale;
    for _ in 0..sub {
        for i in 1..n {
            if c.inv_mass[i] <= 0.0 {
                continue;
            }
            c.vx[i] = (c.vx[i] + p.wind_x * h) * damp;
            c.vy[i] = (c.vy[i] + (grav_y + p.wind_y) * h) * damp;
            c.vz[i] = (c.vz[i] + p.wind_z * h) * damp;
            c.px[i] += c.vx[i] * h;
            c.py[i] += c.vy[i] * h;
            c.pz[i] += c.vz[i] * h;
        }
        for i in 1..n {
            let dx = c.px[i] - c.px[i - 1];
            let dy = c.py[i] - c.py[i - 1];
            let dz = c.pz[i] - c.pz[i - 1];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            if dist < 1e-6 {
                continue;
            }
            let corr = (dist - c.rest_len[i]) / dist;
            c.px[i] -= dx * corr;
            c.py[i] -= dy * corr;
            c.pz[i] -= dz * corr;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c17_xpbd_soft_chain_stays_finite_and_respects_max_stretch() {
        let mut chain = SoftChain::new([0.0, 1.5, 0.0], 4, 0.25, 1.0);
        let params = WkSoftParams {
            dt: 1.0 / 60.0,
            stiffness: 0.7,
            damping: 0.25,
            max_stretch: 0.15,
            gravity_scale: 1.0,
            inertia_transfer: 0.6,
            wind_x: 3.5,
            wind_y: 0.0,
            wind_z: 1.2,
            substeps: 4,
        };
        for step in 0..30 {
            let sway = (step as f32 * 0.2).sin() * 0.15;
            chain.set_anchor([sway, 1.5, 0.0]);
            chain.step(&params);
        }
        let tip = chain.tip();
        assert!(tip.iter().all(|v| v.is_finite()));
        assert!(tip[0] > 0.0, "wind +X should deflect tail in +X, got {tip:?}");
        // Total length from anchor to tip must stay within 3 * 0.25 * (1 + max_stretch) + eps
        let dx = tip[0] - chain.px[0];
        let dy = tip[1] - chain.py[0];
        let dz = tip[2] - chain.pz[0];
        let total = (dx * dx + dy * dy + dz * dz).sqrt();
        assert!(total <= 0.75 * 1.20, "chain stretched too far: {total}");
    }
}
