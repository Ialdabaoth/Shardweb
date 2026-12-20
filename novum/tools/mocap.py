#!/usr/bin/env python3
"""Retarget motion capture (BVH) onto the nOvum folk skeleton (examples/novum/people.rs + folk.rs).

Source data: the CMU Graphics Lab Motion Capture Database (mocap.cs.cmu.edu), BVH conversion by Bruce Hahne
(cgspeed.com), mirrored at github.com/una-dinosauria/cmu-mocap. CMU: "This data is free for use in research and
commercial projects worldwide"; "The data used in this project was obtained from mocap.cs.cmu.edu. The database was
created with funding from NSF EIA-0196217." Bruce Hahne places no further restrictions on the conversion.

How it works: the mocap joints' WORLD rotations are carried over, not their positions, so the game keeps its own
bone lengths and proportions (big head, short legs). For each game bone b fed by mocap joint j:

    G_b = C R_j C^T Q_b

C turns BVH axes (y up, the actor facing +z, his left at +x) into the game's (x right, y front, z up); R_j is the
joint's world rotation; Q_b is a fixed turn taking the game bone's rest direction onto the mocap bone's rest
direction (the mocap rest is a T pose with the arms out; the game rests with them hanging). Each game bone's local
turn is then G_parent^T G_b, split into the game's Euler angles (people.rs `rot` for the spine and head, the limb
order in `bone_moves` for arms and legs). The hips' travel is kept apart as root motion; the clip is played in place.

Usage:
  python3 -I tools/mocap.py info FILE.bvh
  python3 -I tools/mocap.py sheet FILE.bvh OUT.png [START END STEP]   side-view stick figures, to pick a cut
  python3 -I tools/mocap.py pose FILE.bvh OUT.txt START END FPS [female|male]   game poses, one line a frame
  python3 -I tools/mocap.py kata SPEC OUT.txt SECONDS FPS [female|male]        stitch retimed takes into one routine
"""
import math
import os
import sys

import numpy as np

# ---------------------------------------------------------------- BVH


class Joint:
    def __init__(self, name, parent):
        self.name, self.parent = name, parent
        self.offset = np.zeros(3)
        self.channels = []
        self.children = []
        self.end = None


def parse(path):
    toks = open(path).read().split()
    i = 0
    joints = []
    stack = []
    while toks[i] != "MOTION":
        t = toks[i]
        if t in ("ROOT", "JOINT"):
            j = Joint(toks[i + 1], stack[-1] if stack else None)
            if stack:
                stack[-1].children.append(j)
            joints.append(j)
            stack.append(j)
            i += 2
        elif t == "End":
            # End Site { OFFSET x y z }
            stack[-1].end = np.array([float(x) for x in toks[i + 4:i + 7]])
            i += 8
        elif t == "OFFSET":
            stack[-1].offset = np.array([float(x) for x in toks[i + 1:i + 4]])
            i += 4
        elif t == "CHANNELS":
            n = int(toks[i + 1])
            stack[-1].channels = toks[i + 2:i + 2 + n]
            i += 2 + n
        elif t == "}":
            stack.pop()
            i += 1
        else:
            i += 1
    i += 1
    frames = int(toks[i + 1])
    dt = float(toks[i + 4])
    i += 5
    width = sum(len(j.channels) for j in joints)
    data = np.array(toks[i:i + frames * width], dtype=float).reshape(frames, width)
    return joints, data, dt


def axis_rot(axis, deg):
    a = math.radians(deg)
    c, s = math.cos(a), math.sin(a)
    if axis == "X":
        return np.array([[1, 0, 0], [0, c, -s], [0, s, c]])
    if axis == "Y":
        return np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])
    return np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]])


def fk(joints, row):
    """World rotation and position of every joint for one frame of channel values."""
    rots, pos = {}, {}
    k = 0
    for j in joints:
        r = np.eye(3)
        t = j.offset.copy()
        for ch in j.channels:
            v = row[k]
            k += 1
            if ch.endswith("position"):
                t["XYZ".index(ch[0])] = v
            else:
                r = r @ axis_rot(ch[0], v)
        if j.parent is None:
            rots[j.name], pos[j.name] = r, t
        else:
            p = j.parent.name
            rots[j.name] = rots[p] @ r
            pos[j.name] = pos[p] + rots[p] @ t
    return rots, pos


# ---------------------------------------------------------------- the game's rig

