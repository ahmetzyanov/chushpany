// Двор «Балкона»: рисует лист целиком кодом — заливка крупными пятнами и тушь живой толщины, как у чушпанов.
// Пишет assets/art/balkon.webp, balkon-asphalt.webp и вырезки src/minigames/balkon_art.rs.
// Запуск (нужен sharp): NODE_PATH=путь/к/node_modules node tools/balkon.cjs
//
// Размеры вещей — в единицах мира, K точек на единицу. Что светится само (окна, лампы), помечено прозрачностью
// 0.8: шейдер `space.wesl` не гасит это ночью.
const sharp = require('sharp');
const fs = require('fs');
const path = require('path');

const root = path.join(__dirname, '..');
const K = 8;
const WIDE = 2048;
const PAD = 5;
const INK = '#1b1512';
const C = {
  wall: '#8ea59b', wallD: '#728b84', wallL: '#a9bcae', bare: '#c3b79c', plinth: '#5b6a68',
  cream: '#e9dcbf', creamD: '#c6b48f', red: '#c0432f', redD: '#8d2c22', orange: '#dd7a2f', orangeD: '#a9521f',
  blue: '#4a8fb0', blueD: '#2f6680', blueL: '#79b6cb', green: '#5a8f5e', greenD: '#3b6646', greenL: '#86b36c',
  wood: '#c08d55', woodD: '#8f6237', woodL: '#d9ab72', stone: '#bdb7a6', stoneD: '#928d80', stoneL: '#d8d2c0',
  steel: '#8a9a9b', steelD: '#5f6f73', steelL: '#b3c0bd', dark: '#2a2e30', glass: '#24404a', glassL: '#3d6470',
  lit: '#ffc552', litL: '#ffe296', litD: '#ee8f30', rust: '#a8582b', rustD: '#7a3c20', rubber: '#33333a', rubberL: '#5a5b63',
  roof: '#4b5a60', roofL: '#627379',
};

// ---------------------------------------------------------------- кисть

const LETTERS = {
  Ц: [[[0, 0], [0, 0.86], [0.8, 0.86], [0.8, 0]], [[0.8, 0.86], [1, 0.86], [1, 1.12]]],
  О: [[[0.3, 0], [0.7, 0], [0.95, 0.3], [0.95, 0.7], [0.7, 1], [0.3, 1], [0.05, 0.7], [0.05, 0.3], [0.3, 0]]],
  Й: [[[0, 0.1], [0, 1], [0.9, 0.12], [0.9, 1]], [[0.25, -0.14], [0.5, -0.04], [0.7, -0.16]]],
  Ж: [[[0.5, 0], [0.5, 1]], [[0, 0], [0.5, 0.5], [0, 1]], [[1, 0], [0.5, 0.5], [1, 1]]],
  И: [[[0, 0], [0, 1], [0.9, 0], [0.9, 1]]],
  В: [[[0, 0], [0, 1], [0.7, 0.95], [0.85, 0.72], [0.65, 0.48], [0, 0.48]], [[0, 0], [0.6, 0.03], [0.72, 0.25], [0.6, 0.46]]],
  Л: [[[0, 1], [0.45, 0], [0.9, 1]]],
  А: [[[0, 1], [0.45, 0], [0.9, 1]], [[0.2, 0.62], [0.72, 0.62]]],
  Р: [[[0, 1], [0, 0], [0.7, 0.05], [0.85, 0.28], [0.65, 0.52], [0, 0.55]]],
  Ё: [[[0.8, 0], [0, 0], [0, 1], [0.8, 1]], [[0, 0.5], [0.65, 0.5]], [[0.2, -0.2], [0.26, -0.18]], [[0.6, -0.2], [0.66, -0.18]]],
  Е: [[[0.8, 0], [0, 0], [0, 1], [0.8, 1]], [[0, 0.5], [0.65, 0.5]]],
  К: [[[0, 0], [0, 1]], [[0.85, 0], [0, 0.52], [0.85, 1]]],
  Т: [[[0, 0], [0.9, 0]], [[0.45, 0], [0.45, 1]]],
  П: [[[0, 1], [0, 0], [0.85, 0], [0.85, 1]]],
  Н: [[[0, 0], [0, 1]], [[0.85, 0], [0.85, 1]], [[0, 0.5], [0.85, 0.5]]],
  С: [[[0.85, 0.15], [0.55, 0], [0.15, 0.15], [0, 0.5], [0.15, 0.86], [0.55, 1], [0.85, 0.85]]],
  Б: [[[0.8, 0], [0, 0], [0, 1], [0.65, 0.97], [0.85, 0.73], [0.65, 0.47], [0, 0.47]]],
  Д: [[[0.12, 0.88], [0.3, 0], [0.78, 0], [0.78, 0.88]], [[0, 1.12], [0, 0.88], [0.95, 0.88], [0.95, 1.12]]],
  З: [[[0.05, 0.1], [0.5, 0], [0.8, 0.22], [0.4, 0.47], [0.85, 0.72], [0.5, 1], [0, 0.9]]],
  М: [[[0, 1], [0, 0], [0.45, 0.6], [0.9, 0], [0.9, 1]]],
  У: [[[0, 0], [0.45, 0.55]], [[0.9, 0], [0.3, 1]]],
  Х: [[[0, 0], [0.85, 1]], [[0.85, 0], [0, 1]]],
  Ч: [[[0, 0], [0, 0.4], [0.2, 0.55], [0.85, 0.5]], [[0.85, 0], [0.85, 1]]],
  Ш: [[[0, 0], [0, 1], [0.95, 1], [0.95, 0]], [[0.48, 0], [0.48, 1]]],
  Щ: [[[0, 0], [0, 0.88], [0.9, 0.88], [0.9, 0]], [[0.45, 0], [0.45, 0.88]], [[0.9, 0.88], [1.06, 0.88], [1.06, 1.12]]],
  Ы: [[[0, 0], [0, 1], [0.45, 0.95], [0.6, 0.72], [0.45, 0.5], [0, 0.5]], [[0.95, 0], [0.95, 1]]],
  Ь: [[[0, 0], [0, 1], [0.6, 0.97], [0.8, 0.73], [0.6, 0.48], [0, 0.48]]],
  Э: [[[0.05, 0.12], [0.4, 0], [0.8, 0.2], [0.88, 0.5], [0.8, 0.82], [0.4, 1], [0.05, 0.88]], [[0.35, 0.5], [0.88, 0.5]]],
  Ю: [[[0, 0], [0, 1]], [[0, 0.5], [0.3, 0.5]], [[0.5, 0], [0.8, 0], [0.98, 0.3], [0.98, 0.7], [0.8, 1], [0.5, 1], [0.32, 0.7], [0.32, 0.3], [0.5, 0]]],
  Я: [[[0.85, 1], [0.85, 0], [0.2, 0.05], [0.05, 0.28], [0.2, 0.5], [0.85, 0.52]], [[0.35, 0.52], [0, 1]]],
  1: [[[0.15, 0.25], [0.5, 0], [0.5, 1]]], 2: [[[0.05, 0.2], [0.4, 0], [0.75, 0.2], [0.6, 0.5], [0, 1], [0.85, 1]]],
  3: [[[0.05, 0.08], [0.6, 0], [0.75, 0.25], [0.35, 0.48], [0.8, 0.7], [0.55, 1], [0, 0.92]]],
  4: [[[0.7, 1], [0.7, 0], [0, 0.65], [0.95, 0.65]]], 5: [[[0.75, 0], [0.12, 0], [0.05, 0.45], [0.6, 0.42], [0.8, 0.7], [0.5, 1], [0, 0.92]]],
  6: [[[0.7, 0.02], [0.2, 0.35], [0.05, 0.75], [0.4, 1], [0.78, 0.78], [0.5, 0.5], [0.1, 0.65]]],
  7: [[[0, 0], [0.85, 0], [0.3, 1]]], ' ': [],
};

let clips = 0;
class Pen {
  constructor(seed) {
    this.s = [...seed].reduce((a, c) => Math.imul(a, 31) + c.codePointAt(0) | 0, 7);
    this.paint = '';
    this.glow = '';
  }
  r(a = 0, b = 1) {
    this.s = this.s + 0x6d2b79f5 | 0;
    let t = Math.imul(this.s ^ this.s >>> 15, 1 | this.s);
    t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t;
    return a + (b - a) * ((t ^ t >>> 14) >>> 0) / 4294967296;
  }
  raw(d, fill, lit = false, op = 1) {
    this.paint += `<path d="${d}" fill="${fill}"${op < 1 ? ` fill-opacity="${op}"` : ''}/>`;
    if (op > 0.5) this.glow += `<path d="${d}" fill="${lit ? '#fff' : '#000'}"/>`;
  }
  /** Точки вдоль ломаной с живой дрожью. */
  walk(pts, closed, amp = 1) {
    const all = closed ? [...pts, pts[0]] : pts;
    const line = [];
    for (let i = 0; i + 1 < all.length; i++) {
      const [a, b] = [all[i], all[i + 1]];
      const long = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1;
      const n = Math.max(1, Math.round(long / 22));
      const [nx, ny] = [-(b[1] - a[1]) / long, (b[0] - a[0]) / long];
      for (let k = 0; k < n; k++) {
        const o = k ? this.r(-amp, amp) : 0;
        line.push([a[0] + (b[0] - a[0]) * k / n + nx * o, a[1] + (b[1] - a[1]) * k / n + ny * o]);
      }
    }
    if (!closed) line.push(all[all.length - 1]);
    return line;
  }
  d(line) {
    return 'M' + line.map(p => `${p[0].toFixed(1)} ${p[1].toFixed(1)}`).join('L') + 'Z';
  }
  /** Заливка без контура. */
  fill(pts, c, o = {}) {
    this.raw(this.d(this.walk(pts, true, o.amp ?? 0.8)), c, o.lit, o.op);
  }
  /** Штрих тушью: толщина гуляет, концы сходят на нет. */
  ink(pts, w = 3, o = {}) {
    const line = this.walk(pts, false, o.amp ?? 0.8);
    const n = line.length;
    let k = this.r(0.8, 1.15);
    const taper = o.taper ?? 0.45;
    const [l, r] = [[], []];
    const long = line.slice(1).reduce((a, p, i) => a + Math.hypot(p[0] - line[i][0], p[1] - line[i][1]), 0);
    let at = 0;
    line.forEach((p, i) => {
      const [a, b] = [line[Math.max(0, i - 1)], line[Math.min(n - 1, i + 1)]];
      if (i) at += Math.hypot(p[0] - line[i - 1][0], p[1] - line[i - 1][1]);
      const t = Math.atan2(b[1] - a[1], b[0] - a[0]);
      k = Math.min(1.25, Math.max(0.75, k + this.r(-0.2, 0.2)));
      const end = Math.min(1, Math.min(at, long - at) / Math.max(6, long * 0.2));
      const half = w * 0.5 * k * (taper + (1 - taper) * end);
      l.push([p[0] - Math.sin(t) * half, p[1] + Math.cos(t) * half]);
      r.unshift([p[0] + Math.sin(t) * half, p[1] - Math.cos(t) * half]);
    });
    this.raw(this.d([...l, ...r]), o.c ?? INK, o.lit, o.op);
  }
  rim(pts, w = 3, o = {}) {
    pts.forEach((p, i) => {
      const q = pts[(i + 1) % pts.length];
      const long = Math.hypot(q[0] - p[0], q[1] - p[1]) || 1;
      const e = w * 0.35 / long;
      const mix = k => [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k];
      this.ink([mix(-e), mix(1 + e)], w, { taper: 0.9, ...o });
    });
  }
  shape(pts, c, w = 3, o = {}) {
    this.fill(pts, c, { amp: 0, ...o });
    if (w) this.rim(pts, w, { c: o.ink });
  }
  box(x, y, w, h, c, line = 3, o = {}) {
    this.shape([[x, y], [x + w, y], [x + w, y + h], [x, y + h]], c, line, o);
  }
  oval(x, y, rx, ry, c, line = 3, o = {}) {
    const pts = Array.from({ length: 28 }, (_, i) => i / 28 * 2 * Math.PI).map(a => [x + Math.cos(a) * rx, y + Math.sin(a) * ry]);
    if (c) this.raw(this.d(pts), c, o.lit, o.op);
    if (line) {
      const ring = k => pts.map(p => [x + (p[0] - x) * (1 + k * line / rx / 2), y + (p[1] - y) * (1 + k * line / ry / 2)]);
      this.raw(this.d(ring(1)) + this.d(ring(-1).reverse()), o.ink ?? INK);
    }
  }
  /** Всё, что рисует `f`, обрезано многоугольником. */
  clip(pts, f) {
    const id = `c${clips++}`;
    const head = `<clipPath id="${id}"><path d="${this.d(pts)}"/></clipPath><g clip-path="url(#${id})">`;
    this.paint += head;
    this.glow += head.replaceAll(id, id + 'g');
    f();
    this.paint += '</g>';
    this.glow += '</g>';
  }
  /** Штриховка тени: наклонные клинья. */
  hatch(x, y, w, h, gap = 9, line = 2.4, op = 0.55) {
    for (let i = -h * 0.5; i < w; i += gap * this.r(0.8, 1.2)) {
      const [k, m] = [this.r(0, 0.25), this.r(0.7, 1)];
      const at = t => [x + i + h * 0.5 * (1 - t), y + h * t];
      const [a, b] = [at(k), at(m)];
      if (a[0] < x || a[0] > x + w || b[0] < x || b[0] > x + w) continue;
      this.ink([a, b], line, { op, taper: 0.15, amp: 0.4 });
    }
  }
  /** Рваное пятно: облезлая краска, ржавчина, грязь. */
  spot(x, y, rx, ry, c, o = {}) {
    const n = 11;
    const pts = Array.from({ length: n }, (_, i) => {
      const a = (i + this.r(-0.3, 0.3)) / n * 2 * Math.PI;
      const k = this.r(0.72, 1.12);
      return [x + Math.cos(a) * rx * k, y + Math.sin(a) * ry * k];
    });
    this.fill(pts, c, { amp: 0.4, ...o });
    if (o.edge) this.ink([pts[9], pts[10], pts[0], pts[1], pts[2]], 2, { op: 0.8 });
  }
  /** Потёк вниз. */
  drip(x, y, w, h, c, op = 1) {
    this.fill([[x - w, y], [x + w, y], [x + w * 0.5, y + h * 0.5], [x + w * 0.2, y + h], [x - w * 0.4, y + h * 0.55]], c, { amp: 0.5, op });
  }
  crack(x, y, long, dir) {
    const pts = [[x, y]];
    for (let i = 0; i < 5; i++) {
      const p = pts[i];
      const a = dir + this.r(-0.8, 0.8);
      pts.push([p[0] + Math.cos(a) * long / 5, p[1] + Math.sin(a) * long / 5]);
    }
    this.ink(pts, 2.6, { taper: 0.1 });
    this.ink([pts[2], [pts[2][0] + Math.cos(dir + 1.2) * long * 0.2, pts[2][1] + Math.sin(dir + 1.2) * long * 0.2]], 1.8, { taper: 0.1 });
  }
  bolts(list, r = 2.2, c = INK) {
    for (const [x, y] of list) this.oval(x, y, r, r, c, 0);
  }
  text(s, x, y, h, w, c, o = {}) {
    const step = h * (o.step ?? 0.82);
    [...s].forEach((ch, i) => {
      for (const line of LETTERS[ch]) this.ink(line.map(p => [x + i * step + p[0] * h * 0.62, y + p[1] * h]), w, { c, taper: 0.8, amp: 0.5, ...o });
    });
  }
  /** Тени по низу и правому краю, свет сверху слева — на прямоугольной грани. */
  light(W, H, dark, bright, k = 0.24) {
    const edge = [[0, H * (1 - k)]];
    for (let x = 0; x < W * 0.86; x += 26) edge.push([x + 13, H * (1 - k * this.r(0.75, 1.1))]);
    this.fill([...edge, [W * 0.88, H * 0.5], [W * 0.93, 0], [W + 6, -6], [W + 6, H + 6], [-6, H + 6]], dark, { amp: 1.5 });
    if (bright) this.fill([[0, 0], [W * 0.62, 0], [W * 0.5, H * 0.05], [W * 0.05, H * 0.07], [W * 0.03, H * 0.6], [0, H * 0.7]], bright, { amp: 1 });
  }
}

