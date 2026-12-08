"""
Water Strider standing on four floats on an Amsterdam canal at
night, lit from under the water, between quays of gabled canal houses with
a bridge outlined in bulbs further along. With --swarm, a cluster of small
Water Striders instead, each about 1.5 m tall with its own coloured light.

Export Water Strider first (writes blender/water-strider/WaterStrider.json):

    cargo test --release --lib export_water_strider_for_blender -- --ignored --nocapture

Then, from the project folder, build the scene and render:

    Blender -b --python scripts/blender/water_strider.py -- --still     # blender/water-strider/still.png
    Blender -b --python scripts/blender/water_strider.py -- --swarm --still   # blender/water-strider/swarm.png
    Blender -b --python scripts/blender/water_strider.py -- --close --still   # blender/water-strider/swarm-close.png
    Blender -b --python scripts/blender/water_strider.py -- --movie     # blender/water-strider/frames/0001.png …
    Blender -b --python scripts/blender/water_strider.py -- --preview --still   # small and quick

Either way it saves blender/water-strider/WaterStrider.blend (WaterStriders.blend
for the swarm) to open and adjust. Run in Blender's Scripting tab, it only
builds the scene. The still is seen from a boat along the canal toward the
bridge; the movie flies once around.

For the Amsterdam Light Festival 2027 (renders/alf-2027/, see README.md):
--shadow nemo|museum|scrim|hoop|hoops|all throws the strider's shadow from a
light on a pontoon onto a facade across the canal (hoop: where there is
none, a lycra hexagon in a hoop on the quay edge, the light narrowed to it;
hoops: one on each side of the canal, each with its own light), and with --movie sweeps the light
for 10 s; --schematic (with --swarm, for the small one and the swarm's
layout) draws it side and top on white with its dimensions and prints its
census; --view NAME|all sees the swarm beside the quay from one of VIEWS,
people, posts and a boat near it for scale; --bridge floats the swarm into the bridge's arch (--bridge-span,
--bridge-height); --detail looks closely at one small strider; --canopy
cover|street|movie|all spreads a lycra hexagon over the swarm, lit from
below by the striders' own lights, a passing boat's wake rocking them so
the light and shadows on it move. These are
quick previews unless --final.
"""

import bpy
import bmesh
import math
import os
import random
import sys
from mathutils import Matrix, Vector

PROJECT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
FOLDER = os.path.join(PROJECT, "blender", "water-strider")
ALF = os.path.join(PROJECT, "renders", "alf-2027")
JSON = os.path.join(FOLDER, "WaterStrider.json")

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

# The canal runs along y, its water between quay walls at x = ±CANAL.
CANAL = 12.0
QUAY_HEIGHT = 1.0
STREET = 10.0
CANAL_FROM, CANAL_TO = -60.0, 120.0
BRIDGE_AT = 55.0
# The bridge's arch: how wide it opens at the water and how high it clears it
# at its crown (--bridge-span, --bridge-height).
BRIDGE_SPAN = 14.0
BRIDGE_HEIGHT = 3.0
LAMP_SPACING = 12.0
SEED = 2026

SWARM_HEIGHT = 1.5
SWARM_LIGHT = 500
SWARM_COLOURS = (
    ((1.0, 0.15, 0.1), "Red"),
    ((0.1, 1.0, 0.15), "Green"),
    ((0.15, 0.2, 1.0), "Blue"),
    ((1.0, 0.55, 0.1), "Amber"),
    ((0.8, 0.1, 1.0), "Magenta"),
    ((0.1, 0.8, 1.0), "Cyan"),
)
# Where each small strider floats, in units of one's spacing, and its turn.
SWARM = (
    (0.0, 0.0, 10), (1.05, 0.35, 75), (-1.0, 0.5, 140), (-0.5, -0.95, 260),
    (0.65, -1.0, 320),
)
# With --bridge the swarm's middle floats this far short of the bridge's
# middle, its front striders in under the arch; --detail looks at this one.
SWARM_BEFORE_BRIDGE = 7.0
DETAIL = 4
# The canopy (--canopy): a lycra hexagon stretched flat in a horizontal
# hoop LIFT over the swarm's tops (clear of their rocking), reaching MARGIN
# past the striders, the hoop standing on six legs on floats of its own;
# the lycra thin and translucent, so THROUGH of the light below shines
# through it. A small boat passes the
# swarm along x = BOAT_LANE at BOAT_SPEED, its wake spreading at
# WAKE_SPEED and rocking each strider ROCK either way, PITCH in each
# swing, dying away in WAKE_DECAY, for CANOPY_SECONDS.
LIFT = 0.12
MARGIN = 0.5
THROUGH = 0.7
BOAT_LANE = -7.0
BOAT_FROM = -14.0
BOAT_SPEED = 1.8
WAKE_SPEED = 1.2
ROCK = math.radians(6)
PITCH = 1.6
WAKE_DECAY = 2.5
CANOPY_SECONDS = 12
# Under a canopy each strider's light is a small LED, so its struts' shadows
# are sharp on the lycra.
LED = 0.02

# Eyed striders (--eyes): each with a small head at its body's front
# (HEAD, its middle in metres from the strider's middle at the water line,
# front +y; HEAD_SIZE across), two warm white lamps in it EYE_APART apart,
# each shining EYE_BEAM wide onto the water at POOL (sideways, ahead), past
# the front legs. FEEDERS of them on a hexagonal grid FEED_PITCH spacings
# apart, each nudged up to FEED_JITTER off it and never nearer than
# FEED_APART, turned at random and FLOCKING toward their neighbours; their
# middle EYES_BEFORE_BRIDGE short of the bridge, the front ones near its
# arch. The water is murkier (EYES_MURK) and thick with silt at the top
# (EYES_FILM), so the pools and the beams below them show in it, and
# calmer (EYES_WAVES), so the pools wobble without breaking up.
HEAD = (0.0, 0.56, 1.24)
HEAD_SIZE = (0.28, 0.2, 0.15)
EYE_APART = 0.14
EYE_RADIUS = 0.035
EYE_POWER = 2000
EYE_BEAM = math.radians(50)
EYE_COLOUR = (1.0, 0.72, 0.42)
POOL = (0.55, 1.55)
FEEDERS = 5
FEED_PITCH = 1.35
FEED_JITTER = 0.15
FEED_APART = 1.22
FLOCKING = 0.35
EYES_BEFORE_BRIDGE = 11.5
# Small LEDs at the eyed striders' feet, white or each strider's colour,
# each shielded in a short dark tube like a flashlight, shining up the leg
# at the torso, as on Open Claw as built: how strong, how wide, and how
# high on the strider (of its height) they aim.
FOOT_POWER = 400
FOOT_BEAM = math.radians(40)
FOOT_COLOUR = (1.0, 0.93, 0.85)
FOOT_AIM = 0.6
# With --eyes ends: a narrower canal, its bridge's arch narrower too, and
# the five gathered at the bridge's ends, three at its west end and two at
# its east, close by the quay walls, the channel between them and under the
# arch left open; each (x, y from the bridge's middle, turn). Each one's
# foot LEDs are its own colour, as bright to the eye as the others.
ENDS_CANAL = 7.5
ENDS_SPAN = 9.0
ENDS_HEIGHT = 2.8
# Daylight (--day): the overcast sky's strength.
DAY_SKY = 1.5
# each turned away from the bridge and far enough from it that its lamps
# light only water
ENDS = ((-5.8, -8.0, 160), (-5.5, -11.6, 225), (-4.6, -15.0, 170), (5.8, -8.8, 200), (5.6, -12.8, 135))
EYES_MURK = 0.3
EYES_FILM = 30.0
EYES_WAVES = 0.04
# The eyed swarm's loop (--eyes loop): its length, and how long its end
# is faded into its start so the water, which never repeats, seems to.
LOOP_SECONDS = 5
LOOP_BLEND = 1
LOOP_VIEW = "bridge"
# Rendered faster than a still, as moving water hides what a still shows:
# its size, samples (denoised) and light bounces.
LOOP_SIZE = (1280, 720)
LOOP_SAMPLES = 64
LOOP_BOUNCES = 6
# How much the canal's own lights, its street lamps, bridge bulbs,
# windows and sky, are turned down (and the moon put out, its glint
# a hard white patch among the pools) around the eyed swarm.
EYES_DIM = 0.35
# Amsterdam in winter, around the eyed swarm: bare elms along both quays,
# houseboats moored, the streets wet, low cloud glowing with the city's
# light and the faintest mist (how thick, per metre).
ELM_SPACING = 9.0
ELM_FROM_EDGE = 2.2
MIST = 0.004
# The soft light on the house fronts from the street before them, its
# lamps and windows: each wash a broad panel along a row, facing it, this
# strong per metre of row.
FACADE_WASH = 25.0
# The windows' light around the eyed swarm, beyond the canal's dimming:
# rooms seen from the street are lit low.
EYES_WINDOWS = 0.4
# Real canal-house fronts from photos (scripts/blender/facades.py makes them), in
# order along each quay from `PHOTO_FROM` towards the bridge and past it
# (each photo on each quay once, far from where it stands on the other), each at
# `PHOTO_PPM` pixels a metre; with their front height, to the eaves, so a
# dark backing fills what the straightening left empty below it.
PHOTO_FROM = 6.0
PHOTO_PPM = 60.0
PHOTO_ROWS = {
    "West": (("prinsengracht-533", 12.6), ("prinsengracht-422", 16.6), ("prinsengracht-384", 10.2),
             ("prinsengracht-611", 14.0), ("prinsengracht-408", 13.0)),
    "East": (("prinsengracht-420", 13.2), ("prinsengracht-611", 14.0), ("prinsengracht-408", 13.0),
             ("prinsengracht-533", 12.6), ("prinsengracht-422", 16.6)),
}

# Shadow Strider (--shadow): a facade along the east quay from FACADE_FROM to
# FACADE_TO, its front FACADE_AT, or a scrim SCRIM_HEIGHT high on the quay;
# the light on a pontoon at SHADOW_LIGHT (x, y from the strider's middle,
# height over the water), small, so the shadow is sharp; the camera on a boat
# at SHADOW_EYE. Sweeping (--movie), the light rides SWEEP either way along
# its pontoon in SWEEP_SECONDS.
FACADE_AT = CANAL + STREET
FACADE_FROM, FACADE_TO = -18.0, 24.0
SCRIM_FROM, SCRIM_TO = -6.0, 17.0
SCRIM_HEIGHT = 9.0
SHADOW_LIGHT = (-6.5, -3.0, 0.6)
SHADOW_POWER = 25000
SHADOW_SOFTNESS = 0.03
SHADOW_EYE = (-5.0, -17.0, 1.7)
SWEEP = 3.0
SWEEP_SECONDS = 10
SWEEP_PREVIEW_STEP = 3
# Where no building will do (--shadow hoop, hoops): hoops standing on the
# east quay's edge, HOOP_LIFT clear of it, a lycra polygon tied into each
# by its corners, its edges drawn in by SAG of their length. Each is lit by
# its own light, lower and further back than the others, at HOOP_LIGHT and
# its own way along the canal, clear of the moored boat; each hoop stands
# where the strider's shadow falls, turned to face its light, whose beam is
# narrowed to the circle within the polygon. A screen is its hoop's
# radius, its lycra's corners, its light's way along, and its side: 1 the
# east quay, lit from the west, -1 the west quay, lit from the east.
HOOP_AT = CANAL + 0.6
HOOP_LIFT = 0.3
HOOP_LIGHT = (-10.5, 0.3)
SAG = 0.1
# The screens' lights are gentle, cool white LEDs, like moonlight, not the
# theatre light thrown on a building.
SCREEN_POWER = 9000
SCREEN_COLOUR = (0.82, 0.88, 1.0)
SCREENS = {
    "hoop": ((5.0, 6, -5.0, 1),),
    "hoops": ((4.5, 6, -5.0, 1), (4.5, 6, -5.0, -1)),
}
# Two screens face each other across the canal, both turned toward the
# camera looking up the canal at HOOPS_EYE, the moored boat moved to
# HOOPS_BOAT, out of the lights' way.
HOOPS_EYE = (0.0, -22.0, 2.2)
HOOPS_BOAT = (-6.5, -10.0)
# --shadow hoops --loop: a clip this long that loops unseen, the water
# moving and the two lights taking turns, each fading up, holding and
# fading to dark, so one projection shows at a time.
HOOPS_LOOP = 6
# --view above --headlights --loop: the cover with its water rippling,
# looping in this many seconds, rendered with these samples.
COVER_LOOP = 4
COVER_SAMPLES = 32


def arguments():
    return sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []


def empty_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.fps = FPS
    scene.frame_start = 1
    scene.frame_end = FPS * ORBIT_SECONDS
    return scene


def import_water_strider():
    sys.path.insert(0, os.path.join(PROJECT, "scripts", "blender"))
    import tensegrity_fast_import
    if not hasattr(bpy.types, "TENSEGRITY_OT_fast_import_json"):
        tensegrity_fast_import.register()
    bpy.ops.tensegrity.fast_import_json(filepath=JSON, construction_mode=False)
    collection = bpy.data.collections["Tensegrity_WaterStrider"]
    members = [o for o in collection.all_objects]
    return collection, members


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


def brick(name, colour, mortar=(0.18, 0.17, 0.15)):
    """Brick laid in courses on a wall in its object's x–z plane."""
    m = material(name, colour, roughness=0.85)
    nodes, links = m.node_tree.nodes, m.node_tree.links
    p = nodes["Principled BSDF"]
    coordinates = nodes.new("ShaderNodeTexCoord")
    mapping = nodes.new("ShaderNodeMapping")
    mapping.inputs["Rotation"].default_value = (math.radians(-90), 0, 0)
    texture = nodes.new("ShaderNodeTexBrick")
    texture.inputs["Color1"].default_value = (*colour, 1)
    texture.inputs["Color2"].default_value = (*(c * 0.7 for c in colour), 1)
    texture.inputs["Mortar"].default_value = (*mortar, 1)
    texture.inputs["Scale"].default_value = 1.0
    texture.inputs["Mortar Size"].default_value = 0.008
    texture.inputs["Brick Width"].default_value = 0.22
    texture.inputs["Row Height"].default_value = 0.065
    bump = nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.3
    links.new(coordinates.outputs["Object"], mapping.inputs["Vector"])
    links.new(mapping.outputs["Vector"], texture.inputs["Vector"])
    links.new(texture.outputs["Color"], p.inputs["Base Color"])
    links.new(texture.outputs["Fac"], bump.inputs["Height"])
    links.new(bump.outputs["Normal"], p.inputs["Normal"])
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
    return strider, upright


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


def bob(thing, rest=0.0, phase=0.0, loop=None):
    """A slow heave and a little roll, as a float rides a still canal;
    with a `loop`, each swing a whole number of times in it."""
    def period(seconds):
        return loop / max(1, round(loop / seconds)) if loop else seconds
    d = thing.driver_add("location", 2).driver
    d.expression = f"{rest:.4f}+{BOB}*sin(frame*{2 * math.pi / (period(BOB_SECONDS) * FPS):.5f}+{phase:.3f})"
    for index, (amount, seconds) in enumerate(((0.004, 6.1), (0.003, 7.3))):
        d = thing.driver_add("rotation_euler", index).driver
        d.expression = f"{amount}*sin(frame*{2 * math.pi / (period(seconds) * FPS):.5f}+{phase * (index + 2):.3f})"


def water(level, frames, density=0.2, film=0.0, waves=0.08):
    """The canal's water between its quay walls, rippling, murky and
    silted, running on past the bridge to the houses at its end; with a
    `film`, its top few centimetres thick with silt, so light shone down on
    it makes a pool."""
    bpy.ops.mesh.primitive_plane_add(size=1, location=(0, 0, level))
    surface = bpy.context.object
    surface.name = "Canal surface"
    ocean = surface.modifiers.new("Ripples", 'OCEAN')
    ocean.geometry_mode = 'GENERATE'
    ocean.spatial_size = 36
    ocean.repeat_x = 1
    ocean.repeat_y = 5
    ocean.resolution = 14
    ocean.wind_velocity = 1.5
    ocean.wave_scale = waves
    ocean.choppiness = 0.2
    ocean.time = 0.0
    ocean.keyframe_insert("time", frame=1)
    ocean.time = frames / FPS
    ocean.keyframe_insert("time", frame=frames + 1)
    for curve in surface.animation_data.action.fcurves:
        for key in curve.keyframe_points:
            key.interpolation = 'LINEAR'
    bpy.ops.object.shade_smooth()
    surface.location = (0, CANAL_FROM + ocean.spatial_size / 2, level)
    surface.visible_shadow = False
    surface.data.materials.append(material(
        "Canal water", (0.02, 0.03, 0.03), roughness=0.03,
        **{"Transmission Weight": 1.0, "IOR": 1.333}))

    length = CANAL_TO - CANAL_FROM
    layers = [("Murk", level - 1.35, 2.5, density, (0.35, 0.55, 0.45), (0.25, 0.4, 0.3), 0.45)]
    if film:
        layers[0] = ("Murk", level - 1.34, 2.52, density, (0.35, 0.55, 0.45), (0.25, 0.4, 0.3), 0.45)
        layers.append(("Film", level - 0.05, 0.06, film, (0.9, 0.78, 0.6), (0.8, 0.7, 0.55), 0.3))
    for name, middle, height, thick, colour, absorbing, forward in layers:
        bpy.ops.mesh.primitive_cube_add(size=1, location=(0, (CANAL_FROM + CANAL_TO) / 2, middle))
        murk = bpy.context.object
        murk.name = name
        murk.scale = (2 * CANAL, length, height)
        m = bpy.data.materials.new(f"Canal {name.lower()}")
        m.use_nodes = True
        nodes, links = m.node_tree.nodes, m.node_tree.links
        nodes.remove(nodes["Principled BSDF"])
        volume = nodes.new("ShaderNodeVolumePrincipled")
        volume.inputs["Color"].default_value = (*colour, 1)
        volume.inputs["Density"].default_value = thick
        volume.inputs["Anisotropy"].default_value = forward
        volume.inputs["Absorption Color"].default_value = (*absorbing, 1)
        links.new(volume.outputs["Volume"], nodes["Material Output"].inputs["Volume"])
        murk.data.materials.append(m)

    bpy.ops.mesh.primitive_plane_add(size=240, location=(0, 30, level - 2.6))
    bed = bpy.context.object
    bed.name = "Canal bed"
    bed.data.materials.append(material("Silt", (0.03, 0.035, 0.025), roughness=1.0))


