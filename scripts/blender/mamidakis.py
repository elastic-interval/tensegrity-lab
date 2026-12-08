"""
Twisted Infinity for the Mamidakis Art Prize 2027: on a concrete plinth in
a Cretan garden by the sea, late afternoon, with climbing plants rising from
planting pockets at its four feet and growing along its struts and cables,
upward first, rendered at several stages, from just planted to grown over.

The climbers are ones that thrive on Crete: bougainvillea (magenta bracts),
star jasmine (white flowers, glossy dark leaves), grapevine (broad lobed
leaves) and the island's own winter clematis (Clematis cirrhosa, cream
bells). Each stage is how far the vines have grown from the soil, along the
fabric: where two plants meet, the one that got there first holds it.

Export Twisted Infinity first (writes blender/mamidakis/TwistedInfinity.json):

    cargo test --release --lib export_twisted_infinity_for_blender -- --ignored --nocapture

Then, from the project folder:

    Blender -b --python scripts/blender/mamidakis.py                 # blender/mamidakis/<stage>.png, every stage
    Blender -b --python scripts/blender/mamidakis.py -- --preview    # small and quick
    Blender -b --python scripts/blender/mamidakis.py -- --stage year-3

It saves blender/mamidakis/Mamidakis.blend, with the last stage rendered, to open
and adjust.
"""

import bpy
import json
import math
import os
import random
import sys
import heapq
from mathutils import Vector, Matrix

PROJECT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
FOLDER = os.path.join(PROJECT, "blender", "mamidakis")
JSON = os.path.join(FOLDER, "TwistedInfinity.json")

# How far the vines have grown along the fabric from the soil, metres.
STAGES = (
    ("planted", 0.9),
    ("year-1", 4.0),
    ("year-3", 9.0),
    ("grown-over", 40.0),
)
PLINTH = (8.0, 3.6, 0.45)
POCKET = 0.32
FOOT_LIFT = 0.03
# Going down a member is slower for a climber than going up.
DOWNHILL = 1.5
PITCH = 0.35
SEED = 7
CAMERA = (-6.5, -14.5, 1.65)


class Species:
    def __init__(self, name, stem, stem_radius, leaf, leaf_length, leaf_colour,
                 leaves_per_metre, flower=None, flower_colour=None, flowers_per_metre=0.0,
                 flower_size=0.03):
        self.name = name
        self.stem = stem
        self.stem_radius = stem_radius
        self.leaf = leaf
        self.leaf_length = leaf_length
        self.leaf_colour = leaf_colour
        self.leaves_per_metre = leaves_per_metre
        self.flower = flower
        self.flower_colour = flower_colour
        self.flowers_per_metre = flowers_per_metre
        self.flower_size = flower_size


SPECIES = (
    Species("Bougainvillea", (0.22, 0.17, 0.11), 0.010, "ovate", 0.065, (0.10, 0.28, 0.05), 22,
            "bracts", (0.80, 0.03, 0.35), 9, 0.035),
    Species("Star jasmine", (0.16, 0.13, 0.08), 0.006, "ovate", 0.05, (0.03, 0.14, 0.03), 30,
            "star", (0.95, 0.94, 0.88), 14, 0.022),
    Species("Grapevine", (0.30, 0.22, 0.15), 0.014, "lobed", 0.14, (0.22, 0.38, 0.06), 7),
    Species("Clematis cirrhosa", (0.20, 0.17, 0.10), 0.005, "ovate", 0.04, (0.12, 0.30, 0.07), 26,
            "bell", (0.92, 0.88, 0.70), 8, 0.025),
)


def arguments():
    return sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []


def empty_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    return bpy.context.scene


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


def to_world(x, y, z, lift):
    """The export is Y-up; Blender is Z-up."""
    return Vector((x, -z, y + lift))


