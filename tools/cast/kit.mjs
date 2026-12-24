// Общий набор для лепки чушпанов: формы, скелет, лапы, ступни, хвост, пистолет, сетка с поверхности.
// Чушпан — файл рядом (enot.mjs — образец): скелет, части, краска (GLSL), повадки (функции для страницы). Собирает tools/cast.mjs.
//
// Лепка — поле расстояний: шары, конусы и клочья сплавлены вместе, сетка снята с поверхности (surface nets),
// нормали — из самого поля, поэтому гладкие и на грубой сетке. Краску, мех и тушь кладёт шейдер в page.html
// по месту на теле в покое. Единицы и оси — как у `src/figure.rs`: ноги в нуле, лицом к +y, право +x, верх z.
export const { min, max, abs, sqrt, hypot, sin, cos, exp, atan2, PI } = Math;
export const clamp = (x, a = 0, b = 1) => min(max(x, a), b);
export const mix = (a, b, t) => a + (b - a) * t;
export const step = (a, b, x) => { const t = clamp((x - a) / (b - a)); return t * t * (3 - 2 * t); };
export const add = (a, b, k = 1) => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k];
export const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const norm = (a) => { const l = hypot(...a) || 1; return [a[0] / l, a[1] / l, a[2] / l]; };

// ---------------------------------------------------------------- формы