const items = [];
const item = (name, w, h, draw, k = K) => items.push({ name, w: Math.round(w * k), h: Math.round(h * k), draw });
/**
 * Надписи на стене `host`: каждая — тот же кусок стены, только исписанный, в игре она ложится накладкой поверх чистой.
 * Надпись — строки `[текст, x, y, высота, цвет]` в точках стены.
 */
const said = {};
function say(host, name, list) {
  const wall = items.find(i => i.name === host);
  said[name] = list.map((lines, i) => {
    const [a, b] = [Math.min(...lines.map(l => l[1])) - 9, Math.min(...lines.map(l => l[2] - (/[ЙЁ]/.test(l[0]) ? l[3] * 0.2 : 0))) - 9];
    const c = Math.max(...lines.map(l => l[1] + ([...l[0]].length * 0.86 - 0.16) * l[3])) + 9;
    const d = Math.max(...lines.map(l => l[2] + l[3] * (/[ЦЩД]/.test(l[0]) ? 1.12 : 1))) + 9;
    const [x, y, x1, y1] = [Math.max(0, a), Math.max(0, b), Math.min(wall.w, c), Math.min(wall.h, d)].map(Math.round);
    const draw = g => {
      wall.draw(g, wall.w, wall.h);
      for (const [s, x, y, h, c] of lines) {
        g.text(s, x + 1, y + 2, h, h * 0.25, INK, { step: 0.86 });
        g.text(s, x, y, h, h * 0.135, c, { step: 0.86 });
      }
    };
    const it = { name: `${name}_${i}`, host, ox: x, oy: y, w: x1 - x, h: y1 - y, draw };
    items.push(it);
    return it;
  });
}
const rect = (x, y, w, h) => [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];

// ---------------------------------------------------------------- дом

function wall(g, W, H, joint = true) {
  g.fill(rect(-8, -8, W + 16, H + 16), C.wall, { amp: 0 });
  g.fill([[-8, H * 0.8], [W * 0.3, H * 0.86], [W * 0.62, H * 0.8], [W + 8, H * 0.72], [W + 8, H + 8], [-8, H + 8]], C.wallD, { amp: 2 });
  g.fill([[-8, -8], [W + 8, -8], [W + 8, 10], [W * 0.7, 16], [W * 0.4, 9], [-8, 17]], C.wallL, { amp: 1.5 });
  // мелкая плитка: только намёком, пучками
  for (let i = 0; i < 7; i++) {
    const [x, y] = [g.r(8, W - 40), g.r(20, H - 24)];
    for (let k = 0; k < 3; k++) g.ink([[x + k * 9 + (k % 2) * 3, y + k * 5], [x + k * 9 + 8 + (k % 2) * 3, y + k * 5]], 1.7, { c: C.wallD, taper: 0.7 });
  }
  if (joint) {
    g.ink([[1, -6], [1, H + 6]], 4, { taper: 1 });
    g.ink([[-6, 1], [W + 6, 1]], 4, { taper: 1 });
    g.ink([[5, 4], [5, H - 4]], 1.6, { c: C.wallL, taper: 0.4 });
  }
}

/** Окно с форточкой. `kind`: dark, lit, tv, cat, man, foil, net. */
function win(g, x, y, w, h, kind) {
  const warm = ['lit', 'cat', 'man'].includes(kind);
  const lit = warm || kind === 'tv';
  g.box(x - 7, y - 7, w + 14, h + 14, C.cream, 3.4);
  g.fill([[x + w + 1, y - 5], [x + w + 6, y - 5], [x + w + 6, y + h + 6], [x - 5, y + h + 6], [x - 5, y + h + 1], [x + w + 1, y + h + 1]], C.creamD, { amp: 0 });
  const pane = rect(x, y, w, h);
  g.clip(pane, () => {
    if (!lit) {
      g.fill(pane, kind === 'foil' ? C.steelL : C.glass, { amp: 0 });
      if (kind === 'foil') {
        for (let i = 0; i < 7; i++) g.spot(x + g.r(0, w), y + g.r(0, h), 16, 9, i % 2 ? C.steel : '#d5ddd6');
        for (let i = 0; i < 5; i++) g.ink([[x + g.r(0, w), y + g.r(0, h)], [x + g.r(0, w), y + g.r(0, h)]], 1.6, { op: 0.6 });
      } else {
        // небо в стекле
        g.fill([[x + w * 0.1, y + h], [x + w * 0.52, y], [x + w * 0.74, y], [x + w * 0.3, y + h]], C.glassL, { amp: 0 });
        g.fill([[x + w * 0.4, y + h], [x + w * 0.82, y], [x + w * 0.87, y], [x + w * 0.46, y + h]], C.glassL, { amp: 0 });
        const fold = [[x, y], [x + w * 0.2, y], [x + w * 0.15, y + h * 0.5], [x + w * 0.05, y + h], [x, y + h]];
        g.shape(fold, '#5f7f84', 2);
        g.shape(fold.map(p => [2 * x + w - p[0], p[1]]), '#4b686e', 2);
      }
    } else if (kind === 'tv') {
      g.fill(pane, '#2d6d8c', { amp: 0, lit });
      g.spot(x + w * 0.6, y + h * 0.75, w * 0.42, h * 0.5, '#5fb4d0', { lit });
      g.spot(x + w * 0.6, y + h * 0.82, w * 0.2, h * 0.24, '#c4f0f2', { lit });
      g.fill([[x, y], [x + w * 0.24, y], [x + w * 0.16, y + h], [x, y + h]], '#1d4358', { amp: 1 });
    } else {
      g.fill(pane, C.lit, { amp: 0, lit });
      g.fill([[x, y + h * 0.62], [x + w, y + h * 0.5], [x + w, y + h], [x, y + h]], C.litD, { lit });
      // люстра
      g.spot(x + w * 0.56, y + h * 0.2, w * 0.2, h * 0.2, C.litL, { lit });
      g.ink([[x + w * 0.56, y], [x + w * 0.56, y + h * 0.12]], 2.4);
      g.shape([[x + w * 0.44, y + h * 0.22], [x + w * 0.5, y + h * 0.11], [x + w * 0.62, y + h * 0.11], [x + w * 0.68, y + h * 0.22]], C.red, 2.4);
      if (kind === 'man') {
        // сосед в майке: стоит и смотрит
        const [mx, my] = [x + w * 0.5, y + h];
        g.shape([[mx - w * 0.2, my], [mx - w * 0.17, my - h * 0.36], [mx - w * 0.05, my - h * 0.42], [mx + w * 0.06, my - h * 0.42], [mx + w * 0.18, my - h * 0.36], [mx + w * 0.21, my]], '#3a2a24', 0);
        g.oval(mx, my - h * 0.53, w * 0.075, h * 0.12, '#3a2a24', 0);
      }
      // тюль
      for (const side of [0, 1]) {
        const q = [[0, 0], [0.24, 0], [0.2, 0.3], [0.09, 0.62], [0.13, 1], [0, 1]].map(p => [side ? x + w - p[0] * w : x + p[0] * w, y + p[1] * h]);
        g.fill(q, side ? '#f3a640' : '#ffd77c', { lit: true });
        g.rim(q.slice(1, 5), 2);
        for (const k of [0.06, 0.13]) g.ink([[side ? x + w - k * w : x + k * w, y], [side ? x + w - k * w * 0.8 : x + k * w * 0.8, y + h * 0.9]], 1.6, { c: C.litD, lit: true });
      }
    }
    if (kind === 'cat') {
      const [cx, cy] = [x + w * 0.7, y + h];
      g.oval(cx, cy - 15, 12, 17, INK, 0);
      g.oval(cx - 3, cy - 36, 9.5, 8.5, INK, 0);
      g.shape([[cx - 12, cy - 38], [cx - 12, cy - 52], [cx - 4, cy - 43]], INK, 0);
      g.shape([[cx + 6, cy - 38], [cx + 6, cy - 52], [cx - 2, cy - 43]], INK, 0);
      g.ink([[cx + 10, cy - 6], [cx + 24, cy - 12], [cx + 22, cy - 26]], 5);
    }
  });
  // рама: широкая створка и узкая с форточкой
  const bar = (a, b, c, d) => g.box(a, b, c, d, C.cream, 2.4);
  bar(x + w * 0.62, y - 1, 6, h + 2);
  bar(x + w * 0.62 + 6, y + h * 0.33, w * 0.38 - 6, 5);
  g.rim(pane, 2.8);
  if (kind === 'net') {
    // решётка от воров
    for (let i = 0; i <= 5; i++) g.ink([[x + w * i / 5, y - 3], [x + w * i / 5, y + h + 3]], 3.4, { taper: 1 });
    g.clip(rect(x - 3, y - 3, w + 6, h + 6), () => {
      g.oval(x + w * 0.5, y + h, w * 0.3, h * 0.5, null, 3.4);
      g.oval(x + w * 0.5, y + h, w * 0.52, h * 0.86, null, 3);
    });
  }
  // отлив и грязь под ним
  g.shape([[x - 11, y + h + 7], [x + w + 11, y + h + 7], [x + w + 15, y + h + 15], [x - 15, y + h + 15]], C.steelL, 2.8);
  g.drip(x + 6, y + h + 17, 5, g.r(18, 34), C.wallD);
  g.drip(x + w - 14, y + h + 17, 7, g.r(20, 40), C.wallD);
  g.drip(x + w * 0.45, y + h + 17, 3.5, g.r(12, 26), '#5f746f');
}

function pot(g, x, y, k = 1) {
  for (const [a, l] of [[-2.5, 18], [-2, 22], [-1.5, 25], [-1, 22], [-0.6, 17]]) {
    const tip = [x + Math.cos(a) * l * k, y - 11 * k + Math.sin(a) * l * k];
    const nx = Math.cos(a + 1.57) * 4.5 * k;
    g.shape([[x, y - 11 * k], [(x + tip[0]) / 2 + nx, (y - 11 * k + tip[1]) / 2 + Math.sin(a + 1.57) * 4.5 * k], tip, [(x + tip[0]) / 2 - nx, (y - 11 * k + tip[1]) / 2]], C.green, 1.8);
  }
  g.shape([[x - 9 * k, y - 13 * k], [x + 9 * k, y - 13 * k], [x + 7 * k, y], [x - 7 * k, y]], C.orange, 2.4);
}

const FLOOR = 33.05;
const PANELS = [['DARK', 'dark'], ['LIT', 'lit'], ['CAT', 'cat'], ['TV', 'tv'], ['FOIL', 'foil'], ['MAN', 'man'], ['BLIND', 'dark']];
PANELS.forEach(([name, kind], i) => item(`WALL_${name}`, 40, FLOOR, (g, W, H) => {
  wall(g, W, H);
  if (i % 3 === 0) {
    g.spot(52, 212, 36, 20, C.bare, { edge: true });
    g.spot(40, 206, 11, 7, C.stoneD);
  }
  if (i % 3 === 1) g.crack(W - 40, 8, 90, 1.9);
  if (i % 3 === 2) g.spot(W - 34, 40, 22, 26, C.bare, { edge: true });
  win(g, 92, 56, 138, 118, kind);
  if (name === 'DARK' || name === 'LIT') pot(g, 118, 176, 1.15);
  if (name === 'FOIL') {
    // тарелка на стене
    g.ink([[262, 120], [282, 150]], 6);
    g.oval(268, 108, 27, 31, C.stoneL, 3.4);
    g.oval(272, 110, 17, 21, C.stone, 0);
    g.ink([[268, 108], [246, 92]], 3);
    g.oval(246, 92, 4, 4, INK, 0);
  }
  if (name === 'BLIND') {
    // ящик за окном и бельё
    g.ink([[74, 196], [250, 200]], 2.4);
    [[92, C.red, 30], [128, C.cream, 40], [176, C.blue, 34], [214, C.cream, 26]].forEach(([x, c, h]) => {
      g.shape([[x, 197], [x + 28, 198], [x + 26, 198 + h], [x + 14, 194 + h], [x + 2, 199 + h]], c, 2.6);
      g.fill([[x + 19, 200], [x + 26, 200], [x + 24, 194 + h], [x + 17, 193 + h]], c === C.cream ? C.creamD : C.redD, { op: c === C.blue ? 0.4 : 1 });
    });
  }
}));