def box(name, low, high, mat):
    centre = [(a + b) / 2 for a, b in zip(low, high)]
    bpy.ops.mesh.primitive_cube_add(size=1, location=centre)
    o = bpy.context.object
    o.name = name
    o.scale = [b - a for a, b in zip(low, high)]
    o.data.materials.append(mat)
    return o


def quays(level, wet=False):
    """Brick quay walls with wet cobbled streets on top, along both sides
    and across both ends; `wet`, just rained on."""
    m = brick("Quay", (0.07, 0.035, 0.025))
    nodes, links = m.node_tree.nodes, m.node_tree.links
    p = nodes["Principled BSDF"]
    street = nodes.new("ShaderNodeBsdfPrincipled")
    street.inputs["Base Color"].default_value = (0.035, 0.035, 0.04, 1)
    street.inputs["Roughness"].default_value = 0.12 if wet else 0.3
    geometry = nodes.new("ShaderNodeNewGeometry")
    up = nodes.new("ShaderNodeSeparateXYZ")
    top = nodes.new("ShaderNodeMath")
    top.operation = 'GREATER_THAN'
    top.inputs[1].default_value = 0.5
    mix = nodes.new("ShaderNodeMixShader")
    links.new(geometry.outputs["Normal"], up.inputs["Vector"])
    links.new(up.outputs["Z"], top.inputs[0])
    links.new(top.outputs["Value"], mix.inputs["Fac"])
    links.new(p.outputs["BSDF"], mix.inputs[1])
    links.new(street.outputs["BSDF"], mix.inputs[2])
    links.new(mix.outputs["Shader"], nodes["Material Output"].inputs["Surface"])
    low, high = level - 2.7, level + QUAY_HEIGHT
    far = CANAL + STREET + 20
    box("Quay east", (CANAL, CANAL_FROM - 30, low), (far, CANAL_TO + 30, high), m)
    box("Quay west", (-far, CANAL_FROM - 30, low), (-CANAL, CANAL_TO + 30, high), m)
    box("Quay north", (-CANAL, CANAL_TO, low), (CANAL, CANAL_TO + 30, high), m)
    box("Quay south", (-CANAL, CANAL_FROM - 30, low), (CANAL, CANAL_FROM, high), m)


class House:
    """A canal house's front in its x–z plane, facing -y, its width along
    x from 0, standing on the street at z = 0."""
    GROUND = 3.6
    STOREY = 3.0

    def __init__(self, rnd, materials):
        self.rnd = rnd
        self.width = rnd.uniform(5.0, 8.5)
        self.floors = rnd.choice((3, 4, 4, 5))
        self.gable = rnd.choice(("step", "neck", "neck", "bell", "spout", "cornice", "cornice"))
        self.wall = rnd.choice(materials["walls"])
        self.lit = rnd.choice((0.05, 0.15, 0.3, 0.45))
        self.materials = materials
        self.bm = bmesh.new()
        self.slots = [self.wall, materials["trim"], materials["dark glass"], materials["door"]] + materials["lit"]

    def eaves(self):
        return self.GROUND + self.STOREY * (self.floors - 1)

    def outline(self):
        w, h = self.width, self.eaves()
        g = w * self.rnd.uniform(0.55, 0.7)
        if self.gable == "step":
            steps = ((1.0, 0.3), (0.87, 0.3), (0.87, 0.55), (0.74, 0.55), (0.74, 0.8),
                     (0.61, 0.8), (0.61, 1.0), (0.39, 1.0), (0.39, 0.8), (0.26, 0.8),
                     (0.26, 0.55), (0.13, 0.55), (0.13, 0.3), (0.0, 0.3))
        elif self.gable == "neck":
            steps = ((0.72, 0.0), (0.72, 0.8), (0.5, 1.0), (0.28, 0.8), (0.28, 0.0))
        elif self.gable == "bell":
            steps = [(0.85, 0.0)] + [
                (0.5 + 0.35 * u, 0.15 + 0.85 * (1 - u * u)) for u in (1.0, 0.8, 0.6, 0.4, 0.2)
            ] + [(0.55, 1.08), (0.45, 1.08)] + [
                (0.5 - 0.35 * u, 0.15 + 0.85 * (1 - u * u)) for u in (0.2, 0.4, 0.6, 0.8, 1.0)
            ] + [(0.15, 0.0)]
        elif self.gable == "spout":
            steps = ((0.5, 1.0),)
        else:
            g = 0.9
            steps = ((1.0, 1.0), (0.0, 1.0))
        self.top = h + g
        self.gable_height = g
        return [(0, 0), (w, 0), (w, h)] + [(x * w, h + z * g) for x, z in steps] + [(0, h)]

    def solid(self, outline, depth):
        bm = self.bm
        front = [bm.verts.new((x, 0, z)) for x, z in outline]
        back = [bm.verts.new((x, depth, z)) for x, z in outline]
        bm.faces.new(front)
        bm.faces.new(list(reversed(back)))
        n = len(outline)
        for i in range(n):
            j = (i + 1) % n
            bm.faces.new((front[j], front[i], back[i], back[j]))

    def quad(self, x0, z0, x1, z1, y, slot):
        bm = self.bm
        f = bm.faces.new([bm.verts.new(v) for v in ((x0, y, z0), (x1, y, z0), (x1, y, z1), (x0, y, z1))])
        f.material_index = slot

    def window(self, cx, z0, w, h, rows=3):
        """White frame, sash panes two across, lit or dark behind."""
        self.quad(cx - w / 2 - 0.1, z0 - 0.1, cx + w / 2 + 0.1, z0 + h + 0.1, -0.04, 1)
        if self.rnd.random() < self.lit:
            slot = 4 + self.rnd.randrange(len(self.materials["lit"]))
        else:
            slot = 2
        gap = 0.05
        pane_w = (w - gap) / 2
        pane_h = (h - gap * (rows - 1)) / rows
        for c in range(2):
            for r in range(rows):
                x = cx - w / 2 + c * (pane_w + gap)
                z = z0 + r * (pane_h + gap)
                self.quad(x, z, x + pane_w, z + pane_h, -0.06, slot)

    def build(self, name):
        w = self.width
        self.solid(self.outline(), 12.0)
        for f in self.bm.faces:
            f.material_index = 0
        columns = max(2, round(w / 2.0))
        xs = [w * (i + 0.5) / columns for i in range(columns)]
        door = self.rnd.randrange(columns)
        for i, x in enumerate(xs):
            if i == door:
                self.quad(x - 0.6, 0.0, x + 0.6, 2.6, -0.05, 3)
                self.window(x, 2.75, 1.0, 0.6, rows=1)
            else:
                self.window(x, 0.8, 1.15, 2.3)
        for floor in range(1, self.floors):
            z = self.GROUND + self.STOREY * (floor - 1) + 0.6
            high = 1.6 if floor == self.floors - 1 else 1.9
            for x in xs:
                self.window(x, z, 1.05, high)
        h = self.eaves()
        if self.gable == "cornice":
            self.solid([(-0.2, h + 0.55), (w + 0.2, h + 0.55), (w + 0.2, h + 0.95), (-0.2, h + 0.95)], 0.35)
            self.bm.faces.ensure_lookup_table()
            for f in self.bm.faces[-6:]:
                f.material_index = 1
            self.bm.verts.ensure_lookup_table()
            for v in self.bm.verts[-8:]:
                v.co.y -= 0.35
        else:
            g = self.gable_height
            self.window(w / 2, h + 0.25 * g, 0.9, min(1.5, 0.45 * g), rows=2)
        bmesh.ops.recalc_face_normals(self.bm, faces=self.bm.faces)
        mesh = bpy.data.meshes.new(name)
        self.bm.to_mesh(mesh)
        self.bm.free()
        for m in self.slots:
            mesh.materials.append(m)
        o = bpy.data.objects.new(name, mesh)
        bpy.context.scene.collection.objects.link(o)
        return o


def house_materials():
    walls = [
        brick("Brick red", (0.11, 0.035, 0.022)),
        brick("Brick brown", (0.07, 0.035, 0.025)),
        brick("Brick dark", (0.035, 0.028, 0.024)),
        brick("Brick orange", (0.16, 0.06, 0.03)),
        material("Stucco", (0.28, 0.26, 0.22), roughness=0.9),
        material("Painted grey", (0.12, 0.12, 0.11), roughness=0.8),
    ]
    return {
        "walls": walls,
        "trim": material("Trim", (0.7, 0.68, 0.62), roughness=0.6),
        "dark glass": material("Dark glass", (0.005, 0.005, 0.006), roughness=0.04),
        "door": material("Door", (0.01, 0.035, 0.022), roughness=0.3),
        "lit": [
            glowing("Lamplight", (1.0, 0.62, 0.3), 1.2),
            glowing("Warm room", (1.0, 0.5, 0.22), 0.8),
            glowing("Bright kitchen", (1.0, 0.8, 0.6), 1.6),
            glowing("Television", (0.5, 0.65, 1.0), 0.5),
        ],
    }


def row(rnd, materials, start, angle, length, name):
    """Houses side by side from `start`, along the direction `angle`
    turns +x to, their fronts facing that direction turned a right angle
    clockwise."""
    along = Vector((math.cos(angle), math.sin(angle), 0))
    s = 0.0
    i = 0
    while s < length:
        house = House(rnd, materials)
        o = house.build(f"{name} {i + 1}")
        o.location = start + along * s
        o.rotation_euler = (0, 0, angle)
        s += house.width
        i += 1


def houses(level):
    rnd = random.Random(SEED)
    materials = house_materials()
    front = CANAL + STREET
    z = level + QUAY_HEIGHT
    length = CANAL_TO - CANAL_FROM
    row(rnd, materials, Vector((front, CANAL_TO, z)), math.radians(-90), length, "East")
    row(rnd, materials, Vector((-front, CANAL_FROM, z)), math.radians(90), length, "West")
    row(rnd, materials, Vector((-front, CANAL_TO + STREET, z)), 0.0, 2 * front, "North")
    row(rnd, materials, Vector((front, CANAL_FROM - STREET, z)), math.radians(180), 2 * front, "South")


def lantern(x, y, z, post, glass):
    """A lantern on a dark green post standing at (x, y, z)."""
    bpy.ops.mesh.primitive_cylinder_add(vertices=12, radius=0.06, depth=3.8, location=(x, y, z + 1.9))
    bpy.context.object.data.materials.append(post)
    bpy.ops.mesh.primitive_cylinder_add(vertices=6, radius=0.16, depth=0.4, location=(x, y, z + 4.0))
    bpy.context.object.data.materials.append(glass)
    light = bpy.data.lights.new("Street lamp", 'POINT')
    light.energy = 400
    light.color = (1.0, 0.72, 0.42)
    light.shadow_soft_size = 0.15
    o = bpy.data.objects.new("Street lamp", light)
    o.location = (x, y, z + 3.7)
    bpy.context.scene.collection.objects.link(o)


def lamps(level, clear=8.0):
    """Lanterns on dark green posts along both quay edges, none within
    `clear` of the bridge."""
    post = material("Lamp post", (0.01, 0.03, 0.02), roughness=0.4, metallic=0.6)
    glass = glowing("Lantern", (1.0, 0.72, 0.42), 25.0)
    z = level + QUAY_HEIGHT
    y = CANAL_FROM + 6
    while y < CANAL_TO:
        if abs(y - BRIDGE_AT) > clear:
            for side in (-1, 1):
                lantern(side * (CANAL + 0.8), y, z, post, glass)
        y += LAMP_SPACING


def bridge(level, opening=BRIDGE_SPAN, clearance=BRIDGE_HEIGHT):
    """A brick arch bridge across the canal as Amsterdam's are: a white
    stone ring round the arch, a dark deck humped gently from quay to
    quay, iron railings along it and a lantern at each corner; the arch
    `opening` wide at the water, its crown `clearance` above it."""
    span, rise, spring = opening / 2, clearance + 0.3, level - 0.3
    street, crown = level + QUAY_HEIGHT, level + clearance + 0.8
    reach = CANAL + 7
    thick = 9.0

    def deck(x):
        return street + (crown - street) * math.cos(math.pi * x / (2 * reach)) ** 2

    arch = [(span * math.cos(t), spring + rise * math.sin(t))
            for t in (math.pi * i / 24 for i in range(25))]
    top = [(x, deck(x)) for x in (reach - 2 * reach * i / 40 for i in range(41))]
    outline = [(-reach, level - 2.7), (-span, level - 2.7)] + list(reversed(arch)) + [
        (span, level - 2.7), (reach, level - 2.7)] + top
    bm = bmesh.new()
    front = [bm.verts.new((x, -thick / 2, z)) for x, z in outline]
    back = [bm.verts.new((x, thick / 2, z)) for x, z in outline]
    bm.faces.new(front)
    bm.faces.new(list(reversed(back)))
    for i in range(len(outline)):
        j = (i + 1) % len(outline)
        f = bm.faces.new((front[j], front[i], back[i], back[j]))
        if min(outline[i][1], outline[j][1]) > street - 0.01:
            f.material_index = 1
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new("Bridge")
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.append(brick("Bridge brick", (0.09, 0.03, 0.02)))
    mesh.materials.append(material("Bridge deck", (0.025, 0.025, 0.027), roughness=0.3))
    o = bpy.data.objects.new("Bridge", mesh)
    o.location = (0, BRIDGE_AT, 0)
    bpy.context.scene.collection.objects.link(o)

    ring = bmesh.new()
    band = 0.45
    for y in (BRIDGE_AT - thick / 2 - 0.03, BRIDGE_AT + thick / 2 + 0.03):
        inner = [ring.verts.new((span * math.cos(t), y, spring + rise * math.sin(t)))
                 for t in (math.pi * i / 24 for i in range(25))]
        outer = [ring.verts.new(((span + band) * math.cos(t), y, spring + (rise + band) * math.sin(t)))
                 for t in (math.pi * i / 24 for i in range(25))]
        for i in range(24):
            ring.faces.new((inner[i], inner[i + 1], outer[i + 1], outer[i]))
    mesh = bpy.data.meshes.new("Bridge ring")
    ring.to_mesh(mesh)
    ring.free()
    mesh.materials.append(material("Bridge stone", (0.42, 0.4, 0.36), roughness=0.6))
    o = bpy.data.objects.new("Bridge ring", mesh)
    bpy.context.scene.collection.objects.link(o)

    iron = material("Railing", (0.01, 0.025, 0.02), roughness=0.4, metallic=0.6)
    rails = bmesh.new()
    xs = [-reach + 1.5 + i * 0.25 for i in range(int((2 * reach - 3) / 0.25) + 1)]
    for y in (BRIDGE_AT - thick / 2 + 0.08, BRIDGE_AT + thick / 2 - 0.08):
        for k, x in enumerate(xs):
            if k % 5 == 0:
                made = bmesh.ops.create_cone(rails, cap_ends=True, segments=6, radius1=0.02, radius2=0.02, depth=1.0)
                bmesh.ops.translate(rails, verts=made["verts"], vec=(x, y, deck(x) + 0.5))
        for height in (0.95, 0.15):
            for x0, x1 in zip(xs, xs[1:]):
                a, b = Vector((x0, y, deck(x0) + height)), Vector((x1, y, deck(x1) + height))
                made = bmesh.ops.create_cube(rails, size=1.0)
                bmesh.ops.scale(rails, vec=((b - a).length + 0.01, 0.03, 0.04), verts=made["verts"])
                bmesh.ops.rotate(rails, verts=made["verts"], cent=(0, 0, 0),
                                 matrix=Matrix.Rotation(-math.atan2(b.z - a.z, b.x - a.x), 3, 'Y'))
                bmesh.ops.translate(rails, verts=made["verts"], vec=(a + b) / 2)
    mesh = bpy.data.meshes.new("Railings")
    rails.to_mesh(mesh)
    rails.free()
    mesh.materials.append(iron)
    o = bpy.data.objects.new("Railings", mesh)
    bpy.context.scene.collection.objects.link(o)

    post = material("Lamp post", (0.01, 0.03, 0.02), roughness=0.4, metallic=0.6)
    glass = glowing("Lantern", (1.0, 0.72, 0.42), 25.0)
    for side in (-1, 1):
        for end in (-1, 1):
            x = side * (CANAL + 0.4)
            lantern(x, BRIDGE_AT + end * (thick / 2 - 0.35), deck(x), post, glass)


