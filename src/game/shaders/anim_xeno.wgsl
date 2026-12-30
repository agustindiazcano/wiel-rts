// Xenomorph skeleton. Part ids (normal.w): 0 torso, 1 head, 2/3 arms, 4/5 legs, 6 tail root,
// 7 tail tip, 8/9 mandibles, 10/11 small arms. Pivots must match mesh/xeno.rs and tools/blender-lab/creatures.py. Negative scale selects the quadruped Runner gait.

struct CreatureInstance {
    @location(3) pos_scale: vec4<f32>,   // xyz = world base pos, w = signed scale (< 0 => quadruped Runner)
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
    let baked = i32(round(vert.normal.w * 127.0));
    // The mandibles go with the head, and the small arms with the torso.
    let part = select(select(baked, 0, baked >= 10), 1, baked == 8 || baked == 9);
    let is_quad = inst.pos_scale.w < 0.0;
    let walk_phase = inst.anim_params.y;
    let packed = inst.anim_params.z;
    // Under zero, a pose of combat of somebody alive in 0..-4, and over it, by eights, the same state.
    let posed = packed < 0.0;
    let state = i32(select(floor(packed * 0.5), floor(-packed / 8.0), posed));
    let death_t = select(fract(packed * 0.5) * 2.0, packed + 8.0 * floor(-packed / 8.0), posed);
    // Crawl in 0..7 and, over it, the limbs that are gone: ids of flesh.rs.
    let crawl = f32(state & 7) / 7.0;
    let lost = state >> 3u;

    let is_dying = death_t > 0.001;
    let alive_mult = select(1.0, 0.0, is_dying);
    let gait = sin(walk_phase);
    let gait_c = cos(walk_phase);
    let swing = gait * alive_mult;
    // Cheetah-like vertical bound for quadruped Runners; springy feline stride for bipeds.
    let bob = select(abs(gait) * 0.075, max(0.0, -gait_c) * 0.13 + abs(gait) * 0.04, is_quad) * alive_mult;

    let hip_pivot = vec3<f32>(0.0, 0.76, 0.0);
    let neck_pivot = vec3<f32>(0.0, 1.44, 0.02);
    let tail_root = vec3<f32>(0.0, 0.78, -0.18);
    let tail_mid = vec3<f32>(0.0, 0.86, -1.15);

    // Dynamic spine flexion: bipeds hunch aggressively forward and twist hips; quadrupeds flex/extend like panthers!
    let spine_flex = select(gait_c * 0.07, gait_c * 0.24, is_quad) * alive_mult * (1.0 - crawl);
    let torso_yaw = select(swing * 0.17, swing * 0.09, is_quad) * (1.0 - crawl);
    let torso_sc = sin_cos(torso_yaw);
    let lean = mix(select(0.50, 1.16, is_quad) + spine_flex, 1.38, crawl);
    let body_drop = mix(select(0.08, 0.30, is_quad), 0.50, crawl);

    var q = Posed(vert.pos, vert.normal.xyz);
    var blow = blow_of(inst.inst_color.a);
    blow.far = blow.far * alive_mult * (1.0 - crawl);
    let spitting = !is_dying && death_t < -2.75 && death_t > -3.05;
    let fights = (!is_dying && death_t < -1.02 && death_t > -2.08) || spitting;
    let beat = scene.camera_pos.w + inst.pos_scale.x * 0.37 + inst.pos_scale.z * 0.53;
    if (baked == 8 || baked == 9) {
        // Predatory inner jaws/mandibles snap faster and wider while hunting/mauling.
        let s = select(-1.0, 1.0, baked == 9);
        let t = fract(beat * select(0.95, 3.4, fights));
        let open = smoothstep(0.0, 0.45, t) * smoothstep(1.0, 0.84, t);
        let a = s * (open * select(0.50, 0.76, fights) - 0.04) * alive_mult;
        let joint = vec3<f32>(s * 0.052, 1.545, 0.285);
        q.p = joint + rot_y(q.p - joint, sin_cos(a));
        q.n = rot_y(q.n, sin_cos(a));
    } else if (baked == 10 || baked == 11) {
        let s = select(-1.0, 1.0, baked == 11);
        q = turn(q, vec3<f32>(s * 0.115, 1.12, 0.06), (sin(beat * 4.2 + s) * 0.22 + select(0.0, sin(beat * 18.0 + s * 1.5) * 0.55, fights)) * alive_mult);
    } else if (baked == 1) {
        // Sensory feelers twitch alertly
        let far = smoothstep(0.30, 0.60, q.p.z) * smoothstep(1.60, 1.68, q.p.y + max(q.p.z - 0.40, 0.0) * 0.6);
        q.p.x = q.p.x + sin(beat * 5.2 + sign(q.p.x) * 1.4) * 0.055 * far * alive_mult;
        q.p.y = q.p.y + cos(beat * 4.4 + sign(q.p.x) * 0.8) * 0.05 * far * alive_mult;
    } else if (baked == 0) {
        // Heaving predatory thorax
        let k = 1.0 + 0.028 * sin(beat * 3.1) * alive_mult * smoothstep(1.00, 1.16, q.p.y) * smoothstep(1.36, 1.28, q.p.y);
        q.p.x = q.p.x * k;
        q.p.z = q.p.z * k;
    }