for (const [name, lit] of [['DOOR_DARK', false], ['DOOR_LIT', true]]) item(name, 40, FLOOR, (g, W, H) => {
  wall(g, W, H);
  win(g, 150, 54, 116, 112, lit ? 'lit' : 'dark');
  // балконная дверь: стекло сверху, филёнка снизу
  g.box(62, 46, 74, 226, C.cream, 3.4);
  g.box(74, 58, 50, 96, lit ? C.lit : C.glass, 2.8, { lit });
  if (lit) {
    g.fill([[76, 118], [122, 104], [122, 152], [76, 152]], C.litD, { lit });
    g.fill([[76, 60], [94, 60], [84, 152], [76, 152]], C.litL, { lit });
  } else g.fill([[80, 152], [104, 60], [116, 60], [94, 152]], C.glassL);
  g.box(74, 168, 50, 90, C.creamD, 2.6);
  g.oval(130, 164, 4, 4, INK, 0);
});

item('GROUND_NET', 40, 48.75, (g, W, H) => { ground(g, W, H); win(g, 92, 76, 138, 118, 'net'); });
item('GROUND_LIT', 40, 48.75, (g, W, H) => {
  ground(g, W, H);
  win(g, 92, 76, 138, 118, 'lit');
  pot(g, 196, 196, 1.2);
  g.spot(40, 250, 26, 34, C.bare, { edge: true });
  g.crack(280, 180, 120, 1.7);
});
function ground(g, W, H) {
  wall(g, W, H);
  // цоколь с продухом
  g.fill(rect(-8, H - 62, W + 16, 70), C.plinth, { amp: 1.5 });
  g.ink([[-6, H - 62], [W + 6, H - 62]], 3.4, { taper: 1 });
  g.hatch(0, H - 58, W, 54, 13, 2.4, 0.45);
  g.box(222, H - 46, 46, 24, INK, 2.6);
  for (const x of [232, 244, 256]) g.ink([[x, H - 46], [x, H - 22]], 3, { c: C.steel, taper: 1 });
  for (let i = 0; i < 5; i++) grassTuft(g, g.r(10, W - 10), H + 3, g.r(14, 26));
}
function grassTuft(g, x, y, h) {
  for (const a of [-0.5, -0.15, 0.2, 0.55]) {
    const t = [x + Math.sin(a) * h, y - Math.cos(a) * h * g.r(0.8, 1.1)];
    g.shape([[x - 3.4, y], t, [x + 3.4, y]], a > 0 ? C.greenD : C.green, 1.6);
  }
}
// всем известное — наоборот
say('GROUND_NET', 'SAYINGS', [
  [['ЦОЙ', 20, 250, 34, C.cream], ['МЁРТВ', 128, 258, 34, C.red]],
  [['ПАЦАНЫ', 20, 232, 34, C.cream], ['ИЗВИНЯЮТСЯ', 18, 280, 33, C.lit]],
  [['СЛОВО', 26, 234, 36, C.lit], ['ЧУШПАНА', 74, 280, 36, C.cream]],
  [['ЕРАЛАША', 18, 234, 35, C.cream], ['ЗАБУДЕМ', 72, 280, 35, C.red]],
  [['ВАСИ ТУТ', 22, 234, 32, C.blueL], ['НЕ БЫЛО', 70, 280, 34, C.blueL]],
  [['ПАНКИ', 34, 244, 40, C.lit], ['ОЙ', 224, 250, 40, C.red]],
  [['УЛИЦА', 22, 234, 36, C.cream], ['ПРОЩАЕТ', 76, 278, 36, C.greenL]],
  [['СПАРТАК', 20, 234, 34, C.red], ['СТАРАЛСЯ', 48, 280, 34, C.cream]],
  [['РЭП ЭТО', 22, 234, 34, C.cream], ['НОРМ', 150, 278, 38, C.greenL]],
  [['НА СТЕНАХ', 18, 234, 32, C.cream], ['НЕ ПИСАТЬ', 38, 280, 32, C.cream]],
]);

item('ENTRY', 40, 48.75, (g, W, H) => {
  ground(g, W, H);
  // портал, свет из подъезда, распахнутая дверь
  g.box(66, 118, 188, H - 114, C.stone, 3.6);
  g.fill([[238, 120], [252, 120], [252, H], [238, H]], C.stoneD, { amp: 0 });
  const [x, y, w, h] = [88, 138, 146, H - 134];
  g.box(x, y, w, h, C.litD, 0, { lit: true });
  g.clip(rect(x, y, w, h), () => {
    g.fill([[x, y], [x + w, y], [x + w, y + 46], [x + w * 0.6, y + 70], [x, y + 58]], C.lit, { lit: true });
    g.spot(x + 78, y + 20, 34, 24, C.litL, { lit: true });
    // панель крашеная, ступени, перила
    g.fill([[x, y + 120], [x + w, y + 112], [x + w, y + h], [x, y + h]], '#5f8a62', { lit: true });
    g.ink([[x, y + 120], [x + w, y + 112]], 3);
    for (let i = 0; i < 5; i++) {
      const [sy, sx] = [y + h - 16 - i * 17, x + 58 + i * 7];
      g.box(sx, sy, w, 18, i % 2 ? '#d99a4a' : '#eab05c', 2.6, { lit: true });
    }
    g.ink([[x + 70, y + h - 70], [x + w, y + h - 158]], 6);
    for (let i = 0; i < 4; i++) g.ink([[x + 76 + i * 19, y + h - 72 - i * 21], [x + 76 + i * 19, y + h - 16 - i * 17]], 3.4);
    g.ink([[x + 78, y - 2], [x + 78, y + 12]], 2.6);
  });
  g.rim(rect(x, y, w, h), 3.4);
  g.oval(x + 78, y + 18, 9, 9, '#fff3c4', 2.6, { lit: true });
  // дверь с объявлениями
  const door = [[x + 1, y + 1], [x + 44, y + 16], [x + 44, y + h - 4], [x + 1, y + h]];
  g.shape(door, C.redD, 3.4);
  g.shape([[x + 8, y + 16], [x + 36, y + 26], [x + 36, y + 108], [x + 8, y + 104]], C.red, 2.4);
  g.shape([[x + 8, y + 122], [x + 36, y + 124], [x + 36, y + h - 18], [x + 8, y + h - 16]], C.red, 2.4);
  g.oval(x + 39, y + 122, 3.6, 5, C.lit, 1.8);
  g.shape([[x + 12, y + 40], [x + 30, y + 45], [x + 30, y + 74], [x + 12, y + 71]], C.cream, 2);
  // доска объявлений и номер дома
  g.box(262, 150, 48, 62, C.wood, 3);
  g.shape([[267, 156], [286, 158], [285, 182], [268, 181]], C.cream, 1.8);
  g.shape([[289, 162], [305, 160], [306, 190], [290, 191]], '#d8e3d4', 1.8);
  g.shape([[270, 187], [286, 186], [287, 206], [271, 207]], '#f0c95c', 1.8);
  for (const [a, b] of [[270, 164], [270, 170], [292, 170], [292, 177]]) g.ink([[a, b], [a + 12, b + 0.6]], 1.6, { taper: 0.9 });
  g.box(8, 146, 44, 32, C.blueD, 3);
  g.text('17', 16, 153, 17, 4, C.cream, { step: 0.72 });
});

item('CORNICE', 40, 15.5, (g, W, H) => {
  wall(g, W, H, false);
  g.fill(rect(-8, 0, W + 16, 40), C.stone, { amp: 0 });
  g.fill(rect(-8, 28, W + 16, 14), C.stoneD, { amp: 1.5 });
  g.ink([[-6, 41], [W + 6, 41]], 4, { taper: 1 });
  g.ink([[-6, 2], [W + 6, 2]], 4.4, { taper: 1 });
  g.hatch(0, 44, W, 26, 9, 2.4, 0.6);
  for (const x of [60, 214]) g.drip(x, 42, 6, 46, C.wallD);
  g.ink([[1, 40], [1, H + 6]], 4, { taper: 1 });
});

// ограждения балконов: шифер, прутья с бельём, доски, полосы
item('RAIL_SLATE', 40, 15, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.blue, { amp: 0 });
  for (let x = 0; x < W; x += 20) {
    g.fill(rect(x + 11, -4, 9, H + 8), C.blueD, { amp: 0.8 });
    g.ink([[x + 20, 8], [x + 20, H]], 2, { taper: 0.6 });
  }
  g.spot(70, 100, 30, 12, C.rust);
  g.spot(262, 30, 20, 14, C.rust);
  rails(g, W, H);
});
item('RAIL_BARS', 40, 15, (g, W, H) => {
  for (let x = 14; x < W; x += 21) g.box(x, 6, 6, H - 10, C.rust, 2.4);
  const cloth = (x, w, h, c, d) => {
    g.shape([[x, 3], [x + w, 3], [x + w - 2, h], [x + w * 0.6, h - 5], [x + w * 0.3, h + 2], [x + 2, h - 3]], c, 3);
    g.fill([[x + w * 0.7, 5], [x + w - 3, 5], [x + w - 5, h - 3], [x + w * 0.74, h - 5]], d);
    g.ink([[x + w * 0.35, 12], [x + w * 0.32, h - 20]], 2);
  };
  cloth(34, 74, 84, C.cream, C.creamD);
  cloth(214, 62, 68, C.red, C.redD);
  for (const x of [226, 246]) g.ink([[x, 8], [x - 2, 60]], 5, { c: C.cream });
  rails(g, W, H);
});
item('RAIL_WOOD', 40, 15, (g, W, H) => {
  for (let i = 0; i < 8; i++) {
    const x = i * 40;
    g.box(x + 1, 4, 39, H - 4, [C.wood, C.woodL, C.wood, '#a97a48'][i % 4], 2.8);
    g.ink([[x + 13, 16], [x + 11, H - 24]], 1.8, { c: C.woodD });
    g.ink([[x + 27, 30], [x + 28, H - 12]], 1.8, { c: C.woodD });
    g.bolts([[x + 20, 22], [x + 20, H - 20]]);
  }
  rails(g, W, H);
});
// балкон стрелка: красно-белая доска, видно издалека
item('RAIL_NEST', 40, 15, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.cream, { amp: 0 });
  for (let x = -90; x < W; x += 76) g.shape([[x + 40, -4], [x + 78, -4], [x + 38, H + 4], [x, H + 4]], C.red, 2.6);
  g.fill([[-6, H * 0.72], [W * 0.5, H * 0.78], [W + 6, H * 0.68], [W + 6, H + 6], [-6, H + 6]], INK, { op: 0.22, amp: 2 });
  g.hatch(0, H * 0.7, W, H * 0.28, 12, 2.4, 0.5);
  for (const [x, y] of [[80, 44], [92, 58], [214, 70], [230, 36]]) {
    g.oval(x, y, 5, 5, INK, 0);
    g.ink([[x, y], [x + 9, y - 7]], 1.6);
  }
  rails(g, W, H);
});
function rails(g, W, H) {
  g.box(-6, 0, W + 12, 11, C.steelL, 3);
  g.box(-6, H - 12, W + 12, 14, C.stoneD, 3);
}
item('SLAB', 40, 2.2, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.stone, { amp: 0 });
  g.ink([[-6, 1], [W + 6, 1]], 3, { taper: 1 });
  g.ink([[-6, H - 1], [W + 6, H - 1]], 3, { taper: 1 });
  for (let i = 0; i < 6; i++) g.drip(g.r(10, W), 3, 4, 10, C.stoneD);
});
item('CANOPY', 50, 4.5, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.stoneL, { amp: 0 });
  g.fill(rect(-8, H * 0.6, W + 16, H), C.stoneD, { amp: 1.5 });
  g.rim(rect(1, 1, W - 2, H - 2), 3);
  g.spot(80, 10, 26, 9, C.rust);
  g.spot(330, 14, 34, 9, C.bare);
});

// ---------------------------------------------------------------- укрытия

item('BOX_SIDE', 62, 23.5, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.blue, { amp: 0 });
  // волна железа
  for (let x = 14; x < W - 14; x += 24) {
    g.fill([[x + 12, 14], [x + 24, 14], [x + 24, H - 14], [x + 12, H - 14]], C.blueD, { amp: 0.6 });
    g.fill([[x + 2, 18], [x + 6, 18], [x + 5, H * g.r(0.4, 0.7)], [x + 2, H * 0.6]], C.blueL, { amp: 0.6 });
    g.ink([[x + 24, 14], [x + 24, H - 14]], 2.2, { taper: 0.8 });
  }
  g.fill([[0, H * 0.72], [W * 0.25, H * 0.79], [W * 0.5, H * 0.74], [W * 0.8, H * 0.8], [W, H * 0.7], [W, H], [0, H]], INK, { op: 0.22, amp: 2 });
  for (const [x, y, a, b] of [[60, 26, 34, 12], [430, 150, 40, 18], [100, 168, 46, 12], [352, 24, 26, 9]]) {
    g.spot(x, y, a, b, C.rust, { edge: true });
    g.spot(x - 4, y - 2, a * 0.5, b * 0.45, C.rustD);
    g.drip(x + a * 0.3, y + b * 0.5, 4, 32, C.rust);
  }
  frame(g, W, H, C.blueD);
});
say('BOX_SIDE', 'BOX_SAYINGS', [[['СПОРТ', 132, 62, 58, C.cream]], [['ОТДЫХ', 132, 62, 58, C.cream]]]);
function frame(g, W, H, c, t = 13) {
  g.box(-6, -6, W + 12, t + 6, c, 3);
  g.box(-6, H - t, W + 12, t + 6, c, 3);
  g.box(-6, 0, t + 6, H, c, 3);
  g.box(W - t, 0, t + 6, H, c, 3);
  for (const [x, y] of [[0, 0], [W - 20, 0], [0, H - 20], [W - 20, H - 20]]) {
    g.box(x, y, 20, 20, C.steelD, 2.6);
    g.oval(x + 10, y + 10, 4, 5, INK, 0);
  }
}
item('BOX_END', 23, 23.5, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.blue, { amp: 0 });
  for (const x of [12, W / 2]) {
    g.box(x + 2, 14, W / 2 - 14, H - 28, C.blue, 3);
    for (const y of [36, 76, 116]) g.box(x + 10, y, W / 2 - 30, 24, C.blueD, 2.2);
    for (const k of [0.28, 0.72]) {
      g.box(x + (W / 2 - 12) * k, 10, 7, H - 20, C.steelL, 2.4);
      g.box(x + (W / 2 - 12) * k - 5, 96, 18, 9, C.steel, 2.4);
    }
  }
  g.fill([[0, H * 0.74], [W, H * 0.66], [W, H], [0, H]], INK, { op: 0.22, amp: 2 });
  g.spot(40, 160, 26, 12, C.rust, { edge: true });
  frame(g, W, H, C.blueD, 11);
});
item('BOX_TOP', 62, 23, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.blueL, { amp: 0 });
  for (let x = 14; x < W - 14; x += 24) {
    g.fill(rect(x + 13, 10, 10, H - 20), C.blue, { amp: 0.8 });
    g.ink([[x + 24, 12], [x + 24, H - 12]], 2, { taper: 0.5 });
  }
  g.spot(130, 80, 58, 30, C.rust, { edge: true });
  g.spot(120, 76, 28, 14, C.rustD);
  g.spot(390, 130, 44, 20, C.rust, { edge: true });
  // лужа
  g.spot(280, 60, 46, 22, C.glassL);
  g.ink([[256, 54], [296, 50]], 3, { c: C.steelL });
  frame(g, W, H, C.blueD, 11);
});

