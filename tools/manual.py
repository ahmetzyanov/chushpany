#!/usr/bin/env python3
"""Пособие «Не глуши»: десять страниц одним листом, 5×2 → assets/art/manual.webp. Нужны Pillow и numpy.
Запуск: python3 tools/manual.py. Порядок страниц и размер листа знает `src/minigames/neglushi_manual_view.rs`,
лампы — те же рисунки, что там же в `Sign::ink`: поменял одно — поменяй и другое."""
import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
W, H, SS = 576, 768, 3
PAPER, INK, RED, AMBER = (232, 220, 188), (38, 34, 40), (200, 50, 32), (226, 146, 20)
PANEL, VAN, GLASS, TYRE, STEEL, FUR, WATER, MUD, YELLOW = (246, 239, 217), (166, 176, 170), (196, 218, 220), (70, 67, 72), (176, 176, 170), (150, 108, 72), (92, 140, 170), (120, 86, 56), (222, 176, 52)


# ---------------------------------------------------------------- лампы приборки, как `Sign::ink`

def lamp(name, n=300):
    y, x = np.mgrid[0:n, 0:n] / (n / 2) - 1
    x, y = x * 1.04, y * 1.04
    dot = lambda cx, cy, r: r - np.hypot(x - cx, y - cy)
    def line(ax, ay, bx, by, w):
        dx, dy = bx - ax, by - ay
        k = np.clip(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy), 0, 1)
        return w - np.hypot(x - ax - dx * k, y - ay - dy * k)
    def block(cx, cy, hx, hy, r):
        dx, dy = abs(x - cx) - hx + r, abs(y - cy) - hy + r
        return r - np.hypot(np.maximum(dx, 0), np.maximum(dy, 0)) - np.minimum(np.maximum(dx, dy), 0)
    top = lambda *a: np.maximum.reduce(a)
    if name == 'tyre':
        shoe = np.where(y < 0.4, 0.1 - abs(np.hypot(x, y) - 0.68), -1)
        a = top(shoe, line(-.56, .42, -.72, .72, .1), line(.56, .42, .72, .72, .1), line(-.72, .74, .72, .74, .09), line(0, -.36, 0, .08, .1), dot(0, .38, .11))
    elif name == 'heat':
        a = top(line(-.05, -.76, -.05, .2, .13), dot(-.05, .3, .26), *[line(.24, k, .5, k, .07) for k in (-.66, -.36, -.06)],
                line(-.86, .62, -.5, .78, .07), line(-.5, .78, -.05, .66, .07), line(-.05, .66, .4, .78, .07), line(.4, .78, .84, .62, .07))
    elif name == 'fuel':
        a = top(np.minimum(block(-.22, 0, .42, .78, .1), -block(-.22, -.36, .26, .2, .04)), line(-.74, .84, .3, .84, .09), line(.2, .05, .46, .05, .07),
                line(.46, .05, .5, .5, .07), line(.5, .5, .76, .5, .07), line(.76, .5, .76, -.3, .07), line(.76, -.3, .46, -.66, .07))
    elif name == 'battery':
        marks = top(line(-.62, .12, -.26, .12, .07), line(.26, .12, .62, .12, .07), line(.44, -.06, .44, .3, .07))
        a = np.minimum(top(block(0, .14, .86, .5, .1), block(-.46, -.44, .17, .16, .03), block(.46, -.44, .17, .16, .03)), -marks)
    elif name == 'hood':
        k, X, Y = .86, x / .86, (y - .18) / .86
        x0, y0 = x, y
        x, y = X, Y
        hub = np.minimum(np.hypot(x + .5, y - .44), np.hypot(x - .52, y - .44))
        s = top(block(-.2, -.02, .72, .46, .1), block(.62, .18, .32, .26, .1))
        s = np.maximum(np.minimum(np.minimum(s, -block(.3, -.2, .14, .13, .03)), hub - .27), .19 - hub) * k
        x, y = x0, y0
        a = np.maximum(s, line(.22, .05, .62, -.62, .08))
    else:
        hole = top(block(0, -.36, .24, .12, .04), block(0, .52, .24, .08, .04))
        a = top(np.minimum(block(0, 0, .38, .86, .18), -hole), line(-.44, -.2, -.86, .22, .09), line(.44, -.2, .86, .22, .09))
    return Image.fromarray((np.clip(a * n / 2 + .5, 0, 1) * 255).astype('uint8'))


