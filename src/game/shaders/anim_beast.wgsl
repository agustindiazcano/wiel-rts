// Vertex animation for every beast rig (see src/engine/mesh/beasts.rs for pivots).
// Species are selected by the part id range baked in the vertex normal.w.
struct CreatureInstance {
    @location(3) pos_scale: vec4<f32>,   // xyz = world base pos, w = uniform scale
    @location(4) anim_params: vec3<f32>, // x = yaw, y = gait phase, z = death_t (0..1)
    @location(5) inst_color: vec4<f32>,  // rgb = linear tint, a = hit_flash (0..1)
};

fn rot_z(v: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(v.x * c - v.y * s, v.x * s + v.y * c, v.z);
}

fn about_y(ps: Posed, pivot: vec3<f32>, a: f32) -> Posed {
    return Posed(pivot + rot_y(ps.p - pivot, sin_cos(a)), rot_y(ps.n, sin_cos(a)));
}

fn about_z(ps: Posed, pivot: vec3<f32>, a: f32) -> Posed {
    return Posed(pivot + rot_z(ps.p - pivot, a), rot_z(ps.n, a));
}

fn side_of(right: bool) -> f32 {
    return select(-1.0, 1.0, right);
}

// Theropods (raptor, rex): parts 0..=15
fn animate_theropod(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32, grounded: bool) -> Posed {
    var ps = ps_in;
    if (part == 2 || part == 3) {
        let s = side_of(part == 3);
        let ph = phase + select(0.0, PI, part == 3);
        if (ps_in.p.y < 0.62) {
            ps = turn(ps, vec3<f32>(s * 0.25, 0.58, 0.22), max(0.0, cos(ph)) * 0.6 * alive);
        }
        ps = turn(ps, vec3<f32>(s * 0.20, 0.98, 0.0), -sin(ph) * 0.62 * alive);
    } else {
        if (part == 5) {
            ps = about_y(ps, vec3<f32>(0.0, 1.0, -1.25), sin(phase - 1.5) * 0.38 * alive);
        }
        if (part == 4 || part == 5) {
            ps = about_y(ps, vec3<f32>(0.0, 1.0, -0.36), sin(phase - 0.7) * 0.22 * alive);
            ps = turn(ps, vec3<f32>(0.0, 1.0, -0.36), -0.05 + cos(phase * 2.0) * 0.04 * alive);
        }
        if (part == 1) {
            ps = turn(ps, vec3<f32>(0.0, 1.30, 0.80), sin(phase * 2.0) * 0.07 * alive);
            ps = about_y(ps, vec3<f32>(0.0, 1.30, 0.80), select(sin(phase * 0.37) * 0.18, sin(phase) * 0.12, grounded) * alive);
        }
        if (part == 6) {
            if (grounded) {
                let side = sign(ps_in.p.x);

                ps = turn(ps, vec3<f32>(side*0.2112,0.82,0.71), sin(phase*2.0-1.46)*0.15*alive*smoothstep(0.70,0.78,ps_in.p.z));
                ps = creature_arm(ps, vec3<f32>(side * 0.1612, 1.04, 0.5168),
                    vec3<f32>(side * 0.2112, 0.84, 0.6168),
                    sin(phase * 2.0 - 0.48) * 0.105 * alive, -0.05 + sin(phase * 2.0 - 1.03) * 0.13 * alive, 0.035);
            } else {
                ps = turn(ps, vec3<f32>(0.0, 1.05, 0.55), sin(phase * 2.0 + 0.5) * 0.25 * alive);
            }
        }
        ps = turn(ps, vec3<f32>(0.0, 0.98, 0.0), sin(phase * 2.0) * 0.035 * alive);
    }
    ps.p.y = ps.p.y + abs(sin(phase)) * 0.06 * alive;
    if (d > 0.001) {
        ps = about_z(ps, vec3<f32>(0.0, 0.0, 0.0), d * 1.42);
        ps.p.y = ps.p.y + d * 0.18;
    }
    return ps;
}