PELVIS, TORSO, HEAD, UPPER_R, LOWER_R, UPPER_L, LOWER_L, THIGH_R, SHIN_R, FOOT_R, THIGH_L, SHIN_L, FOOT_L, TOOL, CHEST = range(15)
PARENT = {TORSO: PELVIS, CHEST: TORSO, HEAD: CHEST, UPPER_R: CHEST, LOWER_R: UPPER_R, UPPER_L: CHEST, LOWER_L: UPPER_L,
          THIGH_R: PELVIS, SHIN_R: THIGH_R, FOOT_R: SHIN_R, THIGH_L: PELVIS, SHIN_L: THIGH_L, FOOT_L: SHIN_L}
LIMBS = {UPPER_R, LOWER_R, UPPER_L, LOWER_L, THIGH_R, SHIN_R, FOOT_R, THIGH_L, SHIN_L, FOOT_L}
SCALE = np.array([1.38, 2.0, 1.12])  # folk.rs FOLK_XY, FOLK_Y, FOLK_Z


def folk_pivots(male):
    """folk.rs folk_as(): the skeleton at rest (modelled units, before the folk scale)."""
    m = lambda f, v: v if male else f
    sh = m(5.0, 5.7)
    p = {}
    p[PELVIS] = [0, 0, 19.5]
    p[TORSO] = [0, 0, 22.0]
    p[CHEST] = [0, 0, 26.0]
    p[HEAD] = [0, 0.3, 32.6]
    p[UPPER_R] = [sh, 0, 30.0]
    p[LOWER_R] = [sh + 0.6, -0.2, 24.6]
    p[THIGH_R] = [m(2.5, 2.4), 0, 18.6]
    p[SHIN_R] = [m(2.6, 2.5), 0.3, 10.4]
    p[FOOT_R] = [m(2.65, 2.55), -0.1, 2.3]
    p[TOOL] = [sh + 1.0, 0.5, 18.6]
    for l, r in [(UPPER_L, UPPER_R), (LOWER_L, LOWER_R), (THIGH_L, THIGH_R), (SHIN_L, SHIN_R), (FOOT_L, FOOT_R)]:
        p[l] = [-p[r][0], p[r][1], p[r][2]]
    return {k: np.array(v, dtype=float) * SCALE for k, v in p.items()}


def rest_dirs(piv):
    d = {}
    for b, c in [(UPPER_R, LOWER_R), (UPPER_L, LOWER_L), (THIGH_R, SHIN_R), (SHIN_R, FOOT_R), (THIGH_L, SHIN_L), (SHIN_L, FOOT_L)]:
        d[b] = piv[c] - piv[b]
    # the forearm runs to the hand
    d[LOWER_R] = piv[TOOL] - piv[LOWER_R]
    d[LOWER_L] = np.array([-piv[TOOL][0], piv[TOOL][1], piv[TOOL][2]]) - piv[LOWER_L]
    # the foot points ahead and a little down, like the mocap foot at rest (ankle to the ball of the foot)
    d[FOOT_R] = d[FOOT_L] = np.array([0.0, 1.0, -0.35])
    return {k: v / np.linalg.norm(v) for k, v in d.items()}


# BVH axes -> game axes: x right = -bvh x (bvh +x is the actor's left), y front = bvh z, z up = bvh y
C = np.array([[-1.0, 0, 0], [0, 0, 1.0], [0, 1.0, 0]])

SWAP = {UPPER_R: UPPER_L, UPPER_L: UPPER_R, LOWER_R: LOWER_L, LOWER_L: LOWER_R, THIGH_R: THIGH_L, THIGH_L: THIGH_R,
        SHIN_R: SHIN_L, SHIN_L: SHIN_R, FOOT_R: FOOT_L, FOOT_L: FOOT_R}

# game bone <- (mocap joint whose rotation drives it, mocap child whose offset is its rest direction)
FEED = {
    PELVIS: ("Hips", None), TORSO: ("Spine", None), CHEST: ("Spine1", None), HEAD: ("Head", None),
    UPPER_R: ("RightArm", "RightForeArm"), LOWER_R: ("RightForeArm", "RightHand"),
    UPPER_L: ("LeftArm", "LeftForeArm"), LOWER_L: ("LeftForeArm", "LeftHand"),
    THIGH_R: ("RightUpLeg", "RightLeg"), SHIN_R: ("RightLeg", "RightFoot"), FOOT_R: ("RightFoot", "RightToeBase"),
    THIGH_L: ("LeftUpLeg", "LeftLeg"), SHIN_L: ("LeftLeg", "LeftFoot"), FOOT_L: ("LeftFoot", "LeftToeBase"),
}


