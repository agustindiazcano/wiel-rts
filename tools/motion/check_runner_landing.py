"""Mesh-level CPU reference for the Runner's FK-preserving landing correction.

Reads actual embedded near/far alien GLBs. Requires numpy. The shader itself
is validated separately by cargo and the native renderer; this is not a GPU
readback, collision/terrain test, or measurement of other alien variants.
"""
import json
import math
import struct
from pathlib import Path
import numpy as np

ASSETS = Path(__file__).resolve().parents[2] / 'assets/models/creatures'


def load_part(path, part):
    raw = path.read_bytes()
    n, _ = struct.unpack_from('<II', raw, 12)
    doc = json.loads(raw[20:20+n])
    buf = memoryview(raw)[28+n:]
    node = next(node for node in doc['nodes'] if node['name'].endswith(f'.part{part}'))
    primitive = doc['meshes'][node['mesh']]['primitives'][0]
    a = doc['accessors'][primitive['attributes']['POSITION']]
    view = doc['bufferViews'][a['bufferView']]
    assert a['componentType'] == 5126 and a['type'] == 'VEC3'
    return np.frombuffer(buf[view['byteOffset'] + a.get('byteOffset', 0):],
                         dtype='<f4', count=a['count'] * 3).reshape((-1, 3)).astype(float)


def rot_x(p, a):
    c, s = np.cos(a), np.sin(a)
    q = p.copy()
    q[..., 1] = p[..., 1]*c - p[..., 2]*s
    q[..., 2] = p[..., 1]*s + p[..., 2]*c
    return q


def rot_y(p, a):
    c, s = np.cos(a), np.sin(a)
    q = p.copy()
    q[..., 0] = p[..., 0]*c + p[..., 2]*s
    q[..., 2] = -p[..., 0]*s + p[..., 2]*c
    return q


def turn(p, pivot, a):
    return pivot + rot_x(p-pivot, a)


def smooth(lo, hi, x):
    t = np.clip((x-lo)/(hi-lo), 0, 1)
    return t*t*(3-2*t)


def pose(p, part, ph, strength, rest_raise):
    right = part % 2
    side = 1 if right else -1
    gait, gait_c = math.sin(ph)*strength, math.cos(ph)*strength
    bob = max(0, -gait_c)*.13 + abs(gait)*.04
    if rest_raise:
        bob -= .042*strength*max(0., math.cos(2*ph+.52))**2
    lean, yaw = 1.16 + gait_c*.24, gait*.09
    drop = .30 - (.12*(1-strength) if rest_raise else 0)
    if part <= 3:
        sh = np.array([side*.30, 1.32, .04])
        hip = np.array([0, .76, 0])
        arm = math.sin(ph + .55 + right*.20)*1.05*strength
        q = turn(p, sh, -lean+arm)
        q = turn(hip + rot_y(q-hip, yaw), hip, lean)
        q[:, 1] += -drop+bob
    else:
        hip = np.array([side*.16, .76, -.02])
        knee = np.array([side*.184, .48, .12])
        t = ph + right*.22
        q = p.copy()
        q[:, 1] = hip[1] + (q[:, 1]-hip[1])*.72
        q = turn(q, knee, max(0, math.cos(t))*.55*strength*smooth(.54, .36, p[:, 1]))
        q = turn(q, hip, .46-math.sin(t)*1.15*strength)
        q[:, 1] += -drop+bob*.55
    return q


def normal(p):
    return p / max(1e-9, np.linalg.norm(p))


def rotate(v, a, b):
    a, b = normal(a), normal(b)
    c, s = np.dot(a, b), a[0]*b[1]-a[1]*b[0]
    return np.stack((v[..., 0]*c-v[..., 1]*s, v[..., 0]*s+v[..., 1]*c), axis=-1)


def floor_lift(height):
    gap, band = .008-height, .018
    if gap <= -band:
        return 0.
    if gap >= band:
        return gap
    return (gap+band)**2/(4*band)


