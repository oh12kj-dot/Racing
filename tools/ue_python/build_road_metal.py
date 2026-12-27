"""Author the bright metal of the road cars: chrome plating, polished and machined aluminium.

A real metal (metallic 1), so it shows the surroundings instead of a flat grey. Roughness and Tint are set per part."""
import sys; sys.path.insert(0, __file__.replace("\\", "/").rsplit("/", 2)[0] + "/worktree"); import content_lock; content_lock.require()  # docs/worktrees.md
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
import unreal as u
from build_gt3_daylight import angular
from build_road_surfaces import make, node, link, output, scalar, color, save, props

def metal():
    m, path = make("M_RoadBrightMetal")
    m.set_editor_property("two_sided", True)
    tint = color(m, "Tint", (.80, .81, .83), -380)
    rough = scalar(m, "Roughness", .10, 140)
    # Fingerprints, heat and dust: broad patches that are a little less sharp. Fixed to the car, not to the world.
    world = node(m, u.MaterialExpressionWorldPosition, -1180, 330)
    typ = u.MaterialPositionTransformSource
    local = node(m, u.MaterialExpressionTransformPosition, -980, 330, transform_source_type=typ.TRANSFORMPOSSOURCE_WORLD,
                 transform_type=typ.TRANSFORMPOSSOURCE_LOCAL)
    link(world, local, "")
    patch = node(m, u.MaterialExpressionCustom, -500, 230)
    pins = []
    for key in ("P", "R"):
        item = u.CustomInput(); item.set_editor_property("input_name", key); pins.append(item)
    patch.set_editor_property("inputs", pins)
    patch.set_editor_property("output_type", u.CustomMaterialOutputType.CMOT_FLOAT1)
    patch.set_editor_property("code", """
float3 q = P*.31;
float a = sin(q.x*1.7+sin(q.y*1.3+q.z))*sin(q.y*1.9+sin(q.z*1.1+q.x))*sin(q.z*1.6+sin(q.x*.9+q.y));
return clamp(R*(1.+.38*a), .03, .9);
""")
    link(local, patch, "P"); link(rough, patch, "R")
    # Cameras that render without reflections still see a sky and a ground in it.
    light = angular(u, m, "return field * Pigment * Share;", {"Pigment": tint, "Share": scalar(m, "SkyShare", .10, -610)})
    output(tint, props.MP_BASE_COLOR, "RGB")
    output(node(m, u.MaterialExpressionConstant, -420, 20, r=1.), props.MP_METALLIC)
    output(patch, props.MP_ROUGHNESS)
    output(light, props.MP_EMISSIVE_COLOR)
    save(m, path)

if __name__ == "__main__":
    metal()
