"""Лого, маскоты, баннер и иконка «Чушпанов» из пиксельных сеток игры (src/art_data.rs).

    python3 tools/branding.py   # нужен Pillow; пишет docs/img/*.webp и assets/icon.png
"""
import re
from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs/img"

# палитра «вечерний двор» (src/palette.rs)
INK, NIGHT, DUSK, PLUM = (30, 26, 34), (47, 44, 85), (74, 58, 104), (134, 85, 122)
CORAL, PEACH, LAMP, AMBER = (217, 116, 106), (242, 167, 116), (255, 214, 107), (224, 169, 74)
CREAM, PANEL, PANEL_DARK = (255, 241, 196), (139, 138, 160), (91, 86, 117)
ASPHALT, ASPHALT_DARK, CURB = (74, 70, 82), (58, 53, 64), (155, 147, 160)
RUST, STEEL, BIN, MUD = (168, 87, 74), (79, 124, 138), (63, 125, 90), (107, 90, 74)
WIN_DARK = (59, 56, 84)


# ---------- спрайты из art_data.rs ----------

def _parse(block):
    out = {}
    for m in re.finditer(r'key: "(\w+)".*?(?:head: \((\d+), (\d+)\)|brim: (\d+)).*?pal: &\[(.*?)\], grid: &\[(.*?)\]', block):
        pal = {c: tuple(map(int, rgb.split(","))) for c, rgb in re.findall(r"\('(.)', \[([\d,]+)\]\)", m.group(5))}
        grid = re.findall(r'"([^"]*)"', m.group(6))
        anchor = (int(m.group(2)), int(m.group(3))) if m.group(2) else int(m.group(4))
        out[m.group(1)] = (pal, grid, anchor)
    return out


_src = (ROOT / "src/art_data.rs").read_text(encoding="utf-8")
CHARS = _parse(_src.split("pub const HATS")[0])
HATS = _parse(_src.split("pub const HATS")[1])


def sprite(grid, pal):
    w = max(len(r) for r in grid)
    im = Image.new("RGBA", (w, len(grid)))
    for y, row in enumerate(grid):
        for x, c in enumerate(row):
            if c not in ". ":
                im.putpixel((x, y), pal.get(c, INK) + (255,))
    return im