item('BLOCK_SIDE', 46, 11.5, (g, W, H) => {
  const w = W / 3;
  for (let i = 0; i < 3; i++) {
    const x = i * w;
    g.fill(rect(x, -6, w, H + 12), C.cream, { amp: 0 });
    g.clip(rect(x + 2, 2, w - 4, H - 4), () => {
      for (let k = -1; k < 4; k++) g.shape([[x + k * 46 + 24, 0], [x + k * 46 + 47, 0], [x + k * 46 + 5, H], [x + k * 46 - 18, H]], C.red, 2.2);
      g.fill([[x, H * 0.66], [x + w * 0.5, H * 0.74], [x + w, H * 0.6], [x + w, H], [x, H]], INK, { op: 0.24, amp: 1.5 });
      g.spot(x + g.r(20, 100), g.r(22, 40), 15, 9, C.stone, { edge: true });
      g.spot(x + g.r(60, 110), 78, 18, 9, C.stoneD);
    });
    g.box(x + 34, H - 14, 26, 18, INK, 0);
    g.box(x + 72, H - 14, 26, 18, INK, 0);
    g.rim(rect(x + 1.5, 1.5, w - 3, H - 3), 3.4);
  }
  g.crack(170, 6, 60, 1.4);
});
item('BLOCK_TOP', 46, 9, (g, W, H) => {
  const w = W / 3;
  for (let i = 0; i < 3; i++) {
    const x = i * w;
    g.box(x + 1, 1, w - 2, H - 2, C.stoneL, 3.2);
    g.fill([[x + 6, H - 14], [x + w - 6, H - 20], [x + w - 6, H - 5], [x + 6, H - 5]], C.stone);
    for (const k of [0.25, 0.75]) g.oval(x + w * k, H * 0.5, 10, 6, null, 4, { ink: C.rustD });
    g.spot(x + w * 0.5, H * 0.4, 14, 8, C.stone);
  }
});
item('BLOCK_END', 9, 11.5, (g, W, H) => {
  g.box(1, 1, W - 2, H - 2, C.stone, 3.2);
  g.fill([[4, H * 0.6], [W - 4, H * 0.5], [W - 4, H - 4], [4, H - 4]], C.stoneD);
  g.hatch(6, H * 0.5, W - 12, H * 0.45, 9);
});

item('KIOSK_FRONT', 56, 26, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.green, { amp: 0 });
  for (let x = 0; x < W; x += 26) g.ink([[x, 0], [x, H]], 2, { c: C.greenD, taper: 0.9 });
  g.fill([[0, H * 0.8], [W, H * 0.74], [W, H], [0, H]], C.greenD, { amp: 2 });
  // дверь
  g.box(20, 34, 74, H - 30, C.greenD, 3.4);
  g.box(32, 50, 50, 46, C.lit, 2.8, { lit: true });
  g.ink([[57, 50], [57, 96]], 3);
  g.box(32, 112, 50, 70, C.green, 2.4);
  g.oval(86, 110, 4, 5, C.steelL, 2);
  // витрина: три полки
  const [x, y, w, h] = [112, 36, 316, 116];
  g.box(x, y, w, h, C.lit, 0, { lit: true });
  g.clip(rect(x, y, w, h), () => {
    g.fill([[x, y + 70], [x + w, y + 58], [x + w, y + h], [x, y + h]], C.litD, { lit: true });
    g.spot(x + 100, y + 14, 90, 22, C.litL, { lit: true });
    const goods = [[C.green, C.greenL], [C.red, C.cream], [C.orange, C.litL], [C.blue, C.cream], ['#7a4a86', C.cream]];
    for (const row of [0, 1, 2]) {
      const sy = y + 38 + row * 38;
      for (let i = 0, gx = x + 6; gx < x + w - 10; i++) {
        const [c, c2] = goods[Math.floor(g.r(0, 5))];
        if ((i + row) % 3 === 0) {
          // бутылка
          g.shape([[gx, sy], [gx, sy - 18], [gx + 4, sy - 23], [gx + 4, sy - 31], [gx + 9, sy - 31], [gx + 9, sy - 23], [gx + 13, sy - 18], [gx + 13, sy]], c, 2.2);
          g.fill(rect(gx + 1, sy - 14, 11, 7), c2, { amp: 0 });
          gx += 17;
        } else if ((i + row) % 3 === 1) {
          g.box(gx, sy - 23, 19, 23, c, 2.2);
          g.oval(gx + 9.5, sy - 12, 5, 5, c2, 0);
          gx += 23;
        } else {
          g.box(gx, sy - 14, 27, 14, c, 2.2);
          g.ink([[gx + 4, sy - 7], [gx + 22, sy - 7]], 3.4, { c: c2 });
          gx += 31;
        }
      }
      g.ink([[x, sy + 1], [x + w, sy + 1]], 4.4, { taper: 1 });
    }
    // продавщица
    g.shape([[x + 226, y + h], [x + 230, y + 74], [x + 246, y + 64], [x + 264, y + 64], [x + 280, y + 74], [x + 284, y + h]], C.blueD, 3);
    g.oval(x + 255, y + 46, 17, 20, '#e8b48a', 3);
    g.shape([[x + 236, y + 44], [x + 238, y + 22], [x + 255, y + 14], [x + 273, y + 22], [x + 275, y + 44], [x + 266, y + 34], [x + 244, y + 34]], C.orangeD, 2.8);
    g.bolts([[x + 249, y + 46], [x + 262, y + 46]], 2.4);
    g.ink([[x + 249, y + 56], [x + 261, y + 55]], 2.4);
  });
  for (const k of [0, 0.333, 0.666, 1]) g.box(x + w * k - 4, y - 4, 8, h + 8, C.cream, 2.6);
  g.box(x - 4, y - 5, w + 8, 8, C.cream, 2.6);
  g.box(x - 10, y + h, w + 20, 11, C.stoneL, 3);
  // ценники и плакат
  g.box(130, 170, 44, 28, C.cream, 2.4);
  g.ink([[138, 180], [164, 180]], 2.4);
  g.ink([[138, 189], [156, 189]], 2.4);
  g.box(300, 168, 60, 32, '#f0c95c', 2.6);
  g.text('КВАС', 306, 176, 15, 3.8, C.redD, { step: 0.84 });
});
item('KIOSK_SIDE', 28, 26, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.green, { amp: 0 });
  for (let x = 14; x < W; x += 26) g.ink([[x, 0], [x, H]], 2, { c: C.greenD, taper: 0.9 });
  g.fill([[0, H * 0.8], [W, H * 0.7], [W, H], [0, H]], C.greenD, { amp: 2 });
  // афиши внахлёст
  g.shape([[30, 40], [104, 34], [110, 132], [36, 138]], C.cream, 3);
  g.shape([[42, 52], [94, 48], [98, 96], [46, 100]], C.red, 2.4);
  g.oval(70, 74, 15, 15, C.cream, 2.4);
  for (const y of [108, 118, 127]) g.ink([[46, y + 2], [98, y - 2]], 3, { taper: 0.9 });
  g.shape([[112, 58], [184, 66], [176, 168], [104, 160]], '#f0c95c', 3);
  g.shape([[122, 76], [170, 82], [166, 122], [118, 116]], C.blueD, 2.4);
  for (const y of [132, 144]) g.ink([[116, y], [164, y + 5]], 3, { taper: 0.9 });
  g.shape([[176, 167], [150, 165], [170, 146]], C.stone, 2.4);
  g.spot(40, 176, 22, 12, C.rust);
});
item('KIOSK_SIGN', 59, 3, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.cream, { amp: 0 });
  g.rim(rect(1, 1, W - 2, H - 2), 3);
  g.text('ЛАРЁК', 168, 5, 15, 4.6, C.red, { step: 1.55, taper: 1 });
  for (let i = 0; i < 6; i++) for (const x of [14 + i * 24, W - 14 - i * 24]) g.oval(x, 12, 5, 5, C.litL, 1.8, { lit: true });
});
item('AWNING', 45, 8, (g, W, H) => {
  for (let i = 0; i < 9; i++) {
    const x = i * W / 9;
    g.shape([[x, -4], [x + W / 9, -4], [x + W / 9, H - 12], [x + W / 18, H + 1], [x, H - 12]], i % 2 ? C.cream : C.red, 2.8);
    g.fill([[x + 3, H - 24], [x + W / 9 - 3, H - 28], [x + W / 9 - 3, H - 12], [x + W / 18, H - 3], [x + 3, H - 12]], INK, { op: 0.2 });
  }
});
item('ROOF', 60, 34, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.roof, { amp: 0 });
  // рубероид полосами и заплаты
  for (let y = 0; y < H; y += 68) {
    g.fill([[0, y], [W, y + 5], [W, y + 20], [W * 0.5, y + 14], [0, y + 22]], C.roofL, { amp: 2 });
    g.ink([[0, y], [W, y + 3]], 2.8, { taper: 0.9 });
  }
  g.shape([[80, 60], [168, 54], [176, 120], [88, 126]], C.roofL, 2.8);
  g.shape([[320, 150], [416, 160], [406, 226], [314, 220]], '#3c494e', 2.8);
  g.spot(250, 90, 46, 22, C.glass);
  g.ink([[226, 84], [262, 80]], 3, { c: C.steelL });
  g.oval(400, 70, 24, 22, C.steelD, 3.4);
  g.oval(400, 66, 15, 13, INK, 0);
  g.spot(150, 210, 38, 14, C.greenD);
  g.rim(rect(4, 4, W - 8, H - 8), 6, { c: C.steelD });
  g.rim(rect(1, 1, W - 2, H - 2), 3.4);
});

function gate(g, W, H, c, d, l, num) {
  g.fill(rect(-8, -8, W + 16, H + 16), d, { amp: 0 });
  const [x, y, w] = [18, 20, (W - 36) / 2];
  for (const i of [0, 1]) {
    const a = x + i * w;
    g.box(a, y, w, H - y + 6, c, 3.4);
    for (let k = 1; k < 5; k++) g.ink([[a + w * k / 5, y + 4], [a + w * k / 5, H]], 2, { c: d, taper: 0.9 });
    g.fill([[a + 3, y + 3], [a + 13, y + 3], [a + 9, H * 0.7], [a + 3, H * 0.6]], l, { amp: 1 });
    // раскос
    g.shape(i ? [[a + 4, y + 8], [a + 16, y + 8], [a + w - 4, H - 24], [a + w - 14, H - 24]] : [[a + w - 4, y + 8], [a + w - 16, y + 8], [a + 4, H - 24], [a + 14, H - 24]], d, 2.4);
    for (const yy of [38, H - 34]) g.box(i ? a + w - 22 : a - 2, yy, 24, 9, C.steelD, 2.4);
  }
  g.fill([[0, H * 0.8], [W * 0.4, H * 0.86], [W, H * 0.76], [W, H], [0, H]], INK, { op: 0.24, amp: 2 });
  // замок и номер
  g.oval(W / 2, H * 0.55 - 9, 7, 9, null, 4);
  g.box(W / 2 - 12, H * 0.55, 24, 19, C.lit, 3);
  g.oval(W / 2, H * 0.55 + 9, 2.8, 3.6, INK, 0);
  g.oval(x + w * 0.5, 56, 19, 19, C.cream, 3);
  g.text(num, x + w * 0.5 - 7, 46, 20, 4.4, INK);
  g.spot(W - 60, H - 32, 32, 12, C.rust, { edge: true });
  g.drip(W - 52, H - 26, 4, 24, C.rust);
}
item('GATE_RED', 34, 21, (g, W, H) => gate(g, W, H, C.red, C.redD, '#dd6b4e', '7'));
item('GATE_BLUE', 30, 21, (g, W, H) => gate(g, W, H, C.steel, C.steelD, C.steelL, '3'));
item('TIN', 34, 21, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.steel, { amp: 0 });
  for (let i = 0; i < 5; i++) {
    const x = i * W / 5;
    g.box(x, -4, W / 5, H + 8, i % 2 ? C.steel : '#7d8f92', 2.8);
    g.fill(rect(x + 4, 0, 6, H * 0.6), C.steelL);
    g.bolts([[x + 7, 14], [x + 7, H / 2], [x + 7, H - 14]]);
  }
  g.fill([[0, H * 0.72], [W * 0.5, H * 0.8], [W, H * 0.68], [W, H], [0, H]], INK, { op: 0.22, amp: 2 });
  for (const [x, y, a, b] of [[60, 130, 40, 20], [190, 40, 34, 18], [230, 150, 30, 12]]) {
    g.spot(x, y, a, b, C.rust, { edge: true });
    g.drip(x, y + b * 0.6, 5, 26, C.rust);
  }
});
item('TIN_ROOF', 38, 17, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.rust, { amp: 0 });
  for (let i = 0; i < 6; i++) {
    const x = i * W / 6;
    g.fill(rect(x, -4, W / 6 - 9, H + 8), i % 3 === 1 ? C.steelD : '#b86a37', { amp: 1 });
    g.box(x + W / 6 - 8, -4, 8, H + 8, C.rustD, 2.4);
  }
  g.spot(80, 60, 40, 24, C.steel, { edge: true });
  g.spot(236, 90, 30, 18, C.rustD);
  g.rim(rect(1, 1, W - 2, H - 2), 3.4);
});
item('GABLE', 34, 7, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.woodD, { amp: 0 });
  for (let x = 0; x < W; x += 24) g.box(x, -4, 24, H + 8, x % 48 ? C.wood : '#a97a48', 2.6);
});