def fabric():
    """Joints and members from the export, in Blender's frame, standing on
    the plinth: the lift that puts the lowest joints on it, every joint's
    place by its key, and each member as (kind, alpha, omega)."""
    frame = json.load(open(JSON))["frames"][0]
    raw = {j["name"][len("Joint_"):]: j["matrix"][12:15] for j in frame["joints"]}
    lowest = min(y for _, y, _ in raw.values())
    radius = 0.015
    lift = PLINTH[2] - lowest + radius + FOOT_LIFT
    joints = {key: to_world(*p, lift) for key, p in raw.items()}
    members = []
    for interval in frame["intervals"]["push"] + frame["intervals"]["pull"]:
        kind, alpha, omega = interval["name"].split("_")
        members.append((kind, alpha, omega))
    return lift, joints, members


def import_fabric(lift):
    """Imports the fabric, which the add-on turns Z-up under its
    `Prototypes` empty, and lifts that onto the plinth."""
    sys.path.insert(0, os.path.join(PROJECT, "scripts", "blender"))
    import tensegrity_fast_import
    tensegrity_fast_import.register()
    bpy.ops.tensegrity.fast_import_json(filepath=JSON, construction_mode=False)
    members = list(bpy.data.collections["Tensegrity_TwistedInfinity"].all_objects)
    bpy.data.objects["Prototypes"].location.z += lift
    rope = material("Dyneema", (0.86, 0.84, 0.78), roughness=0.85)
    for o in members:
        if o.name.startswith("Pull_"):
            o.material_slots[0].link = 'OBJECT'
            o.material_slots[0].material = rope
    return members


def concrete():
    m = bpy.data.materials.new("Concrete")
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    p = nodes["Principled BSDF"]
    p.inputs["Roughness"].default_value = 0.85
    coords = nodes.new("ShaderNodeTexCoord")
    fine = nodes.new("ShaderNodeTexNoise")
    fine.inputs["Scale"].default_value = 40
    fine.inputs["Detail"].default_value = 8
    coarse = nodes.new("ShaderNodeTexNoise")
    coarse.inputs["Scale"].default_value = 1.5
    coarse.inputs["Detail"].default_value = 3
    for n in (fine, coarse):
        links.new(coords.outputs["Object"], n.inputs["Vector"])
    ramp = nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].color = (0.40, 0.39, 0.37, 1)
    ramp.color_ramp.elements[1].color = (0.62, 0.60, 0.56, 1)
    mix = nodes.new("ShaderNodeMath")
    mix.operation = 'MULTIPLY_ADD'
    mix.inputs[1].default_value = 0.35
    links.new(fine.outputs["Fac"], mix.inputs[0])
    links.new(coarse.outputs["Fac"], mix.inputs[2])
    links.new(mix.outputs[0], ramp.inputs["Fac"])
    links.new(ramp.outputs["Color"], p.inputs["Base Color"])
    bump = nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.15
    links.new(fine.outputs["Fac"], bump.inputs["Height"])
    links.new(bump.outputs["Normal"], p.inputs["Normal"])
    return m


def plinth(pockets):
    """A cast concrete plinth with a square planting pocket by each foot."""
    length, width, height = PLINTH
    bpy.ops.mesh.primitive_cube_add(size=1, location=(0, 0, height / 2))
    slab = bpy.context.object
    slab.name = "Plinth"
    slab.scale = (length, width, height)
    bpy.ops.object.transform_apply(scale=True)
    for i, at in enumerate(pockets):
        bpy.ops.mesh.primitive_cube_add(size=1, location=(at.x, at.y, height - 0.2))
        hole = bpy.context.object
        hole.scale = (POCKET * 2, POCKET * 2, 0.5)
        cut = slab.modifiers.new(f"Pocket {i + 1}", 'BOOLEAN')
        cut.object = hole
        cut.operation = 'DIFFERENCE'
        bpy.context.view_layer.objects.active = slab
        bpy.ops.object.modifier_apply(modifier=cut.name)
        bpy.data.objects.remove(hole)
    bevel = slab.modifiers.new("Arrises", 'BEVEL')
    bevel.width = 0.02
    bevel.segments = 3
    slab.data.materials.append(concrete())
    earth = material("Soil", (0.10, 0.06, 0.035), roughness=1.0)
    for i, at in enumerate(pockets):
        bpy.ops.mesh.primitive_plane_add(size=POCKET * 2 - 0.01, location=(at.x, at.y, height - 0.06))
        soil = bpy.context.object
        soil.name = f"Soil {i + 1}"
        soil.data.materials.append(earth)