/// Сплавить: `k` — ширина шва.
export const melt = (a, b, k) => { const h = max(k - abs(a - b), 0) / k; return min(a, b) - h * h * k * 0.25; };
/// Вырезать `b` из `a` с мягкой кромкой.
export const carve = (a, b, k) => -melt(-a, b, k);
export const egg = (x, y, z, cx, cy, cz, rx, ry, rz) => {
  x -= cx; y -= cy; z -= cz;
  const a = hypot(x / rx, y / ry, z / rz), b = hypot(x / rx / rx, y / ry / ry, z / rz / rz);
  return b < 1e-6 ? -min(rx, ry, rz) : a * (a - 1) / b;
};
export const cone = (x, y, z, a, b, ra, rb) => {
  const bx = b[0] - a[0], by = b[1] - a[1], bz = b[2] - a[2];
  x -= a[0]; y -= a[1]; z -= a[2];
  const h = clamp((x * bx + y * by + z * bz) / (bx * bx + by * by + bz * bz));
  return hypot(x - bx * h, y - by * h, z - bz * h) - mix(ra, rb, h);
};
/// Клок: изогнутый конус через три точки; далёкие пропускаются по охватывающему шару. `shape` — толщина вдоль: LEAF — полный, SPIKE — острый.
export const LEAF = [1, 0.93, 0.72, 0.41, 0], SPIKE = [1, 0.8, 0.52, 0.25, 0];
export const tuft = (a, b, c, r, tip = 0.03, shape = LEAF) => {
  const at = (t) => [0, 1, 2].map((i) => (1 - t) * (1 - t) * a[i] + 2 * t * (1 - t) * (2 * b[i] - (a[i] + c[i]) / 2) + t * t * c[i]);
  const p = [0, 0.25, 0.5, 0.75, 1].map(at);
  const w = shape.map((k) => tip + (r - tip) * k);
  const mid = p[2], far = max(...p.map((q, i) => hypot(...sub(q, mid)) + w[i]));
  return { p, w, mid, far, at };
};
export const tufts = (x, y, z, list, d, k) => {
  for (const s of list) {
    if (hypot(x - s.mid[0], y - s.mid[1], z - s.mid[2]) - s.far > d + k) continue;
    let e = 1e9;
    for (let i = 0; i < 4; i++) e = min(e, cone(x, y, z, s.p[i], s.p[i + 1], s.w[i], s.w[i + 1]));
    d = melt(d, e, k);
  }
  return d;
};
/// Космы черепицей: ряды клочьев лежат по голому полю `hull` и стекают от макушки `pole` (направление из `mid`) вниз. `from`, `to` — углы
/// от макушки, `gap` — шаг, `len`, `r` — длина и толщина, `lift` — на сколько ещё отогнуть кончик, `keep(p)` — где расти.
export const shag = (hull, { mid, pole = [0, 0.45, 0.9], from = 0.5, to = 2.5, gap = 1.6, len = 2.7, r = 0.8, lift = 0.1, keep = () => true, shape = LEAF, seed = 0 }) => {
  const up = norm(pole), side = norm(cross(up, [0, 1, 0.01])), fore = cross(side, up), out = [], rnd = (i, j) => { const s = sin(i * 12.9898 + j * 78.233 + seed) * 43758.5453; return s - Math.floor(s); };
  const slope = (p) => norm([0, 1, 2].map((i) => { const e = [0, 0, 0]; e[i] = 0.05; return hull(...add(p, e)) - hull(...sub(p, e)); }));
  const hit = (d) => { let t = 0.5; for (let i = 0; i < 80; i++) { const h = hull(...add(mid, d, t)); if (h > -0.005) break; t += max(-h * 0.7, 0.02); } return add(mid, d, t); };
  const reach = hypot(...sub(hit(norm([0, -1, 0])), mid)), rows = Math.round((to - from) * reach / (gap * 0.95));
  for (let i = 0; i <= rows; i++) {
    const a = mix(from, to, i / rows), n = max(Math.round(2 * PI * sin(a) * reach / gap), 3);
    for (let j = 0; j < n; j++) {
      const f = (j + (i % 2) * 0.5 + (rnd(i, j) - 0.5) * 0.35) / n * 2 * PI, b = a + (rnd(j, i) - 0.5) * 0.12, d = add(add(up.map((c) => c * cos(b)), side, sin(b) * sin(f)), fore, sin(b) * cos(f)), p = hit(d);
      if (!keep(p)) continue;
      const o = slope(p), down = norm(sub(o.map((c) => c * dot(up, o)), up)), l = len * (0.8 + 0.4 * rnd(i + 3, j)), w = r * (0.85 + 0.3 * rnd(i, j + 5)), sway = add([0, 0, 0], cross(o, down), (rnd(i + 7, j) - 0.5) * 0.7);
      // прядь прямая, голова под ней закругляется — кончик отстаёт сам
      out.push(tuft(add(p, o, -w * 0.6), add(add(p, down, l * 0.5), o, lift * 0.5 - w * 0.15), add(add(add(p, down, l), o, lift), sway), w, 0.03, shape));
    }
  }
  return out;
};
/// Лоскут: плоская полоса от `a` к `b`, ширина вдоль `u`.
export const blade = (x, y, z, a, b, u, wa, wb, thick) => {
  const l = sub(b, a), len = hypot(...l), t = norm(l), s = norm(sub(u, t.map((c) => c * dot(u, t)))), n = cross(t, s);
  const p = [x - a[0], y - a[1], z - a[2]], h = dot(p, t), w = mix(wa, wb, clamp(h / len));
  return hypot(max(abs(dot(p, s)) - w + thick, 0), dot(p, n), max(-h, h - len, 0)) - thick;
};
export const box = (x, y, z, hx, hy, hz, r) => {
  x = abs(x) - hx + r; y = abs(y) - hy + r; z = abs(z) - hz + r;
  return hypot(max(x, 0), max(y, 0), max(z, 0)) + min(max(x, y, z), 0) - r;
};

// ---------------------------------------------------------------- мелочи

