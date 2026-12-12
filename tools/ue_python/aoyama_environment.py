"""Shared fresh-map and incremental settings for Aoyama's sunny race day."""
SUN_ROTATION = (0.0, -33.0, 111.0)
SUN_LIGHT = {"temperature": 5500.0, "intensity": 13.9,
             "cast_cloud_shadows": True, "cloud_shadow_strength": 0.30}
CLOUD_LAYER = {"layer_bottom_altitude": 2.6, "layer_height": 2.5,
               "view_sample_count_scale": 0.7, "reflection_view_sample_count_scale_value": 0.3}
ATMOSPHERE = {"mie_scattering_scale": 0.00125, "mie_absorption_scale": 0.00017}
CLOUD_STYLE = {"Cloud_GlobalCoverage": -0.37, "Cloud_GlobalDensity": 0.0065}

def tune_sun(unreal, sun):
    sun.set_actor_rotation(unreal.Rotator(roll=SUN_ROTATION[0],pitch=SUN_ROTATION[1],yaw=SUN_ROTATION[2]), False)
    light = sun.get_component_by_class(unreal.DirectionalLightComponent)
    for key, value in SUN_LIGHT.items():
        light.set_editor_property(key, value)

def tune_atmosphere(unreal, actor):
    sky = actor.get_component_by_class(unreal.SkyAtmosphereComponent)
    for key, value in ATMOSPHERE.items():
        sky.set_editor_property(key, value)
    # Adjust the sky background, not the sun, exposure or vehicle colors.
    sky.set_editor_property("sky_luminance_factor", unreal.LinearColor(.25,.48,1.03,1.0))

def tune_cloud(unreal, layer):
    cloud = layer.get_component_by_class(unreal.VolumetricCloudComponent)
    folder, name = "/Game/Spike/Materials/Aoyama", "MI_AoyamaFairCloud"
    path = f"{folder}/{name}"
    lib, ed = unreal.EditorAssetLibrary, unreal.MaterialEditingLibrary
    base = lib.load_asset("/Engine/EngineSky/VolumetricClouds/m_SimpleVolumetricCloud_Inst")
    assert base, "UE volumetric cloud material not found"
    mat = lib.load_asset(path) if lib.does_asset_exist(path) else (
        unreal.AssetToolsHelpers.get_asset_tools().create_asset(
            name, folder, unreal.MaterialInstanceConstant, unreal.MaterialInstanceConstantFactoryNew()))
    assert mat
    ed.set_material_instance_parent(mat, base)
    names = set(map(str, ed.get_scalar_parameter_names(base)))
    for key, value in CLOUD_STYLE.items():
        assert key in names, (key, names)
        ed.set_material_instance_scalar_parameter_value(mat, key, value)
    ed.update_material_instance(mat)
    for key, value in CLOUD_STYLE.items():
        actual = ed.get_material_instance_scalar_parameter_value(mat, key)
        assert abs(actual-value)<1e-5, (key, actual, value)
    assert lib.save_loaded_asset(mat, False)
    cloud.set_editor_property("material", mat)
    for key, value in CLOUD_LAYER.items():
        cloud.set_editor_property(key, value)