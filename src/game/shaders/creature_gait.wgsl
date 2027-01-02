// Shared ground-contact locomotion for the game creature rigs. No additional instance attributes.
// Negative phase = -(1 + round(strength * 255) + cycle), from creature_gait.rs.
fn decode_creature_gait(packed: f32) -> vec2<f32> {
    let sample = -packed;
    return vec2<f32>(fract(sample), clamp((floor(sample) - 1.0) / 255.0, 0.0, 1.0));
}

// Ankle path in the body sagittal plane (y, z). A stance moves backwards exactly
// one model-local metre per metre of forward root travel. Swing uses a Hermite
// curve with matching horizontal endpoint velocity and zero lift velocity at contact.
fn creature_step(cycle: f32, strength: f32, distance: f32, duty: f32, clearance: f32) -> vec2<f32> {
    let u = fract(cycle);
    let stride = distance * strength;
    let half_span = stride * duty * 0.5;
    if (u < duty) {
        return vec2<f32>(0.0, half_span - stride * u);
    }
    let t = (u - duty) / (1.0 - duty);
    let t2 = t * t;
    let t3 = t2 * t;
    let tangent = -stride * (1.0 - duty);
    let z = mix(-half_span, half_span, 3.0 * t2 - 2.0 * t3) + tangent * (2.0 * t3 - 3.0 * t2 + t);
    let lift = sin(PI * t);
    return vec2<f32>(clearance * strength * lift * lift * (1.0 + 0.32 * cos(PI * t)), z);
}

// Planar rigid rotation mapping one segment direction onto another, with no
// angle extraction or per-vertex trigonometry. The x coordinate is preserved.
fn creature_rotate_yz(v: vec2<f32>, rest: vec2<f32>, posed: vec2<f32>) -> vec2<f32> {
    let a = normalize(rest);
    let b = normalize(posed);
    let c = dot(a, b);
    let s = a.x * b.y - a.y * b.x;
    return vec2<f32>(v.x * c - v.y * s, v.x * s + v.y * c);
}

// Analytic two-bone solve with a species-specific bend direction, fixed segment lengths,
// and a pitching ankle-to-toe segment. Soft joint influence blends the
// existing single-part mesh around the two real pivot locations.
fn creature_leg(q: Posed, hip: vec2<f32>, knee: vec2<f32>, ankle: vec2<f32>, goal: vec2<f32>, root_offset: vec2<f32>, bend_sign: f32, pitch: f32) -> Posed {
    let h = hip + root_offset;
    let upper = knee - hip;
    let lower = ankle - knee;
    let l1 = length(upper);
    let l2 = length(lower);
    let desired = goal - h;
    let dir = desired / max(length(desired), 0.0001);
    let reach = clamp(length(desired), abs(l1 - l2) + 0.001, l1 + l2 - 0.001);
    let a = h + dir * reach;
    let along = (l1*l1 - l2*l2 + reach*reach) / (2.0 * reach);
    let bend = sqrt(max(0.0, l1*l1 - along*along));
    let k = h + dir * along + vec2<f32>(dir.y, -dir.x) * bend * bend_sign;
    let p = q.p.yz;
    let n = q.n.yz;
    let thigh_pos = h + creature_rotate_yz(p - hip, upper, k - h);
    let shin_pos = k + creature_rotate_yz(p - knee, lower, a - k);
    let toe_sc = sin_cos(pitch);
    let foot_pos = a + rot_x(vec3<f32>(0.0, p - ankle), toe_sc).yz;
    let foot_n = rot_x(q.n, toe_sc).yz;
    let thigh_n = creature_rotate_yz(n, upper, k - h);
    let shin_n = creature_rotate_yz(n, lower, a - k);
    let w_knee = 1.0 - smoothstep(knee.x - 0.07, knee.x + 0.07, p.x);
    let w_ankle = 1.0 - smoothstep(ankle.x - 0.045, ankle.x + 0.045, p.x);
    let out_p = mix(mix(thigh_pos, shin_pos, w_knee), foot_pos, w_ankle);
    let out_n = mix(mix(thigh_n, shin_n, w_knee), foot_n, w_ankle);
    return Posed(vec3<f32>(q.p.x, out_p), normalize(vec3<f32>(q.n.x, out_n)));
}

