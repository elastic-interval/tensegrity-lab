"""Amsterdam canal-house fronts from photographs, for the eyed swarm's
canal (scripts/blender/water_strider.py): each a CC0 photo from Wikimedia Commons
(by Ceescamel, along the Prinsengracht), fetched 1920 px wide, straightened
so its fronts stand square, its sky cut away, and its windows found (each
pane enclosed by white frame) and each window chosen dark or lit.

    Blender -b --python scripts/blender/facades.py

writes blender/water-strider/facades/<name>.png (colour, sky clear) and
<name>-panes.png (white where a lit room, grey where dark glass).
"""
import os
import urllib.parse
import urllib.request

import bpy
import numpy as np

PROJECT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
FOLDER = os.path.join(PROJECT, "blender", "water-strider", "facades")
PPM = 60.0
LIT = 0.3

# Each photo: its Commons file, one house front's corners in the photo
# (1920 × 2560, top left, top right, bottom right at the pavement, bottom
# left), that front's width and its height from the pavement to the
# corners' top, in metres, and how many metres to keep beside it (left,
# right) and above it.
FACADES = {
    "prinsengracht-533": ("2025 Prinsengracht 533, Asd.jpg",
                          ((704, 512), (1195, 512), (1276, 1899), (565, 1899)), 5.5, 12.6, (4.6, 5.2, 4.0)),
    "prinsengracht-384": ("2026 Prinsengracht 384, Asd.jpg",
                          ((378, 448), (1232, 448), (1408, 1888), (224, 1888)), 6.5, 10.2, (3.5, 6.0, 5.0)),
    "prinsengracht-408": ("2026 Prinsengracht 408, Asd.jpg",
                          ((512, 480), (1120, 480), (1184, 1920), (480, 1920)), 5.5, 13.0, (4.0, 7.0, 3.0)),
    "prinsengracht-422": ("2026 Prinsengracht 422, Asd (A).jpg",
                          ((336, 336), (1472, 80), (1504, 2240), (128, 2240)), 10.0, 16.6, (1.5, 4.0, 2.0)),
    "prinsengracht-611": ("2025 Prinsengracht 611, Asd.jpg",
                          ((512, 288), (1888, 272), (1920, 1888), (480, 1888)), 12.0, 14.0, (4.5, 0.5, 2.5)),
    "prinsengracht-420": ("2026 Prinsengracht 420, Asd (A).jpg",
                          ((864, 512), (1376, 512), (1504, 1792), (848, 1792)), 6.0, 13.2, (9.0, 4.0, 3.0)),
}


def fetch(name, commons):
    path = os.path.join(FOLDER, "src", name + ".jpg")
    if not os.path.exists(path):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        url = "https://commons.wikimedia.org/wiki/Special:FilePath/" + urllib.parse.quote(commons) + "?width=1920"
        request = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0 (compatible; render-script/0.1)"})
        with urllib.request.urlopen(request) as response, open(path, "wb") as f:
            f.write(response.read())
    return path


def grow(seed, allowed):
    """`seed` spread through the `allowed` pixels it touches."""
    while True:
        n = seed.copy()
        n[1:] |= seed[:-1]
        n[:-1] |= seed[1:]
        n[:, 1:] |= seed[:, :-1]
        n[:, :-1] |= seed[:, 1:]
        n &= allowed
        if (n == seed).all():
            return n
        seed = n


def labels(mask):
    """Each connected part of `mask` numbered by its least pixel index."""
    h, w = mask.shape
    big = h * w
    label = np.where(mask, np.arange(big).reshape(h, w), big)
    while True:
        n = label.copy()
        n[1:] = np.minimum(n[1:], label[:-1])
        n[:-1] = np.minimum(n[:-1], label[1:])
        n[:, 1:] = np.minimum(n[:, 1:], label[:, :-1])
        n[:, :-1] = np.minimum(n[:, :-1], label[:, 1:])
        n = np.where(mask, n, big)
        if (n == label).all():
            return label
        label = n