    // Here the odd parts are on the +X side.
    if (part >= 4 && part <= 5 && (lost & select(2, 1, part == 5)) != 0) {
        q.p.y = max(q.p.y, 0.42);
    } else if (part >= 2 && part <= 3 && (lost & select(8, 4, part == 3)) != 0) {
        q.p.y = max(q.p.y, 1.02);
    } else if (part == 1 && (lost & 16) != 0) {
        q.p = vec3<f32>(clamp(q.p.x, -0.05, 0.05), min(q.p.y, 1.46), min(q.p.z, 0.10));
    }

    if (part == 4 || part == 5) {
        let side = select(-0.16, 0.16, part == 5);
        let sign_s = select(1.0, -1.0, part == 5);
        let pivot = vec3<f32>(side, 0.76, -0.02);
        if (is_quad) {
            let gallop_leg = -sin(walk_phase + select(0.0, 0.22, part == 5)) * 1.15 * alive_mult;
            let knee_tuck = max(0.0, cos(walk_phase + select(0.0, 0.22, part == 5))) * 0.55 * alive_mult * (1.0 - crawl);
            q.p.y = pivot.y + (q.p.y - pivot.y) * 0.72;
            q = turn(q, vec3<f32>(side * 1.15, 0.48, 0.12), knee_tuck * smoothstep(0.54, 0.36, vert.pos.y));
            q = turn(q, pivot, mix(0.46 + gallop_leg, 1.40 + gallop_leg * 0.15, crawl));
            q.p.y = q.p.y - body_drop + bob * 0.55;
        } else {
            // High feline knee lift + long sprint stride
            let lift = max(0.0, cos(walk_phase + select(PI, 0.0, part == 5))) * alive_mult * (1.0 - crawl);
            q = turn(q, vec3<f32>(side * 1.28, 0.455, 0.175), lift * 0.82 * smoothstep(0.54, 0.38, vert.pos.y));
            q = turn(q, pivot, mix(sign_s * swing * 0.84, 1.40 + sign_s * swing * 0.10, crawl));
            q.p.y = q.p.y - body_drop + bob * 0.35;
        }
    } else if (part == 2 || part == 3) {
        let side = select(-0.30, 0.30, part == 3);
        let sign_s = select(1.0, -1.0, part == 3);
        let pivot = vec3<f32>(side, 1.32, 0.04);
        if (is_quad) {
            let gallop_arm = sin(walk_phase + 0.55 + select(0.0, 0.20, part == 3)) * 1.05 * alive_mult;
            q = turn(q, pivot, -lean + gallop_arm);
        } else {
            // Predatory reaching claws with aggressive alternating slash-pump
            let slash = select(sign_s * swing * 0.62, sin(beat * 16.0 + sign_s * 1.6) * 0.85, fights);
            q = turn(q, pivot, mix(-1.12 + slash, -2.2 + sign_s * swing * 0.6, crawl));
        }
        q = Posed(hip_pivot + rot_y(q.p - hip_pivot, torso_sc), rot_y(q.n, torso_sc));
        q = struck(turn(q, hip_pivot, lean), hip_pivot, blow);
        q.p.y = q.p.y - body_drop + bob;
    } else if (part == 6 || part == 7) {
        // Scorpion counter-balancing whip tail: arches up menacingly during combat poses!
        let tail_arch = select(0.0, 0.55, !is_dying && death_t < -0.01);
        let yaw1 = sin_cos(sin(walk_phase * 1.45) * 0.58 * alive_mult);
        // Dying: cancel the body fall so the tail drops flat behind the corpse.
        let pitch1 = sin_cos((cos(walk_phase * 1.45) * 0.28 + tail_arch) * alive_mult - max(death_t, 0.0) * 1.42);

        if (part == 7) {
            let yaw2 = sin_cos(sin(walk_phase * 1.45 - 1.25) * 0.88 * alive_mult);
            let pitch2 = sin_cos((cos(walk_phase * 1.45 - 0.9) * 0.42 + tail_arch * 0.7) * alive_mult);
            q.p = tail_mid + rot_y(rot_x(q.p - tail_mid, pitch2), yaw2);
            q.n = rot_y(rot_x(q.n, pitch2), yaw2);
        }

        q.p = tail_root + rot_y(rot_x(q.p - tail_root, pitch1), yaw1);
        q.n = rot_y(rot_x(q.n, pitch1), yaw1);

        let attached_root = hip_pivot + rot_x(tail_root - hip_pivot, sin_cos(lean));
        q.p = q.p + (attached_root - tail_root);
        q.p.y = q.p.y - body_drop + bob * 0.85;
    } else {
        if (part == 1) {
            q = struck_head(q, neck_pivot, blow);
            // Stabilize predator head against torso lean & twist so eyes stay locked onto prey!
            let head_pitch = mix(select(-0.36 - spine_flex * 0.7, -0.92 - spine_flex * 0.85, is_quad), -0.95, crawl);
            q = turn(q, neck_pivot, head_pitch);
            let head_counter = sin_cos(-torso_yaw * 0.75);
            q = Posed(neck_pivot + rot_y(q.p - neck_pivot, head_counter), rot_y(q.n, head_counter));
        }
        q = Posed(hip_pivot + rot_y(q.p - hip_pivot, torso_sc), rot_y(q.n, torso_sc));
        q = struck(turn(q, hip_pivot, lean), hip_pivot, blow);
        q.p.y = q.p.y - body_drop + bob;
    }