// Tyrannosaurus: 116 body, 117 skull, 118 jaw, 119/120 legs, 121 arms. The body is one mesh: how much each
// point follows a joint depends on its place, so it bends without cuts. Joints of tools/blender-lab/creatures.py.
fn animate_rex(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32, time: f32, fight: f32, lost: i32, crawl: f32, gait_strength: f32, grounded: bool) -> Posed {
    var ps = ps_in;
    let p0 = ps_in.p;
    if (part == 119 || part == 120) {
        let left = part == 120;
        let s = side_of(left);
        if ((lost & select(2, 1, left)) != 0) {
            ps.p.y = max(ps.p.y, 0.60);
        }
        let ph = phase + select(0.0, PI, left);
        let hip = -sin(ph) * 0.52 * alive + 1.15 * crawl;
        let knee = (max(0.0, cos(ph)) * 0.80 + 0.06) * alive;
        // The foot stays flat while it holds the weight, and hangs in the air
        let foot = clamp(-hip - knee, -0.9, 0.6) * (1.0 - crawl) + max(0.0, cos(ph)) * 0.45 * alive;
        ps = turn(ps, vec3<f32>(s * 0.20, 0.300, -0.075), foot * smoothstep(0.36, 0.26, p0.y));
        ps = turn(ps, vec3<f32>(s * 0.195, 0.62, 0.20), knee * smoothstep(0.70, 0.56, p0.y));
        ps = turn(ps, vec3<f32>(s * 0.165, 0.98, 0.0), hip);
        ps.p.y = ps.p.y - 0.60 * crawl;
    } else {
        // It breathes, roars now and then, and bites when it fights
        let calm = 0.05 + 0.035 * sin(time * 1.5);
        let cycle = fract(time * 0.085 + select(phase * 0.013, 0.0, grounded));
        let roar = smoothstep(0.0, 0.05, cycle) * smoothstep(0.24, 0.17, cycle) * (1.0 - fight) * alive;
        let snap = pow(abs(sin(time * 5.5)), 0.6) * fight;
        if (part == 118) {
            let hold = smoothstep(1.03, 1.13, p0.z) * smoothstep(1.375, 1.315, p0.y);
            ps = turn(ps, vec3<f32>(0.0, 1.335, 1.06), (calm + roar * (0.66 + 0.05 * sin(time * 31.0)) + snap * 0.72 + d * 0.35) * hold);
        }
        let head = select(smoothstep(0.86, 1.04, p0.z), 1.0, part == 117 || part == 118);
        let neck = smoothstep(0.50, 0.95, p0.z);
        if (part != 121) {
            ps = turn(ps, vec3<f32>(0.0, 1.36, 0.98), (sin(phase * 2.0 + 0.6) * 0.06 * alive * gait_strength - roar * 0.30 - snap * 0.10) * head);
            ps = about_y(ps, vec3<f32>(0.0, 1.36, 0.98), (sin(time * 0.43 + select(phase * 0.05, 0.0, grounded)) * 0.24 * (1.0 - fight) + sin(time * 5.5) * 0.12 * fight) * head * alive);
            ps = turn(ps, vec3<f32>(0.0, 1.10, 0.62), (sin(phase * 2.0) * 0.05 * alive * gait_strength + roar * 0.16 + fight * 0.24 + d * 0.25) * neck);
            ps = about_y(ps, vec3<f32>(0.0, 1.10, 0.62), sin(time * 0.43 + select(phase * 0.05, 0.0, grounded) - 0.4) * 0.16 * neck * alive);
            let t = clamp((-0.28 - p0.z) / 2.05, 0.0, 1.0);
            ps.p.x = ps.p.x + (sin(phase - t * 2.4) * 0.30 * gait_strength + sin(time * 0.9 - t * 1.8) * 0.12) * t * sqrt(t) * alive;
            ps.p.y = ps.p.y + (cos(phase * 2.0 - t * 2.0) * 0.06 * gait_strength + 0.05 * roar) * t * alive - d * 0.10 * t;
            // WGSL pow is undefined on negative bases, including the entire tail.
            let chest = (p0.z - 0.30) * 3.2;
            let breath = 0.018 * sin(time * 1.5) * alive * exp(-chest * chest);
            ps.p.x = ps.p.x * (1.0 + breath);
        } else {
            if (grounded) {
                let side = sign(p0.x);

                ps = turn(ps, vec3<f32>(side*0.15, 0.838, 0.735), sin(phase*2.0-1.48)*0.10*gait_strength*smoothstep(0.72,0.79,p0.z));
                let breath_arm = sin(time * 1.1 + side * 0.35) * 0.025;
                ps = creature_arm(ps, vec3<f32>(side * 0.125, 0.985, 0.665),
                    vec3<f32>(side * 0.158, 0.88, 0.64),
                    (sin(phase * 2.0 - 0.55) * 0.074 * gait_strength + breath_arm) * alive,
                    (-0.025 + sin(phase * 2.0 - 1.12) * 0.085 * gait_strength) * alive, 0.022);
            } else {
                ps = turn(ps, vec3<f32>(sign(p0.x) * 0.12, 0.985, 0.665), (sin(phase * 2.0 + p0.x * 9.0) * 0.16 * gait_strength + sin(time * 1.1 + p0.x * 14.0) * 0.12) * alive);
            }
        }
        ps = turn(ps, vec3<f32>(0.0, 0.98, 0.0), sin(phase * 2.0) * 0.025 * alive * gait_strength);
        ps = about_z(ps, vec3<f32>(0.0, 0.98, 0.0), -sin(phase) * 0.045 * alive * gait_strength);
        ps.p.y = ps.p.y - 0.60 * crawl;
    }
    ps.p.y = ps.p.y + select(abs(sin(phase)) * 0.045 * alive, 0.0, grounded);
    if (d > 0.001) {
        ps = about_z(ps, vec3<f32>(0.0, 0.0, 0.0), d * 1.42 * (1.0 - 0.5 * crawl));
        ps.p.y = ps.p.y + d * 0.18;
    }
    return ps;
}

// Land squid: parts 16..=31
fn animate_squid(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32, time: f32) -> Posed {
    var ps = ps_in;
    let p0 = ps_in.p;
    if (part >= 18 && part <= 25) {
        let k = f32(part - 18);
        let a = k * PI * 0.25 + PI * 0.125;
        let t = clamp((length(p0.xz) - 0.32) / 1.35, 0.0, 1.0);
        let ph = phase + f32((part - 18) % 2) * PI + k * 0.3;
        let tangent = vec3<f32>(-sin(a), 0.0, cos(a));
        let lift = max(0.0, sin(ph)) * 0.32 * t * alive;
        let sweep = cos(ph) * 0.30 * t * t * alive;
        let writhe = sin(time * 2.6 + k * 1.7) * 0.06 * t;
        ps.p = ps.p + tangent * (sweep + writhe) + vec3<f32>(0.0, lift, 0.0);
        ps.p = ps.p + vec3<f32>(cos(a), 0.0, sin(a)) * (d * 0.55 * t);
    } else if (part == 26 || part == 27) {
        let s = side_of(part == 27);
        let t = clamp((p0.z - 0.35) / 1.9, 0.0, 1.0);
        ps.p.x = ps.p.x + sin(phase * 1.7 + s * 1.3) * 0.38 * t * t * alive;
        ps.p.y = ps.p.y + (sin(phase * 1.3 + s) * 0.30 + 0.12) * t * t * alive;
    } else {
        let pulse = 1.0 + sin(phase * 2.0) * 0.06 * alive * clamp(p0.y - 1.0, 0.0, 1.0);
        ps.p.x = ps.p.x * pulse;
        ps.p.z = ps.p.z * pulse;
        ps = about_z(ps, vec3<f32>(0.0, 0.8, 0.0), sin(phase) * 0.05 * alive);
        ps.p.y = ps.p.y + abs(sin(phase)) * 0.07 * alive;
    }
    if (d > 0.001) {
        ps.p.y = ps.p.y * (1.0 - 0.72 * d) + 0.04 * d;
        ps.p.x = ps.p.x * (1.0 + 0.3 * d);
        ps.p.z = ps.p.z * (1.0 + 0.3 * d);
    }
    return ps;
}

