"""
Open Claw at night on a paved square, lit only by one downward-facing LED
that orbits slowly on a short arm turning just above its topmost point, so the
sculpture's shadow and its penumbra, the soft half-shadow between light
and dark, sweep and turn across the ground around it. For the Amsterdam
Light Festival proposal, "Penumbra".

Export Open Claw first (writes blender/open-claw/OpenClaw.json):

    cargo test --release --lib export_open_claw_for_blender -- --ignored --nocapture

Then, from the project folder, build the scene and render:

    Blender -b --python scripts/blender/open_claw.py -- --still            # blender/open-claw/still.png
    Blender -b --python scripts/blender/open_claw.py -- --high --still     # blender/open-claw/still-high.png
    Blender -b --python scripts/blender/open_claw.py -- --far --still      # blender/open-claw/still-far.png
    Blender -b --python scripts/blender/open_claw.py -- --movie            # blender/open-claw/OpenClaw-penumbra.mp4
    Blender -b --python scripts/blender/open_claw.py -- --half --movie     # blender/open-claw/OpenClaw-penumbra-half.mp4
    Blender -b --python scripts/blender/open_claw.py -- --slides           # blender/open-claw/OpenClaw-slides.mp4
    Blender -b --python scripts/blender/open_claw.py -- --preview --still --movie   # small and quick
    Blender -b --python scripts/blender/open_claw.py -- --flyover          # renders/alf-2027/open-claw-flyover-preview.mp4
    Blender -b --python scripts/blender/open_claw.py -- --flyover --final  # renders/alf-2027/open-claw-flyover.mp4
    Blender -b --python scripts/blender/open_claw.py -- --cover            # renders/alf-2027/open-claw-cover-*-preview.png
    Blender -b --python scripts/blender/open_claw.py -- --cover --final    # renders/alf-2027/open-claw-cover-*.png

The movie is one orbit of the light, looping, seen by a visitor standing
among the others a few metres from the piece, eyes 1.65 m up (--far: from
further back at eye height, the whole piece in view; --high: from higher
up, the whole shadow seen; --half: standing still half the piece's height
up, framed to hold the shadow web all the way round); its frames go to
blender/open-claw/frames/ and ffmpeg makes the mp4 of them. --preview renders
small, with few samples, and only every PREVIEW_STEP-th frame. Either way
it saves blender/open-claw/OpenClaw.blend to open and adjust.

--cover makes the ALF 2027 cover, landscape 1920×1080 and portrait
1080×1350, from COVER_HEIGHT up, framed to take in the whole piece and the
web of shadows the light casts on the ground; small and quick unless --final.

--flyover is a slow flight FLYOVER_SECONDS long while the light turns: from
high over the square, as the high view, round FLYOVER_TURN degrees and down
to eye height, as the far view; small and quick unless --final.
"""

import bpy
import bmesh
import math
import os
import random
import subprocess
import sys
from mathutils import Vector

PROJECT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
SCRIPTS = os.path.join(PROJECT, "scripts", "blender")
FOLDER = os.path.join(PROJECT, "blender", "open-claw")
ALF = os.path.join(PROJECT, "renders", "alf-2027")
JSON = os.path.join(FOLDER, "OpenClaw.json")
PAVING = os.path.join(SCRIPTS, "assets", "0002-concrete-paving-outdoor-hexagonal-texture-seamless.jpg")
NIGHT_SKY = os.path.join(SCRIPTS, "assets", "moonless_golf_4k.exr")

FPS = 24
ORBIT_SECONDS = 15
PREVIEW_STEP = 6
SLIDES = 4
SLIDE_SECONDS = 3.0
FADE_SECONDS = 1.5

# The arm turns on a pivot RISE above the topmost point, the top of the
# uppermost strut (its mount still to be designed: here a short post): the
# LED at one end, facing down, its battery weighing down the other.
RISE = 0.25
ARM = 0.9
BATTERY_ARM = 0.45
LED_RADIUS = 0.12
LED_POWER = 7500
LED_CONE = 150
LED_COLOUR = (1.0, 0.93, 0.85)

GROUND = 120.0