export const flip = (p) => [-p[0], p[1], p[2]];
export const side = (p) => (p[0] < 0 ? 'L' : 'R');
export const none = () => [0, 0];
export const only = (n) => () => [[n, 1]];
/// Куда смотрит сустав `b` между звеньями `a`—`b`—`c`.
export const bend = (a, b, c) => norm(add(norm(sub(b, a)), norm(sub(c, b))));
/// Веса вдоль цепочки костей: `joints` — суставы, `dirs` — нормали плоскостей раздела, `wide` — полуширина перехода.
export const chain = (p, names, joints, dirs, wide) => {
  const out = [];
  let left = 1;
  for (let i = 0; i < joints.length; i++) {
    const s = step(-wide[i], wide[i], dot(sub(p, joints[i]), dirs[i]));
    out.push([names[i], left * (1 - s)]);
    left *= s;
  }
  out.push([names[joints.length], left]);
  return out;
};
/// Ближайшее на ломаной: [расстояние, место вдоль (0..n), точка, направление].
export const along = (p, pts) => {
  let best = [1e9, 0, null];
  for (let i = 0; i + 1 < pts.length; i++) {
    const a = pts[i], b = sub(pts[i + 1], a), h = clamp(dot(sub(p, a), b) / dot(b, b)), c = add(a, b, h), d = hypot(...sub(p, c));
    if (d < best[0]) best = [d, i + h, c, norm(b)];
  }
  return best;
};
/// Гладкая кривая через точки, t — номер точки.
export const curve = (pts, t) => {
  const i = clamp(Math.floor(t), 0, pts.length - 2), u = t - i, k = (d) => pts[clamp(i + d, 0, pts.length - 1)];
  return [0, 1, 2].map((c) => { const [a, b, e, f] = [k(-1)[c], k(0)[c], k(1)[c], k(2)[c]]; return 0.5 * (2 * b + (e - a) * u + (2 * a - 5 * b + 4 * e - f) * u * u + (3 * b - a - 3 * e + f) * u * u * u); });
};
/// Дуга от лампаса: 0 — по нему, вбок — расстояние по окружности; и место вдоль.
export const stripe = (p, pts, out) => {
  const q = [abs(p[0]), p[1], p[2]], [d, t, c, dir] = along(q, pts), r = sub(q, c), o = norm(sub(out, dir.map((k) => k * dot(out, dir))));
  return [atan2(dot(r, cross(dir, o)), dot(r, o)) * max(d, 0.6), t];
};
/// Волоски тоньше ячейки сетки: трубки в остриё, каждая — [корень, середина, конец]. `r` — толщина у корня.
export function hairs(list, r0 = 0.062) {
  const pos = [], nor = [], index = [], N = 14, K = 6;
  for (const [a, b, c] of list) {
    const at = tuft(a, b, c, 0).at, base = pos.length;
    for (let i = 0; i <= N; i++) {
      const t = i / N, p = at(t), dir = norm(sub(at(t + 0.01), at(t - 0.01))), u = norm(cross(dir, [0, 0, 1])), v = cross(dir, u), r = i ? r0 * (1 - t) ** 0.7 : 0;
      for (let k = 0; k < K; k++) { const n = add([0, 0, 0], u, cos(k / K * PI * 2)).map((e, j) => e + v[j] * sin(k / K * PI * 2)); nor.push(n); pos.push(add(p, n, r)); }
      if (i < N) for (let k = 0; k < K; k++) { const q = base + i * K, l = (k + 1) % K; index.push(q + k, q + l, q + K + k, q + l, q + K + l, q + K + k); }
    }
  }
  return { pos, nor, index };
}

// ---------------------------------------------------------------- скелет

/// Скелет: `at` — суставы в покое (правая сторона, левая — зеркало); `tail` — точки хвоста (n точек → n−1 кость tail0…);
/// `dangles` — висячее на две кости (концы косынки, уши, подвески): { parent, pts: [корень, середина, конец] } → end0a, end0b…;
/// `extra` — свои кости: { name, parent, at }, ими правит `page.drive`. `legs` — растянуть ноги от low до high на lift.
export function skeleton({ at, hand, tail = [], dangles = [], extra = [], legs, knee = 1, heel }) {
  const BONES = [], L = { low: 1.2, high: 5.4, lift: 0, ...legs };
  const id = (name) => { const i = BONES.findIndex((b) => b.name === name); if (i < 0) throw new Error('нет кости ' + name); return i; };
  const tall = (p) => [p[0], p[1], p[2] + L.lift * clamp((p[2] - L.low) / (L.high - L.low))];
  const bone = (name, parent, p) => BONES.push({ name, parent: parent ? id(parent) : -1, at: name === 'gun' ? p : tall(p) });
  bone('hips', null, at.hips); bone('spine', 'hips', at.spine); bone('chest', 'spine', at.chest); bone('neck', 'chest', at.neck); bone('head', 'neck', at.head);
  for (const s of ['R', 'L']) {
    const m = s === 'R' ? (p) => p : flip;
    bone('ear' + s, 'head', m(at.ear));
    bone('arm' + s, 'chest', m(at.shoulder)); bone('fore' + s, 'arm' + s, m(at.elbow)); bone('hand' + s, 'fore' + s, m(at.wrist));
    for (const f of hand.fingers) { bone(f.name + '1' + s, 'hand' + s, m(f.p[0])); bone(f.name + '2' + s, f.name + '1' + s, m(f.p[1])); }
    bone('thigh' + s, 'hips', m(at.hip)); bone('shin' + s, 'thigh' + s, m(at.knee)); bone('foot' + s, 'shin' + s, m(at.ankle)); bone('toe' + s, 'foot' + s, m(at.ball));
  }
  for (let i = 0; i < tail.length - 1; i++) bone('tail' + i, i ? 'tail' + (i - 1) : 'hips', tail[i]);
  dangles.forEach(({ parent, pts }, i) => { bone(`end${i}a`, parent, pts[0]); bone(`end${i}b`, `end${i}a`, pts[1]); });
  for (const e of extra) bone(e.name, e.parent, e.at);
  bone('gun', null, [0, 0, 0]);
  return { bones: BONES, id, tall, legs: L, at, hand, tail, dangles, knee, heel: heel ?? [0, at.ankle[1] - 1.35, 0] };
}