// Humanoid machines: parts 32..=47
fn animate_humanoid(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32, time: f32) -> Posed {
    var ps = ps_in;
    let right = part == 35 || part == 37;
    let s = side_of(right);
    let ph = phase + select(0.0, PI, right);
    if (part == 36 || part == 37) {
        if (ps_in.p.y < 0.55) {
            ps = turn(ps, vec3<f32>(s * 0.12, 0.52, 0.02), max(0.0, cos(ph)) * 0.75 * alive);
        }
        ps = turn(ps, vec3<f32>(s * 0.11, 0.95, 0.0), -sin(ph) * 0.5 * alive);
    } else {
        if (part == 34 || part == 35) {
            if (ps_in.p.y < 1.22) {
                ps = turn(ps, vec3<f32>(s * 0.29, 1.20, 0.0), -0.38);
            }
            ps = turn(ps, vec3<f32>(s * 0.27, 1.48, 0.0), sin(ph) * 0.42 * alive);
        }
        if (part == 33) {
            ps = about_y(ps, vec3<f32>(0.0, 1.6, 0.0), sin(time * 0.9 + phase * 0.13) * 0.35 * alive);
        }
        ps = turn(ps, vec3<f32>(0.0, 0.95, 0.0), 0.07 + sin(phase * 2.0) * 0.02 * alive);
    }
    ps.p.y = ps.p.y + abs(sin(phase)) * 0.035 * alive;
    if (d > 0.001) {
        ps = turn(ps, vec3<f32>(0.0, 0.0, -0.1), -d * 1.5);
        ps.p.y = ps.p.y + d * 0.12;
    }
    return ps;
}

// Hunter-seeker: parts 48..=63 (hovering)
fn animate_sentinel(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32, time: f32) -> Posed {
    var ps = ps_in;
    let p0 = ps_in.p;
    if (part >= 50) {
        let k = f32(part - 50);
        let t = clamp((-0.5 - p0.z) / 2.6, 0.0, 1.0);
        let w = phase * 2.2 + time * 1.5 - t * 5.0 + k * 0.8;
        ps.p.x = ps.p.x + sin(w) * 0.32 * t;
        ps.p.y = ps.p.y + cos(w * 0.9 + k) * 0.22 * t - d * t * 1.1;
    } else if (p0.z > 0.72) {
        // Mandibles snap open and shut.
        let snap = (sin(time * 7.0 + phase) * 0.5 + 0.5) * 0.25 * alive;
        ps = about_y(ps, vec3<f32>(0.0, 1.7, 0.70), snap * sign(p0.x));
    }
    ps = turn(ps, vec3<f32>(0.0, 1.7, 0.0), 0.12 * alive);
    ps.p.y = ps.p.y + sin(phase * 0.9 + time * 1.3) * 0.13 * alive;
    if (d > 0.001) {
        ps = about_z(ps, vec3<f32>(0.0, 1.7, 0.0), d * 0.85);
        ps.p.y = ps.p.y - d * 1.38;
    }
    return ps;
}

// Siege walker: parts 64..=79 (tripod gait)
fn animate_walker(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32) -> Posed {
    var ps = ps_in;
    if (part >= 65) {
        let k = part - 65;
        let kf = f32(k);
        let a = select(PI + 0.9 - 0.9 * (kf - 3.0), -0.9 + 0.9 * kf, k < 3);
        let ph = phase + f32(k % 2) * PI;
        let hip = vec3<f32>(cos(a) * 0.9, 2.5, sin(a) * 1.1);
        let lw = clamp(1.0 - ps_in.p.y / 3.45, 0.0, 1.0);
        ps = about_y(ps, hip, sin(ph) * 0.22 * alive);
        ps.p.y = ps.p.y + max(0.0, cos(ph)) * 0.65 * lw * alive;
        if (d > 0.001) {
            ps.p.y = ps.p.y * (1.0 - 0.5 * d);
            ps.p.x = ps.p.x * (1.0 + 0.25 * d * lw);
            ps.p.z = ps.p.z * (1.0 + 0.25 * d * lw);
        }
    } else {
        ps = about_z(ps, vec3<f32>(0.0, 2.6, 0.0), sin(phase) * 0.035 * alive);
        ps.p.y = ps.p.y + sin(phase * 2.0) * 0.08 * alive;
        if (d > 0.001) {
            ps = turn(ps, vec3<f32>(0.0, 2.6, 0.0), d * 0.22);
            ps.p.y = ps.p.y - d * 1.45;
        }
    }
    return ps;
}