item('BUS_SIDE', 68, 22.2, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.cream, { amp: 0 });
  // синий низ волной, окна
  g.fill([[-6, 104], [W + 6, 104], [W + 6, H + 8], [-6, H + 8]], C.blue, { amp: 0.6 });
  g.fill([[-6, 142], [W * 0.4, 148], [W + 6, 138], [W + 6, H + 8], [-6, H + 8]], C.blueD, { amp: 2 });
  g.ink([[-6, 104], [W + 6, 104]], 3.4, { taper: 1 });
  g.box(-6, 112, W + 12, 7, C.steelL, 2.4);
  for (let i = 0; i < 6; i++) {
    const x = 92 + i * 73;
    if (i === 5) continue;
    g.box(x, 26, 64, 62, C.steelD, 3);
    g.box(x + 5, 31, 54, 52, C.glass, 2.2);
    g.fill([[x + 14, 82], [x + 34, 33], [x + 46, 33], [x + 26, 82]], C.glassL, { amp: 0 });
    g.ink([[x + 5, 48], [x + 59, 48]], 3);
    if (i === 1) {
      // трещина звездой
      for (let k = 0; k < 7; k++) g.ink([[x + 36, 60], [x + 36 + Math.cos(k * 0.9) * g.r(14, 24), 60 + Math.sin(k * 0.9) * g.r(10, 18)]], 1.8, { c: C.steelL });
    }
    if (i === 3) {
      g.oval(x + 32, 62, 11, 13, INK, 0);
      g.shape([[x + 14, 84], [x + 20, 74], [x + 44, 74], [x + 50, 84]], INK, 0);
    }
  }
  // двери-гармошка
  g.box(22, 22, 56, H - 32, C.steelD, 3.2);
  for (const x of [27, 52]) {
    g.box(x, 28, 21, 70, C.glass, 2.4);
    g.fill([[x + 4, 96], [x + 12, 30], [x + 17, 30], [x + 9, 96]], C.glassL, { amp: 0 });
    g.box(x, 106, 21, 46, C.blue, 2.4);
  }
  g.box(466, 26, 62, 126, C.blue, 3);
  g.box(473, 32, 48, 54, C.glass, 2.4);
  g.fill([[480, 84], [500, 34], [510, 34], [492, 84]], C.glassL, { amp: 0 });
  g.ink([[474, 104], [490, 104]], 4);
  // арки колёс
  for (const x of [W / 2 - 17 * K, W / 2 + 20.5 * K]) {
    g.oval(x, H - 10, 41, 41, C.blueD, 3.4);
    g.oval(x, H - 8, 35, 35, INK, 0);
  }
  for (const [x, y, a, b] of [[240, 152, 38, 12], [380, 128, 26, 8], [330, 14, 34, 7], [96, 160, 22, 9]]) {
    g.spot(x, y, a, b, C.rust, { edge: true });
    g.drip(x + 6, y + b * 0.5, 4, 20, C.rust);
  }
  g.rim(rect(1, 1, W - 2, H - 2), 3.4);
});
for (const name of ['BUS_FACE', 'BUS_TAIL']) item(name, 25, 22.2, (g, W, H) => {
  const tail = name === 'BUS_TAIL';
  g.fill(rect(-8, -8, W + 16, H + 16), C.cream, { amp: 0 });
  g.fill([[-6, 100], [W * 0.5, 122], [W + 6, 100], [W + 6, H + 8], [-6, H + 8]], C.blue, { amp: 1 });
  g.ink([[-6, 100], [W * 0.5, 122], [W + 6, 100]], 3.4, { taper: 1 });
  g.box(14, 28, W - 28, 68, C.steelD, 3.4);
  for (const x of [20, W / 2 + 3]) {
    g.box(x, 34, W / 2 - 23, 56, C.glass, 2.6);
    g.fill([[x + 16, 88], [x + 40, 36], [x + 54, 36], [x + 30, 88]], C.glassL, { amp: 0 });
  }
  if (!tail) {
    g.ink([[30, 92], [72, 70]], 3);
    g.box(W / 2 - 38, 6, 76, 18, INK, 2.6);
    g.text('17', W / 2 - 10, 9, 12, 3.4, C.lit, { lit: true });
  }
  for (const x of [32, W - 32]) {
    g.oval(x, 130, 17, 17, C.steelL, 3.2);
    g.oval(x, 130, 11, 11, tail ? C.red : '#fff0bd', 2.2, { lit: !tail });
  }
  g.box(66, 128, W - 132, 22, C.steelD, 2.8);
  for (const y of [134, 141]) g.ink([[70, y], [W - 70, y]], 2.4, { c: C.steelL });
  g.box(-4, H - 22, W + 8, 15, C.steelL, 3.2);
  g.box(W / 2 - 24, H - 24, 48, 14, C.cream, 2.2);
  g.spot(150, 112, 20, 8, C.rust);
  g.rim(rect(1, 1, W - 2, H - 2), 3.4);
});
item('BUS_ROOF', 68, 22, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.cream, { amp: 0 });
  g.fill([[0, H * 0.7], [W * 0.5, H * 0.77], [W, H * 0.66], [W, H], [0, H]], C.creamD, { amp: 2 });
  for (const x of [120, 370]) {
    g.box(x, 52, 76, 66, C.stone, 3.2);
    g.box(x + 10, 60, 56, 46, C.cream, 2.4);
  }
  for (let x = 40; x < W; x += 82) g.ink([[x, 6], [x, H - 6]], 2.2, { c: C.creamD });
  g.spot(280, 60, 46, 20, C.rust, { edge: true });
  g.spot(272, 58, 22, 9, C.rustD);
  g.spot(480, 120, 30, 16, C.rust, { edge: true });
  g.spot(64, 130, 40, 10, C.greenD);
  g.rim(rect(1, 1, W - 2, H - 2), 3.4);
});

const planks = (g, W, H, n, seed = 0) => {
  for (let i = 0; i < n; i++) {
    const y = i * H / n;
    g.box(0, y, W, H / n, [C.wood, C.woodL, '#b07f4b', C.wood][(i + seed) % 4], 2.6);
    g.ink([[14, y + H / n * 0.4], [W * g.r(0.4, 0.7), y + H / n * 0.45]], 1.8, { c: C.woodD });
    g.ink([[W * 0.55, y + H / n * 0.7], [W - 16, y + H / n * 0.66]], 1.8, { c: C.woodD });
  }
};
function crate(g, W, H, cross, seed) {
  planks(g, W, H, 5, seed);
  g.fill([[0, H * 0.74], [W, H * 0.62], [W, H], [0, H]], INK, { op: 0.22, amp: 2 });
  const t = 17;
  if (cross) g.shape([[t, H - t - 12], [t + 12, H - t], [W - t, t + 12], [W - t - 12, t]], C.woodL, 3);
  if (cross > 1) g.shape([[t, t + 12], [t + 12, t], [W - t, H - t - 12], [W - t - 12, H - t]], C.woodL, 3);
  g.box(0, 0, W, t, C.wood, 3);
  g.box(0, H - t, W, t, '#a97a48', 3);
  g.box(0, 0, t, H, C.wood, 3);
  g.box(W - t, 0, t, H, '#a97a48', 3);
  g.bolts([[8, 8], [W - 8, 8], [8, H - 8], [W - 8, H - 8], [8, H / 2], [W - 8, H / 2]], 2.6);
}
item('CRATE_X', 12, 12, (g, W, H) => crate(g, W, H, 2, 0), 12);
item('CRATE_Z', 12, 12, (g, W, H) => crate(g, W, H, 1, 1), 12);
item('CRATE_UP', 12, 12, (g, W, H) => {
  crate(g, W, H, 0, 2);
  // верх — туда, и рюмка
  for (const x of [38, 62]) g.shape([[x, 96], [x, 62], [x - 8, 62], [x + 5, 42], [x + 18, 62], [x + 10, 62], [x + 10, 96]], C.redD, 0);
  g.shape([[84, 44], [112, 44], [106, 68], [101, 72], [101, 90], [109, 96], [87, 96], [95, 90], [95, 72], [90, 68]], C.redD, 0);
}, 12);

item('BIN_FRONT', 15.5, 14, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.green, { amp: 0 });
  g.fill([[0, H * 0.6], [W, H * 0.48], [W, H], [0, H]], C.greenD, { amp: 2 });
  for (const x of [28, 62, 96]) {
    g.box(x - 5, 18, 10, H - 36, C.green, 2.4);
    g.ink([[x - 2, 22], [x - 2, H - 40]], 2, { c: C.greenL });
  }
  g.box(-4, -2, W + 8, 14, C.green, 3);
  g.box(-4, H - 14, W + 8, 18, C.greenD, 3);
  g.spot(86, 78, 26, 12, C.rust, { edge: true });
  g.drip(92, 84, 4, 20, C.rust);
  g.spot(24, 34, 14, 9, C.rust);
  g.rim(rect(1.5, 1.5, W - 3, H - 3), 3.6);
});
item('BIN_LID', 15.5, 13, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.greenL, { amp: 0 });
  g.fill([[0, H * 0.66], [W, H * 0.58], [W, H], [0, H]], C.green, { amp: 2 });
  for (const x of [40, 84]) g.ink([[x, 8], [x, H - 8]], 3, { c: C.green });
  g.box(40, H - 24, 44, 10, C.steelD, 2.8);
  g.spot(90, 34, 18, 11, C.rust, { edge: true });
  g.rim(rect(1.5, 1.5, W - 3, H - 3), 3.6);
});
// открытый бак: мешки и рыбий хвост
item('BIN_OPEN', 15.5, 13, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), INK, { amp: 0 });
  for (const [x, y, r, c] of [[34, 36, 30, C.rubberL], [88, 32, 32, C.rubber], [60, 70, 32, '#4b4c55'], [102, 78, 22, C.creamD], [22, 80, 22, C.blue]]) {
    g.oval(x, y, r, r * 0.9, c, 3);
    g.ink([[x - r * 0.4, y - r * 0.3], [x, y - r * 0.55], [x + r * 0.4, y - r * 0.2]], 3, { c: C.steelL });
    g.ink([[x - 4, y + 2], [x + r * 0.5, y + r * 0.5]], 2.2);
  }
  g.rim(rect(2, 2, W - 4, H - 4), 8, { c: C.green });
  g.rim(rect(1.5, 1.5, W - 3, H - 3), 3);
});

item('CAR_SIDE', 54, 8, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.orange, { amp: 0 });
  g.fill([[-6, 34], [W * 0.5, 38], [W + 6, 32], [W + 6, H + 8], [-6, H + 8]], C.orangeD, { amp: 1.4 });
  g.fill([[6, 5], [W - 8, 5], [W - 20, 10], [20, 11]], '#f2a45c');
  g.box(-4, 27, W + 8, 5, C.steelL, 2.2);
  for (const x of [128, 214, 296]) g.ink([[x, 2], [x, H - 8]], 2.6, { taper: 0.9 });
  for (const x of [196, 280]) g.box(x - 6, 14, 16, 6, C.steelL, 2);
  for (const x of [W / 2 - 17.5 * K, W / 2 + 14.5 * K]) {
    g.oval(x, H - 8, 40, 38, C.orangeD, 3);
    g.oval(x, H - 5, 34, 33, INK, 0);
  }
  g.box(-2, 12, 13, 15, '#fff0bd', 2.4, { lit: true });
  g.box(W - 11, 12, 13, 18, C.red, 2.4);
  g.spot(250, 48, 30, 9, C.rust, { edge: true });
  g.spot(400, 14, 18, 7, C.rustD);
  g.rim(rect(1, 1, W - 2, H - 2), 3.2);
});
item('CAR_FACE', 21, 8, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.orange, { amp: 0 });
  g.box(10, 8, W - 20, 27, INK, 3);
  for (let x = 46; x < W - 44; x += 9) g.ink([[x, 11], [x, 32]], 2.6, { c: C.steelL });
  for (const x of [28, W - 28]) {
    g.oval(x, 21, 14, 12, C.steelL, 2.8);
    g.oval(x, 21, 9.5, 8.5, '#fff0bd', 0, { lit: true });
  }
  g.box(-4, 41, W + 8, 13, C.steelL, 3);
  g.box(W / 2 - 26, 41, 52, 13, C.cream, 2.4);
  g.ink([[W / 2 - 18, 48], [W / 2 + 18, 48]], 4, { taper: 1 });
  g.rim(rect(1, 1, W - 2, H - 2), 3);
});
item('CAR_TAIL', 21, 8, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.orangeD, { amp: 0 });
  g.box(30, 4, W - 60, 32, C.orange, 2.8);
  for (const x of [5, W - 27]) g.box(x, 9, 22, 22, C.red, 2.8);
  g.box(W / 2 - 24, 14, 48, 15, C.cream, 2.4);
  g.ink([[W / 2 - 16, 22], [W / 2 + 16, 22]], 4, { taper: 1 });
  g.box(-4, 41, W + 8, 13, C.steelL, 3);
  g.rim(rect(1, 1, W - 2, H - 2), 3);
});
item('CAR_HOOD', 18, 21, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.orange, { amp: 0 });
  g.fill([[6, 10], [W - 10, 8], [W - 20, 24], [14, 28]], '#f2a45c');
  g.ink([[8, H * 0.24], [W - 4, H * 0.3]], 2.6);
  g.ink([[8, H * 0.76], [W - 4, H * 0.7]], 2.6);
  g.fill([[0, H * 0.82], [W, H * 0.78], [W, H], [0, H]], C.orangeD);
  g.spot(52, 96, 22, 13, C.rust, { edge: true });
  g.spot(96, 40, 13, 9, C.rustD);
  g.rim(rect(1.5, 1.5, W - 3, H - 3), 3.4);
});
item('CAR_ROOF', 20, 17, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.orange, { amp: 0 });
  g.fill([[8, 10], [W - 10, 8], [W - 22, 30], [20, 34]], '#f2a45c');
  g.fill([[0, H * 0.78], [W, H * 0.74], [W, H], [0, H]], C.orangeD);
  // багажник с досками
  for (const x of [40, 116]) g.box(x, 12, 8, H - 24, C.steelD, 2.6);
  g.box(12, 44, W - 24, 15, C.woodL, 2.8);
  g.box(20, 64, W - 28, 13, C.wood, 2.8);
  g.ink([[52, 36], [58, 84]], 4, { c: C.cream });
  g.ink([[122, 36], [128, 84]], 4, { c: C.cream });
  g.rim(rect(1.5, 1.5, W - 3, H - 3), 3.4);
});
item('CAR_WINDOWS', 30, 7, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.orange, { amp: 0 });
  for (const [a, b] of [[40, 114], [124, 200]]) {
    g.box(a, 7, b - a, H - 13, C.glass, 3);
    g.fill([[a + 18, H - 8], [a + 38, 9], [a + 52, 9], [a + 32, H - 8]], C.glassL, { amp: 0 });
  }
});
item('CAR_GLASS', 18, 9, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.orange, { amp: 0 });
  g.box(9, 7, W - 18, H - 14, C.glass, 3);
  g.fill([[28, H - 9], [58, 9], [80, 9], [50, H - 9]], C.glassL, { amp: 0 });
  g.fill([[88, H - 9], [116, 9], [122, 9], [94, H - 9]], C.glassL, { amp: 0 });
});
item('HUB', 8, 8, (g, W, H) => {
  const c = W / 2;
  g.oval(c, c, c + 8, c + 8, C.rubber, 0);
  g.oval(c, c, c - 1, c - 1, C.rubber, 3);
  g.oval(c, c, c * 0.62, c * 0.62, C.steelL, 3);
  g.oval(c, c, c * 0.3, c * 0.3, C.steel, 2.6);
  for (let i = 0; i < 5; i++) g.oval(c + Math.cos(i * 1.257) * c * 0.45, c + Math.sin(i * 1.257) * c * 0.45, 2.6, 2.6, INK, 0);
}, 12);
item('TREAD', 12, 4, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.rubber, { amp: 0 });
  for (let x = -4; x < W; x += 12) {
    g.shape([[x, 2], [x + 8, 2], [x + 11, H / 2], [x + 3, H / 2]], C.rubberL, 0);
    g.shape([[x + 3, H / 2 + 2], [x + 11, H / 2 + 2], [x + 8, H - 2], [x, H - 2]], C.rubberL, 0);
  }
}, 12);
// бок вкопанной шины, крашенной через одну
for (const [name, c, d] of [['TYRE', C.rubber, INK], ['TYRE_PAINT', C.cream, C.creamD]]) item(name, 12, 3, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), c, { amp: 0 });
  for (let x = -2; x < W; x += 16) g.ink([[x, 3], [x + 7, H - 3]], 3, { c: d, taper: 0.8 });
  g.fill([[0, H * 0.75], [W, H * 0.7], [W, H + 6], [0, H + 6]], d, { op: 0.6 });
}, 12);