def lawn_material():
    m = bpy.data.materials.new("Lawn")
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    p = nodes["Principled BSDF"]
    p.inputs["Roughness"].default_value = 0.6
    info = nodes.new("ShaderNodeHairInfo")
    ramp = nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].color = (0.035, 0.09, 0.015, 1)
    ramp.color_ramp.elements[1].color = (0.20, 0.32, 0.06, 1)
    ramp.color_ramp.elements.new(0.85).color = (0.32, 0.36, 0.12, 1)
    links.new(info.outputs["Random"], ramp.inputs["Fac"])
    darken = nodes.new("ShaderNodeMix")
    darken.data_type = 'RGBA'
    darken.blend_type = 'MULTIPLY'
    darken.inputs["Factor"].default_value = 0.6
    links.new(ramp.outputs["Color"], darken.inputs[6])
    links.new(info.outputs["Intercept"], darken.inputs[7])
    links.new(darken.outputs[2], p.inputs["Base Color"])
    p.inputs["Subsurface Weight"].default_value = 0.2
    return m


def garden(camera_at):
    """A watered lawn round the plinth, its blades densest near the camera,
    a low whitewashed wall at its far edge and the sea beyond."""
    bpy.ops.mesh.primitive_plane_add(size=1, location=(-2, -1, 0))
    ground = bpy.context.object
    ground.name = "Lawn"
    ground.scale = (70, 52, 1)
    bpy.ops.object.transform_apply(scale=True)
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.subdivide(number_cuts=60)
    bpy.ops.object.mode_set(mode='OBJECT')
    near = ground.vertex_groups.new(name="Near")
    for v in ground.data.vertices:
        d = (Vector((v.co.x, v.co.y, 0)) + ground.location - Vector((camera_at[0], camera_at[1], 0))).length
        near.add([v.index], max(0.06, min(1.0, (28 - d) / 18)), 'REPLACE')
    turf = material("Turf", (0.06, 0.13, 0.025), roughness=0.9)
    ground.data.materials.append(turf)
    ground.data.materials.append(lawn_material())
    blades = ground.modifiers.new("Grass", 'PARTICLE_SYSTEM').particle_system
    blades.vertex_group_density = "Near"
    blades.seed = SEED
    grass = blades.settings
    grass.type = 'HAIR'
    grass.count = 600000
    grass.use_advanced_hair = False
    grass.hair_length = 0.07
    grass.child_type = 'INTERPOLATED'
    grass.child_percent = 2
    grass.rendered_child_count = 12
    grass.child_length = 1.0
    grass.child_length_threshold = 0.4
    grass.roughness_1 = 0.012
    grass.roughness_2 = 0.03
    grass.roughness_2_size = 1.0
    grass.roughness_endpoint = 0.025
    grass.clump_factor = 0.15
    grass.root_radius = 0.0012
    grass.tip_radius = 0.0
    grass.radius_scale = 1.0
    grass.material = 2

    bpy.ops.mesh.primitive_cube_add(size=1, location=(0, 25, 0.35))
    wall = bpy.context.object
    wall.name = "Terrace wall"
    wall.scale = (90, 0.5, 0.7)
    wall.data.materials.append(material("Whitewash", (0.86, 0.84, 0.79), roughness=0.9))

    bpy.ops.mesh.primitive_plane_add(size=1, location=(0, 0, -4))
    sea = bpy.context.object
    sea.name = "Sea"
    sea.scale = (4000, 4000, 1)
    waves = sea.modifiers.new("Swell", 'OCEAN')
    waves.geometry_mode = 'DISPLACE'
    sea.data.materials.append(material("Sea", (0.02, 0.10, 0.16), roughness=0.08))
    bpy.ops.object.modifier_remove(modifier=waves.name)
    sea.data.materials[0].node_tree.nodes["Principled BSDF"].inputs["Normal"].default_value = (0, 0, 1)
    m = sea.data.materials[0]
    nodes, links = m.node_tree.nodes, m.node_tree.links
    ripple = nodes.new("ShaderNodeTexNoise")
    ripple.inputs["Scale"].default_value = 3
    ripple.inputs["Detail"].default_value = 6
    coords = nodes.new("ShaderNodeTexCoord")
    mapping = nodes.new("ShaderNodeMapping")
    mapping.inputs["Scale"].default_value = (1, 3, 1)
    links.new(coords.outputs["Object"], mapping.inputs["Vector"])
    links.new(mapping.outputs["Vector"], ripple.inputs["Vector"])
    bump = nodes.new("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.08
    links.new(ripple.outputs["Fac"], bump.inputs["Height"])
    links.new(bump.outputs["Normal"], nodes["Principled BSDF"].inputs["Normal"])


def feet(joints):
    by_height = sorted(joints.items(), key=lambda item: item[1].z)
    return by_height[:4]


def pocket_for(foot):
    out = Vector((foot.x, foot.y, 0))
    out = out.normalized() if out.length > 0 else Vector((1, 0, 0))
    return Vector((foot.x + out.x * 0.35, foot.y + out.y * 0.35, PLINTH[2] - 0.06))


def grown(joints, members, roots):
    """How far along the fabric each plant has to grow to reach each joint
    (Dijkstra from its foot, going down a member costing more), and so
    which plant holds each member: the one that reaches it first."""
    neighbours = {key: [] for key in joints}
    for index, (_, a, b) in enumerate(members):
        neighbours[a].append((b, index))
        neighbours[b].append((a, index))
    reach = []
    for start, already in roots:
        distance = {start: already}
        queue = [(already, start)]
        while queue:
            d, here = heapq.heappop(queue)
            if d > distance.get(here, math.inf):
                continue
            for there, _ in neighbours[here]:
                step = (joints[there] - joints[here])
                cost = step.length * (1 + DOWNHILL * max(0.0, -step.z) / max(step.length, 1e-6))
                if d + cost < distance.get(there, math.inf):
                    distance[there] = d + cost
                    heapq.heappush(queue, (d + cost, there))
        reach.append(distance)
    holder = []
    for _, a, b in members:
        arrivals = [min(r.get(a, math.inf), r.get(b, math.inf)) for r in reach]
        holder.append(min(range(len(reach)), key=lambda i: arrivals[i]))
    return reach, holder


def frame_along(direction):
    u = direction.normalized()
    helper = Vector((0, 0, 1)) if abs(u.z) < 0.9 else Vector((1, 0, 0))
    v = u.cross(helper).normalized()
    w = u.cross(v)
    return u, v, w


def helix(start, end, around, phase, turns_per_metre, steps_per_metre=40):
    """Points winding round the member from `start` to `end`."""
    u, v, w = frame_along(end - start)
    length = (end - start).length
    count = max(2, int(length * steps_per_metre))
    points = []
    for i in range(count + 1):
        s = length * i / count
        angle = phase + 2 * math.pi * s * turns_per_metre
        points.append(start + u * s + (v * math.cos(angle) + w * math.sin(angle)) * around)
    return points


def leaf_outline(kind, length):
    """Half-widths along a leaf from stalk to tip."""
    rows = 8
    shape = []
    for i in range(rows + 1):
        t = i / rows
        if kind == "lobed":
            width = 0.55 * length * math.sin(math.pi * t ** 0.75) * (1 + 0.28 * math.sin(3 * math.pi * t + 0.4))
        else:
            width = 0.30 * length * math.sin(math.pi * t ** 0.7)
        shape.append((t * length, width))
    return shape


def add_leaf(verts, faces, tints, place, kind, length, tint):
    """One leaf, folded a little along its midrib and drooping at the tip."""
    base = len(verts)
    shape = leaf_outline(kind, length)
    for y, width in shape:
        droop = -0.18 * y * y / length
        for side in (-1, 0, 1):
            fold = 0.12 * width if side else 0.0
            verts.append(place @ Vector((side * width, y, droop + fold)))
    for i in range(len(shape) - 1):
        a = base + i * 3
        b = a + 3
        faces.append((a, a + 1, b + 1, b))
        faces.append((a + 1, a + 2, b + 2, b + 1))
        tints.extend([tint, tint])


def add_flower(verts, faces, tints, place, kind, size, tint):
    if kind == "bracts":
        petals, length, cup = 3, size, 0.5
    elif kind == "star":
        petals, length, cup = 5, size * 0.6, 0.1
    else:
        petals, length, cup = 4, size * 0.7, 1.2
    for p in range(petals):
        turn = Matrix.Rotation(2 * math.pi * p / petals, 4, 'Z') @ Matrix.Rotation(-cup, 4, 'X')
        add_leaf(verts, faces, tints, place @ turn, "ovate" if kind != "star" else "petal", length, tint)


def oriented(at, outward, rng):
    forward = (outward * 0.8 + Vector((0, 0, 0.6)) +
               Vector((rng.uniform(-1, 1), rng.uniform(-1, 1), rng.uniform(-0.5, 1))) * 0.5).normalized()
    side = forward.cross(Vector((rng.uniform(-1, 1), rng.uniform(-1, 1), 1))).normalized()
    normal = side.cross(forward).normalized()
    m = Matrix((side, forward, normal)).transposed().to_4x4()
    m.translation = at
    return m


def leaf_material(name, colour):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    p = nodes["Principled BSDF"]
    p.inputs["Roughness"].default_value = 0.45
    p.inputs["Subsurface Weight"].default_value = 0.25
    p.inputs["Subsurface Radius"].default_value = (0.05, 0.1, 0.02)
    tint = nodes.new("ShaderNodeAttribute")
    tint.attribute_name = "tint"
    multiply = nodes.new("ShaderNodeMix")
    multiply.data_type = 'RGBA'
    multiply.blend_type = 'MULTIPLY'
    multiply.inputs["Factor"].default_value = 1.0
    multiply.inputs[6].default_value = (*colour, 1)
    links.new(tint.outputs["Color"], multiply.inputs[7])
    links.new(multiply.outputs[2], p.inputs["Base Color"])
    return m


def mesh_object(name, verts, faces, tints, mat):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(v) for v in verts], [], faces)
    colours = mesh.color_attributes.new("tint", 'FLOAT_COLOR', 'FACE')
    for i, t in enumerate(tints):
        colours.data[i].color = (t, t, t * 0.9, 1)
    mesh.materials.append(mat)
    for polygon in mesh.polygons:
        polygon.use_smooth = True
    o = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(o)
    o["plant"] = True
    return o