// Insects (scarab, mantis, queen): parts 80..=90, in two tripods that take turns
fn animate_insect(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32, time: f32) -> Posed {
    var ps = ps_in;
    if (part >= 82 && part <= 87) {
        let k = part - 82;
        let pair = k / 2;
        let s = side_of(k % 2 == 1);
        let ph = phase + f32((pair + k) % 2) * PI;
        let hip = vec3<f32>(s * 0.30, 0.62, 0.42 - 0.40 * f32(pair));
        ps = about_y(ps, hip, -s * sin(ph) * 0.34 * alive);
        ps = about_z(ps, hip, s * max(0.0, cos(ph)) * 0.24 * alive);
        // The legs fold over the body of a dead one
        ps = about_z(ps, hip, s * d * 1.1);
    } else if (part == 88 || part == 89) {
        let s = side_of(part == 89);
        ps = turn(ps, vec3<f32>(s * 0.26, 0.86, 0.55), (sin(phase * 1.3 + s) * 0.24 - 0.10) * alive);
    } else if (part == 90) {
        ps = about_y(ps, vec3<f32>(0.0, 0.70, -0.40), sin(phase) * 0.09 * alive);
        ps = turn(ps, vec3<f32>(0.0, 0.70, -0.40), sin(time * 1.9 + phase * 0.5) * 0.05 * alive);
    } else if (part == 81) {
        ps = about_y(ps, vec3<f32>(0.0, 0.80, 0.62), sin(time * 1.3 + phase * 0.4) * 0.16 * alive);
        ps = turn(ps, vec3<f32>(0.0, 0.80, 0.62), sin(phase * 2.0) * 0.07 * alive);
    }
    ps.p.y = ps.p.y + abs(sin(phase)) * 0.04 * alive;
    if (d > 0.001) {
        ps = about_z(ps, vec3<f32>(0.0, 0.45, 0.0), d * 2.9);
    }
    return ps;
}

// Worm: parts 96..=98. The body sways from the ground up; the soil stays
fn animate_worm(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32, time: f32) -> Posed {
    var ps = ps_in;
    if (part == 98) {
        return ps;
    }
    let top = vec3<f32>(0.0, 2.50, 0.95);
    if (part == 97) {
        let bite = 1.0 + (0.5 + 0.5 * sin(time * 5.0 + phase)) * 0.45 * alive;
        ps.p.x = ps.p.x * bite;
    }
    let t = clamp(ps_in.p.y / top.y, 0.0, 1.15);
    let wave = phase * 0.6 + time * 1.7;
    ps.p.x = ps.p.x + (sin(wave - t * 2.4) * 0.34 * t * t) * alive;
    ps.p.z = ps.p.z + (cos(wave * 0.8 - t * 2.0) * 0.26 * t * t) * alive;
    ps.p.y = ps.p.y + sin(wave * 1.4) * 0.12 * t * alive;
    if (d > 0.001) {
        ps = turn(ps, vec3<f32>(0.0, 0.25, 0.0), d * 1.32 * min(t * 2.2, 1.0));
    }
    return ps;
}

// Harpy: parts 100..=103 (body, wings, tail). The wings bend more toward the tip
fn animate_harpy(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32, time: f32) -> Posed {
    var ps = ps_in;
    if (part == 101 || part == 102) {
        let s = side_of(part == 102);
        let out = clamp((abs(ps_in.p.x) - 0.20) * 0.5, 0.0, 1.0);
        let beat = sin(phase) * 0.55 + 0.12 + sin(phase - 1.0) * 0.50 * out;
        ps = about_z(ps, vec3<f32>(s * 0.20, 1.12, 0.12), s * (beat * alive - d * 1.0));
    } else if (part == 103) {
        ps = about_y(ps, vec3<f32>(0.0, 1.0, -0.55), sin(time * 2.1 + phase * 0.3) * 0.20 * alive);
        ps = turn(ps, vec3<f32>(0.0, 1.0, -0.55), sin(phase - 1.4) * 0.14 * alive);
    }
    ps.p.y = ps.p.y - sin(phase) * 0.11 * alive;
    if (d > 0.001) {
        ps = about_z(ps, vec3<f32>(0.0, 0.9, 0.0), d * 2.6);
        ps.p.y = ps.p.y - 0.45 * d;
    }
    return ps;
}

// Lurker: parts 104..=110 (body, jaw, four legs in a trot, tail)
fn animate_lurker(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32, time: f32) -> Posed {
    var ps = ps_in;
    if (part >= 106 && part <= 109) {
        let k = part - 106;
        let s = side_of(k % 2 == 1);
        let front = k < 2;
        let ph = phase + select(0.0, PI, (k == 0) || (k == 3));
        let hip = vec3<f32>(s * 0.34, 0.46, select(-0.55, 0.62, front));
        ps = about_y(ps, hip, -s * sin(ph) * 0.46 * alive);
        ps = about_z(ps, hip, s * max(0.0, cos(ph)) * 0.32 * alive);
    } else if (part == 105) {
        ps = turn(ps, vec3<f32>(0.0, 0.48, 0.80), (0.14 + 0.14 * sin(time * 3.2 + phase)) * alive + 0.3 * d);
    } else if (part == 110) {
        let t = clamp((-0.78 - ps_in.p.z) / 1.8, 0.0, 1.0);
        ps.p.x = ps.p.x + sin(phase * 0.9 + time * 1.2 - t * 2.6) * 0.62 * t * alive;
    }
    ps = about_y(ps, vec3<f32>(0.0, 0.0, 0.0), sin(phase) * 0.07 * alive);
    if (d > 0.001) {
        ps = about_z(ps, vec3<f32>(0.0, 0.40, 0.0), d * 2.8);
    }
    return ps;
}

