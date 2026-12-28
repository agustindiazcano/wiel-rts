// The three loops of smoke.py that touch every cell. Built by it: gcc -O3 -march=native -ffast-math -fopenmp -shared.
// Arrays are [x][y][z], around in X and Z and clamped in Y.
#include <math.h>
#include <stddef.h>
#ifdef _WIN32
#define OUT __declspec(dllexport)
#else
#define OUT
#endif
typedef const float *restrict In;
#define AT(i, j, k) (((size_t)(i) * ny + (j)) * nz + (k))

static inline int around(int i, int n) { i = i < 0 ? i + n : i; return i >= n ? i - n : i; }

static inline float at(const float *f, int nx, int ny, int nz, float x, float y, float z) {
    y = y < 0.f ? 0.f : (y > ny - 1.001f ? ny - 1.001f : y);
    float fx = floorf(x), fz = floorf(z);
    int j = (int)y, i0 = around((int)fx, nx), k0 = around((int)fz, nz), i1 = around(i0 + 1, nx), k1 = around(k0 + 1, nz);
    float a = x - fx, b = y - (float)j, c = z - fz;
    const float *p = f + AT(i0, j, 0), *q = f + AT(i1, j, 0), *r = p + nz, *s = q + nz;
    float l = (p[k0] * (1 - a) + q[k0] * a) * (1 - b) + (r[k0] * (1 - a) + s[k0] * a) * b;
    float m = (p[k1] * (1 - a) + q[k1] * a) * (1 - b) + (r[k1] * (1 - a) + s[k1] * a) * b;
    return l * (1 - c) + m * c;
}

// `f` carried back for `h`, seconds over the size of a cell. ox, oy, oz: where its samples are in the cell.
OUT void trace(In f, In u, In v, In w, int nx, int ny, int nz, float ox, float oy, float oz, float h, float *restrict out) {
#pragma omp parallel for schedule(static)
    for (int i = 0; i < nx; i++) for (int j = 0; j < ny; j++) for (int k = 0; k < nz; k++) {
        float x = i + ox, y = j + oy, z = k + oz;
        float a = at(u, nx, ny, nz, x, y - .5f, z - .5f), b = at(v, nx, ny, nz, x - .5f, y, z - .5f), c = at(w, nx, ny, nz, x - .5f, y - .5f, z);
        float mx = x - .5f * h * a, my = y - .5f * h * b, mz = z - .5f * h * c;
        a = at(u, nx, ny, nz, mx, my - .5f, mz - .5f), b = at(v, nx, ny, nz, mx - .5f, my, mz - .5f), c = at(w, nx, ny, nz, mx - .5f, my - .5f, mz);
        out[AT(i, j, k)] = at(f, nx, ny, nz, x - h * a - ox, y - h * b - oy, z - h * c - oz);
    }
}

// MacCormack: half of the error comes back, kept within what is around so nothing rings.
OUT void correct(In f, In fwd, In back, int nx, int ny, int nz, float s, float *restrict out) {
#pragma omp parallel for schedule(static)
    for (int i = 0; i < nx; i++) for (int j = 0; j < ny; j++) for (int k = 0; k < nz; k++) {
        size_t n = AT(i, j, k);
        float q[6] = {fwd[AT(around(i - 1, nx), j, k)], fwd[AT(around(i + 1, nx), j, k)], fwd[AT(i, j ? j - 1 : 0, k)], fwd[AT(i, j + 1 < ny ? j + 1 : j, k)], fwd[AT(i, j, around(k - 1, nz))], fwd[AT(i, j, around(k + 1, nz))]};
        float lo = fwd[n], hi = lo, r = lo + s * .5f * (f[n] - back[n]);
        for (int m = 0; m < 6; m++) lo = q[m] < lo ? q[m] : lo, hi = q[m] > hi ? q[m] : hi;
        out[n] = r < lo ? lo : (r > hi ? hi : r);
    }
}

// Buoyancy, weight, and vorticity confinement, which gives back the curls that the grid eats.
OUT void forces(float *restrict u, float *restrict v, float *restrict w, In T, In rho, int nx, int ny, int nz, float dx, float dt, float lift, float weight, float swirl,
                float *restrict cx, float *restrict cy, float *restrict cz, float *restrict mag) {
#pragma omp parallel for schedule(static)
    for (int i = 0; i < nx; i++) for (int j = 0; j < ny; j++) for (int k = 0; k < nz; k++) {
        int a = around(i - 1, nx), b = around(i + 1, nx), d = j ? j - 1 : 0, e = j + 1 < ny ? j + 1 : j, f = around(k - 1, nz), g = around(k + 1, nz);
        size_t n = AT(i, j, k);
        float s = .5f / dx;
        float x = (w[AT(i, e, k)] - w[AT(i, d, k)] - v[AT(i, j, g)] + v[AT(i, j, f)]) * s;
        float y = (u[AT(i, j, g)] - u[AT(i, j, f)] - w[AT(b, j, k)] + w[AT(a, j, k)]) * s;
        float z = (v[AT(b, j, k)] - v[AT(a, j, k)] - u[AT(i, e, k)] + u[AT(i, d, k)]) * s;
        cx[n] = x, cy[n] = y, cz[n] = z, mag[n] = sqrtf(x * x + y * y + z * z);
    }
#pragma omp parallel for schedule(static)
    for (int i = 0; i < nx; i++) for (int j = 1; j < ny - 1; j++) for (int k = 0; k < nz; k++) {
        size_t n = AT(i, j, k);
        float x = mag[AT(around(i + 1, nx), j, k)] - mag[AT(around(i - 1, nx), j, k)], y = mag[AT(i, j + 1, k)] - mag[AT(i, j - 1, k)], z = mag[AT(i, j, around(k + 1, nz))] - mag[AT(i, j, around(k - 1, nz))];
        float r = rho[n] * 3.f;
        float s = swirl * dx * dt * (r < 1.f ? r : 1.f) / (sqrtf(x * x + y * y + z * z) + 1e-4f);
        u[n] += s * (y * cz[n] - z * cy[n]);
        v[n] += s * (z * cx[n] - x * cz[n]) + dt * (lift * T[n] - weight * rho[n]);
        w[n] += s * (x * cy[n] - y * cx[n]);
    }
}