def critter(key, hat=None, grid=None, flip=False):
    """Зверёк с шапкой, как в игре (art.rs: hat_offset). Холст 16×24, ноги внизу."""
    pal, g, (hx, hy) = CHARS[key]
    body = sprite(grid or g, {"y": LAMP, "o": AMBER, "w": (255, 255, 255), **pal})
    im = Image.new("RGBA", (16, 24))
    im.alpha_composite(body, (0, 8))
    if hat:
        hpal, hg, brim = HATS[hat]
        h = sprite(hg, hpal)
        im.alpha_composite(h, (hx - h.width // 2, 8 + hy - brim))
    return im.transpose(Image.FLIP_LEFT_RIGHT) if flip else im


CAP = sprite([".kkk.", "kyoyk", "kooyk", "kyook", ".kkk."], {"y": LAMP, "o": AMBER})
STAR = sprite([".y.", "yyy", ".y."], {"y": LAMP})
BANANA = sprite(["....kk", "...kyk", "kkkyyk", "kyyyk.", ".kkk.."], {"y": (242, 210, 74)})


# ---------- маскоты: новые позы поверх сеток сеттинга ----------

# Шнырь с крышечкой в зубах («бегает с добычей в зубах, даже когда её нет»), подмигивает
SHNYR = [
    "................",
    "..kk........kk..",
    ".kbak......kabk.",
    ".kaakkkkkkkkaak.",
    ".kaaaaaaaaaaaak.",
    "kammmaaaaaambmak",
    "kamwkmaaaambmbak",
    "kammmabbbbammmak",
    ".kaaabbkkbbaaak.",
    "..kaabbbbbbaak..",
    "..kkaawkwaaakk..",
    ".kaakkyoykakaak.",
    ".kak.kooykak.kak",
    "..k.kkyookak.k..",
    "....kakkkaak....",
    "....kkk..kkk....",
]

# Дохлик притворился мёртвым: на спине, лапы кверху, глаза закрыты, язык набок
DOHLIK = [
    "................",
    "................",
    "................",
    "....kk....kk....",
    "....kbk...kbk...",
    "....kbk...kbk...",
    "...kaaaaaaaaaak.",
    "...kaaaaaabaaak.",
    "..kkwwwkaabyaaak",
    ".kwwwwwwkaayyaak",
    "pwwwwwwwwkkaaakp",
    "kwkkwwkkwk.kkkp.",
    "pwwwwwwwwk....p.",
    "pkwwkkwwk.....pp",
    ".kpk..kpk.......",
    "..kk...kk.......",
]


# ---------- лого: свои пиксельные буквы ----------

LETTERS = {
    "Ч": ["XX....XX"] * 5 + ["XXX..XXX", ".XXXXXXX", "..XXXXXX"] + ["......XX"] * 4,
    "У": ["XX....XX"] * 5 + ["XXX..XXX", ".XXXXXXX", "..XXXXXX", "......XX", "XX...XXX", "XXXXXXX.", ".XXXXX.."],
    "Ш": ["XX...XX...XX"] * 10 + ["XXXXXXXXXXXX"] * 2,
    "П": ["XXXXXXXX"] * 2 + ["XX....XX"] * 10,
    "А": ["..XXXX..", ".XXXXXX.", "XXX..XXX"] + ["XX....XX"] * 3 + ["XXXXXXXX"] * 2 + ["XX....XX"] * 4,
    "Н": ["XX....XX"] * 5 + ["XXXXXXXX"] * 2 + ["XX....XX"] * 5,
    "Ы": ["XX........XX"] * 4 + ["XXXXXX....XX", "XXXXXXX...XX", "XX...XXX..XX", "XX....XX..XX", "XX....XX..XX", "XX...XXX..XX", "XXXXXXX...XX", "XXXXXX....XX"],
}
# сверху вниз: блик, фонарь, янтарь, персик
FILL = [CREAM] + [LAMP] * 5 + [AMBER] * 3 + [PEACH] * 3
EXTRUDE = [(168, 87, 74), (110, 52, 58), (70, 36, 52)]


def logo(word="ЧУШПАНЫ", bounce=(0, 1, 0, 1, 0, 1, 0), depth=3):
    """Буквы с заливкой-градиентом, контуром и объёмом вниз; буквы чуть пляшут."""
    gap = 2
    w = sum(len(LETTERS[c][0]) for c in word) + gap * (len(word) - 1)
    hh = len(LETTERS["Ч"])
    fill = Image.new("RGBA", (w, hh + max(bounce)))
    x = 0
    for c, dy in zip(word, bounce):
        for y, row in enumerate(LETTERS[c]):
            for i, ch in enumerate(row):
                if ch == "X":
                    fill.putpixel((x + i, y + dy), FILL[y] + (255,))
        x += len(LETTERS[c][0]) + gap
    pad = depth + 2
    im = Image.new("RGBA", (fill.width + pad * 2, fill.height + pad * 2))
    solid = lambda col: Image.new("RGBA", fill.size, col + (255,))
    mask = fill.getchannel("A")
    # объём: сдвинутые вниз копии, затем контур вокруг всего силуэта
    for d in range(depth, 0, -1):
        im.paste(solid(EXTRUDE[d - 1]), (pad, pad + d), mask)
    shape = im.getchannel("A").copy()
    shape.paste(255, (pad, pad), mask)
    outline = Image.new("RGBA", im.size)
    for ox, oy in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)]:
        outline.paste(INK + (255,), (ox, oy), shape)
    outline.alpha_composite(im)
    outline.paste(fill, (pad, pad), mask)
    return outline.crop(outline.getbbox())


def up(im, k):
    return im.resize((im.width * k, im.height * k), Image.NEAREST)