def correct(p, q, joints, lift, sign, ky, ay):
    if lift <= 0:
        return q, 0.
    h, k, a = joints[:, 1:]
    u, l = k-h, a-k
    l1, l2 = np.linalg.norm(u), np.linalg.norm(l)
    delta = a+np.array([lift, 0])-h
    d = normal(delta)
    r = np.clip(np.linalg.norm(delta), abs(l1-l2)+.001, l1+l2-.001)
    end = h+d*r
    along = (l1*l1-l2*l2+r*r)/(2*r)
    bend = math.sqrt(max(0, l1*l1-along*along))
    middle = h+d*along+np.array([d[1], -d[0]])*bend*sign
    upper = h+rotate(q[:, 1:]-h, u, middle-h)
    lower = middle+rotate(q[:, 1:]-k, l, end-middle)
    paw = q[:, 1:]+end-a
    wk = (1-smooth(ky-.07, ky+.07, p[:, 1]))[:, None]
    wa = (1-smooth(ay-.045, ay+.045, p[:, 1]))[:, None]
    qq = q.copy()
    qq[:, 1:] = (upper*(1-wk)+lower*wk)*(1-wa)+paw*wa
    err = max(abs(np.linalg.norm(middle-h)-l1), abs(np.linalg.norm(end-middle)-l2))
    return qq, err


def landmarks(part):
    side = 1 if part % 2 else -1
    if part <= 3:
        joints = [[side*.30, 1.33, .04], [side*.365, 1.01, -.03], [side*.34, .70, .05]]
        support = [[side*.318, .452, .147], [side*.318, .443, .106],
                   [side*.318, .479, .064], [side*.318, .488, .189]]
        sign, ky, ay = -1, 1.01, .70
    else:
        joints = [[side*.16, .76, -.02], [side*.205, .455, .175], [side*.20, .175, -.125]]
        support = [[side*.121, .004, .21], [side*.196, .014, .051],
                   [side*.195, .044, -.002], [side*.204, .148, -.145], [side*.194, .004, .23]]
        sign, ky, ay = 1, .455, .175
    return np.array(joints), np.array(support), sign, ky, ay


def check():
    count = 0
    for filename in ('alien.glb', 'alien_far.glb'):
        for part in range(2, 6):
            vertices = load_part(ASSETS / filename, part)
            joints, support, sign, ky, ay = landmarks(part)
            old_min, new_min, bone_error = float('inf'), float('inf'), 0.
            flight_unchanged = 0
            for strength in np.linspace(0, 1, 11):
                for phase in np.linspace(0, 2*math.pi, 241):
                    old = pose(vertices, part, phase, strength, False)
                    fk = pose(vertices, part, phase, strength, True)
                    sp = pose(support, part, phase, strength, True)
                    jp = pose(joints, part, phase, strength, True)
                    lift = floor_lift(sp[:, 1].min())
                    corrected, err = correct(vertices, fk, jp, lift, sign, ky, ay)
                    old_min = min(old_min, float(old[:, 1].min()))
                    new_min = min(new_min, float(corrected[:, 1].min()))
                    bone_error = max(bone_error, err)
                    if strength == 1 and lift == 0 and math.cos(2*phase+.52) <= 0:
                        assert np.array_equal(corrected, old)
                        flight_unchanged += 1
                    count += 1
            print(f'{filename:13} part {part}: old minimum {old_min:+.4f} m, corrected {new_min:+.4f} m, '
                  f'unchanged full-speed flight poses {flight_unchanged}, segment error {bone_error:.2e}')
            assert new_min >= -.003 and bone_error < 1e-7 and flight_unchanged > 0
    # The floor transition is C1 and the original FK's pose repeats at one cycle.
    eps = 1e-6
    for h in (.008-.018, .008+.018):
        left = (floor_lift(h)-floor_lift(h-eps))/eps
        right = (floor_lift(h+eps)-floor_lift(h))/eps
        assert abs(left-right) < .001
    print(f'PASS: {count:,} mesh poses; near/far original Runner, all four limbs.')


if __name__ == '__main__':
    check()
