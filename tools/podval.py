#!/usr/bin/env python3
"""Лист подвала в объёме: assets/art/podval.webp и вырезки src/lobby/leaf.rs.

Всё вырезано из картины подвала (docs/design/art/cellar.webp) и листа двора (assets/art/balkon.webp).
Чистой стены, кожи и ржавчины на картине куски маленькие, поэтому большие сшиваются из них заплатами
(швы идут там, где соседние заплаты похожи). Нужны numpy и Pillow: python3 tools/podval.py
"""
from pathlib import Path

import numpy as np
from numpy.lib.stride_tricks import sliding_window_view
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
CELLAR = Image.open(ROOT / "docs/design/art/cellar.webp").convert("RGB")
YARD = Image.open(ROOT / "assets/art/balkon.webp").convert("RGBA")
SIZE = (2048, 2560)
PAD = 4
rng = np.random.default_rng(11)


def seam(cost):
    """Самый дешёвый шов сверху вниз: сколько точек слева оставить в каждой строке."""
    c = cost.copy()
    for y in range(1, len(c)):
        near = np.pad(c[y - 1], 1, constant_values=np.inf)
        c[y] += np.minimum(np.minimum(near[:-2], near[1:-1]), near[2:])
    x = int(c[-1].argmin())
    way = [x]
    for row in c[-2::-1]:
        left = max(x - 1, 0)
        x = left + int(row[left : x + 2].argmin())
        way.append(x)
    return way[::-1]


def quilt(boxes, w, h, block=46, over=16, tries=1500, tol=0.12):
    """Кусок w×h, сшитый из квадратов, взятых в `boxes` картины."""
    art = np.asarray(CELLAR, np.float32) / 255
    step = block - over
    nx, ny = (w - over + step - 1) // step, (h - over + step - 1) // step
    out = np.zeros((ny * step + over, nx * step + over, 3), np.float32)
    parts = [p for x0, y0, x1, y1 in boxes for p in (art[y0:y1, x0:x1], art[y0:y1, x0:x1][:, ::-1])]
    views = [sliding_window_view(p, (block, block), axis=(0, 1)).transpose(0, 1, 3, 4, 2) for p in parts]
    many = np.array([v.shape[0] * v.shape[1] for v in views])
    for y in range(0, ny * step, step):
        for x in range(0, nx * step, step):
            pick = rng.choice(len(views), tries, p=many / many.sum())
            some = np.stack([views[k][rng.integers(views[k].shape[0]), rng.integers(views[k].shape[1])] for k in pick])
            old = out[y : y + block, x : x + block]
            miss = np.zeros(tries)
            if x:
                miss += ((some[:, :, :over] - old[:, :over]) ** 2).sum((1, 2, 3))
            if y:
                miss += ((some[:, :over] - old[:over]) ** 2).sum((1, 2, 3))
            new = some[rng.choice(np.nonzero(miss <= miss.min() * (1 + tol))[0])]
            mask = np.ones((block, block), bool)
            if x:
                for r, s in enumerate(seam(((new[:, :over] - old[:, :over]) ** 2).sum(2))):
                    mask[r, :s] = False
            if y:
                for r, s in enumerate(seam(((new[:over] - old[:over]) ** 2).sum(2).T)):
                    mask[:s, r] = False
            old[mask] = new[mask]
    return Image.fromarray((out[:h, :w] * 255).astype(np.uint8)).convert("RGBA")


def crop(x0, y0, x1, y1, k=1.0):
    im = CELLAR.crop((x0, y0, x1, y1)).convert("RGBA")
    return im.resize((round(im.width * k), round(im.height * k)), Image.LANCZOS) if k != 1 else im


def flat(corners, w, h):
    """Нарисованное наискось — ровно: углы по кругу от левого верхнего."""
    a, b, c, d = corners
    return CELLAR.transform((w, h), Image.QUAD, (*a, *d, *c, *b), Image.BICUBIC).convert("RGBA")


def fridge():
    """Дверца холодильника без нарисованной ручки: она лепная (`emote::props::HANDLE`), вместо неё — чистая краска."""
    im = np.asarray(flat([(744, 236), (930, 236), (930, 544), (748, 544)], 260, 430), np.float32).copy()
    (x, y, w, h), (sx, sy) = (28, 119, 38, 124), (194, 264)
    e = np.minimum(np.minimum(np.arange(w), w - 1 - np.arange(w))[None], np.minimum(np.arange(h), h - 1 - np.arange(h))[:, None])
    k = np.clip((e + 1) / 4, 0, 1)[..., None]
    im[y : y + h, x : x + w] = im[y : y + h, x : x + w] * (1 - k) + im[sy : sy + h, sx : sx + w] * k
    return Image.fromarray(im.astype(np.uint8))