/// Скелет шапки: сама она в нуле, `extra` — что на ней болтается: { name, at } (правое — с R на конце, левое появится само).
/// Размеры — под голову радиусом 4: ноль — середина края, лицом к +y, верх +z. На чушпана её сажает `hats/seats.mjs`.
export function headgear(extra = []) {
  const bones = [{ name: 'hat', parent: -1, at: [0, 0, 0] }];
  for (const { name, at } of extra) { bones.push({ name, parent: 0, at }); if (/R$/.test(name)) bones.push({ name: name.replace(/R$/, 'L'), parent: 0, at: flip(at) }); }
  const id = (name) => { const i = bones.findIndex((b) => b.name === name); if (i < 0) throw new Error('нет кости ' + name); return i; };
  return { bones, id, tall: (p) => p, legs: { low: 98, high: 99, lift: 0 } };
}

// ---------------------------------------------------------------- лапы

/// Кисть с четырьмя пальцами. Пальцы вдоль F, ладонь смотрит в N, большой палец в S. `size` — во сколько раз больше енотовой.
/// Имена пальцев постоянны (idx, mid, pin, thu): ими страница сжимает кулак и держит рукоять. `fingers` — свои [начало, сустав, конец] в осях (f, n, s) и радиусы.
export const PAW = [
  ['idx', [[1.75, 0.0, 0.82], [2.65, 0.12, 0.92], [3.3, 0.38, 0.92]], [0.45, 0.42, 0.37]],
  ['mid', [[1.9, 0.0, 0.0], [2.85, 0.12, 0.0], [3.55, 0.4, 0.0]], [0.47, 0.44, 0.39]],
  ['pin', [[1.7, 0.0, -0.8], [2.5, 0.12, -0.92], [3.1, 0.38, -0.95]], [0.43, 0.4, 0.35]],
  ['thu', [[0.55, 0.3, 0.85], [1.2, 0.62, 1.55], [1.85, 0.8, 1.85]], [0.55, 0.5, 0.43]],
];
export function paws({ elbow, wrist, palm = [-0.75, 0.1, -0.65], size = 1, fingers = PAW, wide = 1 }) {
  const F = norm(sub(wrist, elbow)), N = norm(sub(palm, F.map((c) => c * dot(palm, F)))), S = cross(F, N);
  const place = ([f, n, s]) => add(add(add(wrist, F, f * size), N, n * size), S, s * size);
  const list = fingers.map(([name, p, r]) => ({ name, p: p.map(place), r: r.map((k) => k * size) }));
  const digit = (x, y, z, q) => min(cone(x, y, z, q.p[0], q.p[1], q.r[0], q.r[1]), cone(x, y, z, q.p[1], q.p[2], q.r[1], q.r[2]));
  /// Место в осях кисти: [вдоль, к ладони, к большому пальцу].
  const local = (p) => { const d = sub(p, wrist); return [dot(d, F), dot(d, N), dot(d, S)]; };
  const sdf = (x, y, z) => {
    const [f, n, s] = local([x, y, z]).map((c) => c / size);
    let d = egg(f, n, s, 1.15, 0.08, 0, 1.2, 0.74, 1.18 * wide);
    d = melt(d, cone(f, n, s, [-0.7, 0, 0], [0.5, 0, 0], 0.72, 0.78), 0.4);
    d = melt(d, egg(f, n, s, 0.85, 0.4, 0.62, 0.75, 0.5, 0.55), 0.3) * size;
    let g = 1e9;
    for (const q of list) g = melt(g, digit(x, y, z, q), 0.06 * size);
    return melt(d, g, 0.16 * size);
  };
  const bones = (p) => {
    let best = 1e9, f = null;
    for (const q of list) { const d = digit(...p, q); if (d < best) { best = d; f = q; } }
    const thumb = f.name === 'thu', t = norm(sub(f.p[1], f.p[0]));
    const w = chain(p, ['handR', f.name + '1R', f.name + '2R'], [add(f.p[0], t, (thumb ? 0.15 : 0.1) * size), f.p[1]], [t, bend(...f.p)], [0.4 * size, 0.3 * size]);
    const wrist_ = step(-0.35 * size, 0.35 * size, dot(sub(p, wrist), F));
    return [['foreR', 1 - wrist_], ...w.map(([n, k]) => [n, k * wrist_])];
  };
  /// Когти на концах пальцев: `long` — длина, `r` — толщина.
  const claws = (long = 1, r = 0.16) => list.map((q) => { const t = norm(sub(q.p[2], q.p[1])), e = q.p[2], k = q.r[2]; return tuft(add(add(e, t, k * 0.6), N, -0.08 * size), add(add(e, t, k + 0.16 * long), N, -0.02), add(add(e, t, k + 0.42 * long), N, 0.12 * long), r); });
  return { F, N, S, size, fingers: list, place, local, digit, sdf, bones, claws };
}

