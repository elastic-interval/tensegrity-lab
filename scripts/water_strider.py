"""
Water Strider: Kay Ten standing on four floats on a canal at night, lit
from under the water, with the camera flying once around it.

Export Kay Ten first (writes water-strider/KayTen.json):

    cargo test --release --lib export_kay_ten_for_blender -- --ignored --nocapture

Then, from the project folder, build the scene and render:

    Blender -b --python scripts/water_strider.py -- --still     # water-strider/still.png
    Blender -b --python scripts/water_strider.py -- --movie     # water-strider/frames/0001.png …
    Blender -b --python scripts/water_strider.py -- --preview --still   # small and quick

Either way it saves water-strider/WaterStrider.blend to open and adjust.
Run in Blender's Scripting tab, it only builds the scene. The sky renders
transparent, for blending onto a photograph; the water and its reflections
render.
"""

import bpy
import math
import os
import sys

PROJECT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
FOLDER = os.path.join(PROJECT, "water-strider")
JSON = os.path.join(FOLDER, "KayTen.json")

FPS = 30
ORBIT_SECONDS = 16
FLOAT_RADIUS = 0.35
FLOAT_HEIGHT = 0.30
LIGHT_DEPTH = 0.15
UPLIGHT = 3000
CAMERA_DISTANCE = 14.0
CAMERA_HEIGHT = 1.8
BOB = 0.012
BOB_SECONDS = 4.5


def arguments():
    return sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []


def empty_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = FPS
    scene.frame_start = 1
    scene.frame_end = FPS * ORBIT_SECONDS
    return scene


def import_kay_ten():
    sys.path.insert(0, os.path.join(PROJECT, "scripts"))
    import tensegrity_fast_import
    tensegrity_fast_import.register()
    bpy.ops.tensegrity.fast_import_json(filepath=JSON, construction_mode=False)
    collection = bpy.data.collections["Tensegrity_KayTen"]
    members = [o for o in collection.all_objects]
    return members


def material(name, color, metallic=0.0, roughness=0.5, **inputs):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    p = m.node_tree.nodes["Principled BSDF"]
    p.inputs["Base Color"].default_value = (*color, 1.0)
    p.inputs["Metallic"].default_value = metallic
    p.inputs["Roughness"].default_value = roughness
    for key, value in inputs.items():
        p.inputs[key].default_value = value
    return m


def stand_up(members):
    """The export is Y-up: turned Z-up under `upright`, which hangs from
    `strider`, the empty that bobs on the water."""
    strider = bpy.data.objects.new("Strider", None)
    upright = bpy.data.objects.new("Upright", None)
    for o in (strider, upright):
        bpy.context.scene.collection.objects.link(o)
    upright.parent = strider
    upright.rotation_euler = (math.radians(90), 0, 0)
    for o in members:
        if o.parent is None:
            o.parent = upright
    bpy.context.view_layer.update()
    return strider


def dyneema(members):
    rope = material("Dyneema", (0.86, 0.84, 0.78), roughness=0.85)
    for o in members:
        if o.name.startswith("Pull_"):
            o.material_slots[0].link = 'OBJECT'
            o.material_slots[0].material = rope


def feet(members):
    joints = [o for o in members if o.name.startswith("Joint_")]
    joints.sort(key=lambda o: o.matrix_world.translation.z)
    return [o.matrix_world.translation.copy() for o in joints[:4]]


def floats(strider, under):
    hull = material("Float", (0.06, 0.065, 0.07), roughness=0.35, **{"Coat Weight": 0.4})
    made = []
    for i, foot in enumerate(under):
        bpy.ops.mesh.primitive_cylinder_add(
            vertices=64, radius=FLOAT_RADIUS, depth=FLOAT_HEIGHT,
            location=(foot.x, foot.y, foot.z - FLOAT_HEIGHT / 2))
        f = bpy.context.object
        f.name = f"Float {i + 1}"
        bevel = f.modifiers.new("Rounded", 'BEVEL')
        bevel.width = 0.06
        bevel.segments = 6
        f.data.materials.append(hull)
        bpy.ops.object.shade_smooth()
        f.parent = strider
        f.matrix_parent_inverse = strider.matrix_world.inverted()
        made.append(f)
    return made


def bob(strider):
    """A slow heave and a little roll, as a float rides a still canal."""
    for index, expression in (
        (2, f"{BOB}*sin(frame*{2 * math.pi / (BOB_SECONDS * FPS):.5f})"),
    ):
        d = strider.driver_add("location", index).driver
        d.expression = expression
    for index, (amount, seconds) in enumerate(((0.004, 6.1), (0.003, 7.3))):
        d = strider.driver_add("rotation_euler", index).driver
        d.expression = f"{amount}*sin(frame*{2 * math.pi / (seconds * FPS):.5f})"


