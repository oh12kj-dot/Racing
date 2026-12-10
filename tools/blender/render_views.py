"""tools/blender/render_views.py

Runs INSIDE Blender (headless). Imports a generated GLB and renders seven review views with the
Workbench engine (studio lighting, cavity, shadows, outline).

Usage (through blender-launcher.exe):
    blender --background --factory-startup --python render_views.py -- <glb> <out_dir> <prefix>
Output: <out_dir>/<prefix>_<view>.png for each view.
"""
import math
import sys

import bpy
import mathutils

VIEWS = {
    # name: (camera location, look-at target, focal length mm)
    "front34": ((5.2, -5.0, 1.6), (0.0, 0.0, 0.55), 50),
    "rear34": ((-5.2, -5.0, 1.7), (0.0, 0.0, 0.55), 50),
    "side": ((0.0, -7.5, 0.9), (0.0, 0.0, 0.6), 50),
    "front": ((8.0, 0.0, 0.9), (0.0, 0.0, 0.55), 50),
    "top": ((0.0, -0.01, 9.0), (0.0, 0.0, 0.0), 50),
    "close": ((3.0, -2.6, 0.9), (1.7, 0.0, 0.55), 50),
    "lampF": ((3.9, -2.2, 0.95), (2.3, -0.55, 0.62), 85),
    "lampR": ((-3.9, -2.2, 1.05), (-2.3, -0.55, 0.8), 85),
    "lampH": ((4.0, -2.3, 1.55), (2.2, -0.8, 0.7), 85),
    "lampT": ((-4.4, -1.6, 1.0), (-2.35, -0.6, 0.78), 85),
    "sideR": ((-0.2, -3.0, 0.7), (-0.7, -0.9, 0.35), 70),
    "sideL": ((-2.6, 3.2, 0.75), (-1.0, 0.9, 0.4), 70),
    "broadcast": ((-25.0, -9.0, 1.8), (0.0, 0.0, 0.6), 135),
}
CUTAWAY_VIEWS = {
    "cab_top": ((0.4, -1.6, 2.6), (0.2, 0.0, 0.7), 50),
    "cab_side": ((0.2, -3.2, 0.95), (0.2, 0.0, 0.8), 50),
    "cab_rear": ((-2.8, -1.0, 1.5), (0.4, 0.0, 0.8), 40),
}


def main():
    argv = sys.argv[sys.argv.index("--") + 1:]
    glb, out_dir, prefix = argv[0], argv[1], argv[2]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=glb)
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_WORKBENCH"
    shading = scene.display.shading
    shading.light = "STUDIO"
    shading.color_type = "MATERIAL"
    shading.show_cavity = True
    shading.cavity_type = "BOTH"
    shading.show_shadows = True
    shading.show_object_outline = True
    scene.render.resolution_x = 1280
    scene.render.resolution_y = 720
    scene.world = bpy.data.worlds.new("w")
    scene.world.color = (0.82, 0.86, 0.9)

    cam_data = bpy.data.cameras.new("cam")
    cam = bpy.data.objects.new("cam", cam_data)
    scene.collection.objects.link(cam)
    scene.camera = cam
    sun_data = bpy.data.lights.new("sun", "SUN")
    sun_data.energy = 3.0
    sun = bpy.data.objects.new("sun", sun_data)
    sun.location = (2, 3, 4)
    scene.collection.objects.link(sun)

    views = VIEWS
    if len(argv) > 3 and argv[3] == "cutaway":
        for obj in bpy.data.objects:
            if obj.name.split(".")[0] in ("glass", "body", "mirror_caps", "mirror_stems"):
                obj.hide_render = True
        views = CUTAWAY_VIEWS
    for name, (loc, target, focal) in views.items():
        cam.location = loc
        cam_data.lens = focal
        direction = mathutils.Vector(target) - mathutils.Vector(loc)
        cam.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = f"{out_dir}/{prefix}_{name}.png"
        bpy.ops.render.render(write_still=True)


main()