# ---------------------------------------------------------------- чем рисуем

class Page:
    """Лист в точках страницы. `at` сдвигает и растягивает всё, что рисуется дальше."""
    def __init__(self):
        self.im = Image.new('RGB', (W * SS, H * SS), PAPER)
        self.d = ImageDraw.Draw(self.im)
        self.o = (0, 0, 1, 1)

    def at(self, x=0, y=0, k=1, flip=1):
        self.o = (x, y, k, flip)
        return self

    def p(self, x, y):
        ox, oy, k, f = self.o
        return ((ox + x * k * f) * SS, (oy + y * k) * SS)

    def w(self, w):
        return max(1, round(w * SS))

    def path(self, pts, fill=None, ink=INK, w=5, close=True):
        q = [self.p(*a) for a in pts]
        if fill:
            self.d.polygon(q, fill)
        if ink:
            q = q + q[:2] if close else q
            self.d.line(q, ink, self.w(w), joint='curve')
            for a in ([] if close else [q[0], q[-1]]):
                r = self.w(w) / 2
                self.d.ellipse([a[0] - r, a[1] - r, a[0] + r, a[1] + r], ink)

    def line(self, pts, w=5, ink=INK):
        self.path(pts, None, ink, w, False)

    def disc(self, x, y, r, fill=None, ink=INK, w=5):
        k = self.o[2]
        (a, b), r = self.p(x, y), r * k * SS
        if ink:
            o = r + self.w(w) / 2
            self.d.ellipse([a - o, b - o, a + o, b + o], ink)
            r -= self.w(w) / 2
        if fill:
            self.d.ellipse([a - r, b - r, a + r, b + r], fill)

    def limb(self, pts, w, fill):
        """Толстая линия с обводкой."""
        k = self.o[2]
        self.line(pts, w * k + 8)
        self.line(pts, w * k, fill)

    def text(self, x, y, s, size, ink=INK, font='RussoOne', anchor='lm'):
        self.d.text(self.p(x, y), s, ink, ImageFont.truetype(str(ROOT / f'assets/fonts/{font}.ttf'), round(size * SS)), anchor)

    def arrow(self, pts, w=13, ink=RED):
        (ax, ay), (bx, by) = pts[-2], pts[-1]
        a, h = math.atan2(by - ay, bx - ax), w * 2.5 / self.o[2]
        tip = (bx + math.cos(a) * h * .55, by + math.sin(a) * h * .55)
        wing = lambda s: (tip[0] - math.cos(a + s) * h * 1.25, tip[1] - math.sin(a + s) * h * 1.25)
        self.line(pts, w + 7, PANEL)
        self.path([tip, wing(.62), wing(-.62)], PANEL, PANEL, 9)
        self.line(pts, w, ink)
        self.path([tip, wing(.62), wing(-.62)], ink, ink, 2)

    def turn(self, x, y, r, way, w=13):
        """Дуга со стрелкой: `way` 1 — по часовой."""
        a = [math.radians(-150 + 260 * i / 24) for i in range(25)]
        self.arrow([(x + r * math.cos(t) * way, y + r * math.sin(t)) for t in a], w)

    def panel(self, x, y, w, h, n=None):
        self.at()
        self.d.rounded_rectangle([x * SS, y * SS, (x + w) * SS, (y + h) * SS], 16 * SS, PANEL, INK, 4 * SS)
        if n:
            self.disc(x + 30, y + 30, 20, INK, None)
            self.text(x + 30, y + 31, str(n), 26, PANEL, anchor='mm')

    def either(self, y):
        """Не по порядку, а на выбор."""
        self.at()
        self.disc(W / 2, y, 32, PAPER, INK, 4)
        self.text(W / 2, y, 'или', 24, INK, 'GolosText', 'mm')


# ---------------------------------------------------------------- что рисуем