/// Ступня с пальцами: `toes` — [вбок, вперёд, вверх] от щиколотки, `r` — полуоси пальца.
export const TOES = [[-0.92, 2.1, 0.4], [-0.31, 2.42, 0.43], [0.32, 2.38, 0.43], [0.92, 2.0, 0.39]];
export function feet({ ankle, ball, size = 1, toes = TOES, r = [0.41, 0.85, 0.47] }) {
  const sdf = (x, y, z) => {
    const u = (x - ankle[0]) / size; y /= size; z /= size;
    let d = melt(egg(u, y, z, 0, -0.45, 0.72, 0.98, 1.15, 0.76), egg(u, y, z, 0.02, 0.85, 0.62, 1.22, 1.6, 0.72), 0.5);
    d = melt(d, cone(u, y, z, [0, -0.25, 1.9], [0, -0.2, 0.9], 0.78, 0.85), 0.5);
    let g = 1e9;
    for (const t of toes) g = melt(g, egg(u, y, z, ...t, ...r), 0.05);
    return -melt(-melt(d, g, 0.2), z, 0.2) * size;
  };
  const bones = (p) => { const a = step(1.9 * size, 1.0 * size, p[2]), t = step(-0.35, 0.45, p[1] - ball[1]); return [['shinR', 1 - a], ['footR', a * (1 - t)], ['toeR', a * t]]; };
  const claws = (long = 1, k = 0.17) => toes.map((t) => { const at = (x, y, z) => [ankle[0] + t[0] * x * size, (t[1] + y) * size, z * size]; return tuft(at(1, 0.6, 0.5), at(1.03, 0.6 + 0.4 * long, 0.5), at(1.05, 0.6 + 0.72 * long, 0.3), k); });
  return { sdf, bones, claws };
}

/// Хвост по точкам: место вдоль него, веса, направление шерсти.
export function tails(pts, wide = 1.1) {
  const n = pts.length - 1, last = n - 0.45, K = Array.from({ length: n }, (_, i) => i || 0.02);
  const at = (p) => { let best = 1e9, t = 0; for (let i = 0; i <= n * 20; i++) { const u = min(i / 20, last), d = hypot(...sub(p, curve(pts, u))); if (d < best) { best = d; t = u; } } return t; };
  const names = ['hips', ...K.map((_, i) => 'tail' + i)], joints = K.map((t) => curve(pts, t)), dirs = K.map((t) => norm(sub(curve(pts, t + 0.1), curve(pts, t - 0.02))));
  return {
    at,
    bones: (p) => chain(p, names, joints, dirs, K.map((_, i) => (i ? wide : 0.5))),
    flow: (p) => { const t = at(p); return norm(sub(curve(pts, min(t + 0.2, n)), curve(pts, max(t - 0.2, 0)))); },
  };
}