def water(level, frames):
    bpy.ops.mesh.primitive_plane_add(size=1, location=(0, 0, level))
    surface = bpy.context.object
    surface.name = "Canal surface"
    ocean = surface.modifiers.new("Ripples", 'OCEAN')
    ocean.geometry_mode = 'GENERATE'
    ocean.spatial_size = 40
    ocean.repeat_x = 3
    ocean.repeat_y = 3
    ocean.resolution = 14
    ocean.wind_velocity = 1.5
    ocean.wave_scale = 0.08
    ocean.choppiness = 0.2
    ocean.time = 0.0
    ocean.keyframe_insert("time", frame=1)
    ocean.time = frames / FPS
    ocean.keyframe_insert("time", frame=frames + 1)
    for curve in surface.animation_data.action.fcurves:
        for key in curve.keyframe_points:
            key.interpolation = 'LINEAR'
    bpy.ops.object.shade_smooth()
    surface.location = (-60, -60, level)
    surface.visible_shadow = False
    surface.data.materials.append(material(
        "Canal water", (0.02, 0.03, 0.03), roughness=0.03,
        **{"Transmission Weight": 1.0, "IOR": 1.333}))

    bpy.ops.mesh.primitive_cube_add(size=1, location=(0, 0, level - 1.35))
    murk = bpy.context.object
    murk.name = "Murk"
    murk.scale = (120, 120, 2.5)
    m = bpy.data.materials.new("Canal murk")
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    nodes.remove(nodes["Principled BSDF"])
    volume = nodes.new("ShaderNodeVolumePrincipled")
    volume.inputs["Color"].default_value = (0.35, 0.55, 0.45, 1)
    volume.inputs["Density"].default_value = 0.2
    volume.inputs["Anisotropy"].default_value = 0.45
    volume.inputs["Absorption Color"].default_value = (0.25, 0.4, 0.3, 1)
    links.new(volume.outputs["Volume"], nodes["Material Output"].inputs["Volume"])
    murk.data.materials.append(m)

    bpy.ops.mesh.primitive_plane_add(size=240, location=(0, 0, level - 2.6))
    bed = bpy.context.object
    bed.name = "Canal bed"
    bed.data.materials.append(material("Silt", (0.03, 0.035, 0.025), roughness=1.0))


UPLIGHTS = (
    ((1.0, 0.15, 0.1), "Red", 1.0),
    ((0.1, 1.0, 0.15), "Green", 0.85),
    ((0.15, 0.2, 1.0), "Blue", 1.0),
    ((1.0, 0.55, 0.1), "Amber", 0.9),
)


def underwater_lights(level, under, top):
    """Open Claw's festival uplights, one coloured spot at each float, here
    just under the water on the float's inner side, aimed up into the
    middle of the piece, its lens glowing through the water."""
    centre = sum(under, start=under[0] * 0) / len(under)
    target = centre.copy()
    target.z = level + (top - level) * 0.6
    for foot, (color, name, intensity) in zip(under, UPLIGHTS):
        inward = (centre - foot)
        inward.z = 0
        at = foot + inward.normalized() * (FLOAT_RADIUS + 0.25)
        at.z = level - LIGHT_DEPTH
        turn = (target - at).to_track_quat('-Z', 'Y').to_euler()
        bpy.ops.mesh.primitive_circle_add(radius=0.06, vertices=16, fill_type='NGON', location=at)
        lens = bpy.context.object
        lens.name = f"Lens {name}"
        lens.rotation_euler = turn
        glow = bpy.data.materials.new(f"Lens {name}")
        glow.use_nodes = True
        nodes = glow.node_tree.nodes
        nodes.remove(nodes["Principled BSDF"])
        emission = nodes.new("ShaderNodeEmission")
        emission.inputs["Color"].default_value = (*color, 1)
        emission.inputs["Strength"].default_value = 50.0
        glow.node_tree.links.new(emission.outputs["Emission"], nodes["Material Output"].inputs["Surface"])
        lens.data.materials.append(glow)
        spot = bpy.data.lights.new(f"Uplight {name}", 'SPOT')
        spot.energy = UPLIGHT * intensity
        spot.color = color
        spot.spot_size = math.radians(90)
        spot.spot_blend = 0.85
        spot.shadow_soft_size = 0.5
        light = bpy.data.objects.new(f"Uplight {name}", spot)
        light.location = at + (target - at).normalized() * 0.01
        light.rotation_euler = turn
        bpy.context.scene.collection.objects.link(light)