# Each foot stands on a triangular Eurotruss tower on a concrete ballast
# block, its top TOWER above the ground (OpenClaw/diagram.jpeg).
TOWER = 2.6
TRUSS_SIDE = 0.29
CHORD_RADIUS = 0.024
BRACE_RADIUS = 0.009
TRUSS_BAY = 0.5
BALLAST = (1.2, 1.2, 0.3)
TOP_PLATE = 0.5

# Each strut as made (src/connector/strut.rs): a 40×3 mm outer tube 1471 mm
# long in the middle, a 33 mm inner tube telescoping out of each end.
OUTER_TUBE = (0.020, 1.471)
INNER_TUBE = 0.0165
PAVING_TILE = 2.5
SKY = 0.015
EYE = 1.65
HIGH_HEIGHT = 13.0
COVER_HEIGHT = 7.0
COVER_FRAME = 40
WEB = 0.55
COVERS = (("landscape", 1920, 1080), ("portrait", 1080, 1350))
# Each view stands back along its bearing just far enough that the whole
# piece, ballast blocks to ABOVE_APEX over the topmost point, fills the
# frame within MARGIN.
ABOVE_APEX = 0.6
MARGIN = 0.04
SEED = 2026
FLYOVER_SECONDS = 30
FLYOVER_TURN = 120


def arguments():
    return sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []


def empty_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = FPS
    scene.frame_start = 1
    scene.frame_end = FPS * ORBIT_SECONDS
    return scene


def import_open_claw():
    sys.path.insert(0, SCRIPTS)
    import tensegrity_fast_import
    tensegrity_fast_import.register()
    bpy.ops.tensegrity.fast_import_json(filepath=JSON, construction_mode=False)
    collection = bpy.data.collections["Tensegrity_OpenClaw"]
    return [o for o in collection.all_objects]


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


def glowing(name, color, strength):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nodes = m.node_tree.nodes
    nodes.remove(nodes["Principled BSDF"])
    emission = nodes.new("ShaderNodeEmission")
    emission.inputs["Color"].default_value = (*color, 1)
    emission.inputs["Strength"].default_value = strength
    m.node_tree.links.new(emission.outputs["Emission"], nodes["Material Output"].inputs["Surface"])
    return m


def lift(members):
    """Raise the piece, already turned Z-up by the importer's root empty,
    onto its towers."""
    roots = set()
    for o in members:
        while o.parent:
            o = o.parent
        roots.add(o)
    for root in roots:
        root.location.z += TOWER
    bpy.context.view_layer.update()


def steel_cables(members):
    steel = material("Steel cable", (0.55, 0.56, 0.58), metallic=1.0, roughness=0.35)
    for o in members:
        if o.name.startswith("Pull_"):
            o.material_slots[0].link = 'OBJECT'
            o.material_slots[0].material = steel


def joint_at(name):
    return bpy.data.objects[name].matrix_world.translation.copy()


def uppermost_strut(members):
    """The ends of the strut reaching highest, its top end first."""
    best = None
    for o in members:
        if o.name.startswith("Push_") and o.parent and not o.parent.name.startswith("Push_"):
            _, alpha, omega = o.name.split(".")[0].split("_")
            ends = sorted((joint_at(f"Joint_{alpha}"), joint_at(f"Joint_{omega}")), key=lambda v: -v.z)
            if best is None or ends[0].z > best[0].z:
                best = ends
    return best


def telescoping_struts(members):
    """In place of the importer's generic strut, each as it is made, from
    joint to joint."""
    aluminium = material("Strut aluminium", (0.85, 0.85, 0.87), metallic=1.0, roughness=0.25)
    radius, length = OUTER_TUBE
    for o in members:
        if o.name.startswith("Push_") and not o.parent.name.startswith("Push_"):
            _, alpha, omega = o.name.split(".")[0].split("_")
            a, b = joint_at(f"Joint_{alpha}"), joint_at(f"Joint_{omega}")
            middle, along = (a + b) / 2, (b - a).normalized()
            tube(f"Inner {o.name}", a, b, INNER_TUBE, aluminium)
            tube(f"Outer {o.name}", middle - along * length / 2, middle + along * length / 2, radius, aluminium)
            for part in [o] + list(o.children):
                part.hide_render = True
                part.hide_viewport = True