// ---------------------------------------------------------------- водяной пистолет: рукоять в нуле, ствол к +y

const GUN = {
  red: (x, y, z) => {
    let d = box(x, y - 1.7, z - 1.15, 0.62, 3.0, 0.56, 0.22);
    d = melt(d, box(x, y - 3.9, z - 1.2, 0.5, 1.0, 0.46, 0.2), 0.3);
    d = melt(d, box(x, (y + 0.2) * 0.95 - z * 0.3, z + 0.55, 0.5, 0.72, 1.55, 0.25), 0.3);
    for (let i = 0; i < 4; i++) d = carve(d, box(abs(x) - 0.52, (y + 0.2) * 0.95 - z * 0.3, z + 0.2 + i * 0.42, 0.1, 0.48, 0.07, 0.04), 0.06);
    const guard = max(abs(hypot(max(abs(y - 1.6) - 0.45, 0), max(abs(z + 0.1) - 0.3, 0)) - 0.55) - 0.12, abs(x) - 0.17);
    d = melt(d, guard, 0.12);
    return carve(d, box(abs(x) - 0.62, y - 2.6, z - 1.2, 0.08, 0.6, 0.18, 0.08), 0.06);
  },
  tank: (x, y, z) => cone(x, y, z, [0, -0.3, 2.75], [0, 3.0, 2.75], 1.12, 1.12),
  brass: (x, y, z) => {
    const r = hypot(x, z - 1.2), disc = (at, h, w) => hypot(max(r - w + 0.1, 0), max(abs(y - at) - h + 0.1, 0)) - 0.1;
    let d = min(disc(5.0, 0.22, 0.62), disc(5.55, 0.3, 0.8), cone(x, y, z, [0, 5.6, 1.2], [0, 6.7, 1.2], 0.42, 0.26));
    d = max(d, -max(r - 0.13, 6.3 - y));
    const band = hypot(x, z - 2.75), strap = hypot(max(abs(band - 1.12) - 0.07, 0), max(abs(y - 0.75) - 0.38, 0)) - 0.07;
    d = min(d, strap, box(x, y - 0.75, z - 1.72, 0.7, 0.5, 0.2, 0.1));
    return min(d, melt(cone(x, y, z, [0, 1.35, 0.7], [0, 1.6, 0.05], 0.2, 0.17), cone(x, y, z, [0, 1.6, 0.05], [0, 1.85, -0.2], 0.17, 0.12), 0.1));
  },
};


// ---------------------------------------------------------------- материалы и части

/// Общие материалы красит страница сама. Свои — от 0 до 19, их красит `glsl.paint` чушпана.
export const MAT = { EYE: 20, TEETH: 21, GOLD: 22, WHISKER: 23, CLAW: 24, NOSE: 25, RED: 26, TANK: 27 };
/// Пистолет по лапам.
const toy = (f) => (x, y, z) => f(x / 0.85, y / 0.85, z / 0.85) * 0.85;
const gunBox = [[-1.2, -1.9, -2.4], [1.2, 6.2, 3.6]];
export const PISTOL = [
  { name: 'пистолет', mat: MAT.RED, sdf: toy(GUN.red), lo: gunBox[0], hi: gunBox[1], cell: 0.12, bones: only('gun'), gun: true },
  { name: 'бак', mat: MAT.TANK, sdf: toy(GUN.tank), lo: gunBox[0], hi: gunBox[1], cell: 0.17, bones: only('gun'), gun: true },
  { name: 'латунь', mat: MAT.GOLD, sdf: toy(GUN.brass), lo: gunBox[0], hi: gunBox[1], cell: 0.09, bones: only('gun'), gun: true },
];