// Brood sac and heart: 112 beats, 113 holds to the ground, 114 are tentacles
fn animate_growth(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32, time: f32) -> Posed {
    var ps = ps_in;
    if (part == 112) {
        let beat = pow(max(sin(time * 2.6 + phase - ps_in.p.y * 0.5), 0.0), 3.0);
        let grow = 1.0 + (0.055 * beat + 0.012 * sin(time * 1.1 + ps_in.p.x * 2.0)) * alive;
        ps.p.x = ps.p.x * grow;
        ps.p.z = ps.p.z * grow;
        ps.p.y = ps.p.y * (1.0 + 0.02 * beat * alive);
    } else if (part == 114) {
        let t = clamp(ps_in.p.y / 3.2, 0.0, 2.2);
        let turn_at = atan2(ps_in.p.z, ps_in.p.x) * 3.0;
        ps.p.x = ps.p.x + sin(time * 1.5 + turn_at - t * 1.6) * 0.26 * t * t * alive;
        ps.p.z = ps.p.z + cos(time * 1.2 + turn_at * 1.7 - t * 1.4) * 0.26 * t * t * alive;
    }
    if (d > 0.001) {
        ps.p.y = ps.p.y * (1.0 - 0.82 * d);
        ps.p.x = ps.p.x * (1.0 + 0.22 * d);
        ps.p.z = ps.p.z * (1.0 + 0.22 * d);
    }
    return ps;
}

// Takes the limbs that an explosion tore off: what is under the joint folds into it.
fn maim(part: i32, ps_in: Posed, lost: i32) -> Posed {
    var ps = ps_in;
    if (lost == 0) {
        return ps;
    }
    if (part < 16) {
        if ((part == 2 && (lost & 2) != 0) || (part == 3 && (lost & 1) != 0)) {
            ps.p.y = max(ps.p.y, 0.56);
        }
    } else if (part >= 32 && part < 48) {
        if ((part == 36 && (lost & 2) != 0) || (part == 37 && (lost & 1) != 0)) {
            ps.p.y = max(ps.p.y, 0.48);
        } else if ((part == 34 && (lost & 8) != 0) || (part == 35 && (lost & 4) != 0)) {
            ps.p.y = max(ps.p.y, 1.18);
        } else if (part == 33 && (lost & 16) != 0) {
            ps.p = vec3<f32>(ps.p.x * 0.7, min(ps.p.y, 1.56), ps.p.z * 0.7);
        }
    } else if (part >= 82 && part <= 85) {
        let bit = select(select(2, 1, part % 2 == 1), select(8, 4, part % 2 == 1), part < 84);
        if ((lost & bit) != 0) {
            ps.p.x = clamp(ps.p.x, -0.42, 0.42);
        }
    }
    return ps;
}

// Without legs: people and machines lie face down, the rest drag the belly.
fn crawl_beast(part: i32, ps_in: Posed, phase: f32, d: f32, alive: f32, time: f32, crawl: f32) -> Posed {
    var ps = ps_in;
    if (part < 16) {
        if (part == 2 || part == 3) {
            let s = side_of(part == 3);
            ps = turn(ps, vec3<f32>(s * 0.20, 0.98, 0.0), 1.30 * crawl);
            ps.p.y = ps.p.y - 0.62 * crawl;
        } else {
            ps = animate_theropod(part, ps, phase, 0.0, alive, false);
            ps.p.y = ps.p.y - 0.62 * crawl;
        }
        if (d > 0.001) {
            ps = about_z(ps, vec3<f32>(0.0, 0.0, 0.0), d * 0.7);
        }
        return ps;
    } else if (part >= 32 && part < 48) {
        if (part == 34 || part == 35) {
            let s = side_of(part == 35);
            ps = turn(ps, vec3<f32>(s * 0.27, 1.48, 0.0), (-2.35 + sin(phase) * s * 0.55 * alive) * crawl);
        } else if (part == 33) {
            ps = turn(ps, vec3<f32>(0.0, 1.52, 0.0), -0.95 * crawl * alive);
        }
        ps = turn(ps, vec3<f32>(0.0, 0.95, 0.0), 1.44 * crawl);
        ps.p.y = ps.p.y - 0.74 * crawl;
        return ps;
    } else if (part >= 80) {
        ps = animate_insect(part, ps, phase, 0.0, alive, time);
        if (part >= 82 && part <= 87) {
            let s = side_of(part % 2 == 1);
            ps = about_z(ps, vec3<f32>(s * 0.30, 0.62, 0.0), s * 0.45 * crawl);
        }
        ps.p.y = max(ps.p.y - 0.32 * crawl, 0.02);
        if (d > 0.001) {
            ps = about_z(ps, vec3<f32>(0.0, 0.45, 0.0), d * 2.9);
        }
        return ps;
    }
    return ps;
}

// Continuous, C2 centerline / C1 axial surface for ordinary Raptor locomotion.
// All derivatives are with respect to model-space z, not normalized s.
// See docs/CREATURE_AXIAL_V6_PLAN.md for derivation and limitations.
struct RaptorAxialFrame {
    center: vec3<f32>,
    center_d: vec3<f32>,
    right: vec3<f32>,
    right_d: vec3<f32>,
    up: vec3<f32>,
    up_d: vec3<f32>,
    tangent: vec3<f32>,
};

fn axial_unit_derivative(v: vec3<f32>, unit: vec3<f32>, derivative: vec3<f32>) -> vec3<f32> {
    return (derivative - unit * dot(unit, derivative)) / length(v);
}