def night(scene):
    """Open Claw's night: the moonless sky faint behind and in the water,
    and a soft moonlight from above."""
    world = bpy.data.worlds.new("Night")
    world.use_nodes = True
    nodes, links = world.node_tree.nodes, world.node_tree.links
    background = nodes["Background"]
    background.inputs["Strength"].default_value = 0.1
    sky = os.path.join(PROJECT, "scripts", "moonless_golf_4k.exr")
    if os.path.exists(sky):
        texture = nodes.new("ShaderNodeTexEnvironment")
        texture.image = bpy.data.images.load(sky)
        links.new(texture.outputs["Color"], background.inputs["Color"])
    scene.world = world
    moon = bpy.data.lights.new("Moonlight", 'SUN')
    moon.energy = 2.0
    moon.color = (0.7, 0.75, 1.0)
    moon.angle = math.radians(10)
    light = bpy.data.objects.new("Moonlight", moon)
    light.location = (0, 0, 20)
    light.rotation_euler = (math.radians(30), math.radians(10), 0)
    scene.collection.objects.link(light)


def camera(scene, centre, height, frames):
    look = bpy.data.objects.new("Look", None)
    look.location = (centre.x, centre.y, centre.z + height * 0.3)
    scene.collection.objects.link(look)
    pivot = bpy.data.objects.new("Orbit", None)
    pivot.location = (centre.x, centre.y, centre.z)
    scene.collection.objects.link(pivot)
    data = bpy.data.cameras.new("Camera")
    data.lens = 32
    data.dof.use_dof = True
    data.dof.focus_object = look
    data.dof.aperture_fstop = 5.6
    cam = bpy.data.objects.new("Camera", data)
    scene.collection.objects.link(cam)
    cam.parent = pivot
    cam.location = (0, -CAMERA_DISTANCE, CAMERA_HEIGHT)
    track = cam.constraints.new('TRACK_TO')
    track.target = look
    scene.camera = cam
    pivot.rotation_euler = (0, 0, math.radians(-25))
    pivot.keyframe_insert("rotation_euler", index=2, frame=1)
    pivot.rotation_euler = (0, 0, math.radians(-25 + 360))
    pivot.keyframe_insert("rotation_euler", index=2, frame=frames + 1)
    for curve in pivot.animation_data.action.fcurves:
        for key in curve.keyframe_points:
            key.interpolation = 'LINEAR'
    return look


def render_settings(scene, preview):
    scene.render.engine = 'CYCLES'
    try:
        prefs = bpy.context.preferences.addons["cycles"].preferences
        prefs.compute_device_type = 'METAL'
        prefs.get_devices()
        for device in prefs.devices:
            device.use = True
        scene.cycles.device = 'GPU'
    except Exception as e:
        print("Rendering on the CPU:", e)
    scene.cycles.samples = 48 if preview else 256
    scene.cycles.use_denoising = True
    scene.cycles.volume_step_rate = 2.0 if preview else 1.0
    scene.cycles.max_bounces = 12
    scene.cycles.transmission_bounces = 12
    scene.cycles.caustics_refractive = True
    scene.render.film_transparent = not preview
    scene.render.resolution_x = 1920
    scene.render.resolution_y = 1080
    scene.render.resolution_percentage = 40 if preview else 100
    scene.render.image_settings.file_format = 'PNG'
    scene.render.image_settings.color_mode = 'RGBA'
    scene.view_settings.view_transform = 'AgX'
    scene.view_settings.look = 'AgX - Medium High Contrast'


def main():
    said = arguments()
    preview = "--preview" in said
    scene = empty_scene()
    frames = scene.frame_end
    members = import_kay_ten()
    strider = stand_up(members)
    dyneema(members)
    under = feet(members)
    top = max(o.matrix_world.translation.z for o in members if o.name.startswith("Joint_"))
    floats(strider, under)
    level = sum(f.z for f in under) / len(under) - FLOAT_HEIGHT / 2
    bob(strider)
    water(level, frames)
    underwater_lights(level, under, top)
    centre = sum(under, start=under[0] * 0) / len(under)
    centre.z = level
    camera(scene, centre, top - level, frames)
    night(scene)
    render_settings(scene, preview)
    os.makedirs(FOLDER, exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(FOLDER, "WaterStrider.blend"))
    if "--still" in said:
        scene.frame_set(1)
        scene.render.filepath = os.path.join(FOLDER, "still-preview.png" if preview else "still.png")
        bpy.ops.render.render(write_still=True)
    if "--movie" in said:
        scene.render.filepath = os.path.join(FOLDER, "frames", "")
        bpy.ops.render.render(animation=True)


main()