def stems_object(name, strands, species):
    curve = bpy.data.curves.new(name, 'CURVE')
    curve.dimensions = '3D'
    curve.bevel_depth = 1.0
    curve.bevel_resolution = 2
    curve.use_fill_caps = True
    for points, radii in strands:
        spline = curve.splines.new('POLY')
        spline.points.add(len(points) - 1)
        for point, at, r in zip(spline.points, points, radii):
            point.co = (*at, 1)
            point.radius = r
    curve.materials.append(material(f"{species.name} stem", species.stem, roughness=0.8))
    o = bpy.data.objects.new(name, curve)
    bpy.context.scene.collection.objects.link(o)
    o["plant"] = True
    return o


def plants(joints, members, growth, rng_seed=SEED):
    """Every plant's stems, leaves and flowers, `growth` metres from the soil."""
    for o in [o for o in bpy.data.objects if o.get("plant")]:
        bpy.data.objects.remove(o)
    rng = random.Random(rng_seed)
    footing = feet(joints)
    roots = []
    for key, at in footing:
        pocket = pocket_for(at)
        roots.append((key, (at - pocket).length, pocket))
    reach, holder = grown(joints, members, [(key, already) for key, already, _ in roots])
    centre = sum(joints.values(), Vector()) / len(joints)
    order = (0, 2, 1, 3)
    per_plant = {i: {"strands": [], "leaves": ([], [], []), "flowers": ([], [], [])} for i in range(len(roots))}

    def dress(plant, species, path, start_distance):
        """Leaves and flowers along a stretch of stem: younger toward the
        tip, the flowers on the older wood."""
        bag = per_plant[plant]
        travelled = start_distance
        for i in range(1, len(path)):
            step = (path[i] - path[i - 1]).length
            travelled += step
            age = growth - travelled
            if age < 0:
                break
            maturity = min(1.0, age / 1.5)
            bushiness = 1 + min(1.5, age / 10)
            if rng.random() < species.leaves_per_metre * bushiness * step * (0.4 + 0.6 * maturity):
                outward = (path[i] - centre)
                outward.z *= 0.3
                place = oriented(path[i], outward.normalized(), rng)
                size = species.leaf_length * (0.35 + 0.65 * maturity) * rng.uniform(0.75, 1.15)
                add_leaf(*bag["leaves"], place, species.leaf, size, rng.uniform(0.7, 1.15))
            if species.flower and age > 1.2 and rng.random() < species.flowers_per_metre * step * min(1.0, (age - 1.2) / 2):
                outward = (path[i] - centre).normalized()
                place = oriented(path[i] + outward * 0.02, outward, rng)
                add_flower(*bag["flowers"], place, species.flower, species.flower_size * rng.uniform(0.8, 1.2),
                           rng.uniform(0.85, 1.1))

    for plant, (key, already, pocket) in enumerate(roots):
        species = SPECIES[order[plant]]
        foot = joints[key]
        trunk = [pocket + Vector((0, 0, -0.05))] + [pocket.lerp(foot, t / 10) + Vector((0, 0, 0.05 * math.sin(math.pi * t / 10))) for t in range(1, 11)]
        for strand in range(3 if growth > 3 else 1):
            twist = [p + Vector((math.cos(i + strand * 2), math.sin(i + strand * 2), 0)) * 0.012 for i, p in enumerate(trunk)]
            reach_here = min(growth, already)
            cut = twist[: max(2, int(len(twist) * min(1.0, reach_here / already)))]
            radius = species.stem_radius * (1 + min(growth, 12) / 6)
            per_plant[plant]["strands"].append((cut, [radius * (1 - 0.3 * i / len(cut)) for i in range(len(cut))]))
            dress(plant, species, cut, 0.0)

    for index, (kind, a, b) in enumerate(members):
        plant = holder[index]
        species = SPECIES[order[plant]]
        distance = reach[plant]
        for start, end in ((a, b), (b, a)):
            d = distance.get(start, math.inf)
            if d >= growth:
                continue
            length = (joints[end] - joints[start]).length
            covered = min(length, growth - d)
            other = distance.get(end, math.inf)
            if other < d:
                covered = min(covered, max(0.0, (length + other - d) / 2))
            if covered < 0.05:
                continue
            age = growth - d
            strands = 1 + (age > 3) + (age > 7) + 2 * (age > 14) + (kind == "Push" and age > 2)
            around = (0.028 if kind == "Push" else 0.008) + species.stem_radius
            for strand in range(strands):
                tip = joints[start].lerp(joints[end], covered / length)
                path = helix(joints[start], tip, around + 0.006 * strand, rng.uniform(0, 2 * math.pi),
                             rng.uniform(0.8, 1.6) / PITCH * (1 if strand % 2 else -1) * 0.35)
                thick = species.stem_radius * (0.5 + 0.5 * min(1.0, age / 6))
                radii = [thick * (1 - 0.6 * i / len(path) * min(1.0, covered / max(age, 0.1))) for i in range(len(path))]
                per_plant[plant]["strands"].append((path, radii))
                dress(plant, species, path, d)

    for plant, bag in per_plant.items():
        species = SPECIES[order[plant]]
        name = f"{species.name} {plant + 1}"
        if bag["strands"]:
            stems_object(f"{name} stems", bag["strands"], species)
        if bag["leaves"][1]:
            mesh_object(f"{name} leaves", *bag["leaves"], leaf_material(f"{species.name} leaf", species.leaf_colour))
        if bag["flowers"][1]:
            mesh_object(f"{name} flowers", *bag["flowers"], leaf_material(f"{species.name} flower", species.flower_colour))
    leaves = sum(len(bag["leaves"][1]) // 16 for bag in per_plant.values())
    print(f"growth {growth} m: about {leaves} leaves")


def sky(scene):
    """Crete in June, early afternoon: a high, hard sun from the south-west,
    behind the camera's left shoulder, in a deep clear sky."""
    elevation, azimuth = math.radians(58), math.radians(215)
    world = bpy.data.worlds.new("Crete")
    world.use_nodes = True
    nodes, links = world.node_tree.nodes, world.node_tree.links
    texture = nodes.new("ShaderNodeTexSky")
    texture.sky_type = 'NISHITA'
    texture.sun_elevation = elevation
    texture.sun_rotation = azimuth
    texture.air_density = 1.0
    texture.dust_density = 0.2
    texture.ozone_density = 1.5
    texture.sun_disc = False
    links.new(texture.outputs["Color"], nodes["Background"].inputs["Color"])
    nodes["Background"].inputs["Strength"].default_value = 0.25
    scene.world = world
    sun = bpy.data.lights.new("Sun", 'SUN')
    sun.energy = 8.0
    sun.color = (1.0, 0.96, 0.9)
    sun.angle = math.radians(0.53)
    light = bpy.data.objects.new("Sun", sun)
    # Pointing down at `elevation`, from the direction Nishita puts its sun.
    light.rotation_euler = (math.radians(90) - elevation, 0, azimuth + math.radians(90))
    scene.collection.objects.link(light)


def camera(scene):
    look = bpy.data.objects.new("Look", None)
    look.location = (0.3, 0, 2.0)
    scene.collection.objects.link(look)
    data = bpy.data.cameras.new("Camera")
    data.lens = 35
    data.dof.use_dof = True
    data.dof.focus_object = look
    data.dof.aperture_fstop = 8
    cam = bpy.data.objects.new("Camera", data)
    cam.location = CAMERA
    track = cam.constraints.new('TRACK_TO')
    track.target = look
    scene.collection.objects.link(cam)
    scene.camera = cam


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
    scene.cycles.samples = 64 if preview else 384
    scene.cycles.use_denoising = True
    scene.render.resolution_x = 1920
    scene.render.resolution_y = 1080
    scene.render.resolution_percentage = 50 if preview else 100
    scene.render.image_settings.file_format = 'PNG'
    scene.view_settings.view_transform = 'AgX'
    scene.view_settings.look = 'AgX - Punchy'
    scene.view_settings.exposure = 0.2


def main():
    said = arguments()
    preview = "--preview" in said
    chosen = [said[said.index("--stage") + 1]] if "--stage" in said else [name for name, _ in STAGES]
    scene = empty_scene()
    lift, joints, members = fabric()
    import_fabric(lift)
    plinth([pocket_for(at) for _, at in feet(joints)])
    garden(CAMERA)
    sky(scene)
    camera(scene)
    render_settings(scene, preview)
    os.makedirs(FOLDER, exist_ok=True)
    for name, growth in STAGES:
        if name not in chosen:
            continue
        plants(joints, members, growth)
        scene.render.filepath = os.path.join(FOLDER, f"{name}{'-preview' if preview else ''}.png")
        bpy.ops.render.render(write_still=True)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(FOLDER, "Mamidakis.blend"))


main()