fn raptor_axial_frame(z: f32, direction: f32, span: f32, bend: vec2<f32>, roll: f32) -> RaptorAxialFrame {
    let s = clamp(direction * z / span, 0.0, 1.0);
    let s2 = s*s;
    let s3 = s2*s;
    let s4 = s2*s2;
    let s5 = s4*s;
    let h = 3.0*s2 - 2.0*s3;
    let hd = 6.0*s*(1.0-s);
    let integral_h = s3 - 0.5*s4;
    let integral_h2 = s5*(1.8 - 2.0*s + (4.0/7.0)*s2);
    let a = sqrt(1.0-dot(bend,bend)) - 1.0;
    let center_d = vec3<f32>(direction*bend*h, 1.0+a*h*h);
    var center = vec3<f32>(span*bend*integral_h, direction*span*(s+a*integral_h2));
    if (direction*z > span) {
        center += (z-direction*span)*center_d;
    }
    let center_dd = vec3<f32>(bend*hd, 2.0*direction*a*h*hd)/span;
    let t = normalize(center_d);
    let td = axial_unit_derivative(center_d,t,center_dd);
    let vertical = vec3<f32>(0.0,1.0,0.0);
    let rraw = cross(vertical,t);
    let r = normalize(rraw);
    let rd = axial_unit_derivative(rraw,r,cross(vertical,td));
    let u = cross(t,r);
    let ud = cross(td,r)+cross(t,rd);
    let sc = sin_cos(roll*h);
    let roll_d = roll*direction*hd/span;
    let right = r*sc.y+u*sc.x;
    let up = u*sc.y-r*sc.x;
    return RaptorAxialFrame(center,center_d,right,rd*sc.y+ud*sc.x+roll_d*up,
        up,ud*sc.y-rd*sc.x-roll_d*right,t);
}

struct RaptorAxialPelvis {
    yaw_sc: vec2<f32>,
    bank_sc: vec2<f32>,
    shift: vec3<f32>,
    correction: vec3<f32>,
};

fn raptor_pelvis_rotate(p: vec3<f32>, yaw_sc: vec2<f32>, bank_sc: vec2<f32>) -> vec3<f32> {
    let q = rot_y(p,yaw_sc);
    return vec3<f32>(q.x*bank_sc.y-q.y*bank_sc.x,q.x*bank_sc.x+q.y*bank_sc.y,q.z);
}

fn raptor_pelvis(twist: f32, bank: f32, load: f32, height: f32) -> RaptorAxialPelvis {
    let yaw_sc = sin_cos(twist);
    let bank_sc = sin_cos(bank);
    // Preserve the existing leg solver's *linearized* hip yz offsets exactly,
    // rather than silently changing its stance/contact solution.
    let correction = vec3<f32>(1.0,bank,-twist) - raptor_pelvis_rotate(vec3<f32>(1.0,0.0,0.0),yaw_sc,bank_sc);
    return RaptorAxialPelvis(yaw_sc,bank_sc,vec3<f32>(0.036*load,height,0.0),correction);
}

fn raptor_pelvis_window(z: f32) -> vec2<f32> {
    let s = min(abs(z)/0.30,1.0);
    return vec2<f32>(1.0-s*s*(3.0-2.0*s),-sign(z)*6.0*s*(1.0-s)/0.30);
}

fn raptor_axial_position(p: vec3<f32>, f: RaptorAxialFrame, pelvis: RaptorAxialPelvis) -> vec3<f32> {
    let v = f.center+p.x*f.right+(p.y-0.98)*f.up;
    return vec3<f32>(0.0,0.98,0.0)+pelvis.shift+raptor_pelvis_rotate(v,pelvis.yaw_sc,pelvis.bank_sc)
        +pelvis.correction*p.x*raptor_pelvis_window(p.z).x;
}

fn raptor_axial_skin(q: Posed, f: RaptorAxialFrame, pelvis: RaptorAxialPelvis) -> Posed {
    let w = raptor_pelvis_window(q.p.z);
    let jx = raptor_pelvis_rotate(f.right,pelvis.yaw_sc,pelvis.bank_sc)+pelvis.correction*w.x;
    let jy = raptor_pelvis_rotate(f.up,pelvis.yaw_sc,pelvis.bank_sc);
    let jz = raptor_pelvis_rotate(f.center_d+q.p.x*f.right_d+(q.p.y-0.98)*f.up_d,pelvis.yaw_sc,pelvis.bank_sc)
        +pelvis.correction*q.p.x*w.y;
    // Exact cofactor (inverse-transpose up to positive determinant) of F.
    let normal = normalize(q.n.x*cross(jy,jz)+q.n.y*cross(jz,jx)+q.n.z*cross(jx,jy));
    return Posed(raptor_axial_position(q.p,f,pelvis),normal);
}

fn raptor_axial_rigid(q: Posed, anchor: vec3<f32>, f: RaptorAxialFrame, pelvis: RaptorAxialPelvis) -> Posed {
    let local = q.p-anchor;
    let p = f.right*local.x+f.up*local.y+f.tangent*local.z;
    let n = f.right*q.n.x+f.up*q.n.y+f.tangent*q.n.z;
    return Posed(raptor_axial_position(anchor,f,pelvis)+raptor_pelvis_rotate(p,pelvis.yaw_sc,pelvis.bank_sc),
        raptor_pelvis_rotate(n,pelvis.yaw_sc,pelvis.bank_sc));
}

fn raptor_axial_bend(direction: f32, yaw: f32, pitch: f32) -> vec2<f32> {
    return direction*vec2<f32>(sin(yaw)*cos(pitch),-sin(pitch));
}