def tube(name, a, b, radius, mat, vertices=16):
    axis = b - a
    bpy.ops.mesh.primitive_cylinder_add(vertices=vertices, radius=radius, depth=axis.length,
                                        location=(a + b) / 2)
    o = bpy.context.object
    o.name = name
    o.rotation_euler = axis.to_track_quat('Z', 'Y').to_euler()
    o.data.materials.append(mat)
    return o


def lantern(scene, top, frames):
    """A post on the top of the uppermost strut, and on it an arm turning
    once round the clip: the LED at one end facing down, its battery at
    the other."""
    dark = material("Lantern housing", (0.02, 0.02, 0.022), metallic=0.6, roughness=0.4)
    pivot_at = top + Vector((0, 0, RISE))
    tube("Post", top, pivot_at, 0.012, dark)
    bpy.ops.mesh.primitive_cylinder_add(vertices=24, radius=0.04, depth=0.06, location=pivot_at)
    hub = bpy.context.object
    hub.name = "Pivot"
    hub.data.materials.append(dark)

    pivot = bpy.data.objects.new("Orbit", None)
    pivot.location = pivot_at
    scene.collection.objects.link(pivot)
    parts = [tube("Arm", Vector((-BATTERY_ARM, 0, 0)), Vector((ARM, 0, 0)), 0.012, dark)]

    bpy.ops.mesh.primitive_cylinder_add(vertices=32, radius=LED_RADIUS + 0.02, depth=0.08,
                                        location=(ARM, 0, -0.04))
    housing = bpy.context.object
    housing.name = "LED housing"
    housing.data.materials.append(dark)
    parts.append(housing)
    bpy.ops.mesh.primitive_circle_add(vertices=32, radius=LED_RADIUS, fill_type='NGON',
                                      location=(ARM, 0, -0.081))
    lens = bpy.context.object
    lens.name = "LED lens"
    lens.rotation_euler = (math.pi, 0, 0)
    lens.data.materials.append(glowing("LED lens", LED_COLOUR, 60.0))
    parts.append(lens)

    bpy.ops.mesh.primitive_cube_add(size=1, location=(-BATTERY_ARM, 0, -0.09))
    battery = bpy.context.object
    battery.name = "Battery"
    battery.scale = (0.22, 0.16, 0.14)
    battery.data.materials.append(dark)
    parts.append(battery)

    spot = bpy.data.lights.new("LED", 'SPOT')
    spot.energy = LED_POWER
    spot.color = LED_COLOUR
    spot.spot_size = math.radians(LED_CONE)
    spot.spot_blend = 0.4
    spot.shadow_soft_size = LED_RADIUS
    led = bpy.data.objects.new("LED", spot)
    led.location = (ARM, 0, -0.085)
    scene.collection.objects.link(led)
    parts.append(led)

    for o in parts:
        o.parent = pivot
        if o.type == 'MESH':
            o.visible_shadow = False
    pivot.rotation_euler = (0, 0, 0)
    pivot.keyframe_insert("rotation_euler", index=2, frame=1)
    pivot.rotation_euler = (0, 0, math.radians(360))
    pivot.keyframe_insert("rotation_euler", index=2, frame=frames + 1)
    for curve in pivot.animation_data.action.fcurves:
        for key in curve.keyframe_points:
            key.interpolation = 'LINEAR'


