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

// Original asymmetric Runner gallop. Only the paw is corrected where the
// legacy FK would intersect the floor. The spine, stride silhouette, aerial
// motion and close left/right lead timing are retained instead of a diagonal trot.
fn runner_fore_fk(q: Posed, side: f32, arm: f32, lean: f32, yaw: vec2<f32>, dy: f32, blow: Blow) -> Posed {
    let hip = vec3<f32>(0.0, 0.76, 0.0);
    let sh = vec3<f32>(side * 0.30, 1.32, 0.04);
    var p = turn(q, sh, -lean + arm);
    p = Posed(hip + rot_y(p.p - hip, yaw), rot_y(p.n, yaw));
    p = struck(turn(p, hip, lean), hip, blow);
    p.p.y += dy;
    return p;
}

fn runner_fore_contact(q: Posed, part: i32, phase: f32, strength: f32, lean: f32, yaw: vec2<f32>, dy: f32, blow: Blow) -> Posed {
    let side = select(-1.0, 1.0, part == 3);
    let arm = sin(phase + 0.55 + select(0.0, 0.20, part == 3)) * 1.05 * strength;
    let posed = runner_fore_fk(q, side, arm, lean, yaw, dy, blow);
    // Four extremal claw points of the existing near mesh (alien.glb).
    // The lower-detail mesh lies above this envelope in the sampled poses.
    let n = vec3<f32>(0.0, 1.0, 0.0);
    let p0 = runner_fore_fk(Posed(vec3<f32>(side * 0.318, 0.452, 0.147), n), side, arm, lean, yaw, dy, blow).p.y;
    let p1 = runner_fore_fk(Posed(vec3<f32>(side * 0.318, 0.443, 0.106), n), side, arm, lean, yaw, dy, blow).p.y;
    let p2 = runner_fore_fk(Posed(vec3<f32>(side * 0.318, 0.479, 0.064), n), side, arm, lean, yaw, dy, blow).p.y;
    let p3 = runner_fore_fk(Posed(vec3<f32>(side * 0.318, 0.488, 0.189), n), side, arm, lean, yaw, dy, blow).p.y;
    let lift = creature_floor_lift(min(min(p0, p1), min(p2, p3)));
    if (lift <= 0.0) { return posed; }
    let h = runner_fore_fk(Posed(vec3<f32>(side * 0.300, 1.33, 0.04), n), side, arm, lean, yaw, dy, blow).p;
    let k = runner_fore_fk(Posed(vec3<f32>(side * 0.365, 1.01, -0.03), n), side, arm, lean, yaw, dy, blow).p;
    let a = runner_fore_fk(Posed(vec3<f32>(side * 0.340, 0.70, 0.05), n), side, arm, lean, yaw, dy, blow).p;
    return creature_correct_landing(posed, q.p.y, h, k, a, lift, 1.01, 0.70, -1.0);
}

fn runner_hind_fk(q: Posed, side: f32, tuck: f32, hip_pitch: f32, dy: f32) -> Posed {
    let hp = vec3<f32>(side * 0.16, 0.76, -0.02);
    let kn = vec3<f32>(side * 0.184, 0.48, 0.12);
    var p = q;
    p.p.y = hp.y + (p.p.y - hp.y) * 0.72;
    p = turn(p, kn, tuck * smoothstep(0.54, 0.36, q.p.y));
    p = turn(p, hp, hip_pitch);
    p.p.y += dy;
    return p;
}

fn runner_hind_contact(q: Posed, part: i32, phase: f32, strength: f32, dy: f32) -> Posed {
    let side = select(-1.0, 1.0, part == 5);
    let ph = phase + select(0.0, 0.22, part == 5);
    let tuck = max(0.0, cos(ph)) * 0.55 * strength;
    let hip_pitch = 0.46 - sin(ph) * 1.15 * strength;
    let posed = runner_hind_fk(q, side, tuck, hip_pitch, dy);
    let n = vec3<f32>(0.0, 1.0, 0.0);
    let p0 = runner_hind_fk(Posed(vec3<f32>(side * 0.121, 0.004, 0.21), n), side, tuck, hip_pitch, dy).p.y;
    let p1 = runner_hind_fk(Posed(vec3<f32>(side * 0.196, 0.014, 0.051), n), side, tuck, hip_pitch, dy).p.y;
    let p2 = runner_hind_fk(Posed(vec3<f32>(side * 0.195, 0.044, -0.002), n), side, tuck, hip_pitch, dy).p.y;
    let p3 = runner_hind_fk(Posed(vec3<f32>(side * 0.204, 0.148, -0.145), n), side, tuck, hip_pitch, dy).p.y;
    let p4 = runner_hind_fk(Posed(vec3<f32>(side * 0.194, 0.004, 0.23), n), side, tuck, hip_pitch, dy).p.y;
    let lift = creature_floor_lift(min(min(p0, p1), min(min(p2, p3), p4)));
    if (lift <= 0.0) { return posed; }
    let h = runner_hind_fk(Posed(vec3<f32>(side * 0.16, 0.76, -0.02), n), side, tuck, hip_pitch, dy).p;
    let k = runner_hind_fk(Posed(vec3<f32>(side * 0.205, 0.455, 0.175), n), side, tuck, hip_pitch, dy).p;
    let a = runner_hind_fk(Posed(vec3<f32>(side * 0.20, 0.175, -0.125), n), side, tuck, hip_pitch, dy).p;
    return creature_correct_landing(posed, q.p.y, h, k, a, lift, 0.455, 0.175, 1.0);
}