def straighten(name, commons, quad, width, height, margins, rng):
    img = bpy.data.images.load(fetch(name, commons))
    w, h = img.size
    px = np.array(img.pixels[:], dtype=np.float32).reshape(h, w, 4)
    left, right, top = margins
    ow, oh = int((left + width + right) * PPM), int((height + top) * PPM)
    dst = [(left * PPM, top * PPM), ((left + width) * PPM, top * PPM),
           ((left + width) * PPM, (top + height) * PPM), (left * PPM, (top + height) * PPM)]
    a, b = [], []
    for (x, y), (u, v) in zip(dst, quad):
        a.append([x, y, 1, 0, 0, 0, -u * x, -u * y])
        b.append(u)
        a.append([0, 0, 0, x, y, 1, -v * x, -v * y])
        b.append(v)
    m = np.append(np.linalg.solve(np.array(a), np.array(b)), 1).reshape(3, 3)
    ys, xs = np.mgrid[0:oh, 0:ow].astype(np.float32)
    q = m @ np.stack([xs.ravel(), ys.ravel(), np.ones(xs.size)])
    u, v = q[0] / q[2], q[1] / q[2]
    inside = ((u >= 0) & (u < w - 1) & (v >= 0) & (v < h - 1)).reshape(oh, ow)
    ui, vi = np.clip(u, 0, w - 1).astype(int), np.clip(v, 0, h - 1).astype(int)
    rgb = px[h - 1 - vi, ui, :3]
    r, g, bl = (c.reshape(oh, ow) for c in rgb.T)
    lum = 0.3 * r + 0.6 * g + 0.1 * bl
    sat = np.maximum(np.maximum(r, g), bl) - np.minimum(np.minimum(r, g), bl)

    # the sky, and leaves against it: what is sky- or leaf-coloured and
    # reaches the top
    skyish = ((bl > r + 0.03) & (lum > 0.4)) | (lum > 0.75) | ((g > r + 0.03) & (g > bl))
    open_ = skyish | ~inside
    seed = np.zeros_like(open_)
    seed[0] = open_[0]
    sky = grow(seed, open_)
    leaf = (g > r + 0.03) & (g > bl)
    leaf[int((top + 0.5) * PPM):] = False
    sky |= leaf

    # the windows: what white frames close in, neither sky nor wall
    white = (lum > 0.5) & (sat < 0.1) & (bl < r + 0.04)
    for _ in range(2):
        n = white.copy()
        n[1:] |= white[:-1]
        n[:-1] |= white[1:]
        n[:, 1:] |= white[:, :-1]
        n[:, :-1] |= white[:, 1:]
        white = n
    free = ~white & ~sky & inside
    seed = np.zeros_like(free)
    seed[0], seed[-1], seed[:, 0], seed[:, -1] = free[0], free[-1], free[:, 0], free[:, -1]
    wall = grow(seed | (free & sky), free)
    pane = free & ~wall
    pane[int((top + height - 0.3) * PPM):] = False
    parts = labels(pane)
    sizes = np.bincount(parts[pane], minlength=oh * ow + 1)
    area = sizes[np.minimum(parts, oh * ow)] / PPM ** 2
    pane &= (area > 0.04) & (area < 2.5)
    # a window's panes, across their bars, lit or dark together
    joined = pane.copy()
    for _ in range(int(0.08 * PPM)):
        n = joined.copy()
        n[1:] |= joined[:-1]
        n[:-1] |= joined[1:]
        n[:, 1:] |= joined[:, :-1]
        n[:, :-1] |= joined[:, 1:]
        joined = n
    windows = labels(joined)
    room = np.zeros((oh, ow), np.float32)
    for k in np.unique(windows[pane]):
        room[pane & (windows == k)] = 1.0 if rng.random() < LIT else 0.5

    alpha = (inside & ~sky).astype(np.float32)
    colour = np.concatenate([rgb, alpha.reshape(-1, 1)], axis=1).reshape(oh, ow, 4)
    rooms = np.stack([room, room, room, np.ones_like(room)], axis=-1)
    # only the columns the photo covers from the top of the fronts down
    covered = np.nonzero(inside[int(top * PPM):].mean(axis=0) > 0.97)[0]
    a, b = covered[0], covered[-1] + 1
    colour, rooms, ow = colour[:, a:b], rooms[:, a:b], b - a
    save(f"{name}.png", colour[::-1].copy(), ow, oh)
    save(f"{name}-panes.png", rooms[::-1].copy(), ow, oh)
    print(f"FACADE {name}: {ow / PPM:.1f} × {oh / PPM:.1f} m kept, {len(np.unique(windows[pane]))} windows")


def save(file, pixels, w, h):
    image = bpy.data.images.new(file, w, h, alpha=True)
    image.pixels = pixels.ravel()
    image.filepath_raw = os.path.join(FOLDER, file)
    image.file_format = 'PNG'
    image.save()


def main():
    os.makedirs(FOLDER, exist_ok=True)
    rng = np.random.default_rng(533)
    for name, (commons, quad, width, height, margins) in FACADES.items():
        straighten(name, commons, quad, width, height, margins, rng)


if __name__ == "__main__":
    main()