def people_materials():
    coat = [material(f"Coat {i + 1}", c, roughness=0.8) for i, c in enumerate((
        (0.01, 0.012, 0.025), (0.02, 0.02, 0.02), (0.005, 0.005, 0.005), (0.05, 0.03, 0.018),
        (0.15, 0.02, 0.02), (0.18, 0.15, 0.1), (0.02, 0.05, 0.03), (0.1, 0.1, 0.11)))]
    trousers = [material(f"Trousers {i + 1}", c, roughness=0.85) for i, c in enumerate((
        (0.015, 0.02, 0.04), (0.01, 0.01, 0.01), (0.04, 0.035, 0.03)))]
    skin = [material(f"Skin {i + 1}", c, roughness=0.6) for i, c in enumerate((
        (0.6, 0.4, 0.3), (0.35, 0.2, 0.13), (0.13, 0.07, 0.04), (0.5, 0.33, 0.22)))]
    return {"coat": coat, "trousers": trousers, "skin": skin}


def person(name, rnd, materials, sitting=False):
    """A figure in a winter coat, simple as a silhouette, standing on its
    origin facing -y, or sitting on it."""
    h = rnd.uniform(1.6, 1.9)
    coat_length = rnd.choice((0.45, 0.45, 0.33))
    bm = bmesh.new()

    def part(made, slot):
        for v in made["verts"]:
            for f in v.link_faces:
                f.material_index = slot
        return made["verts"]

    def cone(r1, r2, z0, z1, x=0.0, slot=0, flat=1.0):
        made = bmesh.ops.create_cone(bm, cap_ends=True, segments=12, radius1=r1, radius2=r2, depth=z1 - z0)
        bmesh.ops.scale(bm, vec=(1, flat, 1), verts=made["verts"])
        bmesh.ops.translate(bm, vec=(x, 0, (z0 + z1) / 2), verts=made["verts"])
        part(made, slot)

    if not sitting:
        for side in (-1, 1):
            cone(0.055, 0.075, 0.0, 0.47 * h, x=side * 0.09, slot=1)
    cone(0.2 if coat_length < 0.4 else 0.17, 0.2, coat_length * h, 0.78 * h, flat=0.7)
    cone(0.05, 0.05, 0.77 * h, 0.87 * h, slot=2)
    for side in (-1, 1):
        cone(0.05, 0.055, 0.44 * h, 0.77 * h, x=side * 0.24, flat=0.9)
    head = bmesh.ops.create_uvsphere(bm, u_segments=12, v_segments=8, radius=0.105)
    bmesh.ops.scale(bm, vec=(0.85, 0.95, 1.1), verts=head["verts"])
    bmesh.ops.translate(bm, vec=(0, 0, 0.94 * h), verts=head["verts"])
    part(head, 2)
    if sitting:
        bmesh.ops.translate(bm, vec=(0, 0, -0.45 * h), verts=bm.verts)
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


def onlookers(level, rnd, materials):
    """People in small groups along both quays, behind the posts, most
    turned to the water."""
    z = level + QUAY_HEIGHT
    n = 0
    for side, (y0, y1) in ((-1, (-12.0, 16.0)), (1, (-8.0, 20.0))):
        y = y0
        while y < y1:
            for _ in range(rnd.choice((1, 1, 2, 2, 3))):
                n += 1
                o = person(f"Onlooker {n}", rnd, materials)
                o.location = (side * rnd.uniform(CANAL + 0.7, CANAL + 1.6), y + rnd.uniform(-0.4, 0.4), z)
                o.rotation_euler = (0, 0, math.radians(-90 * side + rnd.uniform(-45, 45)))
            y += rnd.uniform(1.8, 4.5)


def solid(name, low, high, mat, bevel=0.0):
    o = box(name, low, high, mat)
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    if bevel:
        b = o.modifiers.new("Rounded", 'BEVEL')
        b.width = bevel
        b.segments = 4
    return o


def tour_boat(level, x, y):
    """A glass-roofed canal tour boat, 20 m long, its cabin lit."""
    hull = material("Tour boat hull", (0.01, 0.015, 0.04), roughness=0.25, **{"Coat Weight": 0.5})
    solid("Tour boat hull", (x - 2.1, y - 10, level - 0.5), (x + 2.1, y + 10, level + 0.6), hull, 0.6)
    solid("Tour boat stripe", (x - 2.13, y - 9.4, level + 0.42), (x + 2.13, y + 9.4, level + 0.52),
          material("Boat white", (0.7, 0.7, 0.68), roughness=0.4))
    box("Tour boat cabin", (x - 1.85, y - 8.5, level + 0.6), (x + 1.85, y + 8.5, level + 1.85),
        material("Cabin frame", (0.02, 0.02, 0.022), roughness=0.4))
    box("Tour boat roof", (x - 1.95, y - 8.6, level + 1.85), (x + 1.95, y + 8.6, level + 1.95),
        material("Roof glass", (0.01, 0.012, 0.015), roughness=0.05))
    bm = bmesh.new()
    z0, z1 = level + 0.85, level + 1.72
    for side in (-1, 1):
        px = x + side * 1.87
        q = y - 8.3
        while q + 1.1 < y + 8.4:
            bm.faces.new([bm.verts.new(v) for v in ((px, q, z0), (px, q + 1.1, z0), (px, q + 1.1, z1), (px, q, z1))])
            q += 1.25
    for end in (-1, 1):
        py = y + end * 8.52
        for q in (-1.6, -0.5, 0.6):
            bm.faces.new([bm.verts.new(v) for v in ((x + q, py, z0), (x + q + 1.0, py, z0), (x + q + 1.0, py, z1), (x + q, py, z1))])
    mesh = bpy.data.meshes.new("Tour boat windows")
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.append(glowing("Cabin light", (1.0, 0.72, 0.45), 0.4))
    o = bpy.data.objects.new("Tour boat windows", mesh)
    bpy.context.scene.collection.objects.link(o)


def sloep(level, x, y, rnd, materials):
    """A small open boat moored at the quay, people sitting in it."""
    m = material("Sloep", (0.01, 0.04, 0.025), roughness=0.3, **{"Coat Weight": 0.5})
    nodes, links = m.node_tree.nodes, m.node_tree.links
    deck = nodes.new("ShaderNodeBsdfPrincipled")
    deck.inputs["Base Color"].default_value = (0.12, 0.06, 0.03, 1)
    deck.inputs["Roughness"].default_value = 0.5
    geometry = nodes.new("ShaderNodeNewGeometry")
    up = nodes.new("ShaderNodeSeparateXYZ")
    top = nodes.new("ShaderNodeMath")
    top.operation = 'GREATER_THAN'
    top.inputs[1].default_value = 0.7
    mix = nodes.new("ShaderNodeMixShader")
    links.new(geometry.outputs["Normal"], up.inputs["Vector"])
    links.new(up.outputs["Z"], top.inputs[0])
    links.new(top.outputs["Value"], mix.inputs["Fac"])
    links.new(nodes["Principled BSDF"].outputs["BSDF"], mix.inputs[1])
    links.new(deck.outputs["BSDF"], mix.inputs[2])
    links.new(mix.outputs["Shader"], nodes["Material Output"].inputs["Surface"])
    solid("Sloep", (x - 1.1, y - 3.3, level - 0.35), (x + 1.1, y + 3.3, level + 0.4), m, 0.35)
    for i, (dx, dy) in enumerate(((-0.45, -1.6), (0.45, -1.4), (-0.45, 0.6), (0.45, 0.9), (0.0, 2.2))):
        o = person(f"Boater {i + 1}", rnd, materials, sitting=True)
        o.location = (x + dx, y + dy, level + 0.4)
        o.rotation_euler = (0, 0, math.radians(rnd.uniform(0, 360)))
    bpy.ops.mesh.primitive_uv_sphere_add(radius=0.06, location=(x, y - 0.4, level + 0.75))
    bpy.context.object.data.materials.append(glowing("Boat lamp", (1.0, 0.7, 0.4), 30.0))
    lamp = bpy.data.lights.new("Boat lamp", 'POINT')
    lamp.energy = 60
    lamp.color = (1.0, 0.7, 0.4)
    lamp.shadow_soft_size = 0.1
    o = bpy.data.objects.new("Boat lamp", lamp)
    o.location = (x, y - 0.4, level + 0.9)
    bpy.context.scene.collection.objects.link(o)


def visitors(level, close, boat=None, tour=(-8.0, 30.0)):
    """Onlookers on the quays, a tour boat further along, and a small boat
    with people in it beside the striders, on their left as the camera
    sees them."""
    rnd = random.Random(SEED + 1)
    materials = people_materials()
    onlookers(level, rnd, materials)
    tour_boat(level, *tour)
    x, y = boat or ((1.0, 10.0) if close else (-6.5, 2.0))
    sloep(level, x, y, rnd, materials)


UPLIGHTS = (
    ((1.0, 0.15, 0.1), "Red", 1.0),
    ((0.1, 1.0, 0.15), "Green", 0.85),
    ((0.15, 0.2, 1.0), "Blue", 1.0),
    ((1.0, 0.55, 0.1), "Amber", 0.9),
)


def uplight(at, target, color, name, energy, lens_radius=0.06):
    turn = (target - at).to_track_quat('-Z', 'Y').to_euler()
    bpy.ops.mesh.primitive_circle_add(radius=lens_radius, vertices=16, fill_type='NGON', location=at)
    lens = bpy.context.object
    lens.name = f"Lens {name}"
    lens.rotation_euler = turn
    lens.data.materials.append(glowing(f"Lens {name}", color, 50.0))
    spot = bpy.data.lights.new(f"Uplight {name}", 'SPOT')
    spot.energy = energy
    spot.color = color
    spot.spot_size = math.radians(90)
    spot.spot_blend = 0.85
    spot.shadow_soft_size = 0.5
    light = bpy.data.objects.new(f"Uplight {name}", spot)
    light.location = at + (target - at).normalized() * 0.01
    light.rotation_euler = turn
    bpy.context.scene.collection.objects.link(light)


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
        uplight(at, target, color, name, UPLIGHT * intensity)


def swarm(collection, objects, centre, level, top, reach, close, along=None, layout=SWARM, eyed=False, loop=None, feet_at=(),
          placed=None, coloured=False):
    """Small striders floating in a loose cluster, each an instance of the
    one built, turned its own way, bobbing in its own time, with one
    coloured light under its middle, or eyes on its head shining down
    ahead of it. Close up, the cluster floats near the
    east quay, so the quay and its bollards stand beside it for scale.
    `placed`, each one's place in metres instead, its x and its y from the
    bridge's middle, and its turn; its foot LEDs then its own colour, as
    they are if `coloured`."""
    for o in objects:
        collection.objects.link(o)
        bpy.context.scene.collection.objects.unlink(o)
    collection.instance_offset = (centre.x, centre.y, level)
    bpy.context.view_layer.layer_collection.children[collection.name].exclude = True
    scale = SWARM_HEIGHT / (top - level)
    spacing = 1.7 * reach * scale
    if close:
        centre = centre + Vector((CANAL - 1.7 * spacing - reach * scale - 0.8 - centre.x, 0, 0))
    if along is not None:
        centre = Vector((centre.x, along, centre.z))
    for i, (u, v, turn) in enumerate(placed or layout):
        x, y = (u, BRIDGE_AT + v) if placed else (centre.x + u * spacing, centre.y + v * spacing)
        one = bpy.data.objects.new(f"Strider {i + 1}", None)
        one.instance_type = 'COLLECTION'
        one.instance_collection = collection
        one.location = (x, y, level)
        one.scale = (scale, scale, scale)
        bpy.context.scene.collection.objects.link(one)
        bob(one, level, phase=i * 1.7, loop=loop)
        one.driver_add("rotation_euler", 2).driver.expression = f"{math.radians(turn):.4f}"
        if eyed:
            eyes(one, scale, i, feet_at, SWARM_COLOURS[i % len(SWARM_COLOURS)][0] if placed or coloured else None)
            continue
        color, name = SWARM_COLOURS[i % len(SWARM_COLOURS)]
        uplight(Vector((x, y, level - LIGHT_DEPTH)), Vector((x, y, level + SWARM_HEIGHT * 0.6)),
                color, f"{name} {i + 1}", SWARM_LIGHT, lens_radius=0.04)
    if placed:
        centre = Vector((sum(x for x, _, _ in placed) / len(placed),
                         BRIDGE_AT + sum(y for _, y, _ in placed) / len(placed), centre.z))
    return spacing, centre


def searching(layout):
    """The same places, each strider turned to face straight out from the
    group's middle, as if searching."""
    mu = sum(u for u, _, _ in layout) / len(layout)
    mv = sum(v for _, v, _ in layout) / len(layout)
    return [(u, v, math.degrees(math.atan2(-(u - mu), v - mv))) for u, v, _ in layout]


def strider_places(cluster, spacing):
    return [Vector((cluster.x + u * spacing, cluster.y + v * spacing, cluster.z)) for u, v, _ in SWARM]


def feeding(count=FEEDERS):
    """Where each eyed strider floats, in spacings, and its turn: on a
    hexagonal grid round the middle, each nudged off it a little, so the
    spacing is uneven but none come close enough to touch whichever way
    they turn; each turned at random, then a little toward its
    neighbours, so some feed together."""
    rnd = random.Random(SEED + 7)
    grid = sorted(((a + b / 2) * FEED_PITCH, b * FEED_PITCH * math.sqrt(3) / 2)
                  for a in range(-4, 5) for b in range(-4, 5))
    grid.sort(key=lambda p: math.hypot(p[0] / 1.3, p[1]))
    places = []
    for u, v in grid:
        if len(places) == count:
            break
        for _ in range(20):
            p = (u + rnd.uniform(-FEED_JITTER, FEED_JITTER), v + rnd.uniform(-FEED_JITTER, FEED_JITTER))
            if all(math.hypot(p[0] - q[0], p[1] - q[1]) >= FEED_APART for q in places):
                places.append(p)
                break
    own = [rnd.uniform(-math.pi, math.pi) for _ in places]
    turns = []
    for i, (u, v) in enumerate(places):
        sx, sy = math.sin(own[i]), math.cos(own[i])
        for j, (p, q) in enumerate(places):
            if j != i and math.hypot(p - u, q - v) < 1.6 * FEED_PITCH:
                sx += FLOCKING * math.sin(own[j])
                sy += FLOCKING * math.cos(own[j])
        turns.append(math.degrees(math.atan2(sx, sy)))
    return tuple((u, v, t) for (u, v), t in zip(places, turns))


def eye_aims():
    """Each eye's place on the head and the point on the water it aims at,
    in metres from the strider's middle at the water line, its front +y."""
    return [(Vector((side * EYE_APART / 2, HEAD[1] + HEAD_SIZE[1] / 2 - 0.02, HEAD[2] - 0.02)),
             Vector((side * POOL[0], POOL[1], 0.0))) for side in (-1, 1)]


def brightness(colour):
    """How bright a light of this colour looks, for the same power."""
    return 0.2126 * colour[0] + 0.7152 * colour[1] + 0.0722 * colour[2]