class Canvas:
    def __init__(self, w, h):
        self.im = Image.new("RGBA", (w, h))

    def rect(self, x, y, w, h, col):
        self.im.paste(col + (255,), (x, y, x + w, y + h))

    def put(self, spr, x, y):
        self.im.alpha_composite(spr, (x, y))

    def dot(self, x, y, col, a=255):
        if 0 <= x < self.im.width and 0 <= y < self.im.height:
            under = self.im.getpixel((x, y))
            mix = tuple(round(u + (c - u) * a / 255) for u, c in zip(under[:3], col))
            self.im.putpixel((x, y), mix + (255,))


def lcg(seed):
    """То же «случайное», что в scenery.rs."""
    while True:
        seed = seed * 16807 % 2147483647
        yield seed / 2147483647


def yard(w, h, ground):
    """Двор ночью в духе scenery.rs: небо полосами, луна, панельки, гаражи, асфальт."""
    c = Canvas(w, h)
    bands = [NIGHT, DUSK, PLUM, CORAL, PEACH]
    bh = ground // len(bands) + 1
    for i, col in enumerate(bands):
        c.rect(0, i * bh, w, h, col)
        if i:
            for x in range(i % 2, w, 2):
                c.rect(x, i * bh - 1, 1, 1, col)
    r = lcg(7)
    for _ in range(w // 3):
        c.rect(int(next(r) * w), int(next(r) * ground * 0.45), 1, 1, CREAM)
    mx = w - 22  # луна
    c.rect(mx, 6, 6, 6, CREAM); c.rect(mx + 1, 5, 4, 8, CREAM); c.rect(mx - 1, 7, 8, 4, CREAM)
    c.rect(mx + 3, 7, 1, 1, (238, 220, 170)); c.rect(mx + 1, 9, 2, 1, (238, 220, 170))
    # дальняя панелька
    c.rect(w - 70, ground - 34, 60, 34, PANEL_DARK)
    for y in range(ground - 31, ground - 2, 4):
        for x in range(w - 67, w - 12, 4):
            c.rect(x, y, 2, 2, LAMP if next(r) < 0.25 else WIN_DARK)
    # ближняя панелька слева
    c.rect(2, ground - 42, 52, 42, PANEL)
    c.rect(2, ground - 42, 52, 1, (166, 163, 184))
    for y in range(ground - 39, ground - 4, 5):
        c.rect(2, y + 4, 52, 1, (117, 117, 140))
        for x in range(5, 51, 6):
            lit = next(r) < 0.35
            c.rect(x, y, 4, 3, LAMP if lit else (59, 64, 84))
            if lit:
                c.rect(x, y + 2, 4, 1, AMBER)
    c.rect(22, ground - 9, 10, 9, (74, 64, 79)); c.rect(23, ground - 8, 8, 8, (43, 36, 48))  # подъезд
    c.rect(20, ground - 10, 14, 1, (92, 82, 97))
    # гаражи справа
    doors = [RUST, STEEL, (140, 138, 61), BIN]
    for i, col in enumerate(doors):
        x = w - 58 + i * 14
        c.rect(x, ground - 14, 13, 14, (122, 107, 102))
        c.rect(x + 2, ground - 11, 9, 11, col)
        for yy in range(ground - 10, ground, 2):
            c.rect(x + 2, yy, 9, 1, tuple(v * 82 // 100 for v in col))
    c.rect(w - 59, ground - 15, 57, 1, (74, 59, 59))
    # асфальт
    c.rect(0, ground, w, 1, CURB)
    c.rect(0, ground + 1, w, h - ground - 1, ASPHALT)
    r2 = lcg(11)
    for _ in range(w // 4):
        c.rect(int(next(r2) * w), ground + 2 + int(next(r2) * (h - ground - 3)), 2, 1, ASPHALT_DARK)
    return c


def lamp(c, x, top, ground, reach):
    """Фонарь: столб, плечо вправо, плафон и пятно света на асфальте."""
    post = (40, 38, 51)
    c.rect(x, top, 2, ground + 6 - top, post)
    c.rect(x, top, reach + 2, 2, post)
    c.rect(x + reach - 2, top + 2, 6, 2, post)
    c.rect(x + reach - 1, top + 4, 4, 1, LAMP)
    lx, ly = x + reach + 1, ground + 8
    for y in range(top + 5, c.im.height):  # конус света
        half = (y - top - 5) * 0.42
        for xx in range(int(lx - half), int(lx + half) + 1):
            c.dot(xx, y, LAMP, 34)
    for y in range(ground + 1, c.im.height):  # пятно на асфальте
        for xx in range(lx - 24, lx + 25):
            d = ((xx - lx) / 24) ** 2 + ((y - ly) / 6) ** 2
            if d <= 1:
                c.dot(xx, y, CREAM, 52 if d < 0.45 else 26)


def hero():
    w, h, ground = 160, 80, 62
    c = yard(w, h, ground)
    lamp(c, 58, 34, ground, 20)
    feet = 76
    # на крышах и в воздухе
    c.put(critter("vorona", "crown"), 120, ground - 15 - 24 + 1)        # Карга на гаражах с короной
    c.put(critter("chayka", flip=True), 8, ground - 42 - 24 + 1)       # Базар на крыше панельки
    mysh = critter("mysh").transpose(Image.FLIP_TOP_BOTTOM)              # Висяк висит на фонаре
    c.put(mysh, 58, 36 - 1)
    c.put(critter("mol"), 84, 26)                                        # Пушок летит на свет
    # на асфальте
    c.put(critter("zhaba", "cap"), 4, feet - 24)
    c.put(critter("golub", "ush"), 22, feet - 24)
    c.put(critter("krysa", "paper"), 40, feet - 24)
    c.put(critter("enot", "vos", SHNYR), 70, feet - 24)                  # маскот под фонарём
    c.put(BANANA, 87, feet - 5)
    c.put(critter("opossum", grid=DOHLIK), 92, feet - 24)
    for x, y in [(93, feet - 15), (99, feet - 18), (105, feet - 14)]:
        c.put(STAR, x, y)
    c.put(critter("lisa", "pom", flip=True), 125, feet - 24)
    c.put(critter("blokha", "bucket", flip=True), 143, feet - 24)
    krot = critter("krot").crop((0, 11, 16, 20))                          # Очкарик выныривает
    c.put(krot, 107, feet - 9)
    c.rect(106, feet - 1, 18, 2, MUD); c.rect(108, feet - 2, 14, 1, MUD); c.rect(105, feet, 20, 1, (82, 68, 58))
    for x, y in [(36, feet - 3), (61, feet - 1), (139, feet - 1)]:
        c.put(CAP, x, y)
    lg = logo()
    c.put(lg, (w - lg.width) // 2, 3)
    return c.im


def card(w, h, ground):
    """Маленький кусок двора под одного героя: небо, асфальт, без домов."""
    c = Canvas(w, h)
    bands = [NIGHT, DUSK, PLUM, CORAL]
    bh = ground // len(bands) + 1
    for i, col in enumerate(bands):
        c.rect(0, i * bh, w, h, col)
        if i:
            for x in range(i % 2, w, 2):
                c.rect(x, i * bh - 1, 1, 1, col)
    r = lcg(3)
    for _ in range(w // 4):
        c.rect(int(next(r) * w), int(next(r) * ground * 0.5), 1, 1, CREAM)
    c.rect(0, ground, w, 1, CURB)
    c.rect(0, ground + 1, w, h - ground - 1, ASPHALT)
    for _ in range(w // 5):
        c.rect(int(next(r) * w), ground + 2 + int(next(r) * (h - ground - 3)), 2, 1, ASPHALT_DARK)
    return c


def mascot_shnyr():
    w, h, ground = 44, 36, 26
    c = card(w, h, ground)
    cx = w // 2
    for y in range(0, h):  # луч сверху
        half = 6 + y * 0.35
        for x in range(int(cx - half), int(cx + half) + 1):
            c.dot(x, y, LAMP, 30)
    r = lcg(5)
    for _ in range(14):  # конфетти победы, как в игре
        x, y = int(next(r) * w), int(next(r) * (ground - 2))
        if abs(x - cx) > 9 or y < 4:
            c.rect(x, y, 1, 1, [LAMP, (255, 111, 89), (159, 211, 230)][int(next(r) * 3)])
    c.put(critter("enot", "vos", SHNYR), cx - 8, 32 - 24)
    for x, y in [(6, 30), (34, 31), (11, 33)]:
        c.put(CAP, x, y)
    return c.im


def mascot_dohlik():
    w, h, ground = 44, 36, 26
    c = card(w, h, ground)
    cx = w // 2
    c.put(BANANA, 6, 28)
    c.put(critter("opossum", grid=DOHLIK), cx - 7, 32 - 24)
    for x, y in [(cx - 7, 17), (cx - 1, 14), (cx + 5, 18)]:
        c.put(STAR, x, y)
    return c.im


def font(size=16):
    from PIL import ImageFont
    return ImageFont.truetype(str(ROOT / "assets/fonts/unifont.otf"), size)


def text(s, col, k=1):
    """Строка Unifont без сглаживания, увеличенная в k раз."""
    from PIL import ImageDraw
    f = font()
    w = int(f.getlength(s))
    im = Image.new("RGBA", (w, 16))
    d = ImageDraw.Draw(im)
    d.fontmode = "1"
    d.text((0, 0), s, font=f, fill=col + (255,))
    return up(im, k)


CAST = [("enot", "vos"), ("golub", "ush"), ("krysa", "paper"), ("vorona", "crown"), ("zhaba", "cap"), ("opossum", None),
        ("chayka", None), ("mysh", None), ("lisa", "pom"), ("blokha", "bucket"), ("mol", None), ("krot", None)]


def cast(k=6, cols=6):
    """Все 12 зверьков с именами: спрайт ×k, подпись Unifont ×2."""
    cell_w, cell_h = 24 * k, 24 * k + 40
    im = Image.new("RGBA", (cell_w * cols, cell_h * ((len(CAST) + cols - 1) // cols)), (24, 20, 30, 255))
    names = dict(re.findall(r'key: "(\w+)", name: "([^"]+)"', _src))
    for i, (key, hat) in enumerate(CAST):
        x0, y0 = (i % cols) * cell_w, (i // cols) * cell_h
        spot = Canvas(24, 24)
        for y in range(24):
            for x in range(24):
                if ((x - 11.5) / 10) ** 2 + ((y - 21) / 2.6) ** 2 <= 1:
                    spot.im.putpixel((x, y), (46, 40, 58, 255))
        spot.put(critter(key, hat), 4, -1)
        im.alpha_composite(up(spot.im, k), (x0, y0))
        t = text(names[key], LAMP, 2)
        im.alpha_composite(t, (x0 + (cell_w - t.width) // 2, y0 + 24 * k))
    return im


def save(im, path):
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.suffix == ".webp":  # пиксель-арт: без потерь выходит меньше, чем с потерями
        im.save(path, lossless=True, quality=100, method=6)
    else:
        im.save(path, optimize=True)
    print(path.relative_to(ROOT), im.size)


if __name__ == "__main__":
    save(up(hero(), 8), OUT / "hero.webp")
    save(up(logo(), 8), OUT / "logo.webp")
    save(up(mascot_shnyr(), 10), OUT / "shnyr.webp")
    save(up(mascot_dohlik(), 10), OUT / "dohlik.webp")
    save(cast(), OUT / "cast.webp")
    # иконка вкладки: голова Шныря в восьмиклинке, 16×16 → 32×32
    head = critter("enot", "vos").crop((0, 7, 16, 19))
    icon = Image.new("RGBA", (16, 16))
    icon.alpha_composite(head, (0, 2))
    save(up(icon, 2), ROOT / "assets/icon.png")