def cloth(points, k=1.5):
    """Вырезать по контуру."""
    xs, ys = zip(*points)
    x0, y0, x1, y1 = min(xs) - 2, min(ys) - 2, max(xs) + 2, max(ys) + 2
    im = crop(x0, y0, x1, y1, k)
    mask = Image.new("L", (im.width * 4, im.height * 4))
    ImageDraw.Draw(mask).polygon([((x - x0) * k * 4, (y - y0) * k * 4) for x, y in points], fill=255)
    im.putalpha(mask.resize(im.size, Image.LANCZOS))
    return im


def yard(x0, y0, x1, y1, dirt=0.0):
    """Вырезка с листа двора; `dirt` — насколько испачкать полом подвала."""
    im = YARD.crop((x0, y0, x1, y1))
    if dirt:
        a = np.asarray(im, np.float32)
        d = np.asarray(CELLAR.crop((640, 600, 940, 900)).resize(im.size, Image.LANCZOS).convert("L"), np.float32)
        d = np.clip(d / np.median(d), 0.55, 1.5)[..., None]
        a = np.concatenate([a[..., :3] * (1 - dirt + dirt * d) * (1 - 0.18 * dirt), a[..., 3:]], 2)
        im = Image.fromarray(np.clip(a, 0, 255).astype(np.uint8))
    return im