fn animate(vert: VertexInput, inst: CreatureInstance) -> Posed {
    let baked = i32(round(vert.normal.w * 127.0));
    // The mandibles go with the head, and the small arms with the torso.
    let part = select(select(baked, 0, baked >= 10), 1, baked == 8 || baked == 9);
    let is_quad = inst.pos_scale.w < 0.0;
    let packed_phase = inst.anim_params.y;
    let grounded = packed_phase <= -1.0;
    let motion = decode_creature_gait(packed_phase);
    let walk_phase = select(packed_phase, motion.x * 2.0 * PI, grounded);
    let strength = select(1.0, motion.y, grounded);
    let packed = select(inst.anim_params.z, 0.0, grounded);
    let cue = body_cue(select(0u, bitcast<u32>(inst.anim_params.z), grounded));
    // Under zero, a pose of combat of somebody alive in 0..-4, and over it, by eights, the same state.
    let posed = packed < 0.0;
    let state = i32(select(floor(packed * 0.5), floor(-packed / 8.0), posed));
    let death_t = select(fract(packed * 0.5) * 2.0, packed + 8.0 * floor(-packed / 8.0), posed);
    // Crawl in 0..7 and, over it, the limbs that are gone: ids of flesh.rs.
    let crawl = f32(state & 7) / 7.0;
    let lost = state >> 3u;

    let is_dying = death_t > 0.001;
    let alive_mult = select(1.0, 0.0, is_dying);
    let gait = sin(walk_phase) * strength;
    let gait_c = cos(walk_phase) * strength;
    let swing = gait * alive_mult;
    // Cheetah-like vertical bound for quadruped Runners; springy feline stride for bipeds.
    let legacy_bob = select(abs(gait) * 0.075, max(0.0, -gait_c) * 0.13 + abs(gait) * 0.04, is_quad) * alive_mult;
    // Biped support alternates near phase 0 and pi. Keep the original paw
    // trajectory, absorbing the vertical difference above the ankle.
    let pulse = cos(2.0 * walk_phase - 0.42);
    let spring = (0.025 - 0.068 * pulse - 0.009 * pulse * pulse) * strength;
    // Short compression at fore and hind landing, preserving the original bound.
    let landing = max(0.0, cos(2.0 * walk_phase + 0.52));
    let recoil = -0.042 * strength * landing * landing;
    let bob = select(legacy_bob, select(spring, legacy_bob + recoil, is_quad), grounded);

    let hip_pivot = vec3<f32>(0.0, 0.76, 0.0);
    let neck_pivot = vec3<f32>(0.0, 1.44, 0.02);
    let tail_root = vec3<f32>(0.0, 0.78, -0.18);
    let tail_mid = vec3<f32>(0.0, 0.86, -1.15);

    // Dynamic spine flexion: bipeds hunch aggressively forward and twist hips; quadrupeds flex/extend like panthers!
    let spine_flex = select(gait_c * 0.07, gait_c * 0.24, is_quad) * alive_mult * (1.0 - crawl);
    let torso_yaw = select(swing * 0.17, swing * 0.09, is_quad) * (1.0 - crawl);
    let torso_sc = sin_cos(torso_yaw);
    let lean = select(0.0, cue.x * select(0.15, 0.065, is_quad), grounded) + mix(select(select(0.50, 0.34, grounded), 1.16, is_quad) + spine_flex, 1.38, crawl);
    let body_drop = mix(select(select(0.08, 0.08 * strength, grounded), select(0.30, 0.18 + 0.12 * strength, grounded), is_quad), 0.50, crawl);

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

    if (grounded && is_quad && (part == 4 || part == 5)) {
        return runner_hind_contact(q, part, walk_phase, strength, -body_drop + bob * 0.55);
    } else if (grounded && is_quad && (part == 2 || part == 3)) {
        return runner_fore_contact(q, part, walk_phase, strength, lean, torso_sc, -body_drop + bob, blow);
    } else if (part == 4 || part == 5) {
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
            let lift = max(0.0, cos(walk_phase + select(PI, 0.0, part == 5))) * strength * alive_mult * (1.0 - crawl);
            q = turn(q, vec3<f32>(side * 1.28, 0.455, 0.175), lift * 0.82 * smoothstep(0.54, 0.38, vert.pos.y));
            q = turn(q, pivot, mix(sign_s * swing * 0.84, 1.40 + sign_s * swing * 0.10, crawl));
            let hip_weight = smoothstep(0.18, 0.76, vert.pos.y);
            q.p.y = q.p.y - body_drop + legacy_bob * 0.35
                + select(0.0, (bob - legacy_bob * 0.35) * hip_weight, grounded);
        }
    } else if (part == 2 || part == 3) {
        let side = select(-0.30, 0.30, part == 3);
        let sign_s = select(1.0, -1.0, part == 3);
        let pivot = vec3<f32>(side, 1.32, 0.04);
        if (is_quad) {
            let gallop_arm = sin(walk_phase + 0.55 + select(0.0, 0.20, part == 3)) * 1.05 * alive_mult;
            q = turn(q, pivot, -lean + gallop_arm);
        } else if (grounded) {
            // Opposite the same-side leg's forward reach, with a flexed elbow:
            // the claws stay in a predatory guard instead of swinging as sticks.
            let counter = sign_s * swing;
            let sh = vec3<f32>(side, 1.33, 0.04);
            let el = vec3<f32>(sign(side) * 0.365, 1.01, -0.03);
            let delayed = sign_s * sin(walk_phase - 0.52) * strength;
            let wrist = sign_s * sin(walk_phase - 0.96) * strength;
            q = turn(q, vec3<f32>(sign(side)*0.34,0.70,0.05), (0.24*wrist - 0.14*cue.x)*(1.0-smoothstep(0.65,0.75,vert.pos.y)));
            q = creature_arm(q, sh, el, -0.72 + counter * 0.30 - 0.16*cue.x, -0.52 + delayed * 0.24, 0.055);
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
        let yaw1 = sin_cos(sin(walk_phase * select(1.45, 1.0, grounded)) * 0.58 * alive_mult * strength);
        // Dying: cancel the body fall so the tail drops flat behind the corpse.
        let pitch1 = sin_cos((cos(walk_phase * select(1.45, 1.0, grounded)) * 0.28 * strength + tail_arch) * alive_mult - max(death_t, 0.0) * 1.42);

        if (part == 7) {
            let yaw2 = sin_cos(sin(walk_phase * select(1.45, 1.0, grounded) - 1.25) * 0.88 * alive_mult * strength);
            let pitch2 = sin_cos((cos(walk_phase * select(1.45, 1.0, grounded) - 0.9) * 0.42 * strength + tail_arch * 0.7) * alive_mult);
            q.p = tail_mid + rot_y(rot_x(q.p - tail_mid, pitch2), yaw2);
            q.n = rot_y(rot_x(q.n, pitch2), yaw2);
        }

        q.p = tail_root + rot_y(rot_x(q.p - tail_root, pitch1), yaw1);
        q.n = rot_y(rot_x(q.n, pitch1), yaw1);

        let attached_root = hip_pivot + rot_x(tail_root - hip_pivot, sin_cos(lean));
        q.p = q.p + (attached_root - tail_root);
        q.p.y = q.p.y - body_drop + bob * select(0.85, 1.0, grounded);
    } else {
        if (part == 1) {
            q = struck_head(q, neck_pivot, blow);
            // Stabilize predator head against torso lean & twist so eyes stay locked onto prey!
            let head_pitch = mix(select(-0.36 - spine_flex * 0.7, -0.92 - spine_flex * 0.85, is_quad), -0.95, crawl);
            let nod = select(0.0, 0.045 * sin(2.0 * walk_phase - 0.6) * strength, grounded);
            q = turn(q, neck_pivot, head_pitch + nod);
            let head_counter = sin_cos(-torso_yaw * 0.75);
            q = Posed(neck_pivot + rot_y(q.p - neck_pivot, head_counter), rot_y(q.n, head_counter));
        }
        q = Posed(hip_pivot + rot_y(q.p - hip_pivot, torso_sc), rot_y(q.n, torso_sc));
        q = struck(turn(q, hip_pivot, lean), hip_pivot, blow);
        q.p.y = q.p.y - body_drop + bob;
    }

    if (grounded) {
        let hip = hip_pivot + vec3<f32>(0.0, bob-body_drop, 0.0);
        let neck = hip + rot_x(neck_pivot-hip_pivot, sin_cos(lean));
        let weight = select(1.0, smoothstep(0.18,0.76,vert.pos.y), part == 4 || part == 5);
        let trunk = smoothstep(0.76,1.35,vert.pos.y);
        let turn_lead = cue.y * select(0.25,0.10,is_quad);
        let roll = select(0.075 * gait - 0.10*cue.y*strength, 0.0, is_quad);
        let twist = select(0.12*gait_c,0.0,is_quad);
        let breath = (1.0-strength) * sin(beat*3.1);
        let spine = select(trunk,0.0,part == 6 || part == 7);
        q = body_roll(q, hip, roll * weight * (1.0-0.74*spine));
        q = body_yaw(q, hip, weight * (twist*(1.0-spine) + turn_lead*spine));
        q = turn(q, hip, 0.038 * breath * spine);
        if (part == 1) {
            q = body_yaw(q, neck, cue.y * (0.50 - 0.26*strength));
            q = turn(q, neck, -0.10*cue.x - 0.032*breath);
        }
        if (part == 6 || part == 7) {
            q = body_yaw(q, hip, (-1.6*twist - 0.26*cue.y)*smoothstep(0.18,1.7,-vert.pos.z));
        }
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