def wheel(g, x, y, r, flat=False):
    if flat:
        g.path([(x + r * 1.0 * math.cos(t) * (1.12 if math.sin(t) > .5 else 1), y + min(r * math.sin(t), r * .74)) for t in [i / 40 * math.tau for i in range(40)]], TYRE)
        y += r * .04
    else:
        g.disc(x, y, r, TYRE)
    g.disc(x, y, r * .58, STEEL, w=4)
    for i in range(5):
        a = i / 5 * math.tau - math.pi / 2
        g.disc(x + r * .34 * math.cos(a), y + r * .34 * math.sin(a), r * .085, INK, None)
    g.disc(x, y, r * .13, INK, None)


def van(g, hood=0., flat=False, door=True, w=5, wheels=True):
    """Фургон носом вправо: длина 400, земля — ноль, верх вверх. Капот открыт на `hood` градусов."""
    g.path([(-200, -40), (-200, -196), (-188, -208), (48, -208), (62, -200), (118, -122), (190, -104), (204, -88), (204, -40)], VAN, w=w)
    g.path([(204, -58), (212, -58), (212, -34), (168, -34), (168, -44), (204, -44)], TYRE, w=3)
    g.path([(-200, -58), (-210, -58), (-210, -34), (-172, -34), (-172, -44), (-200, -44)], TYRE, w=3)
    g.path([(34, -190), (52, -190), (98, -126), (34, -126)], GLASS, w=4)
    for a in (-172, -74):
        g.path([(a, -190), (a + 84, -190), (a + 84, -128), (a, -128)], GLASS, w=4)
    if door:
        g.line([(24, -200), (24, -52)], 3)
        g.line([(108, -118), (108, -84), (92, -60), (24, -52)], 3)
        g.line([(34, -106), (56, -106)], 6)
    g.disc(194, -80, 9, YELLOW, w=3)
    if hood:
        a = math.radians(hood)
        g.path([(118, -122), (190, -104), (196, -92), (120, -108)], TYRE, w=3)
        g.path([(118, -122), (118 + 80 * math.cos(a), -122 - 80 * math.sin(a)), (124 + 80 * math.cos(a), -112 - 80 * math.sin(a)), (126, -114)], VAN)
    if wheels:
        for x in (-124, 128):
            g.disc(x, -40, 48, PANEL, None)
            wheel(g, x, -34, 34, flat and x > 0)


def guy(g, x, y, s=1., hands=(), lean=0., look=1, legs=((-16, 0), (16, 0)), fur=FUR):
    """Чушпан в ушанке: ноги в (x, y), рост около 120. `hands` — куда тянутся лапы, `lean` — наклон вперёд."""
    hip, neck = (x, y - 38 * s), (x + lean * s, y - 82 * s)
    for lx, ly in legs:
        g.limb([hip, (x + lx * s, y + ly * s - 5 * s)], 13 * s, fur)
        g.line([(x + lx * s - 3 * s, y + ly * s - 3), (x + (lx + 12 * look) * s, y + ly * s - 3)], 12 * s * g.o[2])
    if len(hands) > 1:
        g.limb([(neck[0], neck[1] + 10 * s), hands[1]], 12 * s, fur)
    g.limb([hip, (neck[0], neck[1] + 8 * s)], 34 * s, (92, 104, 84))
    if hands:
        g.limb([(neck[0], neck[1] + 12 * s), hands[0]], 12 * s, fur)
        g.disc(*hands[0], 9 * s, fur, w=4)
    hx, hy = neck[0] + 4 * look * s, neck[1] - 16 * s
    g.disc(hx, hy, 23 * s, fur)
    g.path([(hx + 14 * look * s, hy - 4 * s), (hx + 34 * look * s, hy + 5 * s), (hx + 14 * look * s, hy + 14 * s)], fur, w=4)
    g.disc(hx + 33 * look * s, hy + 5 * s, 4.5 * s, INK, None)
    g.disc(hx + 9 * look * s, hy - 3 * s, 4 * s, INK, None)
    g.path([(hx - 24 * s, hy - 7 * s), (hx - 21 * s, hy - 25 * s), (hx + 19 * s, hy - 25 * s), (hx + 24 * s, hy - 7 * s)], (92, 66, 50), w=4)
    g.path([(hx - 25 * look * s, hy - 10 * s), (hx - 9 * look * s, hy - 10 * s), (hx - 12 * look * s, hy + 13 * s), (hx - 26 * look * s, hy + 10 * s)], (92, 66, 50), w=4)
    g.disc(hx + 5 * look * s, hy - 17 * s, 4.5 * s, RED, None)