def towers(feet, centre):
    """Under each foot a ballast block, a straight three-chord truss braced
    in a zigzag on each face, and a plate on top, one corner toward the
    middle."""
    aluminium = material("Truss aluminium", (0.8, 0.8, 0.82), metallic=1.0, roughness=0.3)
    concrete = material("Ballast concrete", (0.32, 0.32, 0.31), roughness=0.9)
    for n, foot in enumerate(feet):
        w, d, h = BALLAST
        bpy.ops.mesh.primitive_cube_add(size=1, location=(foot.x, foot.y, h / 2))
        block = bpy.context.object
        block.name = f"Ballast {n + 1}"
        block.scale = (w, d, h)
        block.data.materials.append(concrete)
        inward = math.atan2(centre.y - foot.y, centre.x - foot.x)
        block.rotation_euler = (0, 0, inward)
        reach = TRUSS_SIDE / math.sqrt(3)
        corners = [Vector((foot.x + reach * math.cos(inward + k * 2 * math.pi / 3),
                           foot.y + reach * math.sin(inward + k * 2 * math.pi / 3), 0)) for k in range(3)]
        low, high = h, TOWER - 0.01
        for k, c in enumerate(corners):
            tube(f"Tower {n + 1} chord {k + 1}", c + Vector((0, 0, low)), c + Vector((0, 0, high)),
                 CHORD_RADIUS, aluminium, vertices=12)
        bays = max(1, round((high - low) / TRUSS_BAY))
        levels = [low + (high - low) * i / bays for i in range(bays + 1)]
        for k in range(3):
            a, b = corners[k], corners[(k + 1) % 3]
            for i in range(bays):
                lo, hi = (a, b) if i % 2 == 0 else (b, a)
                tube(f"Tower {n + 1} brace", lo + Vector((0, 0, levels[i])), hi + Vector((0, 0, levels[i + 1])),
                     BRACE_RADIUS, aluminium, vertices=8)
            for z in (levels[0], levels[-1]):
                tube(f"Tower {n + 1} rail", a + Vector((0, 0, z)), b + Vector((0, 0, z)),
                     BRACE_RADIUS, aluminium, vertices=8)
        bpy.ops.mesh.primitive_cube_add(size=1, location=(foot.x, foot.y, TOWER - 0.005))
        plate = bpy.context.object
        plate.name = f"Tower {n + 1} plate"
        plate.scale = (TOP_PLATE, TOP_PLATE, 0.01)
        plate.rotation_euler = (0, 0, inward)
        plate.data.materials.append(aluminium)


def pavement():
    """Concrete paving, wide enough that the shadow sweeps nowhere past it."""
    bpy.ops.mesh.primitive_plane_add(size=GROUND, location=(0, 0, 0))
    ground = bpy.context.object
    ground.name = "Pavement"
    m = material("Paving", (0.3, 0.3, 0.3), roughness=0.8)
    nodes, links = m.node_tree.nodes, m.node_tree.links
    p = nodes["Principled BSDF"]
    coordinates = nodes.new("ShaderNodeTexCoord")
    mapping = nodes.new("ShaderNodeMapping")
    mapping.inputs["Scale"].default_value = (1 / PAVING_TILE, 1 / PAVING_TILE, 1)
    image = nodes.new("ShaderNodeTexImage")
    image.image = bpy.data.images.load(PAVING)
    darker = nodes.new("ShaderNodeHueSaturation")
    darker.inputs["Value"].default_value = 0.6
    bump = nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.25
    links.new(coordinates.outputs["Object"], mapping.inputs["Vector"])
    links.new(mapping.outputs["Vector"], image.inputs["Vector"])
    links.new(image.outputs["Color"], darker.inputs["Color"])
    links.new(darker.outputs["Color"], p.inputs["Base Color"])
    links.new(image.outputs["Color"], bump.inputs["Height"])
    links.new(bump.outputs["Normal"], p.inputs["Normal"])
    ground.data.materials.append(m)


def night(scene):
    """A moonless sky, so faint that the LED is all the light there is."""
    world = bpy.data.worlds.new("Night")
    world.use_nodes = True
    nodes, links = world.node_tree.nodes, world.node_tree.links
    background = nodes["Background"]
    background.inputs["Strength"].default_value = SKY
    sky = nodes.new("ShaderNodeTexEnvironment")
    sky.image = bpy.data.images.load(NIGHT_SKY)
    links.new(sky.outputs["Color"], background.inputs["Color"])
    scene.world = world


