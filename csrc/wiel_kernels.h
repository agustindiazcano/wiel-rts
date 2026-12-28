/* The only door between the game and its C17 kernels. `src/game/kernels.rs` mirrors every struct:
 * change both. Buffers go over once per step, never once per body. */
#ifndef WIEL_KERNELS_H
#define WIEL_KERNELS_H

#include <stdint.h>

#define WK_ABI 2u
#define WK_WAVES 8
#define WK_WHIRLPOOLS 2

/* Instruction sets, from the slowest. */
enum { WK_ISA_SCALAR = 0, WK_ISA_SSE2 = 1, WK_ISA_AVX2 = 2 };

typedef struct { float at[3], strength, reach; } WkWell;
typedef struct { float lo[3], hi[3]; } WkBox;
typedef struct { float x, z, radius, depth, turn, saturation; } WkWhirlpool;

typedef struct {
    float number_x[WK_WAVES], number_z[WK_WAVES];
    float phase[WK_WAVES], height[WK_WAVES], pressure[WK_WAVES];
    float speed[WK_WAVES]; /* radians per second */
    WkWhirlpool whirlpools[WK_WHIRLPOOLS];
    float hooke, silk;
    float current[2];
    float density, gravity;
    uint32_t standard; /* 0: the author's formulas */
} WkWater;

/* What a step needs besides the bodies. */
typedef struct {
    float dt;
    uint32_t substeps;
    float gravity, friction, rolling, air_drag;
    float rest_speed, sleep_speed;
    uint32_t sleep;
    float half; /* of the square closed by walls */
    uint32_t walker;
    float feet[3], walker_radius;
    const WkWell *wells;
    uint32_t well_count;
    const WkWater *water; /* or null */
} WkStep;

/* Arrays of the game, one entry per sphere. The first sphere of a box speaks for it: `owner` names
 * it and `arm` has its half sides without the radius. A ball has an `arm` of zeros. */
typedef struct {
    uint32_t count;
    uint32_t any_fresh;
    float *pos, *vel, *omega; /* x y z */
    float *rot;               /* x y z w */
    float *anchor;            /* x y z */
    const float *arm;         /* x y z */
    const float *radius, *volume, *inv_mass, *bounciness;
    const uint32_t *owner;
    float *slow_for, *sunk;
    uint8_t *asleep, *fresh;
} WkBodies;

typedef struct WkPhys WkPhys;

uint32_t wk_abi(void);
/* Best instruction set of this processor. */
uint32_t wk_best_isa(void);

/* Everything is allocated here: a step allocates nothing. Null without memory. */
WkPhys *wk_phys_create(uint32_t capacity, uint32_t boxes, uint32_t isa);
void wk_phys_destroy(WkPhys *p);
/* Forgets the contacts, when the bodies are others. */
void wk_phys_reset(WkPhys *p);
/* `heights` has side * side samples from -extent to extent, row by row along x; they are copied.
 * Returns 0 when something does not fit. */
uint32_t wk_phys_scene(WkPhys *p, const float *heights, uint32_t side, float extent, const WkBox *boxes, uint32_t box_count);
void wk_phys_step(WkPhys *p, const WkStep *step, WkBodies *bodies);
/* Speed that a blast gives to each sphere, `share` being its part of the impulse per kilogram. */
/* Eight ragdolls: thirteen points each (head; right and left shoulder, hip, elbow, hand, knee and
 * foot) and the least and most length of what joins them. */
#define WK_LIMBS 13
#define WK_LINKS 34
typedef struct {
    float pos[WK_LIMBS][3][8], vel[WK_LIMBS][3][8];
    float least[WK_LINKS][8], most[WK_LINKS][8];
    float awake[8]; /* 0 or 1 */
    float speed[8]; /* out: of its fastest point */
} WkRagdoll8;
typedef struct {
    float dt;
    uint32_t substeps;
    float gravity, friction, air_drag, half, max_speed;
} WkRagdollStep;
/* Moves them over the scene of `p`, whose bodies they do not touch. */
void wk_ragdoll_step(const WkPhys *p, const WkRagdollStep *step, WkRagdoll8 *ragdolls, uint32_t count);

void wk_blast(uint32_t count, const float *pos, const float *share, const float at[3], float reach, float power, float lift, float max_speed, float *kick);
/* The water at `count` points: height of the surface, its normal and the flow, seven floats each. */
void wk_water_sample(const WkWater *water, uint32_t isa, uint32_t count, const float *pos, float *out);

#endif
