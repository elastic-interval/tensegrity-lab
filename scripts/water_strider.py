"""
Water Strider standing on four floats on an Amsterdam canal at
night, lit from under the water, between quays of gabled canal houses with
a bridge outlined in bulbs further along. With --swarm, a cluster of small
Water Striders instead, each about 1.5 m tall with its own coloured light.

Export Water Strider first (writes water-strider/WaterStrider.json):

    cargo test --release --lib export_water_strider_for_blender -- --ignored --nocapture

Then, from the project folder, build the scene and render:

    Blender -b --python scripts/water_strider.py -- --still     # water-strider/still.png
    Blender -b --python scripts/water_strider.py -- --swarm --still   # water-strider/swarm.png
    Blender -b --python scripts/water_strider.py -- --close --still   # water-strider/swarm-close.png
    Blender -b --python scripts/water_strider.py -- --movie     # water-strider/frames/0001.png …
    Blender -b --python scripts/water_strider.py -- --preview --still   # small and quick

Either way it saves water-strider/WaterStrider.blend (WaterStriders.blend
for the swarm) to open and adjust. Run in Blender's Scripting tab, it only
builds the scene. The still is seen from a boat along the canal toward the
bridge; the movie flies once around.
"""

import bpy
import bmesh
import math
import os
import random
import sys
from mathutils import Vector

PROJECT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
FOLDER = os.path.join(PROJECT, "water-strider")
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
    sys.path.insert(0, os.path.join(PROJECT, "scripts"))
    import tensegrity_fast_import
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


def bob(thing, rest=0.0, phase=0.0):
    """A slow heave and a little roll, as a float rides a still canal."""
    d = thing.driver_add("location", 2).driver
    d.expression = f"{rest:.4f}+{BOB}*sin(frame*{2 * math.pi / (BOB_SECONDS * FPS):.5f}+{phase:.3f})"
    for index, (amount, seconds) in enumerate(((0.004, 6.1), (0.003, 7.3))):
        d = thing.driver_add("rotation_euler", index).driver
        d.expression = f"{amount}*sin(frame*{2 * math.pi / (seconds * FPS):.5f}+{phase * (index + 2):.3f})"


def water(level, frames):
    """The canal's water between its quay walls, rippling, murky and
    silted, running on past the bridge to the houses at its end."""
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
    surface.location = (0, CANAL_FROM + ocean.spatial_size / 2, level)
    surface.visible_shadow = False
    surface.data.materials.append(material(
        "Canal water", (0.02, 0.03, 0.03), roughness=0.03,
        **{"Transmission Weight": 1.0, "IOR": 1.333}))

    length = CANAL_TO - CANAL_FROM
    bpy.ops.mesh.primitive_cube_add(size=1, location=(0, (CANAL_FROM + CANAL_TO) / 2, level - 1.35))
    murk = bpy.context.object
    murk.name = "Murk"
    murk.scale = (2 * CANAL, length, 2.5)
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


def quays(level):
    """Brick quay walls with wet cobbled streets on top, along both sides
    and across both ends."""
    m = brick("Quay", (0.07, 0.035, 0.025))
    nodes, links = m.node_tree.nodes, m.node_tree.links
    p = nodes["Principled BSDF"]
    street = nodes.new("ShaderNodeBsdfPrincipled")
    street.inputs["Base Color"].default_value = (0.035, 0.035, 0.04, 1)
    street.inputs["Roughness"].default_value = 0.3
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


def lamps(level):
    """Lanterns on dark green posts along both quay edges."""
    post = material("Lamp post", (0.01, 0.03, 0.02), roughness=0.4, metallic=0.6)
    glass = glowing("Lantern", (1.0, 0.72, 0.42), 25.0)
    z = level + QUAY_HEIGHT
    y = CANAL_FROM + 6
    while y < CANAL_TO:
        if abs(y - BRIDGE_AT) > 8:
            for side in (-1, 1):
                x = side * (CANAL + 0.8)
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
        y += LAMP_SPACING