def person(name, rnd, materials):
    """A figure in a coat, simple as a silhouette, standing on its origin
    facing -y."""
    h = rnd.uniform(1.6, 1.9)
    coat_length = rnd.choice((0.45, 0.45, 0.33))
    bm = bmesh.new()

    def cone(r1, r2, z0, z1, x=0.0, slot=0, flat=1.0):
        made = bmesh.ops.create_cone(bm, cap_ends=True, segments=12, radius1=r1, radius2=r2, depth=z1 - z0)
        bmesh.ops.scale(bm, vec=(1, flat, 1), verts=made["verts"])
        bmesh.ops.translate(bm, vec=(x, 0, (z0 + z1) / 2), verts=made["verts"])
        for v in made["verts"]:
            for f in v.link_faces:
                f.material_index = slot

    for side in (-1, 1):
        cone(0.055, 0.075, 0.0, 0.47 * h, x=side * 0.09, slot=1)
    cone(0.2 if coat_length < 0.4 else 0.17, 0.2, coat_length * h, 0.78 * h, flat=0.7)
    cone(0.05, 0.05, 0.77 * h, 0.87 * h, slot=2)
    for side in (-1, 1):
        cone(0.05, 0.055, 0.44 * h, 0.77 * h, x=side * 0.24, flat=0.9)
    head = bmesh.ops.create_uvsphere(bm, u_segments=12, v_segments=8, radius=0.105)
    bmesh.ops.scale(bm, vec=(0.85, 0.95, 1.1), verts=head["verts"])
    bmesh.ops.translate(bm, vec=(0, 0, 0.94 * h), verts=head["verts"])
    for v in head["verts"]:
        for f in v.link_faces:
            f.material_index = 2
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    for f in mesh.polygons:
        f.use_smooth = True
    for key in ("coat", "trousers", "skin"):
        mesh.materials.append(rnd.choice(materials[key]))
    o = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(o)
    return o


def visitors(centre):
    """A few people in the half-shadow round the piece, looking up at it."""
    rnd = random.Random(SEED)
    materials = {
        "coat": [material(f"Coat {i + 1}", c, roughness=0.8) for i, c in enumerate((
            (0.02, 0.02, 0.025), (0.15, 0.02, 0.02), (0.18, 0.15, 0.1), (0.02, 0.05, 0.03)))],
        "trousers": [material(f"Trousers {i + 1}", c, roughness=0.85) for i, c in enumerate((
            (0.015, 0.02, 0.04), (0.01, 0.01, 0.01)))],
        "skin": [material(f"Skin {i + 1}", c, roughness=0.6) for i, c in enumerate((
            (0.6, 0.4, 0.3), (0.35, 0.2, 0.13), (0.13, 0.07, 0.04)))],
    }
    for i, (distance, bearing) in enumerate(((5.5, 200), (6.2, 235), (4.8, 320), (7.5, 120))):
        o = person(f"Visitor {i + 1}", rnd, materials)
        a = math.radians(bearing)
        o.location = (centre.x + distance * math.cos(a), centre.y + distance * math.sin(a), 0)
        facing = math.atan2(centre.y - o.location.y, centre.x - o.location.x)
        o.rotation_euler = (0, 0, facing + math.radians(90 + rnd.uniform(-25, 25)))


def camera(scene, name, centre, bearing, height, lens, extent):
    """Standing `height` up on the bearing (degrees, 0 is +x) from the
    centre, looking at it, as close as shows every point of `extent`."""
    from bpy_extras.object_utils import world_to_camera_view
    data = bpy.data.cameras.new(name)
    data.lens = lens
    cam = bpy.data.objects.new(name, data)
    scene.collection.objects.link(cam)
    a = math.radians(bearing)
    away = Vector((math.cos(a), math.sin(a), 0))
    low = min(p.z for p in extent)
    high = max(p.z for p in extent)

    def view(distance, look_z):
        cam.location = centre + away * distance + Vector((0, 0, height))
        look = Vector((centre.x, centre.y, look_z))
        cam.rotation_euler = (look - cam.location).to_track_quat('-Z', 'Y').to_euler()
        bpy.context.view_layer.update()
        return [world_to_camera_view(scene, cam, p) for p in extent]

    distance = 3.0
    while True:
        below, above = low, high
        for _ in range(30):
            look_z = (below + above) / 2
            seen = view(distance, look_z)
            if min(v.y for v in seen) + max(v.y for v in seen) > 1:
                below = look_z
            else:
                above = look_z
        seen = view(distance, look_z)
        if all(MARGIN < v.x < 1 - MARGIN and MARGIN < v.y < 1 - MARGIN and v.z > 0 for v in seen):
            return cam
        distance += 0.1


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
    scene.cycles.samples = 24 if preview else 192
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 6
    scene.render.resolution_x = 1920
    scene.render.resolution_y = 1080
    scene.render.resolution_percentage = 40 if preview else 100
    scene.render.image_settings.file_format = 'PNG'
    scene.render.image_settings.color_mode = 'RGB'
    scene.view_settings.view_transform = 'AgX'
    scene.view_settings.look = 'AgX - Medium High Contrast'