def ground(g, x0, x1, y=0):
    g.line([(x0, y + 3), (x1, y + 3)], 4)


def wrench(g, x, y, r):
    for a in (.6, .6 + math.pi / 2):
        c, s = math.cos(a) * r, math.sin(a) * r
        g.line([(x - c, y - s), (x + c, y + s)], 17)
        g.line([(x - c, y - s), (x + c, y + s)], 9, STEEL)
    g.disc(x, y, 9, STEEL, w=4)


def bottle(g, x, y, a=0., k=1.):
    c, s = math.cos(a), math.sin(a)
    r = lambda u, v: (x + (u * c - v * s) * k, y + (u * s + v * c) * k)
    g.path([r(-22, 60), r(-22, -14), r(-9, -38), r(-9, -58), r(9, -58), r(9, -38), r(22, -14), r(22, 60)], WATER)
    g.path([r(-22, 4), r(22, 4), r(22, 34), r(-22, 34)], PANEL, w=3)
    g.path([r(-11, -58), r(11, -58), r(11, -70), r(-11, -70)], RED, w=3)


def can(g, x, y, a=0., k=1.):
    c, s = math.cos(a), math.sin(a)
    r = lambda u, v: (x + (u * c - v * s) * k, y + (u * s + v * c) * k)
    g.line([r(32, -46), r(58, -78)], 15 * k)
    g.line([r(32, -46), r(58, -78)], 7 * k, STEEL)
    g.path([r(-46, 58), r(-46, -36), r(-34, -50), r(40, -50), r(46, -40), r(46, 58)], RED)
    g.line([r(-28, -52), r(-28, -68), r(14, -68), r(14, -52)], 8 * k)
    g.line([r(-28, -26), r(28, 40)], 6 * k)
    g.line([r(28, -26), r(-28, 40)], 6 * k)


def leaf(g, x, y, a=0., k=1.):
    """Оторванная дверь."""
    c, s = math.cos(a), math.sin(a)
    r = lambda u, v: (x + (u * c - v * s) * k, y + (u * s + v * c) * k)
    g.path([r(-42, 78), r(-42, -78), r(12, -78), r(42, -14), r(42, 78)], VAN)
    g.path([r(-32, -68), r(6, -68), r(30, -14), r(-32, -14)], GLASS, w=4)
    g.line([r(-30, 6), r(-10, 6)], 7)


def drops(g, pts):
    for x, y in pts:
        g.path([(x, y - 11), (x + 6, y + 2), (x, y + 8), (x - 6, y + 2)], WATER, w=3)


def head(g, name, word, tone):
    g.at()
    g.d.rounded_rectangle([30 * SS, 26 * SS, 138 * SS, 134 * SS], 20 * SS, INK)
    if name:
        m = lamp(name, 82 * SS)
        g.im.paste(Image.new('RGB', m.size, tone), (43 * SS, 39 * SS), m)
    g.text(162, 82, word, 58)


# ---------------------------------------------------------------- страницы

def contents():
    g = Page()
    g.text(W / 2, 58, 'ЧТО ГОРИТ?', 54, anchor='mm')
    rows = [('tyre', AMBER, 1), ('heat', RED, 2), ('fuel', AMBER, 3), ('battery', RED, 4), ('hood', AMBER, 5), ('door', RED, 6)]
    for i, (name, tone, page) in enumerate(rows):
        x, y = 48 + i % 2 * 256, 116 + i // 2 * 212
        g.d.rounded_rectangle([x * SS, y * SS, (x + 224) * SS, (y + 186) * SS], 22 * SS, INK)
        m = lamp(name, 116 * SS)
        g.im.paste(Image.new('RGB', m.size, tone), ((x + 18) * SS, (y + 35) * SS), m)
        g.text(x + 182, y + 94, str(page), 62, PAPER, anchor='mm')
    return g