    if (is_dying) {
        q = turn(q, vec3<f32>(0.0, 0.14, 0.0), death_t * 1.48);
        q.p.y = q.p.y - death_t * 0.05;
    } else if (death_t < -0.01) {
        // Negative anim_params.z encodes alive combat poses: pounce, pin-maul, coil/climb, lateral dodge.
        if (death_t > -1.05) {
            // Mid-air pounce lunge: full horizontal aerodynamic stretch!
            q = turn(q, hip_pivot, 0.92);
            q.p.z = q.p.z + 0.18;
            q.p.y = q.p.y - 0.10;
        } else if (death_t > -2.05) {
            // Pinning maul frenzy: low over victim, rapid vicious strikes.
            let pulse = (-death_t - 1.5);
            q = turn(q, hip_pivot, 1.05 + pulse * 0.42);
            q.p.y = q.p.y - 0.42;
        } else if (death_t > -2.75) {
            // Coiled ambush / stalking predator crouch.
            q.p.y = q.p.y * 0.70;
            q = turn(q, hip_pivot, 0.54);
        } else if (death_t > -3.05) {
            // Acid-Spitter rearing-back & whip-forward spit heave animation!
            let spit_phase = clamp((-death_t - 2.75) * 3.8, 0.0, 1.0);
            let heave = mix(0.45, -0.34, spit_phase);
            q = turn(q, hip_pivot, heave);
            if (part == 1) {
                q = turn(q, neck_pivot, mix(0.28, -0.45, spit_phase));
                q.p.z = q.p.z + (1.0 - spit_phase) * 0.18;
            } else if (part == 6 || part == 7) {
                // Tail whips high overhead like a scorpion while spitting!
                q = turn(q, tail_root, 0.55);
            }
        } else {
            // Athletic lateral dodge bank.
            q.p.x = q.p.x + (q.p.y - 0.45) * 0.42;
            q.p.y = q.p.y * 0.88;
        }
    }
    // Marks of lurk.rs. Up a wall that it has in front, and hanging from a ceiling 1.35 over its place.
    if ((state & 256) != 0) {
        q.p = vec3<f32>(q.p.x, q.p.z + 0.8, 0.5 - q.p.y);
        q.n = vec3<f32>(q.n.x, q.n.z, -q.n.y);
    } else if ((state & 512) != 0) {
        q.p = vec3<f32>(-q.p.x, 1.35 - q.p.y, q.p.z);
        q.n = vec3<f32>(-q.n.x, -q.n.y, q.n.z);
    }
    return q;
}
