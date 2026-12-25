"""Render a GT3 GLB from the cameras solved from reference photographs.

Runs INSIDE Blender (background). Presentation tooling only; nothing here is shipped.
    blender --background --factory-startup --python gt3_photo_views.py -- \
        <glb> <cameras.csv> <out_dir> <summary.json> [wheelbase_scale]
Writes, for every row of cameras.csv, <source_id>_mask.png (alpha silhouette) and
<source_id>_shaded.png at the photograph's own size, plus orthographic front/side/rear
masks at 4 px/cm. Blender's stdout is lost, so the result is reported in summary.json.

Survey axes: X forward from the axle midpoint, Y to the car's left, Z up, centimetres. These
are the generator's Blender axes in centimetres. The camera model is the one in
docs/road-metrology/calibrated-views/check_numbers.py. ``wheelbase_scale`` undoes the 2.75 m
normalisation of the Mesa and Ion GLBs (actual wheelbase / 2.75), along X only.
"""
import csv
import json
import math
import sys
import traceback

ZREF = 70.0
ORTHO_PX_PER_CM = 4.0


def solve_pose(row):
    """Return (camera position [cm], 3 rows right/down/forward, focal [px], principal)."""
    v = {k: float(row[k]) for k in ("native_yaw", "pitch", "native_roll", "distance_cm", "px_per_cm",
                                    "native_origin_u", "origin_v", "native_principal_u", "native_principal_v")}
    a, b, r = (math.radians(v[k]) for k in ("native_yaw", "pitch", "native_roll"))
    ca, sa, cb, sb, cr, sr = math.cos(a), math.sin(a), math.cos(b), math.sin(b), math.cos(r), math.sin(r)
    right = (-sa, ca, 0.0)
    down = (ca * sb, sa * sb, -cb)
    forward = (-ca * cb, -sa * cb, -sb)
    eye = tuple(-v["distance_cm"] * f + (ZREF if i == 2 else 0.0) for i, f in enumerate(forward))
    x = tuple(p * cr - q * sr for p, q in zip(right, down))
    y = tuple(p * sr + q * cr for p, q in zip(right, down))
    focal = v["distance_cm"] * v["px_per_cm"]
    du, dv = v["native_origin_u"] - v["native_principal_u"], v["origin_v"] - v["native_principal_v"]
    n = math.sqrt(du * du + dv * dv + focal * focal)
    ax, ay, az = du / n, dv / n, focal / n
    rows = [[0.0] * 3 for _ in range(3)]
    for i in range(3):
        px, py, pz = x[i], y[i], forward[i]
        dot = ax * px + ay * py
        k = pz - dot / (1.0 + az)
        rows[0][i], rows[1][i], rows[2][i] = px + ax * k, py + ay * k, az * pz - dot
    return eye, rows, focal, (v["native_principal_u"], v["native_principal_v"])


def project(point, row):
    eye, rows, focal, (pu, pv) = solve_pose(row)
    d = [p - e for p, e in zip(point, eye)]
    x, y, z = (sum(m * q for m, q in zip(axis, d)) for axis in rows)
    return pu + focal * x / z, pv + focal * y / z


def main():
    import bpy
    from mathutils import Matrix

    argv = sys.argv[sys.argv.index("--") + 1:]
    glb, cameras, out_dir, summary = argv[:4]
    scale = float(argv[4]) if len(argv) > 4 else 1.0
    result = {"ok": False, "glb": glb, "wheelbase_scale": scale, "images": [], "errors": []}
    try:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.import_scene.gltf(filepath=glb)
        scene = bpy.context.scene
        for obj in [o for o in scene.objects if o.parent is None]:
            obj.matrix_world = Matrix.Diagonal((scale, 1.0, 1.0, 1.0)) @ obj.matrix_world
        scene.render.engine = "BLENDER_WORKBENCH"
        scene.render.film_transparent = True
        scene.render.image_settings.color_mode = "RGBA"
        scene.render.resolution_percentage = 100
        data = bpy.data.cameras.new("photo")
        camera = bpy.data.objects.new("photo", data)
        scene.collection.objects.link(camera)
        scene.camera = camera
        data.sensor_fit = "HORIZONTAL"
        data.clip_start, data.clip_end = 0.05, 500.0

        def place(eye, rows):
            # Blender cameras look down local -Z with +Y up.
            axes = (rows[0], [-q for q in rows[1]], [-q for q in rows[2]])
            m = Matrix.Identity(4)
            for col in range(3):
                for line in range(3):
                    m[line][col] = axes[col][line]
            for line in range(3):
                m[line][3] = eye[line] * 0.01
            camera.matrix_world = m

        def shoot(name, width, height):
            scene.render.resolution_x, scene.render.resolution_y = width, height
            shading = scene.display.shading
            for kind in ("mask", "shaded"):
                shading.light = "FLAT" if kind == "mask" else "STUDIO"
                shading.color_type = "SINGLE" if kind == "mask" else "MATERIAL"
                shading.show_cavity = kind == "shaded"
                path = f"{out_dir}/{name}_{kind}.png"
                scene.render.filepath = path
                bpy.ops.render.render(write_still=True)
                result["images"].append(path)

        with open(cameras, encoding="utf-8") as handle:
            for row in csv.DictReader(handle):
                eye, rows, focal, (pu, pv) = solve_pose(row)
                width, height = int(row["width_px"]), int(row["height_px"])
                data.type = "PERSP"
                data.lens = focal * data.sensor_width / width
                data.shift_x = (width / 2 - pu) / width
                data.shift_y = (pv - height / 2) / width
                place(eye, rows)
                shoot(row["source_id"], width, height)

        data.type, data.shift_x, data.shift_y = "ORTHO", 0.0, 0.0
        down = (0.0, 0.0, -1.0)
        for name, right, forward, span in (("ortho_front", (0, 1, 0), (-1, 0, 0), 260),
                                           ("ortho_side", (-1, 0, 0), (0, -1, 0), 580),
                                           ("ortho_rear", (0, -1, 0), (1, 0, 0), 260)):
            eye = [-1000.0 * f for f in forward]
            eye[2] = 80.0
            data.ortho_scale = span * 0.01
            place(eye, (right, down, forward))
            shoot(name, int(span * ORTHO_PX_PER_CM), int(180 * ORTHO_PX_PER_CM))
        result["ok"] = True
    except Exception:
        result["errors"].append(traceback.format_exc())
    with open(summary, "w", encoding="utf-8") as handle:
        json.dump(result, handle, indent=2)
    if not result["ok"]:
        sys.exit(1)


if __name__ == "__main__":
    main()
