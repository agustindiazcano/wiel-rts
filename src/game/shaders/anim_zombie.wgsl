// Zombie skeleton. Part ids (normal.w): 0 torso, 1 head, 2/3 upper arms (+X / -X), 4/5 thighs,
// 6/7 shins, 8/9 forearms. Even = +X side. Pivots must match mesh/zombie.rs.

struct CreatureInstance {
    @location(3) pos_scale: vec4<f32>,   // xyz = world base pos (y = terrain height), w = uniform scale
    @location(4) anim_params: vec3<f32>, // x = yaw (rad), y = walk_phase (rad), z = death_t (0..1)
    @location(5) inst_color: vec4<f32>,  // rgb = linear tint, a = hit_flash (0..1)
};

// Where a blow went (zombie/jolt.rs) in the low three bits of the flash, and how far the jerk is.
struct Blow {
    mark: u32,
    far: f32,
};

fn blow_of(flash: f32) -> Blow {
    let bits = u32(round(flash * 255.0));
    let light = f32(bits >> 3u) / 31.0;
    return Blow(bits & 7u, sqrt(light) * clamp((1.0 - light) * 6.0, 0.0, 1.0));
}

// The trunk and what hangs from it, on the hips.
fn struck(q_in: Posed, hip: vec3<f32>, b: Blow) -> Posed {
    var q = q_in;
    let shoulder = select(select(0.0, -0.50, b.mark == 4u), 0.50, b.mark == 3u) * b.far;
    if (shoulder != 0.0) {
        let sc = sin_cos(shoulder);
        q = Posed(hip + rot_y(q.p - hip, sc), rot_y(q.n, sc));
    }
    var ahead = array<f32, 8>(0.0, -0.12, 0.14, -0.24, -0.24, 0.36, 0.26, 0.26);
    q = turn(q, hip, ahead[b.mark] * b.far);
    if (b.mark >= 6u) {
        q.p.y = q.p.y - 0.09 * b.far;
    }
    return q;
}

// The head on its neck.
fn struck_head(q: Posed, neck: vec3<f32>, b: Blow) -> Posed {
    var nod = array<f32, 8>(0.0, -0.75, 0.65, 0.18, 0.18, -0.25, 0.0, 0.0);
    return turn(q, neck, nod[b.mark] * b.far);
}

fn animate(vert: VertexInput, inst: CreatureInstance) -> Posed {
    let part = i32(round(vert.normal.w * 127.0));
    let phase = inst.anim_params.y;
    let packed = inst.anim_params.z;
    // Under zero, a pose of combat of somebody alive in 0..-4, and over it, by eights, the same state.
    let posed = packed < 0.0;
    let state = i32(select(floor(packed * 0.5), floor(-packed / 8.0), posed));
    let death_t = select(fract(packed * 0.5) * 2.0, packed + 8.0 * floor(-packed / 8.0), posed);
    // Crawl in 0..7 and, over it, the limbs that are gone: ids of flesh.rs.
    let crawl = f32(state & 7) / 7.0;
    let lost = state >> 3u;
    let alive = select(1.0, 0.0, death_t > 0.001);
    let side = select(-1.0, 1.0, (part & 1) == 0);
    let gait = sin_cos(phase);
    let swing = gait.x * side * alive;
    let lift = max(gait.y * side, 0.0) * alive;

    let hip = vec3<f32>(0.0, 0.92, 0.0);
    var q = Posed(vert.pos, vert.normal.xyz);
    let even = (part & 1) == 0;
    var blow = blow_of(inst.inst_color.a);
    blow.far = blow.far * alive * (1.0 - crawl);

    // A lost limb ends flat, a little under its joint.
    if (part >= 6 && part <= 7 && (lost & select(2, 1, even)) != 0) {
        q.p = vec3<f32>(side * 0.105 + (q.p.x - side * 0.105) * 0.8, max(q.p.y, 0.45), q.p.z);
    } else if (part >= 8 && (lost & select(8, 4, even)) != 0) {
        q.p.y = max(q.p.y, 1.08);
    } else if (part == 1 && (lost & 16) != 0) {
        q.p = vec3<f32>(q.p.x * 0.7, min(q.p.y, 1.47), q.p.z * 0.7);
    }

    if (part >= 4 && part <= 7) {
        if (part >= 6) {
            q = turn(q, vec3<f32>(side * 0.105, 0.49, 0.0), 0.16 + lift * 0.85 * (1.0 - 0.6 * crawl));
        }
        q = turn(q, vec3<f32>(side * 0.10, 0.92, 0.0), (-0.12 - swing * 0.46) * (1.0 - 0.7 * crawl));
        q.p.y = q.p.y - 0.012;
        // The leg that was hit gives way.
        if (blow.mark == select(7u, 6u, even)) {
            q = turn(q, vec3<f32>(side * 0.10, 0.92, 0.0), -0.42 * blow.far);
        }
    } else {
        if (part == 1) {
            q = struck_head(q, vec3<f32>(0.0, 1.46, 0.0), blow);
            // Loose neck: the head lolls out of step with the gait.
            q = turn(q, vec3<f32>(0.0, 1.46, 0.0), -0.10 + sin(phase * 0.5) * 0.12 * alive - 0.95 * crawl * alive);
        } else if (part >= 2) {
            if (part >= 8) {
                q = turn(q, vec3<f32>(side * 0.205, 1.13, 0.0), -0.42 - 0.18 * side + sin(phase + 1.1) * 0.10 * alive);
            }
            // Asymmetric reach: one arm grabs, the other hangs lower.
            q = turn(q, vec3<f32>(side * 0.19, 1.42, 0.0), mix(-0.98 + side * 0.26 + swing * 0.20, -2.25 + gait.x * side * 0.55 * alive, crawl));
        }
        let sway = gait.x * 0.06 * alive;
        q = struck(turn(q, hip, 0.20 * (1.0 - crawl)), hip, blow);
        q.p = vec3<f32>(q.p.x + (q.p.y - hip.y) * sway, q.p.y + abs(gait.x) * 0.035 * alive, q.p.z);
    }

    if (crawl > 0.0) {
        // Face down, with the hips where the feet were
        q = turn(q, hip, 1.44 * crawl);
        q.p.y = q.p.y - 0.76 * crawl;
    }
    if (death_t > 0.001) {
        q = turn(q, vec3<f32>(0.0, 0.12, 0.0), death_t * 1.48 * (1.0 - crawl));
        q.p.y = q.p.y - death_t * 0.05 * (1.0 - crawl);
    } else if (death_t < -0.01) {
        if (death_t > -3.05) {
            // Vault/climb crouch tuck.
            q.p.y = q.p.y * 0.82;
            q = turn(q, hip, 0.25);
        } else {
            // Lateral dodge bank.
            q.p.x = q.p.x + (q.p.y - 0.5) * 0.25;
        }
    }
    return q;
}
