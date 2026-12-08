# Tensegrity Lab

Tensegrity Lab is for efficiently exploring spatial structures based on
pure pairwise push and pull forces using the [Rust](https://www.rust-lang.org/) stack,
and for building them for real.

![Open Claw](open-claw.png)

*Open Claw, built in 2026: 46 struts in threefold symmetry, standing on three truss columns. Red marks
cable ends whose hardware collides, magenta cables too short to make.*

![Headless Hug](headless-hug.png)

*Headless Hug, next, to be built in 2027: standing on its two feet and held by four guy lines, 64 aluminium
struts and 240 steel cables, about 8 m tall.*

*Both are drawn by the app's own renderer: `cargo test --release --lib export_readme_images -- --ignored`.*

The goals of this project are:

* have a fast implementation of [Elastic Interval Geometry](docs/EIG.md), both native and web
* design tensegrity by melting tensegrity modules or "bricks" together, using a [Rust-embedded DSL](docs/DSL.md)
* facilitate the building of designed structures with real materials: the connectors, the parts list, laser-cutting drawings and the structural engineer's model all come from the simulation
* construct a Darwinian evolution of competing tensegrities with arbitrary fitness function

### Two Versions

There are two different versions which are maintained in parallel, the web version and the native version.

1. The native version is for designing tensegrities using the [Rust DSL](docs/DSL.md), and for preparing them to be built. Structures are defined programmatically in Rust and compiled directly into the binary. This provides type safety and better tooling than the older script-based approach.
2. The web version allows for selecting from the existing designs and is intended to facilitate building the physical tensegrity structures. When you click on the structure, you select a joint, and then you can select one of its adjacent intervals. The details about the interval appear above so you can construct a real world tensegrity. Scale can be calibrated easily.

None of this is really documented well enough yet that it is easy for beginners. You kind of have to want to dig in.

If you want to know more, please contact **pretenst@gmail.com**.

### Documentation

* [DSL](docs/DSL.md) — defining fabrics and their build plans
* [Elastic Interval Geometry](docs/EIG.md) — the physics
* [Joint naming](docs/joint-naming.md) — how joints and everything attached to them are named
* [Connectors](docs/connectors.md) — the hardware joining cables to struts, bridles and the parts list
* [Parts](docs/parts.md) — Headless Hug's bill of materials, part designs, sourcing and ordering
* [Fabric JSON](docs/fabric-json.md) — Headless Hug as built, for the structural engineer, and the handoff package
* [Bouwboek](docs/bouwboek/headless-hug.md) — the template for the engineer's report (in Dutch)
* [Open Claw summary](docs/openclaw-software-summary.md), [labeling symmetries](docs/labeling-symmetries.md)
* [GPU compute backend](docs/gpu-compute-backend.md), [evolution](docs/evolution.md), [articulation evolution](docs/articulation-evolution.md), [robot notes](docs/robot.md)

### Running Tensegrity Lab

First you will need Rust installed, and your copy of the source code.

1. [install rust](https://www.rust-lang.org/tools/install)
2. clone the [repository](https://github.com/elastic-interval/tensegrity-lab.git)
3. move into the **tensegrity-lab** directory

To run the native version:

    cargo run --release -- --fabric "Headless Hug"

The fabrics are `Headless Hug`, `Open Claw`, `Halo by Crane`, `Twisted Infinity`, `Propeller` and `Diamond`;
`--cycle` walks through them all. The window lists the keys that work at each moment.

To run the web version, [install trunk](https://trunkrs.dev/guide/getting-started/installation.html), then:

    trunk serve --release

Without `--release` the WebAssembly is unoptimized and runs slowly.

The web version opens on the gallery, which is fluxe.art's front page. To
deploy it there (it builds for /gallery/ and puts its page at the site's root):

    scripts/deploy-gallery.sh

### Building Headless Hug

The handoff package — the figure as built in JSON, the engineer's RFEM script, laser-cutting drawings,
the welding document, figures and the draft Bouwboek — comes from one build:

    cargo test --release --lib export_headless_hug_package -- --ignored

and the Bouwboek as a PDF from that ([WeasyPrint](https://weasyprint.org/) needed):

    python3 scripts/bouwboek/pdf.py HeadlessHug-<date>/HeadlessHug-bouwboek-<date>.md

### Blender pieces

Each piece rendered in Blender has a scene script in `scripts/blender/`, with its
every option in the script's opening comment. An ignored test in `src/blender_export.rs`
writes the piece as built to `blender/<piece>/<Name>.json` (not in git), and the
script builds the scene from that with `scripts/blender/tensegrity_fast_import.py`,
saving its `.blend` and working renders beside it. Textures and the night sky are
in `scripts/blender/assets/`.

- **Water Strider** (`water_strider.py`): on an Amsterdam canal at night, alone or as a swarm.
- **Open Claw** (`open_claw.py`): Penumbra, on its three truss towers with an LED
  orbiting its top, as stills, an orbit, slides and a flyover.
- **Twisted Infinity** (`mamidakis.py`): on a plinth on a Cretan lawn, grown over by climbers.
- **Propeller** (`propeller_blender.py`): a roller-coaster flight through it, the
  whole script written by `src/propeller_blender_export.rs` (edit that, not the script).

### Renders for the Amsterdam Light Festival 2027

Each piece is exported once, then built and rendered in Blender (`Blender` here is
`/Applications/Blender.app/Contents/MacOS/Blender`), from the project folder.
Everything goes to `renders/alf-2027/`. Without `--final` a render is a quick
preview (40% size, few samples, its name ending `-preview`); with it, full quality.
The schematics are always full size.

    cargo test --release --lib export_water_strider_for_blender -- --ignored --nocapture
    cargo test --release --lib export_open_claw_for_blender -- --ignored --nocapture

Shadow Strider (`scripts/blender/water_strider.py`), the strider throwing its shadow on a
facade across the canal: `nemo` (curved copper wall), `museum` (flat light stone),
`scrim` (a screen on the quay), `hoop` (where no building will do: a lycra
hexagon in a 10 m hoop on the quay edge, lit gently by a cool white LED
narrowed to it so none spills onto passers-by or windows), `hoops` (two
such screens facing each other across the canal, each with its own light),
or `all`:

    Blender -b --python scripts/blender/water_strider.py -- --shadow all [--final]           # shadow-strider-<facade>.png
    Blender -b --python scripts/blender/water_strider.py -- --shadow museum --movie [--final] # shadow-strider-museum-sweep.mp4, 10 s
    Blender -b --python scripts/blender/water_strider.py -- --shadow hoops --loop [--final]  # shadow-strider-hoops-loop.mp4: 6 s that loops unseen, the water moving, the two lights taking turns so one projection shows at a time
    Blender -b --python scripts/blender/water_strider.py -- --schematic                      # shadow-strider-schematic.png

The schematic prints the strut count, cable count, total strut length and size.

Swarm of Water Striders:

    Blender -b --python scripts/blender/water_strider.py -- --bridge [--bridge-span 14 --bridge-height 3] [--final]  # swarm-bridge.png
    Blender -b --python scripts/blender/water_strider.py -- --swarm --schematic   # swarm-schematic-strider.png, swarm-schematic-layout.png
    Blender -b --python scripts/blender/water_strider.py -- --detail [--final]    # swarm-strider-detail.png
    Blender -b --python scripts/blender/water_strider.py -- --view all [--final]  # swarm-quay, -across, -above, -among, -beside, -boat .png (or --view quay …)
    Blender -b --python scripts/blender/water_strider.py -- --view above --headlights [--final]  # swarm-above-headlights.png: the same, each strider turned outward, searching, with its head lamps and its foot LEDs in its colour instead of the light under it
    Blender -b --python scripts/blender/water_strider.py -- --view above --headlights --loop [--final]  # swarm-above-headlights-loop.mp4: the cover, its water rippling, 4 s that loops unseen
    Blender -b --python scripts/blender/water_strider.py -- --canopy all [--final] # swarm-canopy-cover.png, -street.png, swarm-canopy-movie.mp4 (12 s): a lycra hexagon stretched flat in a horizontal hoop over the swarm, lit from below, a passing boat's wake rocking it
    Blender -b --python scripts/blender/facades.py                               # blender/water-strider/facades/: CC0 Prinsengracht photos from Commons, straightened, for the eyed canal's house fronts
    Blender -b --python scripts/blender/water_strider.py -- --eyes all [--final]  # swarm-eyes-<view>.png: five striders feeding by the bridge on a winter's night, each with two warm lamps in its head lighting pools on the water past its front legs and shielded LEDs at its feet lighting its legs
    Blender -b --python scripts/blender/water_strider.py -- --eyes bridge,across,low [--final]  # some of the views: wide, bridge, close, quay, low, across
    Blender -b --python scripts/blender/water_strider.py -- --eyes ends [--day] [--final]  # swarm-eyes-ends[-day].png: a narrower canal, three by one end of the bridge and two by the other, the channel open, each strider's foot LEDs its own colour at equal brightness; --day the same view by an overcast winter's day
    Blender -b --python scripts/blender/water_strider.py -- --eyes loop [--final] # swarm-eyes-loop.mp4: 5 s from the bridge that loops unseen, its last second faded into its first
    Blender -b --python scripts/blender/water_strider.py -- --schematic --eyes all  # swarm-eyes-schematic-strider.png (lamps and beams), -layout.png (headings as arrows)

`--bridge-span` is the arch's width at the water and `--bridge-height` its clearance at the crown, in metres.

Open Claw's cover, landscape 1920×1080 and portrait 1080×1350:

    Blender -b --python scripts/blender/open_claw.py -- --cover [--final]   # open-claw-cover-landscape.png, open-claw-cover-portrait.png