def tyre():
    g = Page()
    head(g, 'tyre', 'Прокол', AMBER)
    # поднять
    g.panel(24, 160, 256, 278, 1)
    g.at(92, 402, 1.02)
    g.path([(-66, -150), (120, -132), (160, -112), (160, -76), (-66, -76)], VAN)
    g.disc(84, -58, 50, PANEL, None)
    wheel(g, 84, -58, 38, True)
    g.path([(-30, 0), (30, 0), (30, -9), (-30, -9)], TYRE, w=3)
    g.path([(0, -8), (-32, -38), (0, -68), (32, -38)], None, RED, 11)
    g.line([(-34, -38), (46, -38)], 6)
    g.path([(-18, -68), (18, -68), (18, -77), (-18, -77)], TYRE, w=3)
    ground(g, -60, 170)
    g.arrow([(-36, -98), (-36, -158)])
    # открутить
    g.panel(296, 160, 256, 278, 2)
    g.at()
    wheel(g, 424, 312, 76, False)
    wrench(g, 424, 312, 62)
    g.turn(424, 312, 100, -1)
    # поставить запаску
    g.panel(24, 456, 256, 278, 3)
    g.at()
    wheel(g, 92, 652, 44, True)
    wheel(g, 200, 576, 58)
    bow = lambda x, y, r, a, b: [(x + r * math.cos(math.radians(a + (b - a) * i / 12)), y + r * math.sin(math.radians(a + (b - a) * i / 12))) for i in range(13)]
    g.arrow(bow(146, 606, 82, 190, 262), 11, INK)
    g.arrow(bow(146, 622, 82, 12, 84), 11)
    # закрутить
    g.panel(296, 456, 256, 278, 4)
    g.at()
    wheel(g, 424, 608, 76)
    wrench(g, 424, 608, 62)
    g.turn(424, 608, 100, 1)
    return g


def heat():
    g = Page()
    head(g, 'heat', 'Кипит', RED)
    g.panel(24, 160, 528, 278)
    g.at(222, 412, .84)
    van(g)
    ground(g, -200, 370)
    for i in (0, 1, 2):
        g.line([(134 + i * 22, -128), (126 + i * 22, -150), (142 + i * 22, -172), (134 + i * 22, -196)], 6, STEEL)
    guy(g, 304, 0, 1.1, [(262, -122), (270, -100)], -8, -1)
    bottle(g, 248, -130, -1.95, .8)
    drops(g, [(206, -112), (212, -92)])
    g.either(447)
    g.panel(24, 456, 528, 278)
    g.either(447)
    g.at(262, 690, .92)
    van(g)
    g.path([(-248, -26), (-190, -40), (-130, -26), (-70, -40), (-10, -26), (50, -40), (110, -26), (170, -40), (230, -26), (272, -36), (272, 30), (-248, 30)], WATER, w=5)
    drops(g, [(232, -78), (250, -104), (222, -122), (-222, -76), (-236, -98)])
    g.arrow([(218, -170), (268, -170)])
    return g


def fuel():
    g = Page()
    head(g, 'fuel', 'Бак пуст', AMBER)
    # лючок слева, за водительской дверью: фургон носом влево; стоя — с земли, на ходу — с подножки
    for y, rides in ((160, False), (456, True)):
        g.panel(24, y, 528, 278)
        g.at(290, y + 252, .92, -1)
        van(g)
        ground(g, -270, 260)
        ring = [(2 + 21 * math.cos(t / 20 * math.tau), -92 + 21 * math.sin(t / 20 * math.tau)) for t in range(21)]
        g.disc(2, -92, 11, INK, None)
        g.line(ring, 8, RED)
        if rides:
            guy(g, 74, -46, 1.0, [(48, -166), (98, -140)], 4, -1, ((-10, 0), (10, 0)))
            can(g, 40, -176, 3.6, .74)
            drops(g, [(8, -124)])
        else:
            guy(g, -96, 0, 1.15, [(-46, -160), (-60, -140)], 8, 1)
            can(g, -46, -176, 1.45, .8)
            drops(g, [(-2, -124)])
        if rides:
            g.arrow([(206, -170), (252, -170)])
    g.either(447)
    return g