fn animate_raptor_axial(part: i32, ps: Posed, radians: f32, strength: f32, pelvis_offset: f32, cue: vec2<f32>,
    load: f32, twist: f32, bank: f32, pitch_body: f32, cycle: f32, time: f32) -> Posed {
    let pelvis = raptor_pelvis(twist,bank,load,pelvis_offset);
    let look = cue.y*(1.0-0.62*strength);
    let breath = (1.0-strength)*sin(time*2.25)*0.026;
    let lag = creature_pelvis(cycle-0.042,strength,0.10)-creature_pelvis(cycle,strength,0.10);
    let front_bend = raptor_axial_bend(1.0,-twist+0.42*look,0.55*pitch_body+0.64*lag+breath);
    let front_roll = -0.78*bank;
    let rear_bend = raptor_axial_bend(-1.0,-1.45*twist-0.23*cue.y+0.09*load,-0.50*pitch_body+0.04*cos(2.0*radians)*strength);
    // Shared terminal frame is upstream of the skull's measured rear extent.
    // Freeze exact .76 for the existing mesh and authored mesh preregistered
    // geometry; do not adjust this from candidate videos.
    let front_span = 0.76;
    if (part == 1) {
        let anchor = vec3<f32>(0.0,0.98,front_span);
        let frame = raptor_axial_frame(anchor.z,1.0,front_span,front_bend,front_roll);
        return raptor_axial_rigid(ps,anchor,frame,pelvis);
    }
    if (part == 6) {
        let side = sign(ps.p.x);
        let shoulder = vec3<f32>(side*0.1612,1.04,0.5168);
        // Retain V5 local forelimb articulation; its shoulder inherits the
        // exact common body frame rather than an independent world rotation.
        var arm = turn(ps,vec3<f32>(side*0.2112,0.82,0.71),sin(radians*2.0-1.46)*0.15*strength*smoothstep(0.70,0.78,ps.p.z));
        arm = creature_arm(arm,shoulder,vec3<f32>(side*0.2112,0.84,0.6168),
            sin(radians*2.0-0.48)*0.105*strength,-0.05+sin(radians*2.0-1.03)*0.13*strength,0.035);
        let frame=raptor_axial_frame(shoulder.z,1.0,front_span,front_bend,front_roll);
        return raptor_axial_rigid(arm,shoulder,frame,pelvis);
    }
    let direction = select(-1.0,1.0,ps.p.z>=0.0);
    let frame = raptor_axial_frame(ps.p.z,direction,select(2.25,front_span,direction>0.0),
        select(rear_bend,front_bend,direction>0.0),select(0.0,front_roll,direction>0.0));
    return raptor_axial_skin(ps,frame,pelvis);
}