/// Снять поверхность `sdf` внутри коробки: клетки размера `cell`, вершина в каждой клетке, где меняется знак.
export function skin(sdf, lo, hi, cell) {
  const n = [0, 1, 2].map((i) => Math.ceil((hi[i] - lo[i]) / cell) + 1), [nx, ny, nz] = n;
  const val = new Float32Array(nx * ny * nz), at = (i, j, k) => i + nx * (j + ny * k);
  // кубами по B узлов: если поверхность дальше полутора полудиагоналей куба, внутрь не заглядываем
  const B = 6, far = B * cell * 0.87 * 1.6;
  for (let K = 0; K < nz; K += B) for (let J = 0; J < ny; J += B) for (let I = 0; I < nx; I += B) {
    const c = B / 2 - 0.5, m = sdf(lo[0] + (I + c) * cell, lo[1] + (J + c) * cell, lo[2] + (K + c) * cell), skip = abs(m) > far;
    for (let k = K; k < min(K + B, nz); k++) for (let j = J; j < min(J + B, ny); j++) for (let i = I; i < min(I + B, nx); i++) val[at(i, j, k)] = skip ? m : sdf(lo[0] + i * cell, lo[1] + j * cell, lo[2] + k * cell);
  }
  const cellId = new Int32Array(nx * ny * nz).fill(-1), pos = [], quads = [];
  const edges = [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]];
  for (let k = 0; k < nz - 1; k++) for (let j = 0; j < ny - 1; j++) for (let i = 0; i < nx - 1; i++) {
    const v = [0, 1, 2, 3, 4, 5, 6, 7].map((c) => val[at(i + (c & 1), j + (c >> 1 & 1), k + (c >> 2))]);
    const m = v.reduce((a, d, c) => a | (d < 0) << c, 0);
    if (m === 0 || m === 255) continue;
    const s = [0, 0, 0];
    let hits = 0;
    for (const [a, b] of edges) if ((v[a] < 0) !== (v[b] < 0)) {
      const t = v[a] / (v[a] - v[b]);
      for (const c of [0, 1, 2]) s[c] += mix(a >> c & 1, b >> c & 1, t);
      hits++;
    }
    cellId[at(i, j, k)] = pos.length;
    pos.push([lo[0] + (i + s[0] / hits) * cell, lo[1] + (j + s[1] / hits) * cell, lo[2] + (k + s[2] / hits) * cell]);
  }
  for (let k = 1; k < nz - 1; k++) for (let j = 1; j < ny - 1; j++) for (let i = 1; i < nx - 1; i++) {
    const a = val[at(i, j, k)] < 0;
    if (a !== val[at(i + 1, j, k)] < 0) quads.push([a, at(i, j - 1, k - 1), at(i, j, k - 1), at(i, j, k), at(i, j - 1, k)]);
    if (a !== val[at(i, j + 1, k)] < 0) quads.push([a, at(i - 1, j, k - 1), at(i - 1, j, k), at(i, j, k), at(i, j, k - 1)]);
    if (a !== val[at(i, j, k + 1)] < 0) quads.push([a, at(i - 1, j - 1, k), at(i, j - 1, k), at(i, j, k), at(i - 1, j, k)]);
  }
  const grad = (p, e) => [sdf(p[0] + e, p[1], p[2]) - sdf(p[0] - e, p[1], p[2]), sdf(p[0], p[1] + e, p[2]) - sdf(p[0], p[1] - e, p[2]), sdf(p[0], p[1], p[2] + e) - sdf(p[0], p[1], p[2] - e)].map((d) => d / (2 * e));
  const nor = pos.map((p, i) => {
    const from = p;
    for (let k = 0; k < 2; k++) {
      const d = sdf(...p), g = grad(p, 0.02), l = max(dot(g, g), 0.25), q = add(p, g, -d / l);
      if (hypot(...sub(q, from)) < cell * 0.75) p = q;
    }
    pos[i] = p;
    return norm(grad(p, cell * 0.3));
  });
  const index = [];
  for (const [solid, ...c] of quads) {
    let [a, b, d, e] = c.map((x) => cellId[x]);
    if (min(a, b, d, e) < 0) continue;
    if (!solid) [b, e] = [e, b];
    // короче диагональ — глаже силуэт
    const l1 = hypot(...sub(pos[a], pos[d])), l2 = hypot(...sub(pos[b], pos[e]));
    index.push(...(l1 < l2 ? [a, b, d, a, d, e] : [a, b, e, b, d, e]));
  }
  return { pos, nor, index };
}