def battery():
    g = Page()
    head(g, 'battery', 'Заглох', RED)
    g.panel(24, 160, 528, 278, 1)
    g.at(346, 412, .84)
    van(g)
    ground(g, -330, 226)
    guy(g, -262, 0, 1.15, [(-212, -108), (-212, -84)], 22, 1, ((-34, 0), (2, 0)))
    guy(g, -310, 0, 1.05, [(-216, -62)], 26, 1, ((-34, 0), (4, 0)), (120, 118, 122))
    g.arrow([(-90, -232), (30, -232)], 15)
    g.panel(24, 456, 528, 278, 2)
    g.at(280, 602)
    g.disc(60, 0, 62, STEEL)
    g.disc(60, 0, 44, TYRE, w=4)
    g.limb([(50, 0), (-92, 0)], 16, YELLOW)
    g.disc(-130, 0, 44, YELLOW)
    g.disc(-130, 0, 18, PANEL, w=4)
    g.turn(60, 0, 96, 1, 15)
    return g


def hood():
    g = Page()
    head(g, 'hood', 'Капот', AMBER)
    # стоя — спереди, на ходу — с подножки
    for y, rides in ((160, False), (456, True)):
        g.panel(24, y, 528, 278)
        g.at(236, y + 252, .84)
        van(g, 58)
        ground(g, -200, 350)
        if rides:
            guy(g, 62, -44, 1.05, [(142, -186), (28, -120)], 14, 1, ((-8, 0), (12, 0)))
            g.arrow([(264, -110), (322, -110)])
            g.arrow([(192, -236), (178, -176)])
        else:
            guy(g, 262, 0, 1.2, [(176, -178), (190, -150)], -14, -1)
            g.arrow([(176, -262), (170, -206)])
    g.either(447)
    return g


def door():
    g = Page()
    head(g, 'door', 'Дверь', RED)
    g.panel(24, 160, 528, 278, 1)
    g.at(226, 412, .86)
    van(g, door=False)
    g.path([(24, -200), (56, -196), (108, -120), (108, -84), (92, -58), (24, -52)], INK, w=4)
    ground(g, -200, 366)
    guy(g, 306, 0, 1.15, [(258, -100), (262, -64)], -10, -1)
    leaf(g, 222, -100, 0, .92)
    g.arrow([(172, -236), (92, -236)], 15)
    g.panel(24, 456, 528, 278, 2)
    g.at(200, 600)
    g.path([(-116, -126), (30, -126), (30, 116), (-116, 116)], VAN)
    g.path([(-96, -108), (12, -108), (12, -14), (-96, -14)], GLASS, w=4)
    for y in (-52, 62):
        g.path([(24, y - 20), (78, y - 20), (78, y + 20), (24, y + 20)], STEEL)
        g.line([(51, y - 34), (51, y + 34)], 15)
        g.line([(51, y - 34), (51, y + 34)], 7, YELLOW)
    g.limb([(302, 66), (196, -62)], 13, (170, 122, 74))
    g.path([(152, -46), (214, -98), (240, -66), (178, -14)], STEEL)
    g.arrow([(118, -118), (66, -96)], 13)
    return g


def glass():
    g = Page()
    head(g, None, 'Стекло', INK)
    # грязь — сама и есть значок
    g.at(84, 80)
    g.path([(-30, -26), (30, -26), (40, 26), (-40, 26)], GLASS, PAPER, 4)
    for x, y, r in ((-12, -4, 13), (14, 8, 10), (10, -14, 6), (-26, 14, 6)):
        g.disc(x, y, r, MUD, None)
    g.panel(24, 160, 528, 278, 1)
    g.at(246, 412, .92)
    van(g)
    ground(g, -196, 306)
    guy(g, 62, -46, 1.0, [(98, -150), (26, -118)], 12, 1, ((-8, 0), (12, 0)))
    g.arrow([(248, -120), (300, -120)], 13)
    g.panel(24, 456, 528, 278, 2)
    g.at(288, 598)
    g.path([(-166, -106), (166, -106), (214, 96), (-214, 96)], GLASS, w=9)
    for x, y, r in ((-120, -36, 34), (-150, 34, 26), (-84, 40, 30), (-64, -58, 20), (-24, 62, 18)):
        g.disc(x, y, r, MUD, None)
    g.path([(40, -20), (128, -34), (140, 34), (50, 46)], PANEL)
    g.limb([(206, 124), (102, 14)], 34, FUR)
    for x, y in ((70, 0), (76, 24), (92, -10)):
        g.disc(x, y, 14, FUR, w=4)
    g.arrow([(20, -66), (-36, -66)], 13)
    g.arrow([(76, -66), (132, -66)], 13)
    return g