fn animate_beast(part: i32, pos: vec3<f32>, nrm: vec3<f32>, anim: vec3<f32>, time: f32, bits: u32) -> Posed {
    let phase = anim.y;
    // Crawl in 0..7 and, over it, the limbs that are gone: ids of flesh.rs.
    // Under zero, a pose of combat of somebody alive in 0..-4, and over it, by eights, the same state.
    let posed = anim.z < 0.0;
    let state = i32(select(floor(anim.z * 0.5), floor(-anim.z / 8.0), posed));
    let raw_d = select(fract(anim.z * 0.5) * 2.0, anim.z + 8.0 * floor(-anim.z / 8.0), posed);
    let crawl = f32(state & 7) / 7.0;
    let d = max(raw_d, 0.0);
    let alive = select(1.0, 0.0, raw_d > 0.001);
    let ps = maim(part, Posed(pos, nrm), state >> 3u);
    var out: Posed;
    if (phase <= -1.0 && state == 0 && abs(raw_d) < 0.001 && (part < 16 || part >= 116)) {
        let motion = decode_creature_gait(phase);
        let radians = motion.x * 2.0 * PI;
        let rex = part >= 116;
        let pelvis_offset = creature_pelvis(motion.x, motion.y, select(0.135, 0.105, rex));
        let cue = body_cue(bits);
        let load = sin(radians) * motion.y;
        let twist = cos(radians) * motion.y * select(0.14, 0.095, rex);
        let bank = -load * select(0.082, 0.055, rex) - cue.y * motion.y * 0.10;
        let pitch_body = 0.14 * cue.x + 0.042 * load * cos(radians);
        let leg = select(part == 2 || part == 3, part == 119 || part == 120, rex);
        if (leg) {
            let left = part == 3 || part == 120;
            let u = fract(motion.x + select(0.0, 0.5, left));
            let duty = select(0.58, 0.62, rex);
            let step = creature_step(u, motion.y, select(1.42, 1.36, rex), duty, select(0.22, 0.15, rex));
            // Fold the toes on recovery, then extend before landing. Ease both
            // angular velocity and lift to zero at the support boundaries.
            let t = clamp((u - duty) / (1.0 - duty), 0.0, 1.0);
            let arc = sin(PI * t);
            let pitch = arc * arc * motion.y * (select(0.42, 0.29, rex) - 0.50 * t);
            let hip = vec2<f32>(0.98, 0.0);
            let knee = select(vec2<f32>(0.58, 0.22), vec2<f32>(0.62, 0.20), rex);
            let ankle = select(vec2<f32>(0.20, -0.14), vec2<f32>(0.30, -0.075), rex);
            let pair = bits >> select(0u, 8u, left);
            let lock = select(vec2<f32>(0.0), (vec2<f32>(f32(pair & 15u), f32((pair >> 4u) & 15u)) - vec2<f32>(7.0))*0.01, bits != 0u);
            let side = select(-1.0, 1.0, left);
            let hip_x = side * select(0.20, 0.165, rex);
            let root = vec2<f32>(pelvis_offset + hip_x * bank, -hip_x * twist);
            let goal = ankle + step + vec2<f32>(0.0, lock.y);
            var limb = creature_leg(ps, hip, knee, ankle, goal, root, 1.0, pitch);
            let distal = 1.0 - smoothstep(ankle.x, hip.x, pos.y);
            limb.p.x += mix(0.036 * load, lock.x, distal);
            // Flex around the ball, leaving the proximal metatarsus behind.
            let toe = smoothstep(0.055, 0.17, pos.z) * (1.0 - smoothstep(0.07, 0.16, pos.y));
            return turn(limb, vec3<f32>(pos.x, 0.055 + step.x, 0.055 + step.y + lock.y), -0.65 * pitch * toe);
        }
        if (!rex && (part == 0 || part == 1 || part == 4 || part == 5 || part == 6)) {
            return animate_raptor_axial(part,ps,radians,motion.y,pelvis_offset,cue,load,twist,bank,pitch_body,motion.x,time);
        }
        if (rex) {
            out = animate_rex(part, ps, radians, 0.0, 1.0, time, 0.0, 0, 0.0, motion.y, true);
        } else {
            out = animate_theropod(part, ps, radians, 0.0, motion.y, true);
            out.p.y = out.p.y - abs(sin(radians)) * 0.06 * motion.y;
        }
        // Chest and tail follow the load with a small delay around the hips.
        let lag = creature_pelvis(motion.x - 0.042, motion.y, 0.10) - creature_pelvis(motion.x, motion.y, 0.10);
        out = turn(out, vec3<f32>(0.0, 0.98, 0.0), lag * 0.64);
        let root = vec3<f32>(0.0, 0.98, 0.0);
        let skull = part == 1 || part == 117 || part == 118;
        let head_w = select(smoothstep(0.58, 1.02, pos.z), 1.0, skull);
        let tail_w = smoothstep(0.30, 2.1, -pos.z);
        let spine = smoothstep(0.03, 0.83, pos.z);
        let look = cue.y * (1.0 - 0.62 * motion.y);
        let breath = (1.0 - motion.y) * sin(time * select(2.25, 1.5, rex)) * 0.026;
        let thorax = -twist * 0.75 + look * 0.22;
        out = about_y(out, root, twist + thorax * spine);
        out = about_z(out, root, bank * (1.0 - 0.78 * spine));
        out = turn(out, root, pitch_body + breath * spine);
        out.p.x += 0.036 * load;
        // Counter-bend the neck with a gaze lead. The tail follows the same
        // hip impulse with increasing delay and a restrained distal turn.
        let neck = vec3<f32>(0.0, 1.30, 0.80);
        out = about_y(out, neck, head_w * (look * select(0.56, 0.42, rex) - 0.25 * twist));
        out = turn(out, neck, -head_w * (0.72 * pitch_body + breath));
        out = about_y(out, vec3<f32>(0.0, 1.0, -0.32), tail_w * (-1.45 * twist - 0.23 * cue.y + 0.09 * load));
        out.p.y += pelvis_offset * (1.0 - 0.42 * head_w);
        return out;
    }
    if (part >= 116) {
        out = animate_rex(part, ps, phase, d, alive, time, smoothstep(-1.02, -1.10, raw_d) * smoothstep(-2.1, -2.02, raw_d), state >> 3u, crawl, 1.0, false);
    } else if (crawl > 0.0 && part < 96) {
        out = crawl_beast(part, ps, phase, d, alive, time, crawl);
    } else if (part < 16) {
        out = animate_theropod(part, ps, phase, d, alive, false);
    } else if (part < 32) {
        out = animate_squid(part, ps, phase, d, alive, time);
    } else if (part < 48) {
        out = animate_humanoid(part, ps, phase, d, alive, time);
    } else if (part < 64) {
        out = animate_sentinel(part, ps, phase, d, alive, time);
    } else if (part >= 112) {
        out = animate_growth(part, ps, phase, d, alive, time);
    } else if (part >= 104) {
        out = animate_lurker(part, ps, phase, d, alive, time);
    } else if (part >= 100) {
        out = animate_harpy(part, ps, phase, d, alive, time);
    } else if (part >= 96) {
        out = animate_worm(part, ps, phase, d, alive, time);
    } else if (part >= 80) {
        out = animate_insect(part, ps, phase, d, alive, time);
    } else {
        out = animate_walker(part, ps, phase, d, alive);
    }
    if (raw_d < -0.01) {
        let pivot = vec3<f32>(0.0, 0.85, 0.0);
        if (raw_d > -1.05) {
            out = turn(out, pivot, 0.48);
        } else if (raw_d > -2.05) {
            let pulse = (-raw_d - 1.5);
            out = turn(out, pivot, 0.68 + pulse * 0.30);
            out.p.y = out.p.y - 0.25;
        } else if (raw_d > -3.05) {
            out.p.y = out.p.y * 0.80;
            out = turn(out, pivot, 0.24);
        } else {
            out = about_z(out, pivot, 0.30);
        }
    }
    return out;
}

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
    let active_gait = inst.anim_params.y <= -1.0;
    let pose = vec3<f32>(inst.anim_params.xy, select(inst.anim_params.z, 0.0, active_gait));
    let q = animate_beast(part, vert.pos, vert.normal.xyz, pose, scene.camera_pos.w, bitcast<u32>(inst.anim_params.z));
    // Their rigs differ: what is over the knees shakes as one. Whoever dies or crawls does not.
    var b = blow_of(inst.inst_color.a);
    if (b.mark == 0u || pose.z > 0.001) {
        return q;
    }
    b.far = b.far * 0.6 * smoothstep(0.35, 1.0, q.p.y);
    return struck(q, vec3<f32>(0.0, 0.85, 0.0), b);
}