item('CARPET', 40, 25.5, (g, W, H) => {
  // выбивалка: столбы и труба, на ней ковёр
  for (const x of [5, W - 19]) {
    g.box(x, 8, 14, H - 8, C.steel, 3.2);
    g.fill(rect(x + 9, 12, 4, H - 14), C.steelD, { amp: 0 });
  }
  g.box(0, 5, W, 12, C.steelL, 3.2);
  const [x, y, w, h] = [34, 4, W - 68, H - 36];
  g.shape([[x, y], [x + w, y], [x + w - 2, y + h * 0.5], [x + w, y + h], [x, y + h], [x + 3, y + h * 0.5]], C.redD, 3.6);
  g.box(x + 14, y + 14, w - 28, h - 26, C.cream, 2.6);
  g.box(x + 22, y + 22, w - 44, h - 42, C.red, 2.6);
  const [cx, cy] = [x + w / 2, y + h / 2 - 1];
  g.shape([[cx - 88, cy], [cx, cy - 56], [cx + 88, cy], [cx, cy + 56]], C.blueD, 3);
  g.shape([[cx - 62, cy], [cx, cy - 40], [cx + 62, cy], [cx, cy + 40]], C.cream, 2.6);
  g.shape([[cx - 38, cy], [cx, cy - 25], [cx + 38, cy], [cx, cy + 25]], C.red, 2.6);
  g.oval(cx, cy, 10, 10, C.lit, 2.6);
  for (const sx of [-1, 1]) for (const sy of [-1, 1]) {
    const [a, b] = [cx + sx * 88, cy + sy * 44];
    g.shape([[a - 14, b], [a, b - 11], [a + 14, b], [a, b + 11]], C.cream, 2.4);
    g.oval(a, b, 4, 4, C.blueD, 0);
  }
  for (let i = 0; i < 22; i++) {
    const a = x + 6 + i * (w - 12) / 21;
    g.oval(a, y + 7, 2.6, 2.6, C.lit, 0);
    g.ink([[a, y + h], [a + g.r(-2, 2), y + h + 14]], 4.4);
    g.ink([[a, y + h], [a + g.r(-1, 1), y + h + 12]], 2.4, { c: C.cream, taper: 0.9 });
  }
  g.fill([[x + w * 0.86, y + 4], [x + w - 4, y + 4], [x + w - 4, y + h - 4], [x + w * 0.8, y + h - 4]], INK, { op: 0.22, amp: 2 });
});

item('CABINET', 24, 20, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.steel, { amp: 0 });
  g.fill([[0, H * 0.78], [W * 0.5, H * 0.84], [W, H * 0.72], [W, H], [0, H]], C.steelD, { amp: 2 });
  for (const x of [10, W / 2 + 2]) {
    g.box(x, 14, W / 2 - 12, H - 30, C.steel, 3);
    for (const y of [26, 34, 42]) g.ink([[x + 14, y], [x + 60, y]], 4, { taper: 1 });
    g.fill(rect(x + 3, 18, 6, H * 0.5), C.steelL);
  }
  g.box(W / 2 - 14, 78, 8, 22, C.dark, 2.4);
  const [cx, cy] = [W / 2 + 46, 84];
  g.shape([[cx, cy - 26], [cx + 29, cy + 22], [cx - 29, cy + 22]], C.lit, 4);
  g.shape([[cx + 4, cy - 14], [cx - 9, cy + 5], [cx, cy + 5], [cx - 4, cy + 17], [cx + 10, cy - 2], [cx + 1, cy - 2]], INK, 0);
  g.shape([[22, 64], [66, 60], [68, 112], [25, 115]], C.cream, 2.6);
  for (const y of [76, 86, 96]) g.ink([[31, y], [59, y - 2]], 2.4, { taper: 0.9 });
  g.spot(60, 140, 30, 10, C.rust, { edge: true });
  g.rim(rect(1.5, 1.5, W - 3, H - 3), 3.6);
});
item('CABINET_SIDE', 11, 20, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.steel, { amp: 0 });
  g.fill([[0, H * 0.7], [W, H * 0.6], [W, H], [0, H]], C.steelD, { amp: 2 });
  for (const y of [30, 40, 50, 60]) g.ink([[18, y], [W - 18, y]], 4, { taper: 1 });
  g.spot(40, 118, 20, 14, C.rust, { edge: true });
  g.rim(rect(1.5, 1.5, W - 3, H - 3), 3.6);
});
item('CABINET_TOP', 24, 11, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.steelL, { amp: 0 });
  g.fill([[0, H * 0.6], [W, H * 0.5], [W, H], [0, H]], C.steel, { amp: 2 });
  g.spot(130, 34, 26, 14, C.rust, { edge: true });
  g.rim(rect(1.5, 1.5, W - 3, H - 3), 3.6);
});

// ---------------------------------------------------------------- вокруг

item('FENCE', 48, 21, (g, W, H) => {
  // бетонный забор с ромбами
  g.fill(rect(-8, -8, W + 16, H + 16), C.stone, { amp: 0 });
  const [sx, sy] = [W / 6, (H - 34) / 3];
  for (let j = 0; j < 3; j++) for (let i = 0; i < 6; i++) {
    const [x, y] = [i * sx + sx / 2, 17 + j * sy + sy / 2];
    const [a, b] = [sx / 2 - 3, sy / 2 - 2];
    g.shape([[x, y - b], [x + a, y], [x, y + b], [x - a, y]], C.stoneD, 2.6);
    g.fill([[x, y - b * 0.55], [x + a * 0.6, y], [x, y + b * 0.62], [x - a * 0.6, y]], C.stoneL);
    g.fill([[x + a * 0.6, y], [x, y + b * 0.62], [x - a * 0.6, y], [x, y + b * 0.25]], C.stone);
  }
  g.box(-6, -4, W + 12, 18, C.stoneL, 3);
  g.box(-6, H - 17, W + 12, 24, C.stoneD, 3);
  g.box(-9, -4, 18, H + 8, C.stone, 3);
  g.spot(280, 110, 38, 18, C.bare, { edge: true });
  g.crack(120, 14, 90, 1.3);
  for (const x of [40, 90, 300, 350]) grassTuft(g, x, H + 3, 26);
});

function leaves(g, W, H, n, top) {
  // листва пятнами: тёмная подложка, средний тон, свет
  const edge = [[0, H]];
  for (let x = 0; x <= W; x += 22) edge.push([x, top(x / W) + g.r(-6, 10)]);
  edge.push([W, H]);
  g.shape(edge, C.greenD, 4);
  for (const [c, k, dy] of [[C.green, 1, 8], [C.greenL, 0.45, 2]]) for (let i = 0; i < n * k; i++) {
    const x = g.r(12, W - 12);
    const t = top(x / W);
    const y = t + dy + (H - t) * g.r(0.02, c === C.green ? 0.8 : 0.42);
    const [a, r] = [g.r(-0.9, 0.9), g.r(8, 14)];
    const q = (u, v) => [x + Math.cos(a) * u - Math.sin(a) * v, y + Math.sin(a) * u + Math.cos(a) * v];
    g.fill([q(-r, 0), q(-r * 0.2, -r * 0.5), q(r, 0), q(-r * 0.2, r * 0.5)], c, { amp: 0 });
    if (i % 3 === 0) g.ink([q(-r, 0), q(r * 0.7, 0)], 1.7);
  }
}
item('HEDGE', 52, 21, (g, W, H) => {
  leaves(g, W, H - 8, 150, t => 14 + 12 * Math.abs(Math.sin(t * 13)) + 10 * Math.sin(t * 5));
  // низкая оградка
  for (let x = 4; x < W; x += 52) g.box(x, H - 62, 8, 62, C.steelL, 2.8);
  for (const y of [H - 54, H - 20]) g.box(0, y, W, 7, C.steelL, 2.6);
  for (let x = 12; x < W - 40; x += 52) {
    g.ink([[x, H - 46], [x + 44, H - 21]], 4.4, { taper: 1 });
    g.ink([[x + 44, H - 46], [x, H - 21]], 4.4, { taper: 1 });
  }
});
item('CROWN', 16, 16, (g, W, H) => {
  // листва для крон: серая, цвет даёт дерево; к краям пусто — плитка отражается
  g.fill(rect(-8, -8, W + 16, H + 16), '#8f8f8f', { amp: 0 });
  for (let i = 0; i < 46; i++) {
    const [x, y, a, r] = [g.r(12, W - 12), g.r(12, H - 12), g.r(-1.2, 1.2), g.r(8, 13)];
    const q = (u, v) => [x + Math.cos(a) * u - Math.sin(a) * v, y + Math.sin(a) * u + Math.cos(a) * v];
    g.fill([q(-r, 0), q(-r * 0.2, -r * 0.45), q(r, 0), q(-r * 0.2, r * 0.45)], ['#a6a6a6', '#b9b9b9', '#787878'][i % 3], { amp: 0 });
  }
});
item('BENCH', 40, 23, (g, W, H) => {
  for (const x of [34, W - 58]) {
    g.shape([[x, H], [x + 4, 60], [x + 20, 60], [x + 24, H]], C.steelD, 3.4);
    g.box(x + 4, 12, 14, 80, C.steelD, 3);
  }
  for (const [y, c] of [[8, C.green], [32, C.greenL], [56, C.green]]) {
    g.box(4, y, W - 8, 18, c, 3);
    g.ink([[20, y + 7], [W * 0.6, y + 8]], 1.8, { c: C.greenD });
    g.bolts([[42, y + 9], [W - 48, y + 9]], 2.6);
  }
  g.shape([[10, 92], [W - 10, 92], [W, 112], [0, 112]], C.greenL, 3.2);
  g.box(0, 112, W, 15, C.greenD, 3.2);
  g.spot(90, 101, 18, 5, C.woodL);
  g.spot(230, 40, 16, 6, C.woodL);
});
item('LAMP', 24, 58, (g, W, H) => {
  // дуга к двору
  const arc = Array.from({ length: 13 }, (_, i) => i / 12 * Math.PI).map(a => [86 - Math.cos(a) * 46, 54 - Math.sin(a) * 40]);
  g.shape([[34, 54], [48, 54], [54, H - 46], [30, H - 46]], C.steel, 3.6);
  g.ink(arc, 15, { taper: 1 });
  g.ink(arc, 8, { taper: 1, c: C.steelL });
  g.fill([[36, 58], [40, 58], [41, H - 60], [35, H - 60]], C.steelL);
  g.box(24, H - 48, 36, 48, C.steelD, 3.6);
  g.box(18, H - 14, 48, 14, C.stoneD, 3.4);
  g.box(32, 190, 20, 10, C.steelD, 2.8);
  g.shape([[98, 64], [118, 46], [146, 46], [166, 64]], C.steelD, 3.6);
  g.shape([[106, 65], [158, 65], [150, 92], [138, 104], [126, 104], [114, 92]], '#ffe7a6', 3.4, { lit: true });
  g.oval(132, 80, 11, 12, '#fffbe6', 0, { lit: true });
  g.shape([[28, 250], [56, 246], [58, 290], [31, 293]], C.cream, 2.6);
  g.ink([[35, 260], [51, 258]], 2.4);
  g.ink([[35, 270], [51, 268]], 2.4);
});