def shadow_web(scene, members, frame):
    """Where the light at `frame` casts the lower joints onto the ground:
    those up to WEB of its height, whose shadows lie in the web round the
    piece rather than far out across the square."""
    scene.frame_set(frame)
    led = bpy.data.objects["LED"].matrix_world.translation
    return [led + (j - led) * (led.z / (led.z - j.z)) for j in
            (o.matrix_world.translation for o in members if o.name.startswith("Joint_"))
            if j.z < WEB * led.z]


def covers(scene, members, centre, extent, final):
    """The cover, framed afresh for each shape of picture."""
    os.makedirs(ALF, exist_ok=True)
    seen = extent + shadow_web(scene, members, COVER_FRAME)
    for shape, x, y in COVERS:
        scene.render.resolution_x, scene.render.resolution_y = x, y
        scene.camera = camera(scene, f"Cover camera {shape}", centre, 245, COVER_HEIGHT, 24, seen)
        scene.frame_set(COVER_FRAME)
        scene.render.filepath = os.path.join(ALF, f"open-claw-cover-{shape}" + ("" if final else "-preview") + ".png")
        bpy.ops.render.render(write_still=True)


def movie(scene, preview, view):
    name = "OpenClaw-penumbra" + ("" if view == "visitor" else f"-{view}") + ("-preview" if preview else "")
    frames = os.path.join(FOLDER, "frames" if name == "OpenClaw-penumbra" else name + "-frames")
    if preview:
        scene.frame_step = PREVIEW_STEP
    scene.render.filepath = os.path.join(frames, "")
    bpy.ops.render.render(animation=True)
    rate = FPS / scene.frame_step
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", f"{rate:g}",
                    "-pattern_type", "glob", "-i", os.path.join(frames, "*.png"),
                    "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18", "-r", "24",
                    os.path.join(FOLDER, name + ".mp4")], check=True)


def slides(scene, preview, view):
    """SLIDES frames evenly round the orbit, each held and faded into the
    next, back to the first: a short loop rendered in a few minutes."""
    name = "OpenClaw-slides" + ("" if view == "visitor" else f"-{view}") + ("-preview" if preview else "")
    folder = os.path.join(FOLDER, name)
    os.makedirs(folder, exist_ok=True)
    shown = []
    for i in range(SLIDES):
        scene.frame_set(1 + i * scene.frame_end // SLIDES)
        scene.render.filepath = os.path.join(folder, f"{i + 1}.png")
        bpy.ops.render.render(write_still=True)
        shown.append(scene.render.filepath)
    shown.append(shown[0])
    inputs, chain, last = [], [], "0:v"
    for path in shown:
        inputs += ["-loop", "1", "-t", f"{SLIDE_SECONDS + FADE_SECONDS:g}", "-i", path]
    for i in range(1, len(shown)):
        out = f"f{i}"
        chain.append(f"[{last}][{i}:v]xfade=transition=fade:duration={FADE_SECONDS:g}:offset={i * SLIDE_SECONDS:g}[{out}]")
        last = out
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", *inputs, "-filter_complex", ";".join(chain),
                    "-map", f"[{last}]", "-t", f"{SLIDES * SLIDE_SECONDS:g}", "-r", "24",
                    "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18",
                    os.path.join(FOLDER, name + ".mp4")], check=True)


def looking_at(cam, centre):
    """Where the camera's line of sight passes the piece's vertical axis."""
    ahead = cam.matrix_world.to_quaternion() @ Vector((0, 0, -1))
    flat = Vector((ahead.x, ahead.y, 0))
    across = Vector((centre.x - cam.location.x, centre.y - cam.location.y, 0))
    return cam.location + ahead * (across.dot(flat) / flat.length_squared)