def planks(w=560, h=280, n=4):
    """Доски: у каждой свой тон, волокно вдоль, сучки, гвозди по концам; щели — тушью."""
    rng = np.random.default_rng(7)
    y, x = np.mgrid[0:h, 0:w].astype(np.float32)
    tall = h / n
    out = np.zeros((h, w, 3), np.float32)

    def smooth(a, k, axis):
        kern = np.hanning(k + 2)[1:-1]
        return np.apply_along_axis(lambda r: np.convolve(np.pad(r, k // 2 + 1, mode="wrap"), kern / kern.sum(), "same")[k // 2 + 1 : -(k // 2 + 1)][: len(r)], axis, a)

    for k in range(n):
        top, low = round(k * tall), round((k + 1) * tall)
        g = smooth(smooth(rng.normal(size=(low - top, w)), 161, 1), 3, 0)
        g /= g.std()
        # сучки: волокно обтекает
        wave = np.zeros_like(g)
        for _ in range(2):
            cx, cy = rng.uniform(0.1, 0.9) * w, rng.uniform(0.3, 0.7) * tall
            d = np.hypot((x[top:low] - cx) / 2.6, y[top:low] - top - cy)
            wave += np.exp(-((d / 9) ** 2)) * 2.4 - np.exp(-(((d - 13) / 4) ** 2)) * 0.8
        tone = np.array([150, 96, 52], np.float32) * rng.uniform(0.86, 1.12)
        c = tone * (1 + 0.13 * np.clip(g, -2, 2) - 0.22 * wave)[..., None]
        # фаска: сверху светлее, снизу темнее; щель
        e = np.minimum(y[top:low] - top, low - 1 - y[top:low])
        c *= (1 + 0.22 * np.clip(1 - (y[top:low] - top - 3) / 5, 0, 1) - 0.3 * np.clip(1 - (low - 4 - y[top:low]) / 7, 0, 1))[..., None]
        c[e < 2.5] = (26, 17, 14)
        for nx in (22, w - 22):
            for ny in (0.28, 0.72):
                d = np.hypot(x[top:low] - nx, y[top:low] - top - ny * tall)
                c[d < 5] = (52, 46, 44)
                c[np.hypot(x[top:low] - nx + 1.5, y[top:low] - top - ny * tall + 1.5) < 1.8] = (150, 142, 130)
        out[top:low] = c
    out[:, :2] = out[:, -2:] = (26, 17, 14)
    return Image.fromarray(np.clip(out, 0, 255).astype(np.uint8)).convert("RGBA")


TANK = [(1101, 76), (1105, 68), (1111, 66), (1113, 78), (1112, 90), (1117, 97), (1128, 101), (1140, 98), (1145, 90), (1147, 85), (1150, 75), (1157, 75), (1158, 88), (1154, 112), (1155, 130), (1159, 138), (1158, 195), (1140, 192), (1118, 191), (1100, 186), (1081, 182), (1088, 158), (1090, 130), (1097, 122), (1101, 106)]
PANTS = [(1174, 89), (1180, 90), (1182, 80), (1187, 80), (1187, 91), (1210, 95), (1240, 96), (1266, 95), (1267, 85), (1275, 85), (1273, 95), (1277, 95), (1277, 106), (1272, 106), (1272, 150), (1256, 149), (1246, 154), (1238, 168), (1223, 165), (1206, 167), (1201, 156), (1191, 148), (1172, 144), (1176, 118), (1176, 102), (1174, 102)]
SOCK_A = [(1305, 93), (1314, 93), (1315, 76), (1322, 76), (1321, 92), (1327, 93), (1326, 106), (1322, 107), (1321, 132), (1324, 142), (1318, 153), (1308, 166), (1302, 179), (1294, 182), (1287, 176), (1287, 164), (1300, 142), (1304, 125), (1304, 106)]
SOCK_B = [(1338, 91), (1347, 92), (1349, 73), (1357, 74), (1355, 91), (1360, 91), (1359, 103), (1357, 104), (1356, 133), (1359, 146), (1350, 160), (1341, 178), (1336, 188), (1325, 190), (1321, 182), (1322, 172), (1334, 148), (1337, 125), (1338, 104)]
TOWEL = [(1378, 87), (1420, 78), (1462, 68), (1461, 50), (1468, 50), (1469, 65), (1474, 64), (1474, 100), (1479, 145), (1481, 164), (1482, 173), (1476, 178), (1460, 182), (1440, 190), (1420, 198), (1400, 206), (1384, 210), (1372, 211), (1374, 190), (1377, 150), (1379, 110)]

PIECES = {
    "FLOOR": crop(0, 569, 1672, 941),
    "WALL": quilt([(1345, 216, 1399, 536), (1060, 488, 1400, 544), (945, 488, 1100, 544), (955, 340, 1003, 440)], 1000, 520),
    "BRICKS": quilt([(570, 78, 672, 160)], 640, 400, 40, 14),
    "LEATHER": quilt([(345, 385, 480, 462), (350, 505, 510, 545), (440, 384, 480, 460)], 300, 200, 34, 12),
    "ENAMEL": quilt([(752, 420, 772, 530), (775, 455, 850, 500), (775, 380, 800, 480)], 120, 200, 18, 6),
    "RUST": quilt([(48, 200, 134, 300), (60, 60, 134, 150)], 200, 260, 40, 14),
    "STAIRWELL": quilt([(1424, 215, 1556, 332), (1424, 330, 1500, 380)], 240, 300, 44, 16),
    "FRIDGE": fridge(),
    "BOARD": flat([(995, 230), (1319, 228), (1319, 429), (995, 431)], 486, 302),
    "POSTER": flat([(236, 143), (396, 126), (398, 337), (235, 338)], 243, 318),
    "PHOTO": flat([(413, 287), (492, 274), (502, 336), (424, 351)], 160, 128),
    "WINDOW": flat([(808, 63), (1022, 60), (1022, 146), (808, 147)], 428, 172),
    "GATE": flat([(1566, 206), (1645, 166), (1645, 562), (1566, 538)], 190, 420),
    "PLANKS": planks(),
    "CRATE": yard(1887, 1986, 2031, 2130, 0.8),
    "CRATE_UP": yard(361, 2164, 505, 2308, 0.8),
    "RUG": yard(1351, 5, 1847, 325, 0.9),
    "BOOMBOX": yard(335, 1792, 671, 1972, 0.5),
    "TREAD": yard(979, 2562, 1123, 2610, 0.6),
    "TYRE": yard(1543, 2562, 1687, 2598, 0.6),
    "TANK": cloth(TANK),
    "PANTS": cloth(PANTS),
    "SOCK_A": cloth(SOCK_A),
    "SOCK_B": cloth(SOCK_B),
    "TOWEL": cloth(TOWEL),
    "WHITE": Image.new("RGBA", (12, 12), (255, 255, 255, 255)),
}


def main():
    sheet, cuts = Image.new("RGBA", SIZE), {}
    x = y = tall = 0
    for name, im in sorted(PIECES.items(), key=lambda p: -p[1].height):
        w, h = im.width + 2 * PAD, im.height + 2 * PAD
        if x + w > SIZE[0]:
            x, y, tall = 0, y + tall, 0
        tall = max(tall, h)
        assert y + h <= SIZE[1], f"не влезло: {name}"
        # край повторён: на уменьшенных копиях не подмешивается сосед
        a = np.pad(np.asarray(im), ((PAD, PAD), (PAD, PAD), (0, 0)), mode="edge")
        sheet.paste(Image.fromarray(a), (x, y))
        cuts[name] = (x + PAD, y + PAD, x + PAD + im.width, y + PAD + im.height)
        x += w
    used = (y + tall + 3) // 4 * 4
    sheet = sheet.crop((0, 0, SIZE[0], used))
    sheet.save(ROOT / "assets/art/podval.webp", quality=90, method=6)
    rows = [f"pub const {n}: Cut = [{', '.join(f'{v}.' for v in cuts[n])}];" for n in PIECES]
    head = f"//! Вырезки листа `podval.webp`: пишет tools/podval.py, руками не править.\nuse bevy::math::Vec2;\n\nuse crate::space::Cut;\n\npub const LEAF: Vec2 = Vec2::new({SIZE[0]}., {used}.);\n"
    (ROOT / "src/lobby").mkdir(exist_ok=True)
    (ROOT / "src/lobby/leaf.rs").write_text(head + "\n".join(rows) + "\n")
    print(sheet.size, (ROOT / "assets/art/podval.webp").stat().st_size // 1024, "КБ")


if __name__ == "__main__":
    main()