def eyes(one, scale, index, feet_at=(), colour=None):
    """A small pale head at the front of the body, with two warm white
    lamps standing out of it in short housings, shining forward and down
    onto the water ahead of the front legs, so the legs stand in their
    light and shadow the pools."""
    shell = bpy.data.materials.get("Head") or material("Head", (0.55, 0.56, 0.58), metallic=0.8, roughness=0.3)
    dark = bpy.data.materials.get("Housing") or material("Housing", (0.02, 0.02, 0.022), metallic=0.6, roughness=0.35)
    lens = bpy.data.materials.get("Eye") or glowing("Eye", EYE_COLOUR, 60.0)

    def hang(o, at):
        o.parent = one
        o.location = at / scale
        o.scale = (1 / scale,) * 3

    bpy.ops.mesh.primitive_uv_sphere_add(segments=24, ring_count=12, radius=1.0)
    head = bpy.context.object
    head.name = f"Head {index + 1}"
    head.scale = Vector(HEAD_SIZE) / 2 / scale
    head.data.materials.append(shell)
    bpy.ops.object.shade_smooth()
    head.parent = one
    head.location = Vector(HEAD) / scale
    for k, (at, aim) in enumerate(eye_aims()):
        turn = (aim - at).to_track_quat('-Z', 'Y').to_euler()
        ahead = (aim - at).normalized()
        bpy.ops.mesh.primitive_cylinder_add(vertices=20, radius=EYE_RADIUS + 0.008, depth=0.07)
        housing = bpy.context.object
        housing.name = f"Eye housing {index + 1}{'LR'[k]}"
        housing.data.materials.append(shell)
        hang(housing, at + ahead * 0.005)
        housing.rotation_euler = turn
        bpy.ops.mesh.primitive_circle_add(radius=EYE_RADIUS, vertices=20, fill_type='NGON')
        disc = bpy.context.object
        disc.name = f"Eye {index + 1}{'LR'[k]}"
        disc.data.materials.append(lens)
        hang(disc, at + ahead * 0.041)
        disc.rotation_euler = turn
        spot = bpy.data.lights.new(f"Eye {index + 1}{'LR'[k]}", 'SPOT')
        spot.energy = EYE_POWER
        spot.color = EYE_COLOUR
        spot.spot_size = EYE_BEAM
        spot.spot_blend = 0.3
        spot.shadow_soft_size = EYE_RADIUS
        light = bpy.data.objects.new(spot.name, spot)
        bpy.context.scene.collection.objects.link(light)
        hang(light, at + ahead * 0.045)
        light.rotation_euler = turn
    torso = Vector((0, 0, FOOT_AIM * SWARM_HEIGHT))
    colour = colour or FOOT_COLOUR
    stronger = brightness(FOOT_COLOUR) / brightness(colour)
    led = glowing(f"Foot LED {index + 1}", colour, 40.0 * stronger)
    for k, foot in enumerate(feet_at):
        at = foot + Vector((0, 0, 0.03))
        turn = (torso - at).to_track_quat('-Z', 'Y').to_euler()
        ahead = (torso - at).normalized()
        bpy.ops.mesh.primitive_cylinder_add(vertices=16, radius=0.016, depth=0.06)
        tube = bpy.context.object
        tube.name = f"Foot LED housing {index + 1}.{k + 1}"
        tube.data.materials.append(dark)
        hang(tube, at - ahead * 0.03)
        tube.rotation_euler = turn
        bpy.ops.mesh.primitive_circle_add(radius=0.012, vertices=16, fill_type='NGON')
        lens = bpy.context.object
        lens.name = f"Foot LED {index + 1}.{k + 1}"
        lens.data.materials.append(led)
        hang(lens, at + ahead * 0.001)
        lens.rotation_euler = turn
        spot = bpy.data.lights.new(f"Foot LED {index + 1}.{k + 1}", 'SPOT')
        spot.energy = FOOT_POWER * stronger
        spot.color = colour
        spot.spot_size = FOOT_BEAM
        spot.spot_blend = 0.5
        spot.shadow_soft_size = 0.01
        light = bpy.data.objects.new(spot.name, spot)
        bpy.context.scene.collection.objects.link(light)
        hang(light, at + ahead * 0.005)
        light.rotation_euler = turn


def lycra(name, through):
    """Thin white stretch fabric: `through` of the light falling on it
    shines out of its other side."""
    m = material(name, (0.85, 0.85, 0.85), roughness=0.9, **{"Sheen Weight": 0.3})
    nodes, links = m.node_tree.nodes, m.node_tree.links
    back = nodes.new("ShaderNodeBsdfTranslucent")
    back.inputs["Color"].default_value = (0.9, 0.9, 0.9, 1)
    mix = nodes.new("ShaderNodeMixShader")
    mix.inputs["Fac"].default_value = through
    links.new(nodes["Principled BSDF"].outputs["BSDF"], mix.inputs[1])
    links.new(back.outputs["BSDF"], mix.inputs[2])
    links.new(mix.outputs["Shader"], nodes["Material Output"].inputs["Surface"])
    return m