function booth(g, W, H) {
  g.fill(rect(-8, -8, W + 16, H + 16), C.stoneL, { amp: 0 });
  for (let j = 0; j < 9; j++) for (let i = 0; i < 9; i++) if (g.r() < 0.35) g.ink([[i * 54 + (j % 2) * 27, j * 30 + 12], [i * 54 + 40 + (j % 2) * 27, j * 30 + 12]], 2, { c: C.stone, taper: 0.9 });
  g.fill([[0, H * 0.8], [W * 0.5, H * 0.86], [W, H * 0.74], [W, H], [0, H]], C.stoneD, { amp: 2 });
}
item('BOOTH', 60, 34, (g, W, H) => {
  booth(g, W, H);
  for (const x of [70, 176]) {
    g.box(x, 64, 96, H - 60, C.greenD, 3.6);
    g.box(x + 8, 74, 80, H - 90, C.green, 2.8);
    for (let y = 190; y < 250; y += 12) g.ink([[x + 18, y], [x + 76, y]], 4.4, { taper: 1 });
    const [cx, cy] = [x + 48, 124];
    g.shape([[cx, cy - 26], [cx + 28, cy + 20], [cx - 28, cy + 20]], C.lit, 4);
    g.shape([[cx + 4, cy - 14], [cx - 9, cy + 4], [cx, cy + 4], [cx - 4, cy + 16], [cx + 10, cy - 3], [cx + 1, cy - 3]], INK, 0);
  }
  g.crack(440, 6, 120, 1.6);
  g.rim(rect(1.5, 1.5, W - 3, H - 3), 3.6);
});
say('BOOTH', 'BOOTH_SAYINGS', [[['КИНО', 292, 116, 50, C.red]], [['КИНА', 290, 92, 40, C.red], ['НЕ', 338, 142, 34, C.red], ['БУДЕТ', 290, 190, 38, C.red]]]);
item('BOILER', 62, 32, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), '#b0573c', { amp: 0 });
  for (let j = 0; j < 16; j++) for (let i = 0; i < 14; i++) {
    if (g.r() < 0.42) g.fill(rect(i * 38 + (j % 2) * 19, j * 16 + 2, 34, 12), g.r() < 0.5 ? '#c66f4c' : '#94442f', { amp: 0.6 });
    if (g.r() < 0.3) g.ink([[i * 38 + (j % 2) * 19, j * 16 + 15], [i * 38 + 34 + (j % 2) * 19, j * 16 + 15]], 1.8);
  }
  g.fill([[0, H * 0.82], [W, H * 0.76], [W, H], [0, H]], INK, { op: 0.24, amp: 2 });
  for (const x of [50, 330]) {
    g.box(x, 60, 104, 56, C.lit, 3.6, { lit: true });
    g.fill([[x + 3, 94], [x + 101, 84], [x + 101, 113], [x + 3, 113]], C.litD, { lit: true });
    for (let k = 1; k < 5; k++) g.ink([[x + k * 21, 58], [x + k * 21, 118]], 5, { taper: 1 });
    g.box(x - 6, 116, 116, 10, C.stoneL, 2.8);
  }
  g.box(196, 84, 88, H - 78, C.steelD, 3.6);
  g.box(206, 96, 68, H - 110, C.steel, 2.6);
  g.oval(264, 178, 5, 6, INK, 0);
  g.box(8, 180, 240, 18, C.steelL, 3.2);
  g.box(230, 180, 18, 84, C.steelL, 3.2);
  for (const x of [60, 150]) g.box(x, 176, 14, 26, C.rust, 2.6);
  g.rim(rect(1.5, 1.5, W - 3, H - 3), 3.6);
});
item('CHIMNEY', 10, 30, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), '#b0573c', { amp: 0 });
  for (let j = 0; j < 15; j++) g.fill(rect((j % 2) * 20 + 4, j * 16 + 2, 30, 12), j % 3 ? '#c66f4c' : '#94442f', { amp: 0.6 });
  for (const y of [26, 60]) g.fill(rect(-4, y, W + 8, 20), C.cream, { amp: 1 });
  g.fill(rect(W * 0.7, -4, W * 0.4, H + 8), INK, { op: 0.25 });
  g.rim(rect(1.5, 1.5, W - 3, H - 3), 3.6);
});

// площадка
const PLAY = 5.4;
item('SLIDE', 60, 42, (g, W, H) => {
  for (const x of [40, 84]) g.box(x, 44, 9, H - 44, C.blue, 3);
  for (let y = 70; y < H - 10; y += 26) g.box(44, y, 44, 7, C.lit, 2.6);
  g.shape([[92, 54], [112, 50], [262, H - 26], [312, H - 18], [312, H - 6], [250, H - 10]], C.steelL, 3.6);
  g.shape([[92, 40], [114, 36], [268, H - 42], [312, H - 32], [312, H - 18], [256, H - 28]], C.red, 3.4);
  g.shape([[24, 32], [66, 4], [112, 32]], C.red, 3.6);
  g.shape([[66, 4], [112, 32], [66, 32]], C.redD, 2.4);
  g.box(34, 32, 68, 12, C.lit, 3);
}, PLAY);
item('SWING', 60, 40, (g, W, H) => {
  for (const [a, b] of [[60, 14], [60, 104], [W - 60, W - 104], [W - 60, W - 14]]) g.shape([[a - 5, 10], [a + 5, 10], [b + 5, H], [b - 5, H]], C.blue, 3.2);
  g.box(40, 4, W - 80, 13, C.red, 3.4);
  for (const x of [118, 186]) {
    g.ink([[x, 16], [x - 3, 156]], 3.4, { taper: 1 });
    g.ink([[x + 32, 16], [x + 29, 156]], 3.4, { taper: 1 });
    g.box(x - 9, 154, 46, 11, C.wood, 3);
  }
}, PLAY);
item('ROCKET', 34, 42, (g, W, H) => {
  // ракета-лазалка
  const [cx, r] = [W / 2, 46];
  for (const s of [-1, 1]) g.shape([[cx + s * 36, H - 74], [cx + s * 84, H - 4], [cx + s * 34, H - 26]], C.red, 3.4);
  for (const k of [-1, -0.36, 0.36, 1]) {
    const line = Array.from({ length: 9 }, (_, i) => i / 8).map(t => [cx + k * r * Math.sin(Math.min(1, t * 1.7) * 1.57), 18 + t * (H - 34)]);
    g.ink(line, 10, { taper: 1 });
    g.ink(line, 5, { taper: 1, c: Math.abs(k) > 0.5 ? C.blue : C.blueL });
  }
  for (const [y, k] of [[74, 0.86], [112, 1], [150, 1], [188, 1]]) {
    g.ink([[cx - r * k, y], [cx, y + 7], [cx + r * k, y]], 10, { taper: 1 });
    g.ink([[cx - r * k, y], [cx, y + 7], [cx + r * k, y]], 5, { taper: 1, c: C.lit });
  }
  g.shape([[cx - 15, 32], [cx, 2], [cx + 15, 32]], C.red, 3.4);
}, PLAY);
item('MUSHROOM', 44, 30, (g, W, H) => {
  // песочница с грибком
  g.shape([[6, H - 26], [W - 6, H - 26], [W - 18, H - 44], [20, H - 44]], '#e3c27c', 3);
  g.spot(150, H - 40, 34, 14, '#c9a35c');
  g.box(110, 50, 14, H - 86, C.cream, 3.2);
  g.shape([[40, 56], [54, 26], [90, 6], [144, 6], [180, 26], [194, 56]], C.red, 3.6);
  g.fill([[150, 12], [178, 28], [190, 54], [158, 54]], C.redD);
  for (const [x, y, r] of [[78, 34, 9], [116, 22, 8], [112, 44, 7], [152, 36, 9]]) g.oval(x, y, r, r * 0.85, C.cream, 2.4);
  g.box(0, H - 26, W, 24, C.wood, 3.4);
  for (const x of [50, 118, 180]) g.ink([[x, H - 24], [x, H - 4]], 2.6);
}, PLAY);

// ---------------------------------------------------------------- земля

item('GRASS', 60, 60, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), '#6b8f50', { amp: 0 });
  for (let i = 0; i < 16; i++) g.spot(g.r(20, W - 20), g.r(20, H - 20), g.r(24, 50), g.r(16, 34), i % 2 ? '#5b7d47' : '#7fa35b');
  for (let i = 0; i < 90; i++) {
    const [x, y] = [g.r(8, W - 8), g.r(14, H - 6)];
    for (const a of [-0.5, 0, 0.5]) g.ink([[x, y], [x + a * 9, y - g.r(7, 13)]], 2.6, { c: i % 3 ? '#45633a' : '#9dbd6a', taper: 0.2 });
  }
  for (let i = 0; i < 7; i++) {
    const [x, y] = [g.r(20, W - 20), g.r(20, H - 20)];
    g.oval(x, y, 5, 5, i % 3 ? C.cream : C.lit, 1.8);
  }
}, 5);
item('SLABS', 48, 32, (g, W, H) => {
  const s = W / 6;
  for (let j = 0; j < 4; j++) for (let i = 0; i < 6; i++) {
    g.box(i * s, j * s, s, s, [C.stone, '#b0ab9b', C.stoneL, C.stone][Math.floor(g.r(0, 4))], 3);
    if (g.r() < 0.3) g.spot(i * s + s * 0.6, j * s + s * 0.6, 13, 9, C.stoneD);
    if (g.r() < 0.16) g.crack(i * s + 8, j * s + 6, 46, 0.9);
  }
  for (let i = 0; i < 6; i++) grassTuft(g, s * Math.floor(g.r(1, 6)), s * Math.floor(g.r(1, 4)) + 6, 15);
});
item('KERB', 15, 1.3, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.stoneL, { amp: 0 });
  g.ink([[0, -4], [0, H + 4]], 4, { taper: 1 });
});

// наклейки на асфальт: мел, люк, заплата, трещина
const chalk = (g, pts, w = 4, c = '#dfe6dc') => {
  // мел рвётся: штрих кусками
  const line = g.walk(pts, false, 1);
  for (let i = 0; i + 1 < line.length; i++) if (g.r() < 0.93) g.ink([line[i], line[i + 1]], w * 1.7 * g.r(0.8, 1.15), { c, taper: 0.8, amp: 0.4 });
};
item('HOPSCOTCH', 18, 48, (g, W, H) => {
  const s = 44;
  const cell = (x, y, n) => {
    chalk(g, [[x, y], [x + s, y], [x + s, y + s], [x, y + s], [x, y]], 4.4);
    g.text(String(n), x + 14, y + 11, 24, 5.6, '#f0c95c', { taper: 0.7 });
  };
  const mid = W / 2;
  let y = H - s - 6;
  cell(mid - s / 2, y, 1);
  cell(mid - s / 2, y -= s, 2);
  y -= s;
  cell(mid - s, y, 3);
  cell(mid, y, 4);
  cell(mid - s / 2, y -= s, 5);
  y -= s;
  cell(mid - s, y, 6);
  cell(mid, y, 7);
  const arc = Array.from({ length: 13 }, (_, i) => i / 12 * Math.PI).map(a => [mid + Math.cos(a) * s, y - Math.sin(a) * 50]);
  chalk(g, arc, 4.4, '#e79a86');
});
item('CHALK', 34, 26, (g, W, H) => {
  // дом, солнце и чушпан
  chalk(g, [[20, 176], [20, 100], [92, 100], [92, 176], [20, 176]], 4.6);
  chalk(g, [[12, 102], [56, 54], [100, 102]], 4.6, '#e79a86');
  chalk(g, [[44, 176], [44, 138], [66, 138], [66, 176]], 4);
  chalk(g, Array.from({ length: 15 }, (_, i) => i / 14 * 6.283).map(a => [214 + Math.cos(a) * 26, 46 + Math.sin(a) * 26]), 4.6, '#f0c95c');
  for (let i = 0; i < 9; i++) chalk(g, [[214 + Math.cos(i * 0.7) * 35, 46 + Math.sin(i * 0.7) * 35], [214 + Math.cos(i * 0.7) * 50, 46 + Math.sin(i * 0.7) * 50]], 4, '#f0c95c');
  chalk(g, Array.from({ length: 13 }, (_, i) => i / 12 * 6.283).map(a => [160 + Math.cos(a) * 19, 122 + Math.sin(a) * 18]), 4.4, '#9cc6d6');
  chalk(g, [[146, 110], [142, 90], [156, 104]], 4, '#9cc6d6');
  chalk(g, [[174, 110], [178, 90], [164, 104]], 4, '#9cc6d6');
  chalk(g, [[160, 141], [160, 178], [146, 200]], 4.4, '#9cc6d6');
  chalk(g, [[160, 178], [174, 200]], 4.4, '#9cc6d6');
  chalk(g, [[138, 160], [160, 152], [184, 158]], 4.4, '#9cc6d6');
});
item('HATCH', 10, 10, (g, W, H) => {
  const c = W / 2;
  g.oval(c, c, c - 4, c - 4, C.steelD, 5);
  g.oval(c, c, c - 14, c - 14, C.steel, 3.4);
  for (let i = -2; i <= 2; i++) for (let k = -2; k <= 2; k++) if (i * i + k * k < 7) g.box(c + i * 11 - 4, c + k * 11 - 4, 8, 8, C.steelD, 1.8);
});
item('PATCH', 40, 28, (g, W, H) => {
  g.shape([[10, 16], [W * 0.6, 6], [W - 8, 24], [W - 14, H - 12], [W * 0.4, H - 6], [6, H - 24]], '#4b5658', 5);
  for (let i = 0; i < 10; i++) g.spot(g.r(40, W - 40), g.r(40, H - 40), g.r(8, 22), g.r(6, 12), i % 2 ? '#3d4749' : '#5a6769');
});

// ---------------------------------------------------------------- «Лужа», «Футбол», «Табуретки»

