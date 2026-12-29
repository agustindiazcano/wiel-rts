"""Skeleton of the game's people, its forward kinematics and the `.clip` format.

The measurements are those of src/game/models/soldier.rs, and the first 13 bones, those of
`characters::Bone`. The feet come after them: the engine has no bone for them yet (see legs.py).
Front is +Z, up is +Y and the anatomical left is +X. Quaternions are x, y, z, w.

`.clip` (little endian):
    4s   "WCL1"
    u16  frames. A loop repeats its first frame at the end
    u16  frames per second
    u8   1: loop
    u8   1: the hands are free, so the arms of the clip are meant to be used
    u16  zero
    f32  meters walked in a cycle (0: it stays in place)
    f32  direction of travel, radians from the front to the left
    f32  part of the cycle that each foot is down
    f32  reserved
    then per frame: hips x, y, z as i16 in 1/10000 m, and 15 quaternions of 48 bits
Everything is seen from the ground under the body, facing +Z. A loop starts so that the left foot is
halfway through its contact in the middle of the clip, like the phase of the formulas (PI).
"""

import struct

import numpy as np

UPPER_ARM, FOREARM, PALM, THIGH, SHIN, BOOT = 0.29, 0.26, 0.07, 0.42, 0.41, 0.09
HIP_X = 0.098
HEEL, TOE = -0.07, 0.16
NAMES = ("body", "head", "hips", "upper_r", "hinge_r", "fore_r", "upper_l", "hinge_l", "fore_l", "thigh_l", "shin_l", "thigh_r", "shin_r", "foot_l", "foot_r")
BODY, HEAD, HIPS, RU, RH, RF, LU, LH, LF, LT, LS, RT, RS, LO, RO = range(15)
BONES = 15
SHOULDER, NECK = np.array([0.200, 0.435, -0.005]), np.array([0.0, 0.565, 0.010])


# --- Quaternions, on the last axis ---

def qmul(a, b):
    ax, ay, az, aw = np.moveaxis(np.asarray(a, float), -1, 0)
    bx, by, bz, bw = np.moveaxis(np.asarray(b, float), -1, 0)
    return np.stack([aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz], -1)


def qconj(q):
    return np.asarray(q) * [-1, -1, -1, 1]


def qrot(q, v):
    q, v = np.asarray(q, float), np.asarray(v, float)
    u, w = q[..., :3], q[..., 3:]
    t = 2 * np.cross(u, np.broadcast_to(v, np.broadcast_shapes(u.shape, v.shape)))
    return v + w * t + np.cross(u, t)


def qaxis(axis, angle):
    axis = np.asarray(axis, float)
    angle = np.asarray(angle, float)[..., None]
    return np.concatenate([axis * np.sin(angle / 2), np.cos(angle / 2)], -1)


def qmat(m):
    """Rotation matrices (columns are axes) to quaternions."""
    m = np.asarray(m, float)
    t = np.stack([1 + m[..., 0, 0] - m[..., 1, 1] - m[..., 2, 2], 1 - m[..., 0, 0] + m[..., 1, 1] - m[..., 2, 2], 1 - m[..., 0, 0] - m[..., 1, 1] + m[..., 2, 2], 1 + m[..., 0, 0] + m[..., 1, 1] + m[..., 2, 2]], -1)
    a, b, c = m[..., 2, 1] - m[..., 1, 2], m[..., 0, 2] - m[..., 2, 0], m[..., 1, 0] - m[..., 0, 1]
    d, e, f = m[..., 0, 1] + m[..., 1, 0], m[..., 0, 2] + m[..., 2, 0], m[..., 1, 2] + m[..., 2, 1]
    rows = np.stack([np.stack([t[..., 0], d, e, a], -1), np.stack([d, t[..., 1], f, b], -1), np.stack([e, f, t[..., 2], c], -1), np.stack([a, b, c, t[..., 3]], -1)], -2)
    q = np.take_along_axis(rows, t.argmax(-1)[..., None, None], -2)[..., 0, :]
    return q / np.linalg.norm(q, axis=-1, keepdims=True)


def smooth_signs(q):
    """Along the first axis, the sign of each quaternion that is closest to the one before."""
    q = np.array(q, float)
    flip = np.where((q[1:] * q[:-1]).sum(-1) < 0, -1.0, 1.0)
    q[1:] *= np.cumprod(flip, 0)[..., None]
    return q


def angle_between(a, b):
    return 2 * np.degrees(np.arccos(np.clip(np.abs((a * b).sum(-1)), 0, 1)))


# --- Bones ---

def soles(pos, rot):
    """Heel and toe of the left and of the right foot, (n, 2, 2, 3). The sole follows the foot, and the boot, the shin."""
    return np.stack([np.stack([pos[:, k] + qrot(rot[:, k], [0, -(SHIN + BOOT), 0]) + qrot(rot[:, f], [0, 0, z]) for z in (HEEL, TOE)], 1) for k, f in ((LS, LO), (RS, RO))], 1)


