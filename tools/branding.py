"""Иконка вкладки веб-версии из пиксельных сеток игры (src/art_data.rs).

    python3 tools/branding.py   # нужен Pillow; пишет assets/icon.png и icon.icns
"""
import re
from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent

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
def up(im, k):
    return im.resize((im.width * k, im.height * k), Image.NEAREST)


def save(im, path):
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.suffix == ".webp":  # пиксель-арт: без потерь выходит меньше, чем с потерями
        im.save(path, lossless=True, quality=100, method=6)
    else:
        im.save(path, optimize=True)
    print(path.relative_to(ROOT), im.size)


if __name__ == "__main__":
    # иконка вкладки: голова Шныря в восьмиклинке, 16×16 → 32×32
    head = critter("enot", "vos").crop((0, 7, 16, 19))
    icon = Image.new("RGBA", (16, 16))
    icon.alpha_composite(head, (0, 2))
    save(up(icon, 2), ROOT / "assets/icon.png")
    # иконка Chushpany.app (tools/macos-app.sh); мельче Pillow нарежет сам
    up(icon, 64).save(ROOT / "assets/icon.icns")