const rhomb = (g, x, y, a, b, c, w = 2.4) => g.shape([[x - a, y], [x, y - b], [x + a, y], [x, y + b]], c, w);
// бабушкин ковёр плашмя
item('RUG', 62, 40, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.redD, { amp: 0 });
  g.box(20, 14, W - 40, H - 28, C.cream, 3);
  g.box(30, 24, W - 60, H - 48, C.blueD, 3);
  // кайма ромбами
  for (let x = 56; x < W - 40; x += 32) for (const y of [36, H - 36]) rhomb(g, x, y, 12, 8, C.lit, 2);
  for (let y = 60; y < H - 44; y += 30) for (const x of [42, W - 42]) rhomb(g, x, y, 8, 11, C.lit, 2);
  g.box(54, 48, W - 108, H - 96, C.red, 3);
  const [cx, cy] = [W / 2, H / 2];
  for (const [a, b, c] of [[178, 104, C.redD], [150, 86, C.cream], [120, 68, C.blueD], [84, 48, C.cream], [56, 32, C.red]]) rhomb(g, cx, cy, a, b, c, 3);
  for (let i = 0; i < 8; i++) {
    const a = i / 8 * 2 * Math.PI;
    g.oval(cx + Math.cos(a) * 24, cy + Math.sin(a) * 15, 7, 5, C.lit, 2);
  }
  g.oval(cx, cy, 9, 7, C.cream, 2.2);
  for (const sx of [-1, 1]) for (const sy of [-1, 1]) {
    const [x, y] = [cx + sx * 158, cy + sy * 76];
    rhomb(g, x, y, 30, 20, C.lit);
    rhomb(g, x, y, 17, 11, C.blueD, 2);
    for (const k of [-1, 1]) g.ink([[x + k * 34, y - 14], [x + k * 44, y], [x + k * 34, y + 14]], 3, { c: C.cream });
  }
  // вытерт посередине, пятно от чая, бахрома
  g.spot(cx - 60, cy + 40, 70, 24, C.cream, { op: 0.14 });
  g.spot(cx + 120, cy - 10, 26, 18, '#5a2a18', { op: 0.35 });
  for (let i = 0; i < 26; i++) for (const x of [0, W - 17]) g.box(x, 6 + i * (H - 12) / 26, 17, 6, i % 2 ? C.cream : C.creamD, 1.8);
  g.rim(rect(1, 1, W - 2, H - 2), 3.6);
});
// двухкассетник
item('BOOMBOX', 28, 15, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), '#3a4146', { amp: 0 });
  g.fill([[0, H * 0.7], [W * 0.5, H * 0.78], [W, H * 0.66], [W, H], [0, H]], '#2a2f33', { amp: 2 });
  for (const x of [60, W - 60]) {
    g.oval(x, 112, 50, 50, C.steelL, 3.6);
    g.oval(x, 112, 43, 43, '#23272a', 3);
    g.oval(x, 112, 27, 27, C.steelD, 2.6);
    g.oval(x, 112, 11, 11, C.lit, 2.6);
    for (let i = 0; i < 10; i++) g.ink([[x + Math.cos(i * 0.628) * 30, 112 + Math.sin(i * 0.628) * 30], [x + Math.cos(i * 0.628) * 40, 112 + Math.sin(i * 0.628) * 40]], 2.4, { c: C.steelD });
  }
  // шкала горит
  g.box(16, 12, W - 32, 34, C.steelL, 3);
  g.box(24, 18, W - 116, 22, C.lit, 2.6, { lit: true });
  for (let i = 0; i < 12; i++) g.ink([[34 + i * 17, 22], [34 + i * 17, i % 3 ? 29 : 34]], 2, { c: C.redD, lit: true });
  g.ink([[128, 18], [128, 40]], 4, { c: C.red, lit: true, taper: 1 });
  for (const x of [W - 74, W - 46]) g.oval(x, 29, 11, 11, C.steelD, 2.6);
  for (const y of [58, 112]) {
    g.box(W / 2 - 49, y, 98, 46, C.cream, 3);
    g.box(W / 2 - 38, y + 9, 76, 24, C.glass, 2.4);
    for (const k of [-1, 1]) {
      g.oval(W / 2 + k * 20, y + 21, 9, 9, C.cream, 2.2);
      g.oval(W / 2 + k * 20, y + 21, 3, 3, INK, 0);
    }
  }
  for (let i = 0; i < 6; i++) g.box(W / 2 - 48 + i * 16, 160, 14, 9, i ? C.steelL : C.red, 2);
  g.rim(rect(1.5, 1.5, W - 3, H - 3), 4);
}, 12);
item('BOOMBOX_SIDE', 7, 15, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), '#30363a', { amp: 0 });
  for (let y = 24; y < H - 16; y += 14) g.ink([[14, y], [W - 14, y]], 3);
  g.rim(rect(1.5, 1.5, W - 3, H - 3), 4);
}, 12);
// борт дворовой коробки: доски в три слоя краски
for (const [name, c, d, l] of [['BOARD_BLUE', C.blue, C.blueD, C.blueL], ['BOARD_RED', C.red, C.redD, '#dd6b4e']]) item(name, 48, 11, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), C.cream, { amp: 0 });
  for (let j = 0; j < 3; j++) {
    const y = 12 + j * 22;
    g.box(-6, y, W + 12, 22, [C.cream, '#dccfb0', C.creamD][j], 2.6);
    for (let i = 0; i < 4; i++) {
      const x = g.r(10, W - 60);
      g.ink([[x, y + g.r(7, 15)], [x + g.r(30, 70), y + g.r(7, 15)]], 1.7, { c: C.stoneD });
    }
  }
  g.box(-6, -4, W + 12, 17, c, 3);
  g.fill([[-6, 0], [W + 6, 0], [W + 6, 4], [-6, 3]], l, { amp: 0.6 });
  g.fill([[-6, H - 11], [W + 6, H - 14], [W + 6, H + 8], [-6, H + 8]], d, { amp: 1.4 });
  for (const x of [48, W / 2, W - 48]) g.bolts([[x, 22], [x, 44], [x, 66]], 2.6);
  // следы мяча и сучки
  for (let i = 0; i < 3; i++) g.oval(g.r(40, W - 40), g.r(28, 60), 13, 13, null, 2.4, { ink: '#a99c80' });
  g.spot(g.r(60, W - 60), g.r(28, 60), 15, 8, C.woodD, { edge: true });
  g.ink([[1, -4], [1, H + 4]], 4, { taper: 1 });
});
// стриженый и вытоптанный газон: полосы — яркостью плитки
item('TURF', 60, 60, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), '#6d9450', { amp: 0 });
  for (let i = 0; i < 20; i++) g.spot(g.r(10, W - 10), g.r(10, H - 10), g.r(26, 60), g.r(16, 34), i % 2 ? '#648a4a' : '#779d58');
  for (let i = 0; i < 5; i++) g.spot(g.r(30, W - 30), g.r(30, H - 30), g.r(10, 22), g.r(6, 12), '#8d8a58', { op: 0.8 });
  for (let i = 0; i < 210; i++) {
    const [x, y] = [g.r(6, W - 6), g.r(10, H - 4)];
    g.ink([[x, y], [x + g.r(-3, 3), y - g.r(5, 9)]], 2, { c: i % 3 ? '#4f7340' : '#96b868', taper: 0.2 });
  }
}, 5);
// гараж нараспашку: лампочка, полки, постеры
item('INSIDE', 46, 27, (g, W, H) => {
  g.fill(rect(-8, -8, W + 16, H + 16), '#6b4a30', { amp: 0 });
  g.fill([[W * 0.2, -8], [W * 0.8, -8], [W * 0.92, H * 0.75], [W * 0.08, H * 0.75]], '#9a6a3c', { amp: 1.5 });
  g.fill([[W * 0.33, -8], [W * 0.67, -8], [W * 0.76, H * 0.6], [W * 0.24, H * 0.6]], '#c48a48', { amp: 1.5 });
  for (let y = 26; y < H * 0.75; y += 27) g.ink([[0, y], [W, y + 2]], 2, { c: '#4d3421', taper: 0.8 });
  // полка с банками и колонками
  g.box(20, 92, 104, 9, C.wood, 2.8);
  for (const [x, w, h, c] of [[28, 17, 24, C.greenL], [50, 14, 19, C.redD], [70, 20, 28, C.cream], [98, 16, 22, C.blueL]]) {
    g.box(x, 92 - h, w, h, c, 2.6);
    g.box(x - 1, 90 - h, w + 2, 6, C.steelD, 2);
  }
  // постеры: звезда и чушпан
  g.shape([[30, 118], [96, 113], [99, 182], [34, 186]], C.blueD, 3);
  g.shape(Array.from({ length: 10 }, (_, i) => [66 + Math.sin(i * 0.6283) * (i % 2 ? 11 : 25), 150 - Math.cos(i * 0.6283) * (i % 2 ? 11 : 25)]), C.lit, 2.6);
  g.shape([[W - 104, 40], [W - 30, 45], [W - 34, 128], [W - 106, 124]], C.cream, 3);
  g.oval(W - 68, 88, 23, 21, C.orange, 3);
  for (const k of [-1, 1]) {
    g.shape([[W - 68 + k * 9, 70], [W - 68 + k * 24, 54], [W - 68 + k * 22, 80]], C.orangeD, 2.6);
    g.oval(W - 68 + k * 8, 85, 4, 5, INK, 0);
  }
  g.ink([[W - 78, 98], [W - 68, 102], [W - 58, 97]], 3);
  // шина на гвозде, верстак
  g.oval(W - 66, 160, 28, 27, C.rubber, 3.4);
  g.oval(W - 66, 160, 13, 12, '#8a5c34', 3);
  // лампочка светит сама
  g.ink([[W / 2, -6], [W / 2, 22]], 3);
  g.oval(W / 2, 36, 40, 36, C.lit, 0, { op: 0.35 });
  g.oval(W / 2, 34, 13, 15, C.litL, 3, { lit: true });
  g.box(W / 2 - 6, 16, 12, 9, C.steelD, 2.4);
  g.fill([[0, H * 0.93], [W, H * 0.9], [W, H + 8], [0, H + 8]], INK, { op: 0.4 });
  g.rim(rect(1, 1, W - 2, H - 2), 4);
});

// ---------------------------------------------------------------- сборка

/** Высота листа. Больше ему не вырасти: это память видеокарты и время загрузки. */
const TALL = 2688;
/** Крупные вперёд, каждую — в самую тесную из дырок, куда она влезает. */
function pack() {
  let free = [[0, 0, WIDE, TALL]];
  const inside = (r, q) => q[0] <= r[0] && q[1] <= r[1] && q[2] >= r[2] && q[3] >= r[3];
  // фонарь — первым, в угол: точка (0, 0) листа прозрачная, её берут контуры тушью (`Shape::hull`)
  const big = i => i.name === 'LAMP' ? Infinity : Math.max(i.w, i.h);
  for (const it of [...items].sort((a, b) => big(b) - big(a))) {
    const [w, h] = [it.w + PAD * 2, it.h + PAD * 2];
    const area = r => (r[2] - r[0]) * (r[3] - r[1]);
    const [spot] = free.filter(r => r[2] - r[0] >= w && r[3] - r[1] >= h).sort((a, b) => area(a) - area(b));
    if (!spot) throw new Error(`${it.name} не влезает в лист ${WIDE}×${TALL}`);
    const [x, y] = spot;
    [it.x, it.y] = [x + PAD, y + PAD];
    const left = free.flatMap(r => {
      const [a, b, c, d] = r;
      if (a >= x + w || c <= x || b >= y + h || d <= y) return [r];
      return [[a, b, x, d], [x + w, b, c, d], [a, b, c, y], [a, y + h, c, d]].filter(q => q[2] > q[0] && q[3] > q[1]);
    });
    free = left.filter((r, i) => !left.some((q, k) => k !== i && inside(r, q) && (k < i || !inside(q, r))));
  }
}

async function bake(svg, glow, w, h, grain, file) {
  const raster = s => sharp(Buffer.from(s), { limitInputPixels: false, unlimited: true }).ensureAlpha().raw().toBuffer();
  const [px, lit] = await Promise.all([raster(svg), glow ? raster(glow) : null]);
  let seed = 9;
  for (let i = 0; i < w * h; i++) {
    seed = Math.imul(seed ^ seed >>> 15, 0x2c1b3c6d) + 0x9e3779b9 | 0;
    const k = 1 + ((seed >>> 16 & 255) / 255 - 0.5) * grain;
    for (let c = 0; c < 3; c++) px[i * 4 + c] = Math.min(255, px[i * 4 + c] * k);
    if (lit && lit[i * 4] > 128 && px[i * 4 + 3] > 200) px[i * 4 + 3] = 204;
  }
  await sharp(px, { raw: { width: w, height: h, channels: 4 } }).webp({ quality: 86, alphaQuality: 100, effort: 6, exact: true }).toFile(file);
}

(async () => {
  pack();
  const H = TALL;
  let [a, b] = ['', ''];
  for (const it of items) {
    const g = new Pen(it.host ?? it.name);
    g.first = clips;
    it.draw(g, it.w, it.h);
    const wrap = s => `<svg x="${it.x - PAD}" y="${it.y - PAD}" width="${it.w + PAD * 2}" height="${it.h + PAD * 2}" viewBox="${(it.ox ?? 0) - PAD} ${(it.oy ?? 0) - PAD} ${it.w + PAD * 2} ${it.h + PAD * 2}" overflow="hidden">${s}</svg>`;
    a += wrap(g.paint);
    b += wrap(g.glow);
  }
  const page = s => `<svg xmlns="http://www.w3.org/2000/svg" width="${WIDE}" height="${H}">${s}</svg>`;
  await bake(page(a), page(b), WIDE, H, 0.05, path.join(root, 'assets/art/balkon.webp'));

  // асфальт: пятна крупные, крапа нет
  const [W2, H2] = [1024, 768];
  const g = new Pen('asphalt');
  g.fill(rect(-8, -8, W2 + 16, H2 + 16), '#66726f', { amp: 0 });
  for (let i = 0; i < 34; i++) g.spot(g.r(0, W2), g.r(0, H2), g.r(50, 130), g.r(24, 60), i % 2 ? '#5d6966' : '#6f7c78');
  for (let i = 0; i < 120; i++) g.spot(g.r(0, W2), g.r(0, H2), g.r(2, 5), g.r(2, 4), i % 3 ? '#505b59' : '#87938d');
  for (let i = 0; i < 9; i++) g.crack(g.r(60, W2 - 60), g.r(60, H2 - 60), g.r(90, 200), g.r(0, 6.28));
  await bake(`<svg xmlns="http://www.w3.org/2000/svg" width="${W2}" height="${H2}">${g.paint}</svg>`, null, W2, H2, 0.05, path.join(root, 'assets/art/balkon-asphalt.webp'));

  const cut = (x, y, i) => `[${[x, y, x + i.w, y + i.h].map(v => v.toFixed(1)).join(', ')}]`;
  const cuts = items.filter(i => !i.host).map(i => `pub const ${i.name}: Cut = ${cut(i.x, i.y, i)};`);
  for (const [name, list] of Object.entries(said)) {
    cuts.push(`/// Надписи на \`${list[0].host}\`: вырезка и её место на стене, в точках от левого верха.`);
    cuts.push(`pub const ${name}: [(Cut, Cut); ${list.length}] = [\n${list.map(i => `    (${cut(i.x, i.y, i)}, ${cut(i.ox, i.oy, i)}),`).join('\n')}\n];`);
  }
  fs.writeFileSync(path.join(root, 'src/minigames/balkon_art.rs'), `//! Вырезки листа balkon.webp. Пишет tools/balkon.cjs — руками не править.
use crate::space::Cut;
use bevy::math::Vec2;

pub const LEAF: Vec2 = Vec2::new(${WIDE}., ${H}.);
${cuts.join('\n')}
`);
  console.log(`готово: ${items.length} вещей, лист ${WIDE}×${H}`);
})();