def stuck():
    g = Page()
    head(g, None, 'Застряли', INK)
    g.at(84, 80)
    g.disc(0, -6, 30, STEEL, PAPER, 4)
    g.disc(0, -6, 13, INK, None)
    g.path([(-46, 12), (-24, 6), (0, 14), (24, 6), (46, 12), (46, 38), (-46, 38)], MUD, None)
    g.panel(24, 160, 528, 278)
    g.at(334, 404, .9)
    van(g)
    g.path([(-240, -14), (-190, -24), (-124, -12), (-60, -24), (0, -14), (64, -24), (128, -12), (190, -24), (232, -14), (232, 28), (-240, 28)], MUD, w=5)
    guy(g, -262, 6, 1.15, [(-212, -108), (-212, -84)], 22, 1, ((-34, 0), (2, 0)))
    g.arrow([(-90, -232), (30, -232)], 15)
    g.either(447)
    g.panel(24, 456, 528, 278)
    g.either(447)
    g.at(286, 680)
    g.path([(-236, -20), (-170, -30), (-110, -18), (-40, -30), (30, -18), (110, -30), (180, -18), (232, -26), (232, 34), (-236, 34)], MUD, w=5)
    g.path([(-24, -6), (172, -58), (180, -40), (-14, 14)], VAN)
    wheel(g, -46, -76, 72)
    g.turn(-46, -76, 98, 1, 13)
    g.arrow([(106, -120), (182, -120)], 15)
    return g


def back():
    g = Page()
    # буря во всё небо, под ней фургон
    for i in range(60, 0, -1):
        k = i / 60
        g.d.ellipse([(W / 2 - 470 * k - 40) * SS, (330 - 330 * k) * SS, (W / 2 + 470 * k - 40) * SS, (330 + 330 * k) * SS], tuple(round(a + (b - a) * (1 - k)) for a, b in zip(PAPER, (150, 84, 44))))
    for r, a0 in ((250, 0), (190, 40), (130, 80), (70, 120)):
        pts = [(W / 2 - 40 + r * math.cos(math.radians(a0 + t)) * 1.1, 320 + r * math.sin(math.radians(a0 + t)) * .8) for t in range(0, 250, 8)]
        g.line(pts, 9, (112, 60, 34))
    g.d.rectangle([0, 560 * SS, W * SS, H * SS], PAPER)
    g.at(330, 640, .92)
    van(g)
    ground(g, -300, 250)
    for y in (-60, -110, -160):
        g.line([(-300, y), (-236, y)], 6)
    g.at()
    g.text(W / 2, 706, 'НЕ ГЛУШИ', 64, RED, anchor='mm')
    return g


def main():
    pages = [contents(), tyre(), heat(), fuel(), battery(), hood(), door(), glass(), stuck(), back()]
    sheet = Image.new('RGB', (W * 5, H * 2))
    for i, g in enumerate(pages):
        if 0 < i < 9:
            g.at()
            g.text(W - 44 if i % 2 else 44, 751, str(i), 24, (140, 128, 102), anchor='mm')
        sheet.paste(g.im.resize((W, H), Image.LANCZOS), (i % 5 * W, i // 5 * H))
    out = ROOT / 'assets/art/manual.webp'
    sheet.save(out, quality=90, method=6)
    print(out, sheet.size, out.stat().st_size // 1024, 'КБ')


if __name__ == '__main__':
    main()
