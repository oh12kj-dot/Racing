"""Shared fresh-map and incremental settings, measured against the combined build."""
SUN_ROTATION = (0.0, -33.0, 111.0)
SUN_LIGHT = {"temperature": 5500.0, "intensity": 13.9,
             "cast_cloud_shadows": True, "cloud_shadow_strength": 0.75}
CLOUD_LAYER = {"layer_bottom_altitude": 3.2, "layer_height": 4.5,
               "view_sample_count_scale": 0.7, "reflection_view_sample_count_scale_value": 0.3}

def tune_sun(unreal, sun):
    sun.set_actor_rotation(unreal.Rotator(roll=SUN_ROTATION[0],pitch=SUN_ROTATION[1],yaw=SUN_ROTATION[2]), False)
    light = sun.get_component_by_class(unreal.DirectionalLightComponent)
    for key, value in SUN_LIGHT.items():
        light.set_editor_property(key, value)

def tune_cloud(unreal, layer):
    cloud = layer.get_component_by_class(unreal.VolumetricCloudComponent)
    for key, value in CLOUD_LAYER.items():
        cloud.set_editor_property(key, value)
