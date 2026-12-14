"""Write a stand-in test scene (vase + table + curved backdrop) as .obj/.mtl.

This is only for testing the .obj reader before the real scene is modeled in
Blender/Maya. Output: assets/scene_test.obj and assets/scene_test.mtl,
Y up, the room opens toward +z (same as a Blender export with Forward -Z, Up Y).

    python3 tools/make_test_scene.py
"""
import math
import os

out = []          # obj lines
vcount = 0        # vertices written so far (OBJ indices are global)
ncount = 0


def obj_start(name, mtl):
    out.append(f"o {name}\nusemtl {mtl}")


def emit(verts, normals, faces):
    """faces: list of ((v0, v1, v2), (n0, n1, n2)) with local 0-based indices."""
    global vcount, ncount
    for v in verts:
        out.append("v %.6f %.6f %.6f" % v)
    for n in normals:
        out.append("vn %.6f %.6f %.6f" % n)
    for (vs, ns) in faces:
        out.append("f " + " ".join(f"{vcount + v + 1}//{ncount + n + 1}" for v, n in zip(vs, ns)))
    vcount += len(verts)
    ncount += len(normals)


def sub(a, b): return (a[0] - b[0], a[1] - b[1], a[2] - b[2])
def add(a, b): return (a[0] + b[0], a[1] + b[1], a[2] + b[2])
def cross(a, b): return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])
def norm(a):
    l = math.sqrt(a[0] ** 2 + a[1] ** 2 + a[2] ** 2) or 1.0
    return (a[0] / l, a[1] / l, a[2] / l)


def smooth_grid(points, rows, cols, wrap):
    """Triangulate a rows x cols grid of points with averaged (smooth) vertex normals."""
    idx = lambda r, c: r * cols + (c % cols)
    tris = []
    for r in range(rows - 1):
        for c in range(cols if wrap else cols - 1):
            a, b, cc, d = idx(r, c), idx(r, c + 1), idx(r + 1, c + 1), idx(r + 1, c)
            tris += [(a, b, cc), (a, cc, d)]
    acc = [(0.0, 0.0, 0.0)] * len(points)
    for t in tris:
        p = [points[i] for i in t]
        fn = cross(sub(p[1], p[0]), sub(p[2], p[0]))
        for i in t:
            acc[i] = add(acc[i], fn)
    normals = [norm(n) for n in acc]
    emit(points, normals, [(t, t) for t in tris])


def box(lo, hi):
    """Axis-aligned box with one normal per face (hard edges)."""
    x0, y0, z0 = lo
    x1, y1, z1 = hi
    v = [(x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0),
         (x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)]
    n = [(0, 0, -1), (0, 0, 1), (-1, 0, 0), (1, 0, 0), (0, -1, 0), (0, 1, 0)]
    quads = [((0, 3, 2, 1), 0), ((4, 5, 6, 7), 1), ((0, 4, 7, 3), 2),
             ((1, 2, 6, 5), 3), ((0, 1, 5, 4), 4), ((3, 7, 6, 2), 5)]
    faces = []
    for (a, b, c, d), k in quads:
        faces += [((a, b, c), (k, k, k)), ((a, c, d), (k, k, k))]
    emit(v, n, faces)


# --- Vase: a lathe (surface of revolution) of a baluster profile -----------
def vase(cx, base_y, cz, segs=48):
    # (radius, height) from the foot up the outside, over the lip, down the inside.
    outside = [(0.0, 0.0), (0.09, 0.0), (0.10, 0.012), (0.085, 0.03), (0.075, 0.06),
               (0.10, 0.10), (0.135, 0.16), (0.15, 0.22), (0.145, 0.27), (0.125, 0.32),
               (0.095, 0.36), (0.07, 0.40), (0.06, 0.44), (0.065, 0.48), (0.085, 0.52),
               (0.10, 0.545), (0.105, 0.555)]
    inside = [(0.093, 0.555), (0.085, 0.535), (0.07, 0.505), (0.055, 0.47), (0.05, 0.44)]
    profile = outside + inside
    pts = []
    for (r, h) in profile:
        for s in range(segs):
            a = 2 * math.pi * s / segs
            # Order angles clockwise seen from above so faces point outward.
            pts.append((cx + r * math.cos(-a), base_y + h, cz + r * math.sin(-a)))
    smooth_grid(pts, len(profile), segs, wrap=True)


# --- Backdrop: floor that sweeps up into a wall (a "cyclorama") -------------
def backdrop(width=14.0, front=5.0, wall_z=-2.0, radius=1.0, height=5.0, nx=8, ncurve=12):
    profile = [(0.0, front), (0.0, wall_z + radius)]          # (y, z) floor
    for i in range(1, ncurve):
        a = (math.pi / 2) * i / ncurve
        profile.append((radius - radius * math.cos(a), wall_z + radius - radius * math.sin(a)))
    profile += [(radius, wall_z), (height, wall_z)]            # wall
    pts = []
    for (y, z) in profile:
        for i in range(nx + 1):
            x = -width / 2 + width * i / nx
            pts.append((x, y, z))
    # Rows run front -> back; reverse x so faces point up / toward +z.
    rows = len(profile)
    cols = nx + 1
    pts = [pts[r * cols + (cols - 1 - c)] for r in range(rows) for c in range(cols)]
    smooth_grid(pts, rows, cols, wrap=False)


def table(top_y=0.78, w=1.6, d=0.9, t=0.05, leg=0.06):
    obj_start("table_top", "Wood")
    box((-w / 2, top_y - t, -d / 2), (w / 2, top_y, d / 2))
    obj_start("table_legs", "Wood")
    inset = 0.06
    for sx in (-1, 1):
        for sz in (-1, 1):
            x = sx * (w / 2 - inset)
            z = sz * (d / 2 - inset)
            box((x - leg / 2, 0.0, z - leg / 2), (x + leg / 2, top_y - t, z + leg / 2))


root = os.path.join(os.path.dirname(__file__), "..", "assets")
os.makedirs(root, exist_ok=True)
out.append("# stand-in test scene: vase, table, backdrop\nmtllib scene_test.mtl")
obj_start("backdrop", "Backdrop")
backdrop()
table()
obj_start("vase", "Glaze")
vase(0.15, 0.78, 0.0)

with open(os.path.join(root, "scene_test.obj"), "w") as f:
    f.write("\n".join(out) + "\n")
with open(os.path.join(root, "scene_test.mtl"), "w") as f:
    f.write("""newmtl Backdrop
Kd 0.55 0.58 0.62
Ks 0.0 0.0 0.0
Ns 1

newmtl Wood
Kd 0.42 0.22 0.10
Ks 0.15 0.15 0.15
Ns 20

newmtl Glaze
Kd 0.10 0.28 0.55
Ks 0.6 0.6 0.6
Ns 120
""")
print("wrote assets/scene_test.obj and assets/scene_test.mtl")
