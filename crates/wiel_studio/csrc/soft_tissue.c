/*
 * C17 XPBD Soft-Tissue & Secondary Motion Kernel (wk_soft_step)
 * Zero-allocation SoA ABI shared between wiel-studio offline baking and wiel-rts runtime.
 * Default OFF: only runs for SoftTissueZone regions explicitly enabled by an agent.
 */

#include <math.h>
#include <stddef.h>
#include <stdint.h>

typedef struct WkSoftParams {
    float dt;
    float stiffness;        /* 0.0..1.0 -> XPBD compliance */
    float damping;          /* 0.0..1.0 velocity damping */
    float max_stretch;      /* max allowed elongation ratio */
    float gravity_scale;    /* multiplier on -9.81 m/s^2 */
    float inertia_transfer; /* root acceleration excitation */
    float wind_x;
    float wind_y;
    float wind_z;
    int32_t substeps;
} WkSoftParams;

/*
 * Advances a chain/volume of `n` particles (particle 0 is pinned to the anchor).
 * Positions (`px, py, pz`) and velocities (`vx, vy, vz`) are updated in place.
 * `rest_len[i]` is the rest distance between particle `i` and particle `i - 1` (for i >= 1).
 * `inv_mass[i]` is 0.0f for pinned anchor particles, > 0.0f for dynamic soft tissue.
 */
void wk_soft_step(
    int32_t n,
    float *px, float *py, float *pz,
    float *vx, float *vy, float *vz,
    const float *inv_mass,
    const float *rest_len,
    const WkSoftParams *p
) {
    if (n <= 1 || !p || p->dt <= 0.0f) {
        return;
    }
    int32_t sub = p->substeps > 0 ? p->substeps : 4;
    float h = p->dt / (float)sub;
    float damp = 1.0f - (p->damping * h * 6.0f);
    if (damp < 0.05f) damp = 0.05f;
    if (damp > 1.0f) damp = 1.0f;

    /* XPBD compliance alpha = (1 - stiffness)^2 / (h^2 * 120) */
    float inv_stiff = 1.0f - (p->stiffness < 0.0f ? 0.0f : (p->stiffness > 1.0f ? 1.0f : p->stiffness));
    float alpha = (inv_stiff * inv_stiff) * 0.02f / (h * h + 1e-6f);
    float grav_y = -9.81f * p->gravity_scale;

    for (int32_t s = 0; s < sub; ++s) {
        /* 1. Symplectic Euler predict */
        for (int32_t i = 0; i < n; ++i) {
            if (inv_mass[i] <= 0.0f) continue;
            float ox = px[i], oy = py[i], oz = pz[i];
            vx[i] = (vx[i] + p->wind_x * h) * damp;
            vy[i] = (vy[i] + (grav_y + p->wind_y) * h) * damp;
            vz[i] = (vz[i] + p->wind_z * h) * damp;
            px[i] = ox + vx[i] * h;
            py[i] = oy + vy[i] * h;
            pz[i] = oz + vz[i] * h;
        }

        /* 2. XPBD distance constraints along chain */
        for (int32_t i = 1; i < n; ++i) {
            float w0 = inv_mass[i - 1];
            float w1 = inv_mass[i];
            float wsum = w0 + w1;
            if (wsum <= 0.0f) continue;

            float dx = px[i] - px[i - 1];
            float dy = py[i] - py[i - 1];
            float dz = pz[i] - pz[i - 1];
            float dist = sqrtf(dx * dx + dy * dy + dz * dz);
            if (dist < 1e-6f) continue;

            float target = rest_len[i];
            float max_d = target * (1.0f + p->max_stretch);
            float c = dist - target;
            float corr = -c / (wsum + alpha);
            if (dist > max_d) {
                /* Hard clamp against over-stretching */
                corr = -(dist - max_d) / wsum;
            }
            float nx = dx / dist;
            float ny = dy / dist;
            float nz = dz / dist;

            if (w0 > 0.0f) {
                px[i - 1] -= w0 * corr * nx;
                py[i - 1] -= w0 * corr * ny;
                pz[i - 1] -= w0 * corr * nz;
                vx[i - 1] -= (w0 * corr * nx) / h;
                vy[i - 1] -= (w0 * corr * ny) / h;
                vz[i - 1] -= (w0 * corr * nz) / h;
            }
            if (w1 > 0.0f) {
                px[i] += w1 * corr * nx;
                py[i] += w1 * corr * ny;
                pz[i] += w1 * corr * nz;
                vx[i] += (w1 * corr * nx) / h;
                vy[i] += (w1 * corr * ny) / h;
                vz[i] += (w1 * corr * nz) / h;
            }
        }
    }
}