def turn_between(a, b):
    """The smallest rotation taking unit vector a onto unit vector b."""
    a = a / np.linalg.norm(a)
    b = b / np.linalg.norm(b)
    v = np.cross(a, b)
    c = float(np.dot(a, b))
    if c < -0.9999:
        # half a turn about any axis square to a
        ax = np.cross(a, [1, 0, 0]) if abs(a[0]) < 0.9 else np.cross(a, [0, 1, 0])
        ax /= np.linalg.norm(ax)
        return 2 * np.outer(ax, ax) - np.eye(3)
    vx = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + vx + vx @ vx / (1 + c)


def euler_body(m):
    """people.rs rot(): m = Rz(yaw) Ry(roll) Rx(pitch) -> [pitch, roll, yaw]."""
    roll = math.asin(max(-1.0, min(1.0, -m[2][0])))
    pitch = math.atan2(m[2][1], m[2][2])
    yaw = math.atan2(m[1][0], m[0][0])
    return [pitch, roll, yaw]


def euler_limb(m):
    """bone_moves() limbs: m = Rz(t2) Rx(t0) Ry(-t1) -> [t0 pitch, t1 spread, t2 yaw]."""
    pitch = math.asin(max(-1.0, min(1.0, m[2][1])))
    a = math.atan2(-m[2][0], m[2][2])
    yaw = math.atan2(-m[0][1], m[1][1])
    return [pitch, -a, yaw]


def heading(r):
    """Yaw of a game-space rotation's forward (+y) about z."""
    f = r @ np.array([0, 1.0, 0])
    return math.atan2(-f[0], f[1])


def rz(a):
    c, s = math.cos(a), math.sin(a)
    return np.array([[c, -s, 0], [s, c, 0], [0, 0, 1.0]])


class Retarget:
    def __init__(self, joints, male=False):
        self.joints = {j.name: j for j in joints}
        piv = folk_pivots(male)
        rd = rest_dirs(piv)
        self.q = {}
        for b, (_, child) in FEED.items():
            if child is None:
                self.q[b] = np.eye(3)
            else:
                mo = C @ self.joints[child].offset
                self.q[b] = turn_between(rd[b], mo)
        # the hips' height at rest (ground to hips along the legs), for scaling root travel to the game
        leg = sum(abs(self.joints[n].offset[1]) for n in ("LeftUpLeg", "LeftLeg", "LeftFoot", "LeftToeBase"))
        self.scale = piv[PELVIS][2] / leg

    def pose(self, rots, pos, face0, mirror=False):
        """Game turns for one mocap frame, its heading turned so `face0` (radians) is straight ahead. `mirror`:
        left for right (a right kick becomes a left one)."""
        undo = rz(-face0)
        g = {}
        for b, (j, _) in FEED.items():
            g[b] = undo @ C @ rots[j] @ C.T @ self.q[b]
        # LEAN=k keeps the trunk and head k of their tilt from upright (the folk's head is a third of her: a
        # leaning spine swings it about and shows its crown; Heph 2026-12-20, "a mess of random bending overs").
        # The arms and legs keep their own directions in the world, so only the trunk straightens.
        lean = float(os.environ.get("LEAN", "1"))
        if lean != 1:
            for b in (PELVIS, TORSO, CHEST, HEAD):
                up = g[b][:, 2]
                ax = np.cross(up, [0, 0, 1.0])
                sn = np.linalg.norm(ax)
                if sn > 1e-6:
                    ang = math.atan2(sn, up[2]) * (1 - lean)
                    ax /= sn
                    k = np.array([[0, -ax[2], ax[1]], [ax[2], 0, -ax[0]], [-ax[1], ax[0], 0]])
                    g[b] = (np.eye(3) + math.sin(ang) * k + (1 - math.cos(ang)) * k @ k) @ g[b]
        if mirror:
            m = np.diag([-1.0, 1.0, 1.0])
            g = {b: m @ g[SWAP.get(b, b)] @ m for b in g}
        turns = {}
        for b in FEED:
            local = g[b] if b == PELVIS else g[PARENT[b]].T @ g[b]
            turns[b] = euler_limb(local) if b in LIMBS else euler_body(local)
        hips = undo @ C @ pos["Hips"]
        if mirror:
            hips[0] = -hips[0]
        return turns, hips


def unwrap(seq):
    """Keep each angle continuous from frame to frame (no 2 pi jumps)."""
    out = [list(seq[0])]
    for t in seq[1:]:
        prev = out[-1]
        out.append([a + round((p - a) / (2 * math.pi)) * 2 * math.pi for a, p in zip(t, prev)])
    return out


# ---------------------------------------------------------------- commands