def bridge(level):
    """A brick arch bridge across the canal, its arch and parapet outlined
    in small bulbs on both faces, as Amsterdam's are."""
    span, rise, spring = 7.0, 3.3, level - 0.3
    deck = level + 4.4
    reach = CANAL + 6
    arch = [(span * math.cos(t), spring + rise * math.sin(t))
            for t in (math.pi * i / 24 for i in range(25))]
    outline = [(-reach, level - 2.7), (-span, level - 2.7)] + list(reversed(arch)) + [
        (span, level - 2.7), (reach, level - 2.7), (reach, level + QUAY_HEIGHT),
        (CANAL - 2, deck), (-(CANAL - 2), deck), (-reach, level + QUAY_HEIGHT)]
    thick = 9.0
    bm = bmesh.new()
    front = [bm.verts.new((x, -thick / 2, z)) for x, z in outline]
    back = [bm.verts.new((x, thick / 2, z)) for x, z in outline]
    bm.faces.new(front)
    bm.faces.new(list(reversed(back)))
    for i in range(len(outline)):
        j = (i + 1) % len(outline)
        bm.faces.new((front[j], front[i], back[i], back[j]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new("Bridge")
    bm.to_mesh(mesh)
    bm.free()
    mesh.materials.append(brick("Bridge brick", (0.09, 0.03, 0.02)))
    o = bpy.data.objects.new("Bridge", mesh)
    o.location = (0, BRIDGE_AT, 0)
    bpy.context.scene.collection.objects.link(o)

    def along(points, spacing):
        out = []
        for (x0, z0), (x1, z1) in zip(points, points[1:]):
            n = max(1, round(math.hypot(x1 - x0, z1 - z0) / spacing))
            out += [(x0 + (x1 - x0) * k / n, z0 + (z1 - z0) * k / n) for k in range(n)]
        return out + [points[-1]]

    lit = [(x, z + 0.12) for x, z in along(arch, 0.35)]
    parapet = [(-reach + 1, level + QUAY_HEIGHT + 0.1), (-(CANAL - 2), deck + 0.1),
               (CANAL - 2, deck + 0.1), (reach - 1, level + QUAY_HEIGHT + 0.1)]
    lit += along(parapet, 0.35)
    bulbs = bmesh.new()
    for y in (BRIDGE_AT - thick / 2 - 0.05, BRIDGE_AT + thick / 2 + 0.05):
        for x, z in lit:
            made = bmesh.ops.create_icosphere(bulbs, subdivisions=1, radius=0.035)
            bmesh.ops.translate(bulbs, verts=made["verts"], vec=(x, y, z))
    mesh = bpy.data.meshes.new("Bridge bulbs")
    bulbs.to_mesh(mesh)
    bulbs.free()
    mesh.materials.append(glowing("Bulb", (1.0, 0.78, 0.5), 40.0))
    o = bpy.data.objects.new("Bridge bulbs", mesh)
    bpy.context.scene.collection.objects.link(o)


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
                o.location = (side * rnd.uniform(12.7, 13.6), y + rnd.uniform(-0.4, 0.4), z)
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


def visitors(level, close):
    """Onlookers on the quays, a tour boat further along, and a small boat
    with people in it beside the striders, on their left as the camera
    sees them."""
    rnd = random.Random(SEED + 1)
    materials = people_materials()
    onlookers(level, rnd, materials)
    tour_boat(level, -8.0, 30.0)
    x, y = (1.0, 10.0) if close else (-6.5, 2.0)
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


def swarm(collection, objects, centre, level, top, reach, close):
    """Small striders floating in a loose cluster, each an instance of the
    one built, turned its own way, bobbing in its own time, with one
    coloured light under its middle. Close up, the cluster floats near the
    east quay, so the quay and its bollards stand beside it for scale."""
    for o in objects:
        collection.objects.link(o)
        bpy.context.scene.collection.objects.unlink(o)
    collection.instance_offset = (centre.x, centre.y, level)
    bpy.context.view_layer.layer_collection.children[collection.name].exclude = True
    scale = SWARM_HEIGHT / (top - level)
    spacing = 1.7 * reach * scale
    if close:
        centre = centre + Vector((CANAL - 1.7 * spacing - reach * scale - 0.8 - centre.x, 0, 0))
    for i, (u, v, turn) in enumerate(SWARM):
        x, y = centre.x + u * spacing, centre.y + v * spacing
        one = bpy.data.objects.new(f"Strider {i + 1}", None)
        one.instance_type = 'COLLECTION'
        one.instance_collection = collection
        one.location = (x, y, level)
        one.scale = (scale, scale, scale)
        bpy.context.scene.collection.objects.link(one)
        bob(one, level, phase=i * 1.7)
        one.driver_add("rotation_euler", 2).driver.expression = f"{math.radians(turn):.4f}"
        color, name = SWARM_COLOURS[i % len(SWARM_COLOURS)]
        uplight(Vector((x, y, level - LIGHT_DEPTH)), Vector((x, y, level + SWARM_HEIGHT * 0.6)),
                color, f"{name} {i + 1}", SWARM_LIGHT, lens_radius=0.04)
    return spacing, centre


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


def main():
    said = arguments()
    preview = "--preview" in said
    close = "--close" in said
    many = "--swarm" in said or close
    scene = empty_scene()
    frames = scene.frame_end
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
    water(level, frames)
    quays(level)
    houses(level)
    lamps(level)
    bollards(level)
    visitors(level, close)
    bridge(level)
    if many:
        spacing, cluster = swarm(collection, [strider, upright] + made, centre, level, top, reach, close)
        height, distance, eye, aside, drop = SWARM_HEIGHT, 4.0 * spacing, 3.4, 0.1, 0.14
    else:
        bob(strider)
        underwater_lights(level, under, top)
        height, distance, eye, aside, drop = top - level, 12.5, 1.6, 0.3, 0.0
    orbit = orbit_camera(scene, centre, height, frames)
    cover = cover_camera(scene, centre, height, distance, eye, aside, drop)
    city_night(scene)
    render_settings(scene, preview)
    os.makedirs(FOLDER, exist_ok=True)
    name = "WaterStriders" if many else "WaterStrider"
    scene.camera = close_camera(scene, cluster, level, spacing) if close else cover
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(FOLDER, f"{name}.blend"))
    if "--still" in said:
        scene.frame_set(1)
        still = "swarm-close" if close else "swarm" if many else "still"
        scene.render.filepath = os.path.join(FOLDER, f"{still}-preview.png" if preview else f"{still}.png")
        bpy.ops.render.render(write_still=True)
    if "--movie" in said:
        scene.camera = orbit
        scene.render.filepath = os.path.join(FOLDER, "swarm-frames" if many else "frames", "")
        bpy.ops.render.render(animation=True)


main()
