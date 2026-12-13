"""Author the shared race-light finishes. Called before both map imports.

Nothing here edits the cockpit display or the tail MID's brake input. The
same GLB slot is also used on the dashboard, so assign only by mesh name.
"""
FOLDER = "/Game/Spike/CarEffects"

# Linear colours. The projector can be driven for night scenes; the other surfaces are lit by the
# world, with a bounded bounce term inside the deep undercut of the hood.
# base, metallic, roughness, specular, minimum emission, optional tint opacity
FINISHES = {
    "Emitter": ((.50,.58,.66), .05,.18,.39, (3.50,3.98,4.55), None),
    "Amber": ((.57,.38,.025), .06,.21,.36, (4.12,2.49,.087), None),
    "Reflector": ((.55,.60,.67), .89,.17,.55, (.039,.044,.051), None),
    "Cassette": ((.021,.025,.033), .28,.29,.39, (.002,.003,.005), None),
    "Seal": ((.011,.014,.017), .0,.38,.31, None, None),
    "Ruby": ((.071,.003,.006), .35,.22,.38, (.014,.0004,.0007), None),
    "Smoke": ((.012,.010,.013), .11,.25,.34, (.001,.001,.001), None),
    "Polycarbonate": ((.24,.31,.40), .0,.087,.51, None, (.075,.39)),
    "Garnet": ((.18,.005,.009), .0,.108,.49, None, (.145,.33)),
}


def build_optical_finishes(u):
    lib = u.EditorAssetLibrary
    mel = u.MaterialEditingLibrary
    prop = u.MaterialProperty
    tools = u.AssetToolsHelpers.get_asset_tools()
    result = {}
    for label, (tint, metal, rough, spec, energy, opacity) in FINISHES.items():
        name = "M_GT3Optic" + label
        path = FOLDER + "/" + name
        if lib.does_asset_exist(path):
            mat = lib.load_asset(path)
            mel.delete_all_material_expressions(mat)
        else:
            mat = tools.create_asset(name, FOLDER, u.Material, u.MaterialFactoryNew())
        mat.set_editor_property("two_sided", True)
        mat.set_editor_property("shading_model", u.MaterialShadingModel.MSM_DEFAULT_LIT)

        def expr(kind, x, y):
            return mel.create_material_expression(mat, kind, x, y)

        def color(key, value, port, y):
            node = expr(u.MaterialExpressionVectorParameter, -480, y)
            node.set_editor_property("parameter_name", key)
            node.set_editor_property("default_value", u.LinearColor(*value, 1.))
            assert mel.connect_material_property(node, "RGB", port)

        def number(value, y):
            node = expr(u.MaterialExpressionConstant, -520, y)
            node.set_editor_property("r", value)
            return node

        color("OpticTint", tint, prop.MP_BASE_COLOR, -360)
        for v, port, y in ((metal, prop.MP_METALLIC, -190), (rough, prop.MP_ROUGHNESS, -95),
                           (spec, prop.MP_SPECULAR, 0)):
            assert mel.connect_material_property(number(v, y), "", port)
        if energy and label in ("Emitter", "Amber"):
            # Both shipped race environments are daylight (clear/light rain).
            # The emitter stays modelled and reflective, but does not glow.
            # Keep a gain input ready for a future night-lighting condition.
            output = expr(u.MaterialExpressionVectorParameter, -520, 120)
            output.set_editor_property("parameter_name", "OpticRadiance")
            output.set_editor_property("default_value", u.LinearColor(*energy, 1.))
            power = expr(u.MaterialExpressionScalarParameter, -520, 220)
            power.set_editor_property("parameter_name", "HeadlampPower")
            power.set_editor_property("default_value", 0.0)
            radiance = expr(u.MaterialExpressionMultiply, -225, 120)
            assert mel.connect_material_expressions(output, "RGB", radiance, "A")
            assert mel.connect_material_expressions(power, "", radiance, "B")
            assert mel.connect_material_property(radiance, "", prop.MP_EMISSIVE_COLOR)
        elif energy:
            color("OpticRadiance", energy, prop.MP_EMISSIVE_COLOR, 120)
        if opacity:
            # Optical cover picks up the sky and road before the internal
            # projector does. This is not lamp emission, which is commanded
            # independently and remains zero for the two daylight presets.
            from build_gt3_daylight import angular
            tint_rgb = "float3(.95,.99,1.)" if label == "Polycarbonate" else "float3(.91,.61,.58)"
            coat = angular(u,mat,f"""
float3 tint = {tint_rgb};
return field * tint * (.188+.38*edge);
""")
            assert mel.connect_material_property(coat,"",prop.MP_EMISSIVE_COLOR)
            # One curled surface per cover. Preserve transmission head on;
            # use forward specular only on this small exterior envelope.
            mat.set_editor_property("blend_mode", u.BlendMode.BLEND_TRANSLUCENT)
            mat.set_editor_property("translucency_lighting_mode",
                                    u.TranslucencyLightingMode.TLM_SURFACE_PER_PIXEL_LIGHTING)
            rim = expr(u.MaterialExpressionFresnel, -550, 115)
            rim.set_editor_property("exponent", 4.2)
            gain = expr(u.MaterialExpressionMultiply, -285, 210)
            add = expr(u.MaterialExpressionAdd, -110, 210)
            assert mel.connect_material_expressions(rim, "", gain, "A")
            assert mel.connect_material_expressions(number(opacity[1], 280), "", gain, "B")
            assert mel.connect_material_expressions(gain, "", add, "A")
            assert mel.connect_material_expressions(number(opacity[0], 400), "", add, "B")
            assert mel.connect_material_property(add, "", prop.MP_OPACITY)
        mel.recompile_material(mat)
        assert lib.save_loaded_asset(mat, only_if_is_dirty=False), path
        result[label] = mat
    return result


def finish_for(family, part):
    return {
        "headlamp_elements": "Amber" if family == "ridge" else "Emitter",
        "headlamp_covers": "Polycarbonate",
        "headlamp_housings": "Cassette",
        "headlamp_housings_bezels": "Seal",
        "headlamp_reflectors": "Reflector",
        "rear_lamp_housings": "Ruby" if family in ("crest", "ridge") else "Smoke",
        "rear_lamp_housings_bezels": "Seal",
        "rear_lamp_covers": "Garnet",
    }.get(part)