def flyover(scene, centre, high, low, final):
    """Round FLYOVER_TURN degrees from the high view down to the low one,
    easing in and out, the light turning on all the while."""
    scene.frame_end = FPS * FLYOVER_SECONDS
    for curve in bpy.data.objects["Orbit"].animation_data.action.fcurves:
        curve.modifiers.new('CYCLES')
    ends = []
    for cam in (high, low):
        off = cam.location - centre
        ends.append((math.atan2(off.y, off.x), off.xy.length, off.z, looking_at(cam, centre).z))
    data = bpy.data.cameras.new("Flyover camera")
    data.lens = low.data.lens
    cam = bpy.data.objects.new("Flyover camera", data)
    scene.collection.objects.link(cam)
    start, end = ends
    turn = math.radians(FLYOVER_TURN)
    for frame in range(1, scene.frame_end + 1):
        t = (frame - 1) / (scene.frame_end - 1)
        s = t * t * (3 - 2 * t)
        bearing = end[0] - turn * (1 - s)
        distance, height, look_z = (a + (b - a) * s for a, b in zip(start[1:], end[1:]))
        lens = high.data.lens + (low.data.lens - high.data.lens) * s
        cam.location = centre + Vector((math.cos(bearing) * distance, math.sin(bearing) * distance, height))
        cam.rotation_euler = (Vector((centre.x, centre.y, look_z)) - cam.location).to_track_quat('-Z', 'Y').to_euler()
        data.lens = lens
        cam.keyframe_insert("location", frame=frame)
        cam.keyframe_insert("rotation_euler", frame=frame)
        data.keyframe_insert("lens", frame=frame)
    scene.camera = cam
    name = "open-claw-flyover" + ("" if final else "-preview")
    frames = os.path.join(ALF, name + "-frames")
    if not final:
        scene.frame_step = PREVIEW_STEP
    scene.render.filepath = os.path.join(frames, "")
    bpy.ops.render.render(animation=True)
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", f"{FPS / scene.frame_step:g}",
                    "-pattern_type", "glob", "-i", os.path.join(frames, "*.png"),
                    "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18", "-r", f"{FPS}",
                    os.path.join(ALF, name + ".mp4")], check=True)


def main():
    said = arguments()
    preview = "--preview" in said
    view = ("high" if "--high" in said else "far" if "--far" in said
            else "half" if "--half" in said else "visitor")
    scene = empty_scene()
    members = import_open_claw()
    lift(members)
    steel_cables(members)
    telescoping_struts(members)
    top, _ = uppermost_strut(members)
    joints = [o.matrix_world.translation for o in members if o.name.startswith("Joint_")]
    feet = sorted(joints, key=lambda v: v.z)[:3]
    centre = sum(feet, start=Vector()) / 3
    centre.z = 0
    height = max(v.z for v in joints)
    lantern(scene, top, scene.frame_end)
    towers(feet, centre)
    pavement()
    visitors(centre)
    night(scene)
    scene.render.resolution_x, scene.render.resolution_y = 1920, 1080
    extent = [o.matrix_world @ Vector(corner) for o in bpy.data.objects
              if o.name.startswith("Ballast") for corner in o.bound_box]
    extent.append(top + Vector((0, 0, ABOVE_APEX)))
    visitor = camera(scene, "Visitor camera", centre, 253, EYE, 18, extent)
    eye = camera(scene, "Eye camera", centre, 256, EYE, 35, extent)
    overview = camera(scene, "High camera", centre, 253, HIGH_HEIGHT, 24, extent)
    if view == "half":
        web = [p for f in range(1, scene.frame_end, scene.frame_end // 8) for p in shadow_web(scene, members, f)]
        scene.camera = camera(scene, "Half camera", centre, 253, height / 2, 24, extent[:-1] + web + [centre + Vector((0, 0, height * 0.6))])
    else:
        scene.camera = {"high": overview, "far": eye}.get(view, visitor)
    render_settings(scene, preview)
    os.makedirs(FOLDER, exist_ok=True)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(FOLDER, "OpenClaw.blend"))
    print(f"Open Claw {height:.2f} m tall, LED orbiting {ARM} m round {top.x:.2f}, {top.y:.2f}, {top.z + RISE:.2f}")
    if "--still" in said:
        scene.frame_set(1)
        still = "still" if view == "visitor" else f"still-{view}"
        scene.render.filepath = os.path.join(FOLDER, f"{still}-preview.png" if preview else f"{still}.png")
        bpy.ops.render.render(write_still=True)
    if "--movie" in said:
        movie(scene, preview, view)
    if "--slides" in said:
        slides(scene, preview, view)
    if "--cover" in said:
        final = "--final" in said
        render_settings(scene, not final)
        covers(scene, members, centre, extent, final)
    if "--flyover" in said:
        final = "--final" in said
        render_settings(scene, not final)
        flyover(scene, centre, overview, eye, final)


main()