def canopy(level, cluster, spacing, half):
    """A lycra hexagon stretched flat in a horizontal hoop over the swarm,
    tied in by its corners, its edges drawn in between them; the hoop on
    six legs standing on floats."""
    places = strider_places(cluster, spacing)
    radius = max((p - cluster).length for p in places) + half + MARGIN
    middle = Vector((cluster.x, cluster.y, level + SWARM_HEIGHT + LIFT))
    metal = material("Hoop", (0.6, 0.6, 0.62), metallic=0.9, roughness=0.35)
    bpy.ops.mesh.primitive_torus_add(major_radius=radius, minor_radius=0.06, major_segments=128,
                                     minor_segments=12, location=middle)
    bpy.context.object.name = "Canopy hoop"
    bpy.context.object.data.materials.append(metal)
    tied = radius - 0.25
    corners = [middle + Vector((tied * math.cos(math.radians(30 + 60 * k)),
                                tied * math.sin(math.radians(30 + 60 * k)), 0)) for k in range(6)]
    rim = []
    for k in range(6):
        a, b = corners[k], corners[(k + 1) % 6]
        inward = (middle - (a + b) / 2).normalized() * SAG * (b - a).length
        for i in range(16):
            t = i / 16
            rim.append(a + (b - a) * t + inward * 4 * t * (1 - t))
    rings = 24
    bm = bmesh.new()
    grid = [[bm.verts.new(middle + (p - middle) * r / rings) for p in rim] for r in range(1, rings + 1)]
    hub = bm.verts.new(middle)
    n = len(rim)
    for i in range(n):
        bm.faces.new((hub, grid[0][i], grid[0][(i + 1) % n]))
    for r in range(rings - 1):
        for i in range(n):
            j = (i + 1) % n
            bm.faces.new((grid[r][i], grid[r + 1][i], grid[r + 1][j], grid[r][j]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    for light in bpy.data.lights:
        if light.name.startswith("Uplight"):
            light.shadow_soft_size = LED
    mesh_object("Canopy", bm, lycra("Canopy lycra", THROUGH))
    afloat = material("Canopy float", (0.05, 0.05, 0.055), roughness=0.5)
    for c in corners:
        ring = middle + (c - middle).normalized() * radius
        tube_between("Canopy tie", c, ring, 0.012, metal)
        foot = Vector((ring.x, ring.y, level + 0.1))
        tube_between("Canopy leg", ring, foot, 0.03, metal)
        bpy.ops.mesh.primitive_cylinder_add(vertices=24, radius=0.3, depth=0.35, location=(foot.x, foot.y, level))
        bpy.context.object.name = "Canopy float"
        bpy.context.object.data.materials.append(afloat)
    return radius


def wake(cluster, spacing):
    """A boat passing along BOAT_LANE: as its wake reaches each strider, the
    strider rolls and heaves with it, then settles."""
    for i, p in enumerate(strider_places(cluster, spacing)):
        one = bpy.data.objects[f"Strider {i + 1}"]
        passing = (p.y - BOAT_FROM) / BOAT_SPEED + abs(p.x - BOAT_LANE) / WAKE_SPEED
        at, decay, turn = 1 + passing * FPS, WAKE_DECAY * FPS, 2 * math.pi / (PITCH * FPS)
        swell = f"exp(-pow((frame-{at:.1f})/{decay:.1f},2))*sin((frame-{at:.1f})*{turn:.5f})"
        for index, share in ((1, 1.0), (0, 0.35)):
            d = one.animation_data.drivers.find("rotation_euler", index=index).driver
            d.expression += f"+{ROCK * share:.4f}*{swell}"
        d = one.animation_data.drivers.find("location", index=2).driver
        d.expression += f"+0.04*{swell}"


def sail(level):
    """The small boat with its people and lamp, moving along BOAT_LANE."""
    hull = bpy.data.objects["Sloep"].location
    keel = bpy.data.objects.new("Passing boat", None)
    keel.location = (hull.x, hull.y, 0)
    bpy.context.scene.collection.objects.link(keel)
    for o in list(bpy.data.objects):
        lamp = o.type == 'MESH' and o.data.materials and o.data.materials[0].name.startswith("Boat lamp")
        if o.name.startswith(("Sloep", "Boater", "Boat lamp")) or lamp:
            o.parent = keel
            o.location -= keel.location
    keel.keyframe_insert("location", index=1, frame=1)
    keel.location.y += BOAT_SPEED * CANOPY_SECONDS
    keel.keyframe_insert("location", index=1, frame=CANOPY_SECONDS * FPS)
    for key in keel.animation_data.action.fcurves[0].keyframe_points:
        key.interpolation = 'LINEAR'


# Views of the swarm under its canopy, from the cluster's middle `c`, the
# striders' spacing `s` and the water level `w`.
CANOPY_VIEWS = {
    # From high on the west quay's houses: the canopy glowing over the swarm.
    "cover": lambda c, s, w: ((c.x - 3.4 * s, c.y - 4.6 * s, w + 10.0), Vector((c.x + 0.3 * s, c.y + 0.4 * s, w + 0.6)), 24),
    # A passer-by on the west quay looking across at it and the far quay,
    # before the boat comes by.
    "street": lambda c, s, w: ((-CANAL - 1.0, c.y - 1.8 * s, w + QUAY_HEIGHT + 1.65),
                               Vector((c.x + 0.4 * s, c.y + 0.4 * s, w + 1.4)), 28),
    # From a window over the east quay as the boat goes by on the far side.
    "movie": lambda c, s, w: ((c.x + 1.2 * s, c.y - 4.4 * s, w + 6.0), Vector((c.x - 0.7 * s, c.y + 0.3 * s, w + 0.6)), 26),
}


def bollards(level):
    """Amsterdammertjes: dark red-brown posts about 0.9 m tall, a pace
    apart along both quay edges."""
    bm = bmesh.new()
    z = level + QUAY_HEIGHT
    y = CANAL_FROM
    while y < CANAL_TO:
        if abs(y - BRIDGE_AT) > 6:
            for side in (-1, 1):
                x = side * (CANAL + 0.35)
                made = bmesh.ops.create_cone(bm, cap_ends=True, segments=16, radius1=0.065,
                                             radius2=0.055, depth=0.82)
                bmesh.ops.translate(bm, verts=made["verts"], vec=(x, y, z + 0.41))
                made = bmesh.ops.create_uvsphere(bm, u_segments=16, v_segments=8, radius=0.07)
                bmesh.ops.translate(bm, verts=made["verts"], vec=(x, y, z + 0.84))
        y += 1.6
    mesh = bpy.data.meshes.new("Amsterdammertjes")
    bm.to_mesh(mesh)
    bm.free()
    for f in mesh.polygons:
        f.use_smooth = True
    mesh.materials.append(material("Amsterdammertje", (0.12, 0.02, 0.012), roughness=0.45))
    o = bpy.data.objects.new("Amsterdammertjes", mesh)
    bpy.context.scene.collection.objects.link(o)


def close_camera(scene, centre, level, spacing):
    """Low over the water, a pace from the nearest striders, looking
    across them at the quay."""
    data = bpy.data.cameras.new("Close camera")
    data.lens = 22
    data.dof.use_dof = True
    data.dof.aperture_fstop = 4
    cam = bpy.data.objects.new("Close camera", data)
    scene.collection.objects.link(cam)
    cam.location = (centre.x - 0.9 * spacing, centre.y - 2.2 * spacing, level + 0.45)
    look = Vector((centre.x + 0.9 * spacing, centre.y + 1.5 * spacing, level + 1.3))
    data.dof.focus_distance = (Vector((centre.x - 1.0 * spacing, centre.y - 0.6 * spacing, level + 0.7)) - cam.location).length
    cam.rotation_euler = (look - cam.location).to_track_quat('-Z', 'Y').to_euler()
    return cam


def elm(bm, rnd, base):
    """A bare elm, as they stand along Amsterdam's canals in winter: a
    trunk forking low into a few limbs that rise and spread like a vase,
    dividing on into fine twigs."""
    def branch(at, way, length, radius, depth):
        tip = at + way * length
        rotation = way.to_track_quat('Z', 'Y').to_matrix().to_4x4()
        bmesh.ops.create_cone(bm, cap_ends=False, segments=6, radius1=radius, radius2=radius * 0.72,
                              depth=length, matrix=Matrix.Translation((at + tip) / 2) @ rotation)
        if depth == 0:
            return
        for k in range(rnd.choice((2, 2, 3))):
            spin = rnd.uniform(0, 2 * math.pi) if depth < 5 else 2 * math.pi * k / 3 + rnd.uniform(-0.4, 0.4)
            out = Vector((math.cos(spin), math.sin(spin), 0))
            lean = rnd.uniform(0.35, 0.75) if depth >= 4 else rnd.uniform(0.3, 1.0)
            new = (way * (1 - lean) + out * lean + Vector((0, 0, rnd.uniform(0.0, 0.25)))).normalized()
            branch(tip, new, length * rnd.uniform(0.66, 0.8), radius * 0.62, depth - 1)
    branch(base, Vector((rnd.uniform(-0.05, 0.05), rnd.uniform(-0.05, 0.05), 1)).normalized(),
           rnd.uniform(2.8, 3.6), 0.24, 6)


def elms(level):
    """Rows of bare elms along both quays, a few metres in from the edge."""
    rnd = random.Random(SEED + 7)
    bm = bmesh.new()
    z = level + QUAY_HEIGHT
    y = CANAL_FROM + 3
    while y < CANAL_TO:
        if abs(y - BRIDGE_AT) > 8:
            for side in (-1, 1):
                elm(bm, rnd, Vector((side * (CANAL + ELM_FROM_EDGE), y + rnd.uniform(-1, 1), z)))
        y += ELM_SPACING
    mesh = bpy.data.meshes.new("Elms")
    bm.to_mesh(mesh)
    bm.free()
    for f in mesh.polygons:
        f.use_smooth = True
    mesh.materials.append(material("Wet bark", (0.018, 0.016, 0.014), roughness=0.35))
    o = bpy.data.objects.new("Elms", mesh)
    bpy.context.scene.collection.objects.link(o)


def houseboat(level, x, y, length, rnd, name):
    """A houseboat moored at the quay: a long dark steel hull, a cabin on
    it with a band of windows, some lit, under a flat roof."""
    hull = material("Houseboat hull", (0.012, 0.016, 0.018), roughness=0.35, **{"Coat Weight": 0.3})
    cabin = material(f"{name} cabin", rnd.choice(((0.05, 0.07, 0.05), (0.09, 0.05, 0.03), (0.06, 0.06, 0.07))),
                     roughness=0.6)
    half = length / 2
    solid(f"{name} hull", (x - 2.1, y - half, level - 0.6), (x + 2.1, y + half, level + 0.5), hull, 0.15)
    box(f"{name} cabin", (x - 1.85, y - half + 0.8, level + 0.5), (x + 1.85, y + half - 0.8, level + 2.6), cabin)
    box(f"{name} roof", (x - 2.0, y - half + 0.6, level + 2.6), (x + 2.0, y + half - 0.6, level + 2.75),
        material("Houseboat roof", (0.02, 0.02, 0.02), roughness=0.4))
    lit = glowing("Houseboat window", (1.0, 0.6, 0.3), 1.0)
    dark = material("Dark glass", (0.005, 0.005, 0.006), roughness=0.04)
    q = y - half + 1.4
    while q + 1.3 < y + half - 1.2:
        glass = lit if rnd.random() < 0.45 else dark
        for side in (-1, 1):
            box(f"{name} window", (x + side * 1.86 - 0.02, q, level + 1.1), (x + side * 1.86 + 0.02, q + 1.3, level + 2.2),
                glass)
        q += 1.9


def amsterdam(level):
    """What makes the canal Amsterdam's beyond its gabled houses and
    bridge: elms and houseboats."""
    elms(level)
    rnd = random.Random(SEED + 11)
    for i, (x, y, length) in enumerate(((CANAL - 2.3, 21.0, 17.0), (CANAL - 2.3, -32.0, 15.0),
                                        (-(CANAL - 2.3), -14.0, 18.0), (CANAL - 2.3, 1.0, 16.0))):
        houseboat(level, x, y, length, rnd, f"Houseboat {i + 1}")


def photo_facade(level, path, side, y0, front_height):
    """A row of real canal-house fronts from a straightened daylight photo,
    standing in the west (`side` -1) or east row along y from `y0`: the
    photo gives only their colour, lit like the rest by the street lamps,
    and their panes (white in `path`'s -panes image, lit rooms whiter) are
    glass or lit rooms instead of the day's reflections. Returns how far
    along it reaches."""
    photo_image = bpy.data.images.load(path)
    width, height = (n / PHOTO_PPM for n in photo_image.size)
    front = side * (CANAL + STREET - 0.1)
    span = (y0, y0 + width)
    for o in list(bpy.data.objects):
        if o.name.startswith("West " if side < 0 else "East ") and o.type == 'MESH':
            w = max(v.co.x for v in o.data.vertices)
            middle = o.location.y + (w / 2 if side < 0 else -w / 2)
            if span[0] < middle < span[1]:
                bpy.data.objects.remove(o, do_unlink=True)
    m = bpy.data.materials.new("Photo facade")
    m.use_nodes = True
    m.blend_method = 'HASHED'
    nodes, links = m.node_tree.nodes, m.node_tree.links
    wall = nodes["Principled BSDF"]
    wall.inputs["Roughness"].default_value = 0.8
    photo = nodes.new("ShaderNodeTexImage")
    photo.image = photo_image
    panes = nodes.new("ShaderNodeTexImage")
    panes.image = bpy.data.images.load(path.replace(".png", "-panes.png"))
    panes.image.colorspace_settings.name = 'Non-Color'
    darker = nodes.new("ShaderNodeMix")
    darker.data_type = 'RGBA'
    darker.blend_type = 'MULTIPLY'
    darker.inputs["Factor"].default_value = 1.0
    darker.inputs["B"].default_value = (0.7, 0.7, 0.7, 1)
    links.new(photo.outputs["Color"], darker.inputs["A"])
    links.new(darker.outputs["Result"], wall.inputs["Base Color"])
    glass = nodes.new("ShaderNodeBsdfPrincipled")
    glass.inputs["Base Color"].default_value = (0.005, 0.005, 0.006, 1)
    glass.inputs["Roughness"].default_value = 0.05
    room = nodes.new("ShaderNodeEmission")
    room.inputs["Color"].default_value = (1.0, 0.58, 0.28, 1)
    room.inputs["Strength"].default_value = 1.0
    is_pane, is_lit = nodes.new("ShaderNodeMath"), nodes.new("ShaderNodeMath")
    for node, edge in ((is_pane, 0.25), (is_lit, 0.75)):
        node.operation = 'GREATER_THAN'
        node.inputs[1].default_value = edge
        links.new(panes.outputs["Color"], node.inputs[0])
    window = nodes.new("ShaderNodeMixShader")
    links.new(is_lit.outputs["Value"], window.inputs["Fac"])
    links.new(glass.outputs["BSDF"], window.inputs[1])
    links.new(room.outputs["Emission"], window.inputs[2])
    face = nodes.new("ShaderNodeMixShader")
    links.new(is_pane.outputs["Value"], face.inputs["Fac"])
    links.new(wall.outputs["BSDF"], face.inputs[1])
    links.new(window.outputs["Shader"], face.inputs[2])
    clear = nodes.new("ShaderNodeBsdfTransparent")
    cut = nodes.new("ShaderNodeMixShader")
    links.new(photo.outputs["Alpha"], cut.inputs["Fac"])
    links.new(clear.outputs["BSDF"], cut.inputs[1])
    links.new(face.outputs["Shader"], cut.inputs[2])
    links.new(cut.outputs["Shader"], nodes["Material Output"].inputs["Surface"])
    z = level + QUAY_HEIGHT
    ends = (y0, y0 + width) if side < 0 else (y0 + width, y0)
    mesh = bpy.data.meshes.new("Photo facade")
    mesh.from_pydata([(front, ends[0], z), (front, ends[1], z), (front, ends[1], z + height),
                      (front, ends[0], z + height)], [], [(0, 1, 2, 3)])
    uv = mesh.uv_layers.new()
    for loop, coords in zip(uv.data, ((0, 0), (1, 0), (1, 1), (0, 1))):
        loop.uv = coords
    mesh.materials.append(m)
    o = bpy.data.objects.new("Photo facade", mesh)
    bpy.context.scene.collection.objects.link(o)
    backing = bpy.data.materials.get("Facade backing") or material("Facade backing", (0.03, 0.02, 0.018), roughness=0.9)
    deep = side * (CANAL + STREET + 10)
    box("Facade backing", (min(front + side * 0.05, deep), y0, z), (max(front + side * 0.05, deep), y0 + width, z + front_height),
        backing)
    return y0 + width


def photo_rows(level):
    """The photographed fronts along both quays, where the views see them,
    if scripts/blender/facades.py has made them."""
    folder = os.path.join(FOLDER, "facades")
    for row, side in (("West", -1), ("East", 1)):
        y = PHOTO_FROM
        for name, front_height in PHOTO_ROWS[row]:
            path = os.path.join(folder, f"{name}.png")
            if not os.path.exists(path):
                print(f"No {path}: run scripts/blender/facades.py for the photographed fronts")
                return
            y = photo_facade(level, path, side, y, front_height)


def facade_wash(level):
    """A soft warm light on both rows of house fronts, as from the street
    before them, so their brick and trim show at night while the canal
    stays dark: broad panels a few metres out from the fronts, low over
    the street, facing them, lighting only the houses."""
    z = level + QUAY_HEIGHT + 4.0
    length, y = 20.0, CANAL_FROM
    while y < CANAL_TO:
        for side in (-1, 1):
            wash = bpy.data.lights.new("Facade wash", 'AREA')
            wash.shape = 'RECTANGLE'
            wash.size, wash.size_y = 6.0, length
            wash.energy = FACADE_WASH * length
            wash.color = (1.0, 0.78, 0.55)
            wash.spread = math.radians(100)
            o = bpy.data.objects.new("Facade wash", wash)
            o.location = (side * (CANAL + STREET - 4.0), y + length / 2, z)
            o.rotation_euler = (0, math.radians(-90 * side), 0)
            o.visible_camera = False
            bpy.context.scene.collection.objects.link(o)
        y += length


def winter(scene, level):
    """A winter's night under low cloud: the sky a dull glow of the city's
    light on the cloud, and the faintest mist over the canal, enough to
    show a halo round a lamp."""
    ramp = next(n for n in scene.world.node_tree.nodes if n.type == 'VALTORGB')
    stops = ramp.color_ramp.elements
    stops[0].color = (0.07, 0.045, 0.032, 1)
    stops[1].position = 0.6
    stops[1].color = (0.03, 0.022, 0.02, 1)
    m = bpy.data.materials.new("Mist")
    m.use_nodes = True
    nodes = m.node_tree.nodes
    nodes.remove(nodes["Principled BSDF"])
    mist = nodes.new("ShaderNodeVolumePrincipled")
    mist.inputs["Color"].default_value = (0.8, 0.8, 0.82, 1)
    mist.inputs["Density"].default_value = MIST
    mist.inputs["Anisotropy"].default_value = 0.6
    m.node_tree.links.new(mist.outputs["Volume"], nodes["Material Output"].inputs["Volume"])
    o = box("Mist", (-CANAL - STREET - 5, CANAL_FROM, level + 0.05), (CANAL + STREET + 5, CANAL_TO, level + 30), m)
    o.visible_shadow = False


def dim(scene, by):
    """The canal's lights turned down `by`, all but the striders' own,
    and the moon out; the windows lower still."""
    for light in bpy.data.lights:
        if light.name.startswith("Street lamp"):
            light.energy *= by
        if light.name.startswith("Moonlight"):
            light.energy = 0.0
    for m in bpy.data.materials:
        name = m.name.split(".")[0]
        if name in ("Lantern", "Bulb"):
            m.node_tree.nodes["Emission"].inputs["Strength"].default_value *= by
        if name in ("Lamplight", "Warm room", "Bright kitchen", "Television", "Houseboat window", "Photo facade",
                    "Cabin light"):
            m.node_tree.nodes["Emission"].inputs["Strength"].default_value *= by * EYES_WINDOWS
    scene.world.node_tree.nodes["Background"].inputs["Strength"].default_value *= by


def daylight(scene):
    """The same canal by day under winter cloud: the sky an even bright
    grey, the street lamps, lit windows and the wash on the fronts out;
    the striders' own lamps stay on, as they would."""
    ramp = next(n for n in scene.world.node_tree.nodes if n.type == 'VALTORGB')
    stops = ramp.color_ramp.elements
    stops[0].color = (0.62, 0.64, 0.67, 1)
    stops[1].position = 0.6
    stops[1].color = (0.5, 0.53, 0.58, 1)
    scene.world.node_tree.nodes["Background"].inputs["Strength"].default_value = DAY_SKY
    for light in bpy.data.lights:
        if light.name.startswith(("Street lamp", "Facade wash", "Moonlight")):
            light.energy = 0.0
    for m in bpy.data.materials:
        if m.name.split(".")[0] in ("Lantern", "Bulb", "Lamplight", "Warm room", "Bright kitchen", "Television",
                                    "Houseboat window", "Photo facade", "Cabin light"):
            m.node_tree.nodes["Emission"].inputs["Strength"].default_value = 0.0


def city_night(scene):
    """A city's night sky: dark blue overhead, glowing orange-brown low
    down from the streetlights, and a faint moon."""
    world = bpy.data.worlds.new("City night")
    world.use_nodes = True
    nodes, links = world.node_tree.nodes, world.node_tree.links
    background = nodes["Background"]
    background.inputs["Strength"].default_value = 1.0
    coordinates = nodes.new("ShaderNodeTexCoord")
    up = nodes.new("ShaderNodeSeparateXYZ")
    ramp = nodes.new("ShaderNodeValToRGB")
    stops = ramp.color_ramp.elements
    stops[0].position = 0.0
    stops[0].color = (0.05, 0.03, 0.02, 1)
    stops[1].position = 0.35
    stops[1].color = (0.004, 0.006, 0.014, 1)
    links.new(coordinates.outputs["Generated"], up.inputs["Vector"])
    links.new(up.outputs["Z"], ramp.inputs["Fac"])
    links.new(ramp.outputs["Color"], background.inputs["Color"])
    scene.world = world
    moon = bpy.data.lights.new("Moonlight", 'SUN')
    moon.energy = 0.3
    moon.color = (0.7, 0.75, 1.0)
    moon.angle = math.radians(10)
    light = bpy.data.objects.new("Moonlight", moon)
    light.location = (0, 0, 20)
    light.rotation_euler = (math.radians(30), math.radians(10), 0)
    scene.collection.objects.link(light)


def orbit_camera(scene, centre, height, frames):
    look = bpy.data.objects.new("Look", None)
    look.location = (centre.x, centre.y, centre.z + height * 0.3)
    scene.collection.objects.link(look)
    pivot = bpy.data.objects.new("Orbit", None)
    pivot.location = (centre.x, centre.y, centre.z)
    scene.collection.objects.link(pivot)
    data = bpy.data.cameras.new("Orbit camera")
    data.lens = 32
    data.dof.use_dof = True
    data.dof.focus_object = look
    data.dof.aperture_fstop = 5.6
    cam = bpy.data.objects.new("Orbit camera", data)
    scene.collection.objects.link(cam)
    cam.parent = pivot
    cam.location = (0, -CAMERA_DISTANCE, CAMERA_HEIGHT)
    track = cam.constraints.new('TRACK_TO')
    track.target = look
    pivot.rotation_euler = (0, 0, math.radians(-25))
    pivot.keyframe_insert("rotation_euler", index=2, frame=1)
    pivot.rotation_euler = (0, 0, math.radians(-25 + 360))
    pivot.keyframe_insert("rotation_euler", index=2, frame=frames + 1)
    for curve in pivot.animation_data.action.fcurves:
        for key in curve.keyframe_points:
            key.interpolation = 'LINEAR'
    return cam


def cover_camera(scene, centre, height, distance, eye, aside, drop):
    """From a boat on the canal, `eye` above the water and `aside` of
    `distance` to the left, looking along it past the piece to the bridge,
    tilted down by the slope `drop`."""
    data = bpy.data.cameras.new("Cover camera")
    data.lens = 28
    data.dof.use_dof = True
    data.dof.focus_distance = distance
    data.dof.aperture_fstop = 8
    cam = bpy.data.objects.new("Cover camera", data)
    scene.collection.objects.link(cam)
    cam.location = (centre.x - aside * distance, centre.y - distance, centre.z + eye)
    look = Vector((centre.x + 0.4 * aside * distance, centre.y + 2 * distance,
                   centre.z + eye + height * 0.4 - 3 * distance * drop))
    cam.rotation_euler = (look - cam.location).to_track_quat('-Z', 'Y').to_euler()
    return cam


def option(said, flag, default):
    return said[said.index(flag) + 1] if flag in said else default


def stone(name, colour, panel_width, panel_height, seam=(0.02, 0.02, 0.02), **inputs):
    """Cladding in panels on a wall in its object's y–z plane."""
    m = material(name, colour, **inputs)
    nodes, links = m.node_tree.nodes, m.node_tree.links
    p = nodes["Principled BSDF"]
    coordinates = nodes.new("ShaderNodeTexCoord")
    split = nodes.new("ShaderNodeSeparateXYZ")
    plane = nodes.new("ShaderNodeCombineXYZ")
    texture = nodes.new("ShaderNodeTexBrick")
    texture.offset = 0.0
    texture.inputs["Color1"].default_value = (*colour, 1)
    texture.inputs["Color2"].default_value = (*(c * 0.85 for c in colour), 1)
    texture.inputs["Mortar"].default_value = (*seam, 1)
    texture.inputs["Scale"].default_value = 1.0
    texture.inputs["Mortar Size"].default_value = 0.02
    texture.inputs["Brick Width"].default_value = panel_width
    texture.inputs["Row Height"].default_value = panel_height
    links.new(coordinates.outputs["Object"], split.inputs["Vector"])
    links.new(split.outputs["Y"], plane.inputs["X"])
    links.new(split.outputs["Z"], plane.inputs["Y"])
    links.new(plane.outputs["Vector"], texture.inputs["Vector"])
    links.new(texture.outputs["Color"], p.inputs["Base Color"])
    return m


def mesh_object(name, bm, mat):
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.append(mat)
    o = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(o)
    return o


def clear_east(level, y0, y1, houses_too=True, bank=1):
    """Take away what stands on the east quay (the west, bank -1) between y0
    and y1 that would hide the facade or light it: the houses there, and
    the street lamps."""
    for o in list(bpy.data.objects):
        x, y = o.location.x, o.location.y
        house = houses_too and o.name.startswith("East ") and y - 9 < y1 and y > y0
        lamp = CANAL < bank * x < CANAL + 1.5 and y0 - 6 < y < y1 + 6 and o.type in ('MESH', 'LIGHT') \
            and (o.name.startswith("Cylinder") or o.name.startswith("Street lamp"))
        if house or lamp:
            bpy.data.objects.remove(o, do_unlink=True)


def nemo(level):
    """A dark copper-clad wall like NEMO's: curving out toward the canal in
    plan and leaning out over the quay as it rises, as a ship's bow does."""
    y0, y1 = FACADE_FROM, FACADE_TO
    clear_east(level, y0, y1)
    bm = bmesh.new()
    z0, height = level + QUAY_HEIGHT, 22.0
    rows, columns = 12, 48
    grid = []
    for i in range(rows + 1):
        z = height * i / rows
        line = []
        for j in range(columns + 1):
            y = y0 + (y1 - y0) * j / columns
            bulge = 3.0 * math.cos(math.pi * (y - (y0 + y1) / 2) / (y1 - y0))
            line.append(bm.verts.new((FACADE_AT + 2.5 - bulge - 0.18 * z, y, z0 + z)))
        grid.append(line)
    for i in range(rows):
        for j in range(columns):
            bm.faces.new((grid[i][j], grid[i][j + 1], grid[i + 1][j + 1], grid[i + 1][j]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    for f in bm.faces:
        if f.normal.x > 0:
            f.normal_flip()
    o = mesh_object("NEMO wall", bm, stone(
        "Copper cladding", (0.075, 0.05, 0.035), 1.2, 3.0, metallic=0.75, roughness=0.42))
    solidify = o.modifiers.new("Thick", 'SOLIDIFY')
    solidify.thickness = 0.3
    for p in o.data.polygons:
        p.use_smooth = True


def museum(level):
    """A flat, light sandstone front like Het Scheepvaartmuseum's: a plinth,
    three storeys of tall windows, a cornice."""
    y0, y1 = FACADE_FROM, FACADE_TO
    clear_east(level, y0, y1)
    z0, height = level + QUAY_HEIGHT, 17.0
    x = FACADE_AT
    sandstone = stone("Sandstone", (0.5, 0.44, 0.34), 0.9, 0.45, seam=(0.3, 0.27, 0.22), roughness=0.85)
    box("Museum", (x, y0, z0), (x + 14, y1, z0 + height), sandstone)
    box("Museum cornice", (x - 0.6, y0 - 0.6, z0 + height - 1.0), (x + 14, y1 + 0.6, z0 + height - 0.4), sandstone)
    box("Museum plinth", (x - 0.3, y0, z0), (x + 14, y1, z0 + 1.2), sandstone)
    bm = bmesh.new()
    glass = material("Museum glass", (0.01, 0.012, 0.015), roughness=0.08)
    bays = int((y1 - y0) / 3.2)
    for storey, (z, h) in enumerate(((2.2, 2.6), (6.4, 3.0), (10.8, 3.0))):
        for k in range(bays):
            y = y0 + (y1 - y0) * (k + 0.5) / bays
            v = [bm.verts.new((x - 0.02, y + dy, z0 + z + dz)) for dy, dz in ((-0.65, 0), (0.65, 0), (0.65, h), (-0.65, h))]
            bm.faces.new(v)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh_object("Museum windows", bm, glass)


def scrim(level):
    """A free-standing white projection screen on the east quay, in front
    of the houses, stretched in a black truss frame."""
    y0, y1 = SCRIM_FROM, SCRIM_TO
    clear_east(level, y0, y1, houses_too=False)
    x, z0 = CANAL + 3.0, level + QUAY_HEIGHT
    bottom, top = 0.6, 0.6 + SCRIM_HEIGHT
    cloth = material("Scrim", (0.8, 0.8, 0.78), roughness=0.95)
    bm = bmesh.new()
    bm.faces.new([bm.verts.new(v) for v in ((x, y0, z0 + bottom), (x, y0, z0 + top),
                                            (x, y1, z0 + top), (x, y1, z0 + bottom))])
    mesh_object("Scrim", bm, cloth)
    truss = material("Black truss", (0.01, 0.01, 0.01), metallic=0.5, roughness=0.5)
    for y in (y0 - 0.15, y1 + 0.15):
        box("Scrim post", (x - 0.15, y - 0.15, z0), (x + 0.15, y + 0.15, z0 + top + 0.3), truss)
        box("Scrim foot", (x - 1.5, y - 0.4, z0), (x + 1.5, y + 0.4, z0 + 0.2), truss)
    for z in (bottom - 0.15, top + 0.15):
        box("Scrim beam", (x - 0.15, y0 - 0.15, z0 + z - 0.15), (x + 0.15, y1 + 0.15, z0 + z + 0.15), truss)


def hoop_light(level, centre, screen):
    return Vector((screen[3] * HOOP_LIGHT[0], centre.y + screen[2], level + HOOP_LIGHT[1]))


def hoop_centre(level, centre, screen):
    light = hoop_light(level, centre, screen)
    at = screen[3] * HOOP_AT
    along = light.y + (centre.y - light.y) * (at - light.x) / (centre.x - light.x)
    return Vector((at, along, level + QUAY_HEIGHT + HOOP_LIFT + screen[0]))


def hoop_inner(screen):
    """How far the lycra reaches from the middle where it reaches least:
    half-way along an edge, drawn in."""
    radius, corners = screen[:2]
    tied = radius - 0.25
    return tied * math.cos(math.pi / corners) - SAG * 2 * tied * math.sin(math.pi / corners)


def hoop(level, centre, screen):
    """A big aluminium hoop on a quay's edge facing its light, braced back
    to the street and clamped over the quay wall, a white lycra polygon
    stretched in it from its corner ties."""
    radius, sides, _, bank = screen
    middle = hoop_centre(level, centre, screen)
    facing = hoop_light(level, centre, screen) - middle
    facing.z = 0
    facing.normalize()
    across = Vector((-facing.y, facing.x, 0))
    clear_east(level, middle.y - radius, middle.y + radius, houses_too=False, bank=bank)
    metal = material("Hoop", (0.6, 0.6, 0.62), metallic=0.9, roughness=0.35)
    bpy.ops.mesh.primitive_torus_add(major_radius=radius, minor_radius=0.08, major_segments=96,
                                     minor_segments=12, location=middle)
    ring = bpy.context.object
    ring.name = "Hoop"
    ring.rotation_euler = facing.to_track_quat('Z', 'Y').to_euler()
    ring.data.materials.append(metal)

    def on_ring(angle, r=radius):
        return middle + across * r * math.cos(angle) + Vector((0, 0, r * math.sin(angle)))

    z0 = level + QUAY_HEIGHT
    for side in (-1, 1):
        foot = on_ring(math.radians(-90 + side * 25))
        tube_between("Hoop leg", foot, Vector((foot.x, foot.y, z0)), 0.06, metal)
        brace = on_ring(math.radians(side * 40))
        back = Vector((brace.x, brace.y, z0)) - facing * 3.5
        tube_between("Hoop brace", brace, back, 0.05, metal)
        box("Brace foot", (back.x - 0.5, back.y - 0.4, z0), (back.x + 0.5, back.y + 0.4, z0 + 0.15), metal)
        edge, outer = bank * (CANAL - 0.08), foot.x + bank * 0.4
        box("Quay clamp", (min(edge, outer), foot.y - 0.3, z0 - 0.6), (max(edge, outer), foot.y + 0.3, z0 + 0.1), metal)
    tie_at = radius - 0.25
    corners = [on_ring(math.radians(90 + 360 * k / sides), tie_at) for k in range(sides)]
    bm = bmesh.new()
    edge = []
    steps = 16
    for k in range(sides):
        a, b = corners[k], corners[(k + 1) % sides]
        inward = (middle - (a + b) / 2).normalized() * SAG * (b - a).length
        for i in range(steps):
            t = i / steps
            edge.append(bm.verts.new(a + (b - a) * t + inward * 4 * t * (1 - t)))
    hub = bm.verts.new(middle)
    for i in range(len(edge)):
        bm.faces.new((hub, edge[i], edge[(i + 1) % len(edge)]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    sheet = mesh_object("Lycra", bm, lycra("Lycra", 0.3))
    for f in sheet.data.polygons:
        f.use_smooth = True
    for c in corners:
        tube_between("Corner tie", c, middle + (c - middle).normalized() * radius, 0.012, metal)


def tube_between(name, a, b, radius, mat):
    bpy.ops.mesh.primitive_cylinder_add(vertices=12, radius=radius, depth=(b - a).length,
                                        location=(a + b) / 2)
    o = bpy.context.object
    o.name = name
    o.rotation_euler = (b - a).to_track_quat('Z', 'Y').to_euler()
    o.data.materials.append(mat)
    return o


def hoops(level, centre, facade):
    for screen in SCREENS[facade]:
        hoop(level, centre, screen)


FACADES = {"nemo": nemo, "museum": museum, "scrim": scrim, "hoop": hoops, "hoops": hoops}


def facade_plane(facade):
    return CANAL + 3.0 if facade == "scrim" else HOOP_AT if facade in SCREENS else FACADE_AT


def shadow_light(scene, level, centre, top, facade, frames, sweep, screen=None):
    """A hard theatre light on a small pontoon on the west side of the
    canal, low over the water, throwing the strider's shadow large across
    the canal onto the facade. Sweeping, it rides along the pontoon and
    back, so the shadow walks along the wall."""
    at = hoop_light(level, centre, screen) if screen else \
        Vector((SHADOW_LIGHT[0], centre.y + SHADOW_LIGHT[1], level + SHADOW_LIGHT[2]))
    middle = Vector((centre.x, centre.y, level + (top - level) * 0.45))
    reach = (facade_plane(facade) - at.x) / (middle.x - at.x)
    aim = bpy.data.objects.new("Shadow aim", None)
    aim.location = hoop_centre(level, centre, screen) if screen else at + (middle - at) * reach
    scene.collection.objects.link(aim)
    dark = material("Fixture", (0.02, 0.02, 0.022), metallic=0.6, roughness=0.4)
    rig = bpy.data.objects.new("Shadow rig", None)
    rig.location = at
    scene.collection.objects.link(rig)
    long = 2.4 + (SWEEP if sweep else 0)
    solid("Light pontoon", (at.x - 1.2, at.y - long, level - 0.3), (at.x + 1.2, at.y + long, level + 0.15),
                    material("Pontoon", (0.03, 0.03, 0.03), roughness=0.6), 0.05)
    spot = bpy.data.lights.new("Shadow light", 'SPOT')
    spot.energy = SCREEN_POWER if screen else SHADOW_POWER
    spot.color = SCREEN_COLOUR if screen else (1.0, 0.96, 0.9)
    if screen:
        spot.spot_size = 2 * math.atan(hoop_inner(screen) / (aim.location - at).length)
        spot.spot_blend = 0.03
    else:
        spot.spot_size = math.radians(55)
        spot.spot_blend = 0.25
    spot.shadow_soft_size = SHADOW_SOFTNESS
    light = bpy.data.objects.new("Shadow light", spot)
    scene.collection.objects.link(light)
    light.parent = rig
    track = light.constraints.new('TRACK_TO')
    track.target = aim
    bpy.ops.mesh.primitive_cylinder_add(vertices=24, radius=0.2, depth=0.5, location=(0, 0, 0))
    can = bpy.context.object
    can.name = "Shadow fixture"
    can.data.materials.append(dark)
    can.parent = rig
    can.visible_shadow = False
    can.constraints.new('TRACK_TO').target = aim
    bpy.ops.mesh.primitive_cylinder_add(vertices=24, radius=0.6, depth=0.3, location=(0, 0, -0.4))
    stand = bpy.context.object
    stand.data.materials.append(dark)
    stand.parent = rig
    stand.visible_shadow = False
    if sweep:
        rig.location.y = at.y - SWEEP
        rig.keyframe_insert("location", index=1, frame=1)
        rig.location.y = at.y + SWEEP
        rig.keyframe_insert("location", index=1, frame=frames)
    return at, aim.location


def shadow_camera(scene, level, light, wall, centre, eye=SHADOW_EYE):
    """From a boat further down the canal, the strider on the water before
    the facade and its shadow on it, the light off to the left."""
    data = bpy.data.cameras.new("Shadow camera")
    data.lens = 20
    data.dof.use_dof = True
    data.dof.focus_distance = (Vector(eye) + Vector((0, centre.y, level)) - centre).length
    data.dof.aperture_fstop = 8
    cam = bpy.data.objects.new("Shadow camera", data)
    scene.collection.objects.link(cam)
    cam.location = Vector(eye) + Vector((0, centre.y, level))
    look = centre.lerp(Vector((wall.x, wall.y, wall.z)), 0.45)
    look.z = level + 5.0
    cam.rotation_euler = (look - cam.location).to_track_quat('-Z', 'Y').to_euler()
    return cam


def swarm_bridge_camera(scene, level, cluster, spacing):
    """From a boat behind the swarm, looking along the canal past it into
    the bridge's arch."""
    data = bpy.data.cameras.new("Bridge camera")
    data.lens = 28
    data.dof.use_dof = True
    data.dof.focus_distance = 4.0 * spacing
    data.dof.aperture_fstop = 8
    cam = bpy.data.objects.new("Bridge camera", data)
    scene.collection.objects.link(cam)
    cam.location = (cluster.x + 1.2 * spacing, cluster.y - 4.0 * spacing, level + 1.8)
    look = Vector((cluster.x - 0.3 * spacing, cluster.y + 2.5, level + 1.1))
    cam.rotation_euler = (look - Vector(cam.location)).to_track_quat('-Z', 'Y').to_euler()
    return cam


def aimed(scene, name, at, look, lens, fstop=None):
    data = bpy.data.cameras.new(name)
    data.lens = lens
    if fstop:
        data.dof.use_dof = True
        data.dof.aperture_fstop = fstop
        data.dof.focus_distance = (look - at).length
    cam = bpy.data.objects.new(name, data)
    scene.collection.objects.link(cam)
    cam.location = at
    cam.rotation_euler = (look - at).to_track_quat('-Z', 'Y').to_euler()
    return cam


# Views of the swarm floating beside the east quay (--view), each placed
# from the cluster's middle `c`, the striders' spacing `s` and the water
# level `w`, so that people, posts or a boat stand near them for scale.
VIEWS = {
    # Standing at the quay's edge among the onlookers, looking down at the
    # striders floating just below.
    "quay": lambda c, s, w: ((CANAL + 0.8, c.y - 1.7 * s, w + QUAY_HEIGHT + 1.65),
                             Vector((c.x + 0.3 * s, c.y + 0.2 * s, w + 0.5)), 24, 8),
    # From a boat across the canal, level with them: the striders against
    # the quay wall, the people on it a head taller.
    "across": lambda c, s, w: ((c.x - 3.2 * s, c.y - 0.6 * s, w + 1.2),
                               Vector((c.x + 0.4 * s, c.y + 0.1 * s, w + 1.3)), 32, 8),
    # From the next bridge's railing, looking down on the whole cluster,
    # the quay and its people beside it.
    "above": lambda c, s, w: ((c.x - 1.6 * s, c.y - 3.4 * s, w + 5.5),
                              Vector((c.x + 0.4 * s, c.y + 0.2 * s, w + 0.3)), 26, None),
    # From a boat drifting past at the striders' feet, looking up through
    # them at the houses.
    "among": lambda c, s, w: ((c.x - 1.3 * s, c.y - 1.6 * s, w + 0.55),
                              Vector((c.x + 0.6 * s, c.y + 0.4 * s, w + 1.9)), 18, 5.6),
    # Right beside the nearest one, at a standing person's eye, its float
    # and light at the bottom of the frame, the others and the quay behind.
    "beside": lambda c, s, w: ((c.x - 0.2 * s, c.y - 1.9 * s, w + 1.7),
                               Vector((c.x + 0.4 * s, c.y + 0.1 * s, w + 0.7)), 20, 4),
    # Along the canal, the small boat with its people beside them and the
    # bridge's lights behind.
    "boat": lambda c, s, w: ((c.x - 1.4 * s, c.y - 3.0 * s, w + 1.1),
                             Vector((c.x + 0.1 * s, c.y + 1.5 * s, w + 1.0)), 28, 8),
}


def close_to_one(c, s, w):
    """Ahead of one strider and to its side, low over the water, looking
    at its head and the pools under it: the strider whose such place is
    clearest of the others."""
    places = [Vector((c.x + u * s, c.y + v * s, w)) for u, v, _ in feeding()]
    best = None
    for p, (_, _, turn) in zip(places, feeding()):
        spin = Matrix.Rotation(math.radians(turn), 3, 'Z')
        at = p + spin @ Vector((1.3, 3.1, 1.9))
        room = min((at - q).length for q in places if q is not p)
        if best is None or room > best[0]:
            best = (room, at, p + spin @ Vector((0.0, 1.0, 0.5)))
    return best[1], best[2], 28, 5.6


# Views of the eyed swarm (--eyes), from the cluster's middle `c`, the
# striders' spacing `s` and the water level `w`.
EYES_VIEWS = {
    # From the east quay among the onlookers, the swarm feeding in front
    # of the bridge, its front ones by the arch.
    "wide": lambda c, s, w: ((CANAL + 1.5, c.y - 10.0, w + QUAY_HEIGHT + 1.65),
                             Vector((c.x - 0.2 * s, c.y + 0.6 * s, w + 0.2)), 30, None),
    # From the bridge's parapet, looking down on the pools and the legs'
    # shadows in them.
    "bridge": lambda c, s, w: ((c.x - 1.5, BRIDGE_AT - 4.3, w + max(4.4, BRIDGE_HEIGHT + 1.4) + 1.6),
                               Vector((c.x + 0.2 * s, c.y - 0.25 * s, w)), 16, None),
    "close": close_to_one,
    # From the east quay, low, across the five to the photographed fronts
    # on the far quay and the bridge.
    "across": lambda c, s, w: ((CANAL + 0.8, c.y - 4.5, w + QUAY_HEIGHT + 1.65),
                               Vector((c.x - 3.0, c.y + 1.5, w + 1.0)), 24, None),
    # Half as high as the bridge's parapet, over the water south of the
    # five, looking at them searching together with the bridge beyond.
    "low": lambda c, s, w: ((c.x + 1.0, c.y - 10.0, w + (max(4.4, BRIDGE_HEIGHT + 1.4) + 1.6) / 2),
                            Vector((c.x, c.y, w)), 20, None),
    # In the narrower canal (--eyes ends), as "wide": from the east quay
    # among the onlookers, up the canal to the bridge, three by its west
    # end and two by its east, the channel and the arch open between them.
    "ends": lambda c, s, w: ((CANAL + 0.8, BRIDGE_AT - 24.0, w + QUAY_HEIGHT + 1.65),
                             Vector((-1.2, BRIDGE_AT - 7.0, w + 0.9)), 26, None),
    # A passer-by at the east quay's edge, looking down at the swarm
    # feeding near it.
    "quay": lambda c, s, w: ((CANAL + 0.3, c.y - 3.5, w + QUAY_HEIGHT + 1.65),
                             Vector((c.x + 0.3 * s, c.y - 0.1 * s, w - 0.3)), 26, None),
}


def detail_camera(scene, level, cluster, spacing):
    """Low over the water a few paces from the swarm's nearest strider, its
    float and the light under it in view, the others behind."""
    u, v, _ = SWARM[DETAIL]
    one = Vector((cluster.x + u * spacing, cluster.y + v * spacing, level))
    data = bpy.data.cameras.new("Detail camera")
    data.lens = 28
    data.dof.use_dof = True
    data.dof.aperture_fstop = 2.8
    cam = bpy.data.objects.new("Detail camera", data)
    scene.collection.objects.link(cam)
    cam.location = one + Vector((-0.5 * spacing, -1.6 * spacing, 0.8))
    look = one + Vector((0, 0, 0.5))
    data.dof.focus_distance = (look - cam.location).length
    cam.rotation_euler = (look - cam.location).to_track_quat('-Z', 'Y').to_euler()
    return cam


# The schematic sheets: drawn flat in the x–z plane at y = SHEET, seen by an
# orthographic camera from -y, in the Workbench renderer, black on white.
SHEET = -30.0
INK = (0.0, 0.0, 0.0, 1.0)
STRUT_INK = (0.05, 0.12, 0.45, 1.0)
CABLE_INK = (0.85, 0.12, 0.05, 1.0)
FLOAT_INK = (0.55, 0.55, 0.55, 1.0)
WATER_INK = (0.82, 0.9, 0.97, 1.0)
WATER_LINE = (0.35, 0.6, 0.9, 1.0)
BEAM_INK = (0.85, 0.5, 0.0, 1.0)
LED_INK = (0.0, 0.55, 0.25, 1.0)


class Sheet:
    def __init__(self, size):
        self.size = size
        self.points = []

    def bar(self, a, b, width=None, colour=INK, depth=SHEET):
        a, b = Vector((a[0], a[1])), Vector((b[0], b[1]))
        w = (width or self.size * 0.004) / 2
        along = (b - a).normalized()
        side = Vector((-along.y, along.x)) * w
        bm = bmesh.new()
        bm.faces.new([bm.verts.new((p.x, depth, p.y)) for p in (a - side, b - side, b + side, a + side)])
        o = mesh_object("Ink", bm, ink("Ink " + "-".join(f"{c:.2f}" for c in colour), colour))
        self.points += [a, b]
        return o

    def text(self, at, body, size=None, align='CENTER', colour=INK):
        size = size or self.size * 0.04
        curve = bpy.data.curves.new("Label", 'FONT')
        curve.body = body
        curve.size = size
        curve.align_x = align
        curve.align_y = 'CENTER'
        o = bpy.data.objects.new("Label", curve)
        o.location = (at[0], SHEET, at[1])
        o.rotation_euler = (math.radians(90), 0, 0)
        curve.materials.append(ink("Ink " + "-".join(f"{c:.2f}" for c in colour), colour))
        bpy.context.scene.collection.objects.link(o)
        width = size * 0.55 * len(body)
        left = {'LEFT': at[0], 'RIGHT': at[0] - width, 'CENTER': at[0] - width / 2}[align]
        self.points += [Vector((left, at[1] - size / 2)), Vector((left + width, at[1] + size / 2))]

    def dimension(self, a, b, label, outward):
        """A dimension line from a to b with ticks at its ends and its
        length beside its middle, on the side `outward` points to."""
        a, b = Vector(a), Vector(b)
        along = (b - a).normalized()
        tick = Vector((-along.y, along.x)) * self.size * 0.02
        self.bar(a, b)
        self.bar(a - tick, a + tick)
        self.bar(b - tick, b + tick)
        middle = (a + b) / 2 + Vector(outward) * self.size * 0.05
        self.text(middle, label, align='CENTER')

    def scale_bar(self, at, length):
        """Alternating black and white quarters, 0 and the length below."""
        quarter = length / 4
        h = self.size * 0.012
        for k in range(4):
            x = at[0] + k * quarter
            self.bar((x, at[1]), (x + quarter, at[1]), width=2 * h, colour=INK if k % 2 == 0 else (1, 1, 1, 1))
        self.bar((at[0], at[1] - h), (at[0] + length, at[1] - h), width=self.size * 0.002)
        self.bar((at[0], at[1] + h), (at[0] + length, at[1] + h), width=self.size * 0.002)
        for x, label in ((at[0], "0"), (at[0] + length / 2, f"{length / 2:g} m"), (at[0] + length, f"{length:g} m")):
            self.text((x, at[1] - 4 * h), label, size=self.size * 0.03)

    def render(self, scene, path):
        low = Vector((min(p.x for p in self.points), min(p.y for p in self.points)))
        high = Vector((max(p.x for p in self.points), max(p.y for p in self.points)))
        middle = (low + high) / 2
        aspect = scene.render.resolution_x / scene.render.resolution_y
        width = max(high.x - low.x, (high.y - low.y) * aspect) * 1.08
        data = bpy.data.cameras.new("Sheet camera")
        data.type = 'ORTHO'
        data.ortho_scale = width
        data.clip_end = 200
        cam = bpy.data.objects.new("Sheet camera", data)
        scene.collection.objects.link(cam)
        cam.location = (middle.x, SHEET - 50, middle.y)
        cam.rotation_euler = (math.radians(90), 0, 0)
        scene.camera = cam
        scene.render.engine = 'BLENDER_WORKBENCH'
        scene.display.shading.light = 'FLAT'
        scene.display.shading.color_type = 'MATERIAL'
        scene.display.shading.show_shadows = False
        scene.display.shading.show_object_outline = False
        scene.display.render_aa = '16'
        scene.view_settings.view_transform = 'Standard'
        scene.view_settings.look = 'None'
        world = bpy.data.worlds.new("Paper")
        world.color = (1, 1, 1)
        scene.world = world
        scene.render.resolution_percentage = 100
        scene.render.filepath = path
        bpy.ops.render.render(write_still=True)


def nice(length):
    """A round length, 1, 2 or 5 times a power of ten, near a quarter of `length`."""
    rough = length / 4
    power = 10 ** math.floor(math.log10(rough))
    return min((f * power for f in (1, 2, 5, 10)), key=lambda v: abs(v - rough))


def census(scale):
    """Struts, cables and the struts' length end to end, from the export."""
    import json
    with open(JSON) as f:
        frame = json.load(f)["frames"][0]
    at = {j["name"][len("Joint_"):]: Vector(j["matrix"][12:15]) for j in frame["joints"]}
    pushes, pulls = frame["intervals"]["push"], frame["intervals"]["pull"]
    lengths = [(at[a] - at[b]).length * scale for a, b in (p["name"].split("_")[1:] for p in pushes)]
    return len(pushes), len(pulls), sum(lengths), lengths


def ink(name, colour):
    m = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    m.diffuse_color = colour
    return m


def ink_strider(collection, scale, cable_radius):
    """Struts blue, cables red and thickened to show, floats grey: the
    Workbench colours of the strider's objects, carried by their materials
    since instances show those and not their objects' own colours."""
    for o in collection.all_objects:
        if o.name.startswith("Pull_"):
            colour = ink("Cable ink", CABLE_INK)
            o.scale.x = o.scale.z = cable_radius / scale
        elif o.name.startswith("Float"):
            colour = ink("Float ink", FLOAT_INK)
        else:
            colour = ink("Strut ink", STRUT_INK)
        for slot in o.material_slots:
            slot.link = 'OBJECT'
            slot.material = colour


def instance(collection, name, place, turn, scale, plan):
    one = bpy.data.objects.new(name, None)
    one.instance_type = 'COLLECTION'
    one.instance_collection = collection
    bpy.context.scene.collection.objects.link(one)
    lay = Matrix.Rotation(math.radians(90), 4, 'X') if plan else Matrix.Identity(4)
    one.matrix_world = Matrix.Translation((place[0], 0, place[1])) @ lay @ \
        Matrix.Rotation(math.radians(turn), 4, 'Z') @ Matrix.Scale(scale, 4)
    return one


def gather(collection, objects, centre, level):
    for o in objects:
        collection.objects.link(o)
        bpy.context.scene.collection.objects.unlink(o)
    collection.instance_offset = (centre.x, centre.y, level)
    bpy.context.view_layer.layer_collection.children[collection.name].exclude = True


def extent(members, made, centre, level, scale):
    """The strider's reach from its middle at the water line, each way."""
    points = [o.matrix_world.translation - Vector((centre.x, centre.y, level)) for o in members
              if o.name.startswith("Joint_")]
    for f in made:
        for corner in f.bound_box:
            points.append(f.matrix_world @ Vector(corner) - Vector((centre.x, centre.y, level)))
    low = Vector((min(p.x for p in points), min(p.y for p in points), min(p.z for p in points))) * scale
    high = Vector((max(p.x for p in points), max(p.y for p in points), max(p.z for p in points))) * scale
    return low, high


def strider_sheet(scene, collection, low, high, scale, title, path):
    """One strider seen from the side above and from above below it, with
    its length, width and height, a scale bar and its census."""
    size = max(high - low)
    sheet = Sheet(size)
    ink_strider(collection, scale, size / 900)
    struts, cables, total, lengths = census(scale)
    length, width, height = high.y - low.y, high.x - low.x, high.z
    gap = 0.35 * size
    plan_z = low.z - gap - high.y
    instance(collection, "Side view", (0, 0), 0, scale, plan=False)
    instance(collection, "Top view", (0, plan_z), 0, scale, plan=True)
    span = size * 0.08
    sheet.bar((low.x - span, 0), (high.x + span, 0), width=size * 0.003, colour=WATER_LINE)
    sheet.text((low.x - span, size * 0.03), "water line", size=size * 0.025, align='LEFT', colour=WATER_LINE)
    right = high.x + span
    sheet.dimension((right, 0), (right, high.z), f"{height:.2f} m", (2.2, 0))
    sheet.dimension((right, plan_z + low.y), (right, plan_z + high.y), f"{length:.2f} m", (2.2, 0))
    bottom = plan_z + low.y - span
    sheet.dimension((low.x, bottom), (high.x, bottom), f"{width:.2f} m", (0, -1))
    sheet.text((low.x - span, high.z * 0.5), "side", align='RIGHT')
    sheet.text((low.x - span, plan_z), "top", align='RIGHT')
    sheet.text((0, high.z + size * 0.2), title, size=size * 0.06)
    sheet.text((0, high.z + size * 0.1),
               f"{struts} struts, {total:.1f} m in all   ·   {cables} cables   ·   "
               f"{length:.2f} long × {width:.2f} wide × {height:.2f} m high")
    sheet.scale_bar((low.x, bottom - size * 0.22), nice(size))
    sheet.text((high.x, bottom - size * 0.22), "struts", size=size * 0.03, align='RIGHT', colour=STRUT_INK)
    sheet.text((high.x, bottom - size * 0.27), "cables", size=size * 0.03, align='RIGHT', colour=CABLE_INK)
    print(f"{title}: {struts} struts, {cables} cables, struts {total:.2f} m in all "
          f"(shortest {min(lengths):.3f} m, longest {max(lengths):.3f} m); "
          f"{length:.2f} m long, {width:.2f} m wide, {height:.2f} m high above the water")
    sheet.render(scene, path)


def pool_outline(at, aim, steps=48):
    """Where the edge of a lamp's beam from `at` toward `aim` meets the
    water; edge rays that never reach it are left out."""
    axis = (aim - at).normalized()
    across = axis.cross(Vector((0, 0, 1))).normalized()
    up = across.cross(axis)
    half = EYE_BEAM / 2
    hits = []
    for k in range(steps):
        a = 2 * math.pi * k / steps
        ray = axis * math.cos(half) + (across * math.cos(a) + up * math.sin(a)) * math.sin(half)
        if ray.z < -0.05:
            hits.append(at + ray * (-at.z / ray.z))
    return hits


def ellipse(sheet, middle, radii, colour, steps=32):
    ring = [Vector((middle[0] + radii[0] * math.cos(2 * math.pi * k / steps),
                    middle[1] + radii[1] * math.sin(2 * math.pi * k / steps))) for k in range(steps + 1)]
    for a, b in zip(ring, ring[1:]):
        sheet.bar(a, b, colour=colour)


def eyes_sheet(scene, collection, low, high, scale, path, feet_at=()):
    """One eyed strider, from the side and from above, its front to the
    right: the head and its two lamps, each beam's edges down to the
    water and its pool there, how high the lamps are and how they aim;
    and the shielded LED at each foot with its beam up the leg."""
    size = max(high - low)
    sheet = Sheet(size)
    ink_strider(collection, scale, size / 900)
    gap = 0.45 * size
    plan_z = low.z - gap - high.x
    instance(collection, "Side view", (0, 0), -90, scale, plan=False)
    instance(collection, "Top view", (0, plan_z), -90, scale, plan=True)
    span = size * 0.1
    reach_y = max(p.y for at, aim in eye_aims() for p in pool_outline(at, aim))
    sheet.bar((low.y - span, 0), (reach_y + span, 0), width=size * 0.003, colour=WATER_LINE)
    sheet.text((low.y - span, size * 0.03), "water line", size=size * 0.025, align='LEFT', colour=WATER_LINE)
    head = Vector(HEAD)
    ellipse(sheet, (head.y, head.z), (HEAD_SIZE[1] / 2, HEAD_SIZE[2] / 2), INK)
    ellipse(sheet, (head.y, plan_z), (HEAD_SIZE[1] / 2, HEAD_SIZE[0] / 2), INK)
    for at, aim in eye_aims():
        hits = pool_outline(at, aim)
        near = min(hits, key=lambda p: p.y)
        far = max(hits, key=lambda p: p.y)
        for edge in (near, far):
            sheet.bar((at.y, at.z), (edge.y, 0), colour=BEAM_INK)
        sheet.bar((at.y, at.z), (aim.y, 0), width=size * 0.002, colour=BEAM_INK)
        outline = [Vector((p.y, plan_z - p.x)) for p in hits] + [Vector((hits[0].y, plan_z - hits[0].x))]
        for a, b in zip(outline, outline[1:]):
            sheet.bar(a, b, colour=BEAM_INK)
        sheet.bar((at.y, plan_z - at.x), (aim.y, plan_z - aim.x), width=size * 0.002, colour=BEAM_INK)
        ellipse(sheet, (at.y, plan_z - at.x), (EYE_RADIUS, EYE_RADIUS), BEAM_INK, steps=12)
    torso = Vector((0, 0, FOOT_AIM * SWARM_HEIGHT))
    for foot in feet_at:
        led = foot + Vector((0, 0, 0.03))
        for flat in (lambda p: Vector((p.y, p.z)), lambda p: Vector((p.y, plan_z - p.x))):
            a, b = flat(led), flat(torso)
            way = b - a
            if way.length < 1e-6:
                continue
            for turn in (-FOOT_BEAM / 2, FOOT_BEAM / 2):
                edge = Vector((way.x * math.cos(turn) - way.y * math.sin(turn),
                               way.x * math.sin(turn) + way.y * math.cos(turn)))
                sheet.bar(a, a + edge * 0.9, colour=LED_INK)
            sheet.bar(a, b, width=size * 0.002, colour=LED_INK)
            ellipse(sheet, a, (0.025, 0.025), LED_INK, steps=12)
    at, aim = eye_aims()[1]
    drop = math.degrees(math.atan2(at.z - aim.z, (aim - at).xy.length))
    outward = math.degrees(math.atan2(aim.x - at.x, aim.y - at.y))
    left = low.y - span
    sheet.dimension((left, 0), (left, at.z), f"{at.z:.2f} m", (-2.2, 0))
    sheet.text((head.y + 0.12 * size, head.z + 0.1 * size), "head with two lamps (eyes)", size=size * 0.03, align='LEFT')
    sheet.text((reach_y + 1.5 * span, 0.08 * size),
               f"each lamp aimed {drop:.0f}° down\nand {outward:.0f}° outward,\n{math.degrees(EYE_BEAM):.0f}° beam, warm white",
               size=size * 0.03, align='LEFT', colour=BEAM_INK)
    sheet.text((reach_y + 1.5 * span, plan_z),
               f"the pools on the water,\nreaching {reach_y - high.y:.1f} m past the front floats;\nthe front legs stand in the beams",
               size=size * 0.03, align='LEFT', colour=BEAM_INK)
    if feet_at:
        rear = min(feet_at, key=lambda f: f.y)
        sheet.text((rear.y - 0.05 * size, -0.12 * size),
                   f"a shielded LED at each foot, {math.degrees(FOOT_BEAM):.0f}° beam,\naimed up its leg at the torso, white",
                   size=size * 0.03, align='LEFT', colour=LED_INK)
    sheet.text((left - 0.25 * size, high.z * 0.5), "side", align='RIGHT')
    sheet.text((left - 0.25 * size, plan_z), "top", align='RIGHT')
    sheet.text((0.5, high.z + size * 0.22), "One small Water Strider with its eyes and foot LEDs", size=size * 0.06)
    sheet.text((0.5, high.z + size * 0.12),
               f"{high.z:.2f} m high, {high.y - low.y:.2f} m long; the front is to the right", size=size * 0.035)
    sheet.scale_bar((left, plan_z + low.x - 0.25 * size), nice(size))
    print(f"Eyes: {at.z:.2f} m above the water, aimed {drop:.1f}° down, {outward:.1f}° outward, "
          f"pool reaching {reach_y:.2f} m ahead of the middle")
    sheet.render(scene, path)


def swarm_sheet(scene, collection, low, high, scale, spacing, path, layout=SWARM):
    """The swarm from above on its stretch of canal: each strider where it
    floats, turned its way (an arrow showing which way an eyed one faces),
    the distance from each to its nearest, the whole cluster's length and
    width."""
    size = 4 * spacing
    sheet = Sheet(size)
    ink_strider(collection, scale, size / 1200)
    places = [(u * spacing, v * spacing, turn) for u, v, turn in layout]
    for i, (x, z, turn) in enumerate(places):
        instance(collection, f"Strider {i + 1}", (x, z), turn, scale, plan=True)
        if layout is not SWARM:
            ahead = Vector((-math.sin(math.radians(turn)), math.cos(math.radians(turn))))
            tip = Vector((x, z)) + ahead * 0.75 * spacing
            sheet.bar((x, z), tip, width=size * 0.006, colour=BEAM_INK)
            for wing in (150, -150):
                back = Matrix.Rotation(math.radians(wing), 2) @ ahead
                sheet.bar(tip, tip + back * 0.18 * spacing, width=size * 0.006, colour=BEAM_INK)
    reach = max(abs(c) for c in (low.x, low.y, high.x, high.y))
    xs = [x for x, _, _ in places]
    zs = [z for _, z, _ in places]
    x0, x1, z0, z1 = min(xs) - reach, max(xs) + reach, min(zs) - reach, max(zs) + reach
    sheet.bar((x0 - 0.3 * size, (z0 + z1) / 2), (x1 + 0.3 * size, (z0 + z1) / 2),
              width=(z1 - z0) + 0.5 * size, colour=WATER_INK, depth=20)
    drawn = set()
    apart = []
    for i, (x, z, _) in enumerate(places):
        j = min((k for k in range(len(places)) if k != i),
                key=lambda k: math.hypot(places[k][0] - x, places[k][1] - z))
        pair = tuple(sorted((i, j)))
        if pair in drawn:
            continue
        drawn.add(pair)
        a, b = Vector((x, z)), Vector(places[j][:2])
        apart.append((b - a).length)
        sheet.bar(a, b, width=size * 0.003)
        side = (b - a).normalized()
        sheet.text((a + b) / 2 + Vector((-side.y, side.x)) * size * 0.035, f"{(b - a).length:.2f} m", size=size * 0.03)
    sheet.dimension((x0, z0 - 0.12 * size), (x1, z0 - 0.12 * size), f"{x1 - x0:.1f} m", (0, -1))
    sheet.dimension((x1 + 0.12 * size, z0), (x1 + 0.12 * size, z1), f"{z1 - z0:.1f} m", (2.6, 0))
    sheet.text(((x0 + x1) / 2, z1 + 0.22 * size), "Swarm of Water Striders: layout from above", size=size * 0.05)
    sheet.text(((x0 + x1) / 2, z1 + 0.13 * size),
               f"{len(places)} striders, each {high.z:.2f} m high and {high.y - low.y:.2f} × {high.x - low.x:.2f} m, "
               f"each {min(apart):.1f} to {max(apart):.1f} m from the nearest; the canal runs up the page", size=size * 0.03)
    if layout is not SWARM:
        sheet.text(((x0 + x1) / 2, z1 + 0.07 * size),
                   "arrows: the way each faces, its eyes lighting the water ahead", size=size * 0.03, colour=BEAM_INK)
    sheet.scale_bar((x0, z0 - 0.3 * size), nice(size))
    print(f"Swarm: {len(places)} striders, each {min(apart):.2f} to {max(apart):.2f} m from its nearest, "
          f"the cluster {x1 - x0:.1f} × {z1 - z0:.1f} m")
    sheet.render(scene, path)


def sweep_movie(scene, preview, path, frames):
    """The light sweeping, rendered frame by frame and made an H.264 mp4."""
    import subprocess
    folder = path[:-len(".mp4")] + "-frames"
    scene.frame_start, scene.frame_end = 1, frames
    scene.frame_step = SWEEP_PREVIEW_STEP if preview else 1
    scene.render.filepath = os.path.join(folder, "")
    bpy.ops.render.render(animation=True)
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", f"{FPS / scene.frame_step:g}",
                    "-pattern_type", "glob", "-i", os.path.join(folder, "*.png"),
                    "-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18", "-r", f"{FPS}", path], check=True)


def loop_movie(scene, preview, path, seconds, blend):
    """A clip that loops unseen: rendered `blend` seconds past its end, and
    those seconds faded into its start, so its last frame runs on into its
    first. Everything else in it repeats in `seconds`."""
    import subprocess
    folder = path[:-len(".mp4")] + "-frames"
    step = SWEEP_PREVIEW_STEP if preview else 1
    scene.frame_start, scene.frame_end = 1, (seconds + blend) * FPS
    scene.frame_step = step
    scene.render.filepath = os.path.join(folder, "")
    bpy.ops.render.render(animation=True)
    body, fade = seconds * FPS // step, blend * FPS // step
    joined = (f"[0:v]format=gbrp,split=3[a][b][c];"
              f"[a]trim=end_frame={fade},setpts=PTS-STARTPTS[head];"
              f"[b]trim=start_frame={body},setpts=PTS-STARTPTS[tail];"
              f"[c]trim=start_frame={fade}:end_frame={body},setpts=PTS-STARTPTS[rest];"
              f"[tail][head]blend=all_expr='A+(B-A)*N/{fade}'[mixed];"
              f"[mixed][rest]concat=n=2:v=1,format=yuv420p[out]")
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-framerate", f"{FPS / step:g}",
                    "-pattern_type", "glob", "-i", os.path.join(folder, "*.png"),
                    "-filter_complex", joined, "-map", "[out]",
                    "-c:v", "libx264", "-crf", "18", "-r", f"{FPS}", path], check=True)


def alternate(lights, seconds, power):
    """The `lights` taking turns through `seconds`, over and over: each in
    its share of them fading up, holding at `power` and fading to dark, the
    others dark meanwhile."""
    share = seconds / len(lights)
    fade = share / 4
    for k, light in enumerate(lights):
        start = k * share
        keys = {0.0: 0.0, seconds: 0.0, start: 0.0, start + fade: power,
                start + share - fade: power, start + share: 0.0}
        for t, energy in sorted(keys.items()):
            light.data.energy = energy
            light.data.keyframe_insert("energy", frame=1 + t * FPS)
        curve = light.data.animation_data.action.fcurves.find("energy")
        curve.modifiers.new('CYCLES')


def loop_settings(scene):
    """The loop's own render settings, beyond the final ones."""
    scene.render.resolution_x, scene.render.resolution_y = LOOP_SIZE
    scene.cycles.samples = LOOP_SAMPLES
    scene.cycles.max_bounces = LOOP_BOUNCES
    scene.cycles.transmission_bounces = LOOP_BOUNCES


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
    scene.cycles.light_sampling_threshold = 0.01
    scene.render.resolution_x = 1920
    scene.render.resolution_y = 1080
    scene.render.resolution_percentage = 40 if preview else 100
    scene.render.image_settings.file_format = 'PNG'
    scene.render.image_settings.color_mode = 'RGB'
    scene.view_settings.view_transform = 'AgX'
    scene.view_settings.look = 'AgX - Medium High Contrast'


def main(said):
    global CANAL
    final = "--final" in said
    facade = option(said, "--shadow", None)
    by_bridge = "--bridge" in said
    detail = "--detail" in said
    schematic = "--schematic" in said
    alf = facade or by_bridge or detail or schematic
    view = option(said, "--view", None)
    covered = option(said, "--canopy", None)
    eyed = option(said, "--eyes", None)
    alf = alf or view or covered or eyed
    preview = "--preview" in said or (alf and not final)
    close = "--close" in said or bool(view) or eyed == "quay"
    ends = bool(eyed) and "ends" in eyed.split(",")
    headlights = bool(view) and "--headlights" in said
    if ends:
        CANAL = ENDS_CANAL
    many = "--swarm" in said or close or by_bridge or detail or bool(covered) or bool(eyed)
    scene = empty_scene()
    frames = scene.frame_end
    looping = (facade == "hoops" or headlights) and "--loop" in said
    looped = COVER_LOOP if headlights else HOOPS_LOOP
    if looping:
        frames = (looped + LOOP_BLEND) * FPS
    collection, members = import_water_strider()
    strider, upright = stand_up(members)
    dyneema(members)
    under = feet(members)
    top = max(o.matrix_world.translation.z for o in members if o.name.startswith("Joint_"))
    made = floats(strider, under)
    level = sum(f.z for f in under) / len(under) - FLOAT_HEIGHT / 2
    centre = sum(under, start=under[0] * 0) / len(under)
    centre.z = level
    reach = max((Vector((f.x, f.y, 0)) - Vector((centre.x, centre.y, 0))).length for f in under) + FLOAT_RADIUS
    os.makedirs(ALF, exist_ok=True)
    if schematic:
        low, high = extent(members, made, centre, level, 1.0)
        gather(collection, [strider, upright] + made, centre, level)
        scene.render.resolution_x, scene.render.resolution_y = 1920, 1080
        if eyed:
            scale = SWARM_HEIGHT / (top - level)
            eyes_sheet(scene, collection, low * scale, high * scale, scale,
                       os.path.join(ALF, "swarm-eyes-schematic-strider.png"),
                       [(f - centre) * scale for f in under])
            for o in list(bpy.data.objects):
                if o.name.split(".")[0] in ("Ink", "Label", "Sheet camera", "Side view", "Top view"):
                    bpy.data.objects.remove(o, do_unlink=True)
            swarm_sheet(scene, collection, low * scale, high * scale, scale, 1.7 * reach * scale,
                        os.path.join(ALF, "swarm-eyes-schematic-layout.png"), feeding())
        elif many:
            scale = SWARM_HEIGHT / (top - level)
            strider_sheet(scene, collection, low * scale, high * scale, scale, "One small Water Strider",
                          os.path.join(ALF, "swarm-schematic-strider.png"))
            for o in list(bpy.data.objects):
                if o.name.split(".")[0] in ("Ink", "Label", "Sheet camera", "Side view", "Top view"):
                    bpy.data.objects.remove(o, do_unlink=True)
            swarm_sheet(scene, collection, low * scale, high * scale, scale, 1.7 * reach * scale,
                        os.path.join(ALF, "swarm-schematic-layout.png"))
        else:
            strider_sheet(scene, collection, low, high, 1.0, "Shadow Strider",
                          os.path.join(ALF, "shadow-strider-schematic.png"))
        return
    # the eyed water's silt shows the beams and pools under the lamps
    water(level, frames, *((EYES_MURK, EYES_FILM, EYES_WAVES) if eyed or headlights else (0.2, 0.0, 0.08)))
    quays(level, wet=bool(eyed))
    houses(level)
    lamps(level, 13.0 if ends else 8.0)  # by the bridge's own lanterns
    bollards(level)
    if ends:
        visitors(level, close, (0.6, BRIDGE_AT - 3.0), tour=(-(CANAL - 2.3), 10.0))
    else:
        visitors(level, close, HOOPS_BOAT if facade == "hoops" else
                 (BOAT_LANE, BOAT_FROM) if covered else None)
    bridge(level, float(option(said, "--bridge-span", ENDS_SPAN if ends else BRIDGE_SPAN)),
           float(option(said, "--bridge-height", ENDS_HEIGHT if ends else BRIDGE_HEIGHT)))
    if many:
        along = BRIDGE_AT - EYES_BEFORE_BRIDGE if eyed else BRIDGE_AT - SWARM_BEFORE_BRIDGE if by_bridge else None
        spacing, cluster = swarm(collection, [strider, upright] + made, centre, level, top, reach, close, along,
                                 feeding() if eyed else searching(SWARM) if headlights else SWARM,
                                 bool(eyed) or headlights,
                                 LOOP_SECONDS if eyed == "loop" else looped if looping else None,
                                 [(f - centre) * (SWARM_HEIGHT / (top - level)) for f in under],
                                 ENDS if ends else None, headlights)
        height, distance, eye, aside, drop = SWARM_HEIGHT, 4.0 * spacing, 3.4, 0.1, 0.14
        if covered:
            canopy(level, cluster, spacing, reach * SWARM_HEIGHT / (top - level))
            wake(cluster, spacing)
            sail(level)
    else:
        bob(strider, loop=HOOPS_LOOP if looping else None)
        underwater_lights(level, under, top)
        height, distance, eye, aside, drop = top - level, 12.5, 1.6, 0.3, 0.0
    if facade:
        FACADES[facade](level, centre, facade) if facade in SCREENS else FACADES[facade](level)
        sweep = "--movie" in said
        frames = FPS * SWEEP_SECONDS if sweep else frames
        lit = [shadow_light(scene, level, centre, top, facade, frames, sweep, screen)
               for screen in SCREENS.get(facade, (None,))]
        light, wall = lit[0][0], sum((w for _, w in lit), Vector()) / len(lit)
    orbit = orbit_camera(scene, centre, height, frames)
    cover = cover_camera(scene, centre, height, distance, eye, aside, drop)
    city_night(scene)
    if eyed:
        amsterdam(level)
        photo_rows(level)
        if ends:
            # lit as the cover (--view above --headlights): the city's
            # night undimmed, no mist or wash, only the windows lower
            dim(scene, 1.0)
        else:
            dim(scene, EYES_DIM)
            winter(scene, level)
            facade_wash(level)
        if "--day" in said:
            daylight(scene)
    render_settings(scene, preview)
    os.makedirs(FOLDER, exist_ok=True)
    name = "WaterStriders" if many else "WaterStrider"
    scene.camera = close_camera(scene, cluster, level, spacing) if close else cover
    if facade:
        scene.camera = shadow_camera(scene, level, light, wall, centre,
                                     HOOPS_EYE if facade == "hoops" else SHADOW_EYE)
        name = f"ShadowStrider-{facade}"
    elif by_bridge:
        scene.camera = swarm_bridge_camera(scene, level, cluster, spacing)
        name = "WaterStriders-bridge"
    elif detail:
        scene.camera = detail_camera(scene, level, cluster, spacing)
        name = "WaterStriders-detail"
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(FOLDER, f"{name}.blend"))
    suffix = "-preview" if preview else ""
    if covered:
        for seen in CANOPY_VIEWS if covered == "all" else [covered]:
            at, look, lens = CANOPY_VIEWS[seen](cluster, spacing, level)
            scene.camera = aimed(scene, f"Canopy {seen}", Vector(at), look, lens)
            if seen == "movie":
                sweep_movie(scene, preview, os.path.join(ALF, f"swarm-canopy-movie{suffix}.mp4"), CANOPY_SECONDS * FPS)
                continue
            scene.frame_set(1 + int(CANOPY_SECONDS * FPS * (0.55 if seen == "cover" else 0.0)))
            scene.render.filepath = os.path.join(ALF, f"swarm-canopy-{seen}{suffix}.png")
            bpy.ops.render.render(write_still=True)
        return
    if eyed == "loop":
        at, look, lens, fstop = EYES_VIEWS[LOOP_VIEW](cluster, spacing, level)
        scene.camera = aimed(scene, "Eyes loop", Vector(at), look, lens, fstop)
        if not preview:
            loop_settings(scene)
        loop_movie(scene, preview, os.path.join(ALF, f"swarm-eyes-loop{suffix}.mp4"), LOOP_SECONDS, LOOP_BLEND)
        return
    if eyed:
        for seen in [v for v in EYES_VIEWS if v != "ends"] if eyed == "all" else eyed.split(","):
            at, look, lens, fstop = EYES_VIEWS[seen](cluster, spacing, level)
            scene.camera = aimed(scene, f"Eyes {seen}", Vector(at), look, lens, fstop)
            scene.frame_set(1)
            day = "-day" if "--day" in said else ""
            scene.render.filepath = os.path.join(ALF, f"swarm-eyes-{seen}{day}{suffix}.png")
            bpy.ops.render.render(write_still=True)
        return
    if view and looping:
        at, look, lens, fstop = VIEWS[view](cluster, spacing, level)
        scene.camera = aimed(scene, f"View {view}", Vector(at), look, lens, fstop)
        if not preview:
            loop_settings(scene)
            scene.cycles.samples = COVER_SAMPLES
        loop_movie(scene, preview, os.path.join(ALF, f"swarm-{view}-headlights-loop{suffix}.mp4"),
                   COVER_LOOP, LOOP_BLEND)
        return
    if view:
        for seen in VIEWS if view == "all" else [view]:
            at, look, lens, fstop = VIEWS[seen](cluster, spacing, level)
            scene.camera = aimed(scene, f"View {seen}", Vector(at), look, lens, fstop)
            scene.frame_set(1)
            lit = "-headlights" if headlights else ""
            scene.render.filepath = os.path.join(ALF, f"swarm-{seen}{lit}{suffix}.png")
            bpy.ops.render.render(write_still=True)
        return
    if looping:
        alternate(sorted((o for o in scene.objects if o.name.startswith("Shadow light")), key=lambda o: o.name),
                  HOOPS_LOOP, SCREEN_POWER)
        if not preview:
            loop_settings(scene)
        loop_movie(scene, preview, os.path.join(ALF, f"shadow-strider-hoops-loop{suffix}.mp4"), HOOPS_LOOP, LOOP_BLEND)
        return
    if alf:
        if "--movie" in said and facade:
            sweep_movie(scene, preview, os.path.join(ALF, f"shadow-strider-{facade}-sweep{suffix}.mp4"), frames)
            return
        still = f"shadow-strider-{facade}" if facade else "swarm-bridge" if by_bridge else "swarm-strider-detail"
        scene.frame_set(1)
        scene.render.filepath = os.path.join(ALF, f"{still}{suffix}.png")
        bpy.ops.render.render(write_still=True)
        return
    if "--still" in said:
        scene.frame_set(1)
        still = "swarm-close" if close else "swarm" if many else "still"
        scene.render.filepath = os.path.join(FOLDER, f"{still}-preview.png" if preview else f"{still}.png")
        bpy.ops.render.render(write_still=True)
    if "--movie" in said:
        scene.camera = orbit
        scene.render.filepath = os.path.join(FOLDER, "swarm-frames" if many else "frames", "")
        bpy.ops.render.render(animation=True)


def each_facade(said):
    """--shadow all: the same, once for each facade."""
    if option(said, "--shadow", None) != "all":
        return [said]
    at = said.index("--shadow") + 1
    return [said[:at] + [facade] + said[at + 1:] for facade in FACADES]


for run in each_facade(arguments()):
    main(run)