def side_sheet(joints, data, dt, out, start, end, step):
    from PIL import Image, ImageDraw
    names = [j for j in joints]
    frames = list(range(start, min(end, len(data)), step))
    cell = 90
    cols = 12
    rows = (len(frames) + cols - 1) // cols
    im = Image.new("RGB", (cols * cell, rows * cell), (250, 250, 245))
    d = ImageDraw.Draw(im)
    for n, f in enumerate(frames):
        rots, pos = fk(joints, data[f])
        ox, oy = (n % cols) * cell + cell // 2, (n // cols) * cell + cell - 8
        root = pos["Hips"]
        for j in names:
            if j.parent is None:
                continue
            a, b = pos[j.parent.name] - root, pos[j.name] - root
            col = (200, 40, 40) if "Right" in j.name or j.name.startswith("R") else (40, 40, 200) if "Left" in j.name or j.name.startswith("L") else (30, 30, 30)
            # side view: bvh z across, y up (the actor faces +z, so he faces right)
            d.line([(ox + a[2] * 2.2, oy - 38 - a[1] * 2.2), (ox + b[2] * 2.2, oy - 38 - b[1] * 2.2)], fill=col, width=2)
        d.text((ox - cell // 2 + 3, oy - cell + 10), f"{f} {f * dt:.1f}s", fill=(0, 0, 0))
    im.save(out)


def segment_poses(rt, joints, data, dt, mirror, face, keys, times):
    """Game turns for one retimed take at the routine's times (seconds) `times`."""
    srcs = [np.interp(t, [a for a, _ in keys], [b for _, b in keys]) / dt for t in times]
    if face == "auto":
        _, p0 = fk(joints, data[int(round(srcs[0]))])
        _, p1 = fk(joints, data[int(round(srcs[-1]))])
        move = C @ (p1["Hips"] - p0["Hips"])
        face0 = math.atan2(-move[0], move[1])
    else:
        rots0, _ = fk(joints, data[int(round(srcs[0]))])
        face0 = heading(C @ rots0["Hips"] @ C.T) + math.radians(float(face))
    poses = [rt.pose(*fk(joints, data[int(round(f))]), face0, mirror)[0] for f in srcs]
    return {b: unwrap([p[b] for p in poses]) for b in FEED}


def kata(spec, out, seconds, fps, male):
    """Stitch takes into one routine: SPEC lines are `FILE.bvh mirror(0|1) face(auto|degrees) out:src,...` (seconds;
    out on the routine's clock, src on the take's). Where two takes overlap the first eases into the second."""
    import os.path
    segs = []
    for line in open(spec):
        line = line.split("#")[0].strip()
        if not line:
            continue
        f, mirror, face, tmap = line.split()
        keys = [tuple(float(x) for x in kv.split(":")) for kv in tmap.split(",")]
        path = f if os.path.isabs(f) else os.path.join(os.environ.get("MOCAP_DATA", "."), f)
        joints, data, dt = parse(path)
        rt = Retarget(joints, male)
        times = [k / fps for k in range(int(round(seconds * fps))) if keys[0][0] - 1e-6 <= k / fps <= keys[-1][0] + 1e-6]
        segs.append((times, segment_poses(rt, joints, data, dt, mirror == "1", face, keys, times), f))
    n = int(round(seconds * fps))
    rows = []
    for k in range(n):
        t = k / fps
        have = [(sg, sg[0].index(tt)) for sg in segs for tt in sg[0] if abs(tt - t) < 1e-6]
        if not have:
            raise SystemExit(f"no take covers {t:.2f} s")
        (sa, ia) = have[0]
        row = {b: list(sa[1][b][ia]) for b in FEED}
        if len(have) > 1:
            (sb, ib) = have[1]
            lo, hi = sb[0][0], sa[0][-1]
            u = (t - lo) / max(hi - lo, 1e-6)
            u = u * u * (3 - 2 * u)
            for b in FEED:
                vb = sb[1][b][ib]
                row[b] = [a + ((v + round((a - v) / (2 * math.pi)) * 2 * math.pi) - a) * u for a, v in zip(row[b], vb)]
        rows.append(row)
    with open(out, "w") as fh:
        fh.write(f"# nOvum mocap routine from {os.path.basename(spec)}, {seconds:g} s at {fps:g} fps ({'male' if male else 'female'} folk)\n")
        fh.write("# source: CMU Graphics Lab Motion Capture Database, mocap.cs.cmu.edu (funded by NSF EIA-0196217); BVH by Bruce Hahne\n")
        fh.write("# takes: " + ", ".join(os.path.basename(sg[2]) for sg in segs) + "\n")
        fh.write("# per line: root travel dx dy dz (0: played in place), then pitch roll yaw for bones 0..14 (TOOL left 0)\n")
        for row in rows:
            vals = [0.0, 0.0, 0.0]
            for b in range(15):
                vals += row[b] if b in row else [0.0, 0.0, 0.0]
            fh.write(" ".join(f"{v:.4f}" for v in vals) + "\n")
    print(f"wrote {n} frames to {out}")


def main():
    cmd, path = sys.argv[1], sys.argv[2]
    if cmd == "kata":
        kata(path, sys.argv[3], float(sys.argv[4]), float(sys.argv[5]), len(sys.argv) > 6 and sys.argv[6] == "male")
        return
    joints, data, dt = parse(path)
    if cmd == "info":
        print(f"{len(data)} frames at {1 / dt:.0f} fps = {len(data) * dt:.1f} s; joints: {' '.join(j.name for j in joints)}")
        return
    if cmd == "sheet":
        start, end, step = (int(x) for x in sys.argv[4:7]) if len(sys.argv) > 6 else (0, len(data), 30)
        side_sheet(joints, data, dt, sys.argv[3], start, end, step)
        return
    if cmd == "pose":
        out, start, end, fps = sys.argv[3], int(sys.argv[4]), int(sys.argv[5]), float(sys.argv[6])
        male = len(sys.argv) > 7 and sys.argv[7] == "male"
        rt = Retarget(joints, male)
        # TIME=out:src,out:src,... (seconds) retimes the take, piecewise linear: real motion runs at an even
        # pace, but a game strike wants a held wind-up, a strike over two frames, a held impact and a quick
        # recovery (Slynyrd's top-down attack timing, see the character-motion notes). START and END are then
        # unused. MIRROR=1 swaps left and right. BACK=n adds n frames easing back to the first pose, so the clip loops.
        tmap = os.environ.get("TIME")
        if tmap:
            keys = [tuple(float(x) for x in kv.split(":")) for kv in tmap.split(",")]
            n = int(round(keys[-1][0] * fps)) + 1
            src = [np.interp(k / fps, [a for a, _ in keys], [b for _, b in keys]) / dt for k in range(n)]
        else:
            src = list(np.arange(start, end, 1 / dt / fps))
        # straight ahead = the way the hips travel through the take (a fighting stance stands bladed, so the
        # hips' own heading is off by the blade; mirrored, that error doubles); the hips' heading if they stay put
        rots0, p0 = fk(joints, data[int(round(src[0]))])
        _, p1 = fk(joints, data[int(round(src[-1]))])
        move = C @ (p1["Hips"] - p0["Hips"])
        face0 = math.atan2(-move[0], move[1]) if math.hypot(move[0], move[1]) > 3 else heading(C @ rots0["Hips"] @ C.T)
        poses, hips = [], []
        for f in src:
            rots, pos = fk(joints, data[int(round(f))])
            t, h = rt.pose(rots, pos, face0, os.environ.get("MIRROR") == "1")
            poses.append(t)
            hips.append(h)
        h0 = hips[0]
        bones = sorted(FEED)
        seqs = {b: unwrap([p[b] for p in poses]) for b in bones}
        back = int(os.environ.get("BACK", "0"))
        for i in range(1, back + 1):
            u = i / (back + 1)
            u = u * u * (3 - 2 * u)
            for b in bones:
                seqs[b].append([e + (a - e) * u for a, e in zip(seqs[b][0], seqs[b][len(poses) - 1])])
            hips.append(hips[-1] + (hips[0] - hips[-1]) * u)
        n_out = len(poses) + back
        with open(out, "w") as fh:
            fh.write(f"# nOvum mocap clip: {path.split('/')[-1]} {"retimed " + tmap if tmap else f"frames {start}-{end}"} at {fps:g} fps{f" + {back} back" if back else ""} ({'male' if male else 'female'} folk)\n")
            fh.write("# source: CMU Graphics Lab Motion Capture Database, mocap.cs.cmu.edu (funded by NSF EIA-0196217); BVH by Bruce Hahne\n")
            fh.write("# per line: root travel dx dy dz (game slices), then pitch roll yaw for bones 0..14 (TOOL left 0)\n")
            for k in range(n_out):
                d = (hips[k] - h0) * rt.scale
                vals = [d[0], d[1], d[2]]
                for b in range(15):
                    vals += seqs[b][k] if b in seqs else [0.0, 0.0, 0.0]
                fh.write(" ".join(f"{v:.4f}" for v in vals) + "\n")
        print(f"wrote {n_out} frames to {out}")
        return
    raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