def limb(direction, face):
    """Like `limb_basis` of the game: -Y along `direction` and +Z leaning toward `face`."""
    y = -direction / np.linalg.norm(direction, axis=-1, keepdims=True)
    z = face - y * (face * y).sum(-1, keepdims=True)
    z = z / np.linalg.norm(z, axis=-1, keepdims=True)
    return qmat(np.stack([np.cross(y, z), y, z], -1))


def forward(hips, rot, shoulder=SHOULDER, neck=NECK):
    """Origins of the bones from the hips (n, 3) and the rotations (n, 15, 4). Those of the feet are the ankles."""
    pos = np.zeros(rot.shape[:-1] + (3,))
    pos[:, [BODY, HIPS]] = hips[:, None]
    pos[:, HEAD] = hips + qrot(rot[:, BODY], neck)
    for s, u, h, f in ((-1, RU, RH, RF), (1, LU, LH, LF)):
        pos[:, u] = hips + qrot(rot[:, BODY], shoulder * [s, 1, 1])
        pos[:, h] = pos[:, f] = pos[:, u] + qrot(rot[:, u], [0, -UPPER_ARM, 0])
    for s, t, k in ((1, LT, LS), (-1, RT, RS)):
        pos[:, t] = hips + qrot(rot[:, HIPS], [s * HIP_X, 0, 0])
        pos[:, k] = pos[:, t] + qrot(rot[:, t], [0, -THIGH, 0])
    for k, f in ((LS, LO), (RS, RO)):
        pos[:, f] = pos[:, k] + qrot(rot[:, k], [0, -SHIN, 0])
    return pos


# --- Files ---

def pack48(q):
    """The largest component is left out (2 bits say which) and the others take 15 bits each."""
    q = np.asarray(q, float)
    top = np.abs(q).argmax(-1)
    q = q * np.where(np.take_along_axis(q, top[..., None], -1) < 0, -1.0, 1.0)
    rest = np.stack([np.take_along_axis(q, ((top + k) % 4)[..., None], -1)[..., 0] for k in (1, 2, 3)], -1)
    n = np.round((rest * np.sqrt(2) + 1) * 0.5 * 32767).clip(0, 32767).astype(np.uint64)
    word = top.astype(np.uint64) << np.uint64(45) | n[..., 0] << np.uint64(30) | n[..., 1] << np.uint64(15) | n[..., 2]
    return np.stack([word >> np.uint64(16 * k) & np.uint64(0xFFFF) for k in range(3)], -1).astype("<u2")


def unpack48(w):
    w = w.astype(np.uint64)
    word = w[..., 0] | w[..., 1] << np.uint64(16) | w[..., 2] << np.uint64(32)
    top = (word >> np.uint64(45)).astype(int)
    rest = np.stack([(word >> np.uint64(s) & np.uint64(32767)).astype(float) for s in (30, 15, 0)], -1)
    rest = (rest / 32767 * 2 - 1) / np.sqrt(2)
    q = np.zeros(top.shape + (4,))
    for k in (1, 2, 3):
        np.put_along_axis(q, ((top + k) % 4)[..., None], rest[..., k - 1 : k], -1)
    np.put_along_axis(q, top[..., None], np.sqrt(np.maximum(0, 1 - (rest**2).sum(-1, keepdims=True))), -1)
    return q


HEADER = "<4s2H2BH4f"


def write_clip(path, hips, rot, fps=60, loop=True, free=False, distance=0.0, heading=0.0, duty=0.0):
    data = bytearray(struct.pack(HEADER, b"WCL1", len(hips), fps, loop, free, 0, distance, heading, duty, 0.0))
    h, r = np.round(np.asarray(hips) * 10000).astype("<i2"), pack48(rot)
    for k in range(len(h)):
        data += h[k].tobytes() + r[k].tobytes()
    with open(path, "wb") as f:
        f.write(data)


def read_clip(path):
    data = open(path, "rb").read()
    magic, frames, fps, loop, free, _, distance, heading, duty, _ = struct.unpack_from(HEADER, data)
    if magic != b"WCL1" or len(data) != struct.calcsize(HEADER) + frames * 96:
        raise ValueError(f"{path}: not a clip")
    rows = np.frombuffer(data, "<u2", offset=struct.calcsize(HEADER)).reshape(frames, 48)
    return {"hips": rows[:, :3].astype("<i2") / 10000, "rot": unpack48(rows[:, 3:].reshape(frames, 15, 3)), "fps": fps, "loop": bool(loop), "free": bool(free), "distance": distance, "heading": heading, "duty": duty}