// Two loading events per stride. The fundamental gives spring-like compression,
// the harmonic rounds the crest and concentrates loading around mid-support.
// A negative baseline leaves extension reserve for the trailing foot.
fn creature_pelvis(cycle: f32, strength: f32, travel: f32) -> f32 {
    let wave = cos(4.0 * PI * cycle);
    let load = 0.5 * (1.0 - wave);
    return strength * (travel * (0.21 - load * (0.74 + 0.26 * load)) - 0.012);
}

// Bounded articulated forelimb: all vertices share shoulder angle; only the
// narrow elbow seam blends the forearm hinge. The claws inherit the forearm.
fn creature_arm(q: Posed, shoulder: vec3<f32>, elbow: vec3<f32>, shoulder_pitch: f32, elbow_pitch: f32, seam: f32) -> Posed {
    let w = 1.0 - smoothstep(elbow.y - seam, elbow.y + seam, q.p.y);
    return turn(turn(q, elbow, elbow_pitch * w), shoulder, shoulder_pitch);
}

// C1 unilateral floor correction: exactly zero far above the floor, with a
// quadratic approach over a short band to avoid a velocity discontinuity.
fn creature_floor_lift(height: f32) -> f32 {
    let gap = 0.008 - height;
    let band = 0.018;
    if (gap <= -band) { return 0.0; }
    if (gap >= band) { return gap; }
    return (gap + band) * (gap + band) / (4.0 * band);
}

// Retarget only the distal endpoint of the existing FK pose. The original
// posed segment lengths and paw orientation are retained. Classify weights in
// rest space (not posed height, which changes drastically during a gallop).
fn creature_correct_landing(q: Posed, rest_y: f32, h3: vec3<f32>, k3: vec3<f32>, a3: vec3<f32>,
    lift: f32, knee_y: f32, ankle_y: f32, bend_sign: f32) -> Posed {
    if (lift <= 0.0) { return q; }
    let h = h3.yz;
    let k0 = k3.yz;
    let a0 = a3.yz;
    let upper = k0 - h;
    let lower = a0 - k0;
    let l1 = length(upper);
    let l2 = length(lower);
    let desired = a0 + vec2<f32>(lift, 0.0) - h;
    let dir = desired / max(length(desired), 0.0001);
    let reach = clamp(length(desired), abs(l1 - l2) + 0.001, l1 + l2 - 0.001);
    let a = h + dir * reach;
    let along = (l1*l1 - l2*l2 + reach*reach) / (2.0 * reach);
    let bend = sqrt(max(0.0, l1*l1 - along*along));
    let k = h + dir * along + vec2<f32>(dir.y, -dir.x) * bend * bend_sign;
    let p = q.p.yz;
    let n = q.n.yz;
    let upper_p = h + creature_rotate_yz(p - h, upper, k - h);
    let lower_p = k + creature_rotate_yz(p - k0, lower, a - k);
    let paw_p = p + a - a0;
    let upper_n = creature_rotate_yz(n, upper, k - h);
    let lower_n = creature_rotate_yz(n, lower, a - k);
    let w_k = 1.0 - smoothstep(knee_y - 0.07, knee_y + 0.07, rest_y);
    let w_a = 1.0 - smoothstep(ankle_y - 0.045, ankle_y + 0.045, rest_y);
    let out_p = mix(mix(upper_p, lower_p, w_k), paw_p, w_a);
    let out_n = mix(mix(upper_n, lower_n, w_k), n, w_a);
    return Posed(vec3<f32>(q.p.x, out_p), normalize(vec3<f32>(q.n.x, out_n)));
}

// Signed acceleration and steering (or a damped gaze target at rest).
fn body_cue(bits: u32) -> vec2<f32> {
    if (bits == 0u) { return vec2<f32>(0.0); }
    return (vec2<f32>(f32((bits >> 16u) & 63u), f32((bits >> 22u) & 63u)) - vec2<f32>(31.0)) / 31.0;
}

fn body_yaw(q: Posed, root: vec3<f32>, angle: f32) -> Posed {
    let sc = sin_cos(angle);
    return Posed(root + rot_y(q.p - root, sc), rot_y(q.n, sc));
}

fn body_roll(q: Posed, root: vec3<f32>, angle: f32) -> Posed {
    let sc = sin_cos(angle);
    let p = q.p - root;
    return Posed(root + vec3<f32>(p.x*sc.y-p.y*sc.x, p.x*sc.x+p.y*sc.y, p.z),
        vec3<f32>(q.n.x*sc.y-q.n.y*sc.x, q.n.x*sc.x+q.n.y*sc.y, q.n.z));
}
