"""Numerical reference for creature_gait.wgsl's flat-ground contact solver.

This is a geometry/unit test, not a measurement of rendered vertices or gameplay.
It checks all phases and 11 stride envelopes for every grounded chain, for dinosaurs. Runner landing is verified against actual mesh vertices in
check_runner_landing.py. A native A/B tour is in sandbox/creature_contact_tour.txt.
"""
from math import cos, sin, pi, hypot, sqrt


def add(a, b):
    return (a[0] + b[0], a[1] + b[1])


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1])


def scale(a, k):
    return (a[0] * k, a[1] * k)


def length(a):
    return hypot(*a)


def step(cycle, strength, distance, duty, clearance):
    u = cycle % 1
    stride = distance * strength
    half = stride * duty / 2
    if u < duty:
        return (0., half - stride * u)
    t = (u - duty) / (1 - duty)
    z = -half + 2 * half * (3*t*t - 2*t**3) - stride * (1-duty) * (2*t**3 - 3*t*t + t)
    return (clearance * strength * sin(pi*t)**2 * (1 + .32*cos(pi*t)), z)


def pelvis(cycle, strength, drop):
    load = .5 * (1 - cos(4*pi*cycle))
    return strength * (drop * (.21 - load * (.74 + .26*load)) - .012)


def ik(hip, knee, ankle, root, goal, sign):
    l1, l2 = length(sub(knee, hip)), length(sub(ankle, knee))
    delta = sub(goal, root)
    n = length(delta)
    direction = scale(delta, 1 / max(n, .0001))
    reach = min(l1 + l2 - .001, max(abs(l1-l2) + .001, n))
    end = add(root, scale(direction, reach))
    along = (l1*l1 - l2*l2 + reach*reach) / (2*reach)
    bend = sqrt(max(0., l1*l1 - along*along)) * sign
    middle = add(add(root, scale(direction, along)), scale((direction[1], -direction[0]), bend))
    deviation = max(abs(length(sub(middle, root))-l1), abs(length(sub(end, middle))-l2))
    return length(sub(end, goal)), deviation


# hip, knee, ankle, cycle length, duty factor, lift, pelvis drop, neutral body drop
RIGS = {
    'rex': ((.98, 0), (.62, .20), (.30, -.075), 1.36, .62, .15, .105, 0),
    'raptor': ((.98, 0), (.58, .22), (.20, -.14), 1.42, .58, .22, .135, 0),
}


def check():
    for name, (h, k, a, distance, duty, lift, drop, body_drop) in RIGS.items():
        assert abs(pelvis(0,1,drop)-pelvis(.25,1,drop)-drop) < 1e-8
        assert pelvis(.25,0,drop) == 0
        worst_contact = worst_bone = worst_reach = 0.
        for strength_i in range(11):
            strength = strength_i / 10
            for i in range(1001):
                u = i / 1000
                for offset in (0., .5):
                    cycle = (u + offset) % 1
                    y, z = step(cycle, strength, distance, duty, lift)
                    t = max(0., (cycle-duty)/(1-duty))
                    pitch = sin(pi*t)**2 * strength * ((.29 if name == 'rex' else .42)-.50*t)
                    assert y - max(0., sin(pitch)) * .43 >= -1e-7, (name, 'toe clearance')
                    p = pelvis(u, strength, drop) - body_drop
                    root = add(h, (p, 0))
                    goal = add(a, (y, z))
                    sign = 1.
                    reach, bone = ik(h, k, a, root, goal, sign)
                    worst_bone, worst_reach = max(worst_bone, bone), max(worst_reach, reach)
                    if cycle < duty:
                        # In one straight steady cycle world-root z = stride * cycle.
                        worst_contact = max(worst_contact, abs(z + distance*strength*cycle - distance*strength*duty/2), abs(y))
            eps = 1e-6
            for boundary in (0., duty):
                left, right = step(boundary-eps, strength, distance, duty, lift), step(boundary+eps, strength, distance, duty, lift)
                assert length(sub(left, right)) < 4e-6, (name, 'position seam')
                m = step(boundary, strength, distance, duty, lift)
                assert length(sub(scale(sub(m, left), 1/eps), scale(sub(right, m), 1/eps))) < 0.0001, (name, 'velocity seam')
        print(f'{name:12s} stance residual {worst_contact:.3e} m; bone error {worst_bone:.3e} m; reach error {worst_reach:.3e} m')
        assert worst_contact < 1e-7 and worst_bone < 1e-7 and worst_reach < 0.001, name
    print('PASS: 44,044 chain poses; flat steady support, segment lengths, reach and C1 step seams.')


if __name__ == '__main__':
    check()
