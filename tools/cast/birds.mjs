// Общее для птиц: перо отдельной сеткой, крыло-рука с веером маховых, птичья лапа, хвост, чешуя клочьев на шее, краска пера.
// Крыло держит рука енота: плечо, локоть, запястье и пальцы те же, поэтому птица сжимает кулак, толкает и держит пистолет.
// Маховые сидят на своих костях (fan…) и сами ложатся вниз-назад, а в прыжке и рывке раскрываются веером — см. `drive`.
import { min, max, abs, hypot, sin, cos, atan2, PI, clamp, mix, step, add, sub, dot, cross, norm, melt, egg, cone, tuft, tufts, flip, bend, chain, along, curve, paws, tails } from './kit.mjs';

export const v3 = (p) => `vec3(${p.map((c) => c.toFixed(3))})`;
export const rgb = (h) => `C(0x${h.toString(16).padStart(6, '0')})`;
export const each = (list) => list.flatMap(([a, b, c, r]) => [tuft(a, b, c, r), tuft(flip(a), flip(b), flip(c), r)]);

// ---------------------------------------------------------------- перо

/// Перо — выпуклая чечевица вдоль изогнутого стержня: `at` корень, `dir` куда, `up` лицевая сторона, `len`, `wide` (полуширина), `thick`.
/// `arch` — загиб к изнанке на всю длину, `lean` — загиб вбок, `point` — 0 круглый конец, 1 острый. `kind` и `n` уходят в краску:
/// aux = [поперёк −0.9..0.9 + 2·kind − 8, вдоль 0..0.98 + n]: kind 0..8, n 0..9, дальше упаковка режет. Веса — `bones(p, at)`: весь лист твёрдый, если считать по корню.
export function plume(out, { at, dir, up, len, wide, thick = 0.1, arch = 0.1, lean = 0, point = 0.3, root = 0.35, kind = 0, n = 0, bones, N = 11, K = 10 }) {
  dir = norm(dir); up = norm(sub(up, dir.map((c) => c * dot(up, dir))));
  const side = cross(dir, up), base = out.pos.length, line = (t) => add(add(add(at, dir, len * (t - lean * lean * t * t * 0.3)), up, -arch * len * t * t), side, lean * len * t * t);
  for (let i = 0; i <= N; i++) {
    const t = sin(i / N * PI / 2) ** 1.15, p = line(t), d = norm(sub(line(t + 0.01), line(t - 0.01))), s = norm(cross(d, up)), u = cross(s, d);
    const tip = clamp((t - 0.62 + point * 0.3) / (0.38 + point * 0.3)), body = min(1, root + t * 3.2) * (1 - tip ** mix(2.6, 1.5, point)) ** mix(0.55, 0.9, point);
    const w = max(wide * body, 0.004), h = max(thick * (0.35 + 0.65 * body) * (i === 0 || i === N ? 0.05 : 1), 0.003);
    for (let k = 0; k < K; k++) {
      const a = k / K * 2 * PI, c = cos(a), e = sin(a), q = add(add(p, s, c * w), u, e * h * (e > 0 ? 1.25 : 0.8));
      const m = norm(add(s.map((x) => x * c / w * h), u, e * 0.9));
      q.aux = [c * 0.9 + 2 * kind - 8, t * 0.98 + n]; q.flow = d; q.bones = bones; q.edge = m;
      out.pos.push(q); out.nor.push(i === N ? norm(add(m, d, 0.8)) : i === 0 ? norm(add(m, d, -0.8)) : m);
    }
    if (i < N) for (let k = 0; k < K; k++) { const b = base + i * K, l = (k + 1) % K; out.index.push(b + k, b + K + k, b + l, b + l, b + K + k, b + K + l); }
  }
}
/// Часть из перьев: `fill(out)` кладёт их через `plume`.
export const plumes = (name, mat, fill, more = {}) => ({
  name, mat, tiny: true, sdf: () => 0, lo: [0, 0, 0], hi: [0, 0, 0], cell: 1,
  mesh: () => { const out = { pos: [], nor: [], index: [] }; fill(out); return out; },
  bones: (p) => (typeof p.bones === 'function' ? p.bones(p) : p.bones), flow: (p) => p.flow, aux: (p) => p.aux, ...more,
});
/// Точка поверхности на пути от `a` к `b` и нормаль в ней.
export const onto = (sdf, a, b) => {
  const d = norm(sub(b, a)), len = hypot(...sub(b, a));
  let t = 0;
  for (let i = 0; i < 120 && t < len; i++) { const e = sdf(...add(a, d, t)); if (e < 0.004) break; t += max(e * 0.7, 0.004); }
  const p = add(a, d, t), e = 0.03;
  return { p, n: norm([0, 1, 2].map((i) => { const q = [...p], r = [...p]; q[i] += e; r[i] -= e; return sdf(...q) - sdf(...r); })) };
};

// ---------------------------------------------------------------- скелет и крыло

/// Кости вееров: [хозяин, место на его звене 0..1, угол от звена к задней кромке раскрытым крылом, пределы угла сложенным].
export const FANS = [
  ['arm', 0.5, 1.75, 0.2, 1.5], ['arm', 0.95, 1.5, 0.15, 1.7],
  ['fore', 0.35, 1.25, 0.12, 2.1], ['fore', 0.72, 0.95, 0.1, 2.0], ['hand', 0.0, 0.62, 0.06, 2.5], ['hand', 0.9, 0.28, 0.02, 2.3],
];
/// Под каким углом веер слеплен.
export const SET = 0.8;

export function wing({ shoulder, elbow, wrist, size = 1, fingers, palm, fans = FANS }) {
  const HAND = paws({ elbow, wrist, size, fingers, palm }), { F, N, S } = HAND, U = norm(sub(elbow, shoulder));
  const T = norm(sub(S, U.map((c) => c * dot(S, U)))), M = cross(T, U); // в плоскости плеча: T вперёд, M к телу
  const frame = (host) => (host === 'arm' ? { f: U, s: T, n: M, a: shoulder, b: elbow } : host === 'fore' ? { f: F, s: S, n: N, a: elbow, b: wrist } : { f: F, s: S, n: N, a: wrist, b: add(wrist, F, 1.8 * size) });
  const spots = fans.map(([host, t, open, lo, hi], i) => { const k = frame(host); return { name: 'fan' + i, host, open, lo, hi, k, at: add(add(k.a, sub(k.b, k.a), t), k.s, -0.25 * size) }; });
  const extra = ['R', 'L'].flatMap((s) => spots.map((q) => ({ name: q.name + s, parent: q.host + s, at: s === 'R' ? q.at : flip(q.at) })));
  /// Направление под углом `a` от звена к задней кромке.
  const aim = (k, a) => add(k.f.map((c) => c * cos(a)), k.s, -sin(a));
  /// Рукав крыла: приплюснут по толщине. `r` — ширина у плеча, локтя, запястья.
  const arm = (r, flat = 1.5) => (x, y, z) => {
    const seg = (a, b, k, ra, rb) => { const d = sub(b, a), p = [x - a[0], y - a[1], z - a[2]], h = clamp(dot(p, d) / dot(d, d)), q = add(p, d, -h), n = dot(q, k.n), l = q.map((c, i) => c + k.n[i] * n * (flat - 1)); return (hypot(...l) - mix(ra, rb, h)) / mix(1, flat, 0.45); };
    return melt(seg(shoulder, elbow, frame('arm'), r[0], r[1]), seg(elbow, wrist, frame('fore'), r[1], r[2]), 0.5);
  };
  const armBones = (p) => chain(p, ['armR', 'foreR', 'handR'], [elbow, add(wrist, F, 0.15)], [bend(shoulder, elbow, wrist), F], [0.9 * size, 0.4 * size]);
  /// Дуга поперёк крыла (0 — середина лица, + к передней кромке) и место вдоль 0..2.
  const armAt = (p) => { const [, t, c] = along(p, [shoulder, elbow, wrist]), k = frame(t < 1 ? 'arm' : 'fore'), r = sub(p, c); return [atan2(dot(r, k.s), -dot(r, k.n)) * 1.2, t]; };
  /// Краска рукава: перья-чешуя там, куда листы не достают, — у плеча и с изнанки. (до края своего пера, вдоль него 0..1.4, номер)
  const A = frame('arm'), B = frame('fore');
  const glsl = `vec3 sleeve(){vec3 p=vec3(abs(q.x),q.yz),a=${v3(shoulder)},f=${v3(A.f)},s=${v3(A.s)},m=${v3(A.n)};float l=${hypot(...sub(elbow, shoulder)).toFixed(3)},t=dot(p-a,f),o=0.;
 if(t>l){a=${v3(elbow)};f=${v3(B.f)};s=${v3(B.s)};m=${v3(B.n)};o=l;t=dot(p-a,f);}
 vec3 r=p-a-f*t;return scales(vec2(atan(dot(r,s),-dot(r,m))*${(12 / 2 / PI).toFixed(4)},(t+o+9.)/.72));}
`;
  return { HAND, F, N, S, U, spots, extra, aim, frame, arm, armBones, armAt, glsl };
}
/// То, что странице надо знать о веерах.
export const fanData = (w) => w.spots.map((q) => [q.name, q.host, q.open, q.lo, q.hi, q.k.f, q.k.s.map((c) => -c)]);

/// Повернуть веера: сложенным крылом перья ложатся вниз и назад, раскрытым (`actor.fan` → 1) — расходятся.
/// Пишется в страницу текстом: видит только её помощников и `actor.rig.page`.
export function turnFans(put, { Q, P, B, p, d, actor }) {
  const page = actor.rig.page, fan = clamp(actor.fan ?? 0), set = 0.8, lay = page.lay ?? [0.12, -0.62, -0.78], old = actor.fans ??= {};
  for (const s of 'RL') for (const [i, [name, host, open, lo, hi, f, b]] of page.fans.entries()) {
    const F = mir(f, s), T = mir(b, s), q = Q[B[host + s]], back = [-q[0], -q[1], -q[2], q[3]];
    const down = qrot(Q[B.chest], mir(lay, s)); down[2] = max(down[2], (0.4 - P[B['hand' + s]][2]) / 5.2); // кисть у земли — перья стелются, а не уходят в пол
    const want = qrot(back, norm(down)), x = dot(want, F), y = dot(want, T);
    let a = clamp(y > 0 ? atan2(y, x) : x > 0 ? 0 : PI, lo, hi);
    a = mix(a, open, fan) + sin(d.t * (9 + fan * 8) - i * 0.9) * (0.012 + 0.05 * fan + 0.02 * clamp(actor.speed / 30)) - clamp((d.hv?.[2] ?? 0) * 0.012, -0.2, 0.3) * (0.4 + i * 0.12);
    put(B[name + s], qmul(q, turn(norm(cross(F, T)), a - set)));
  }
}

// ---------------------------------------------------------------- лапа

/// Птичья лапа: цевка от сустава, три пальца вперёд, один назад. `web` — перепонка.
export function claw({ hip, knee, ankle, r = 0.4, size = 1, splay = 0.46, long = [2.0, 2.35, 2.0], hind = 1.25, web = false, toe = 1 }) {
  const X = ankle[0], K = size, toes = [-splay, 0.02, splay].map((a, i) => [sin(a) * long[i], cos(a) * long[i]]);
  const at = (x, y, z) => [X + x * K, ankle[1] + y * K, z * K];
  const segs = toes.flatMap(([x, y]) => [[at(x * 0.05, y * 0.05, 0.52), at(x * 0.52, y * 0.52, 0.46), 0.42, 0.34], [at(x * 0.52, y * 0.52, 0.46), at(x, y, 0.27), 0.37, 0.25]])
    .concat([[at(0, 0, 0.52), at(0.12, -hind * 0.62, 0.42), 0.4, 0.32], [at(0.12, -hind * 0.62, 0.42), at(0.16, -hind, 0.27), 0.32, 0.23]]);
  const sdf = (x, y, z) => {
    let d = melt(cone(x, y, z, hip, knee, r * 1.25, r * 1.18), cone(x, y, z, knee, add(ankle, [0, 0, -0.1]), r * 1.12, r * 0.92), 0.2);
    d = melt(d, hypot(x - knee[0], y - knee[1], (z - knee[2]) * 0.9) - r * 1.3, 0.3);
    let g = 1e9;
    for (const [a, b, ra, rb] of segs) g = melt(g, cone(x, y, z, a, b, ra * K * toe, rb * K * toe), 0.12);
    if (web) {
      // перепонка: тонкий лист между крайними пальцами, край вогнут дугами
      const u = (x - X) / K, v = (y - ankle[1]) / K, a = atan2(u, v), l = hypot(u, v), s = abs(((a + splay) / splay) % 1 - 0.5) * 2, edge = long[1] * mix(0.84, 0.98, s ** 2);
      const flat = max(abs(z / K - 0.3 + l * 0.03) - 0.07, l - edge, (abs(a) - splay) * max(l, 0.3));
      g = melt(g, flat * K, 0.14);
    }
    d = melt(d, g, 0.35);
    return -melt(-d, z, 0.08);
  };
  const ball = [X, ankle[1] + 1.05 * K, 0.36 * K], heel = [X, ankle[1] - hind * 0.9 * K, 0];
  const bones = (p) => {
    const up = step(knee[2] - 0.35, knee[2] + 0.35, p[2] - (p[1] - knee[1]) * 0.3), a = step(ankle[2] + 0.45, ankle[2] - 0.2, p[2]), t = step(-0.35, 0.4, p[1] - ball[1]);
    return [['thighR', up], ['shinR', (1 - up) * (1 - a)], ['footR', (1 - up) * a * (1 - t)], ['toeR', (1 - up) * a * t]];
  };
  const nails = (len = 0.62, k = 0.17) => toes.map(([x, y]) => { const l = hypot(x, y), e = [x / l, y / l]; return tuft(at(x - e[0] * 0.05, y - e[1] * 0.05, 0.32), at(x + e[0] * len * 0.55, y + e[1] * len * 0.55, 0.36), at(x + e[0] * len, y + e[1] * len, 0.08), k * K); })
    .concat([tuft(at(0.16, -hind + 0.05, 0.3), at(0.18, -hind - len * 0.45, 0.33), at(0.19, -hind - len * 0.85, 0.08), k * K)]);
  return { sdf, bones, ball, heel, nails, box: [[X - 2.3 * K, ankle[1] - (hind + 0.8) * K, -0.1], [X + 2.3 * K, ankle[1] + (long[1] + 0.9) * K, hip[2] + 0.4]] };
}

/// Веса тулова: таз, поясница, грудь; низ «штанов» идёт за бёдрами (но не гузка под хвостом), верх — за шеей.
export const trunkBones = ({ waist, breast, neck, thigh }) => (p) => {
  const right = step(-0.8, 0.8, p[0]), leg = step(thigh[0], thigh[1], p[2] - 0.1 * abs(p[0])) * step(-3, -1.7, p[1]), up = neck ? step(neck[0], neck[1], p[2]) : 0;
  return [...chain(p, ['hips', 'spine', 'chest'], [[0, 0, waist], [0, 0, breast]], [[0, 0, 1], [0, 0, 1]], [0.9, 1.1]).map(([n, w]) => [n, w * (1 - leg) * (1 - up)]), ['thighR', leg * right], ['thighL', leg * (1 - right)], ['neck', up]];
};

/// Хвост веером: `n` перьев, `wide` — раствор.
export const tailFan = (out, { pts, n = 7, wide = 0.42, len, w = 0.75, kind, drop = 0.1, point = 0.2 }) => {
  const T = tails(pts), back = norm(sub(pts[pts.length - 1], pts[0]));
  // средние перья сверху
  for (const i of Array.from({ length: n }, (_, k) => k).sort((a, b) => abs(b - (n - 1) / 2) - abs(a - (n - 1) / 2))) {
    const a = ((i + 0.5) / n - 0.5) * 2, dir = norm(add(back, [1, 0, 0], a * wide)), lift = 0.16 * (1 - abs(a));
    plume(out, { at: add(pts[0], [a * 0.9, 0.5, lift - 0.12 * a * a]), dir: add(dir, [0, 0, -1], drop * a * a), up: [a * 0.35, 0, 1], len: len * (1 - 0.1 * a * a), wide: w, thick: 0.13, arch: 0.06, point, kind, n: i, bones: T.bones, N: 13 });
  }
};

// ---------------------------------------------------------------- краска

/// GLSL птиц: чешуя пера на гладком месте, лист пера, лапа, клюв. Цвета и узор — у каждой птицы свои.
export const FEATHERS = `
/// Ряды перьев как черепица: u — поперёк, v — вниз. Возвращает (до края своего пера, место в нём сверху вниз, номер).
/// Перо под точкой: (поперёк −1..1, вдоль 0..1, вид, номер).
vec4 quill(){float k=floor((aux.x+9.)*.5),id=floor(aux.y+.001);return vec4((aux.x+8.-2.*k)/.9,(aux.y-id)/.98,k,id);}
vec3 tiles(vec2 p){float r=floor(p.y);vec3 b=vec3(9.,0.,0.);
 for(int i=0;i<2;i++){float k=r-float(i),o=mod(k,2.)*.5,c=floor(p.x+o)+.5-o;vec2 d=vec2(p.x-c,p.y-k);float e=length(vec2(d.x*1.12,max(d.y-.62,0.)*.92))-.6+.05*sin(d.x*40.);if(d.y<0.)continue;if(e<0.){b=vec3(-e,d.y,k*7.+c);break;}}
 return b;}
/// Перья внахлёст: g.x — поперёк (шаг 1), g.y — вдоль. Верхний ряд лежит на нижнем. (до края своего пера, вдоль него 0..1.5, номер)
vec3 scales(vec2 g){float k=floor(g.y);vec3 b=vec3(0.);
 for(int i=0;i<2;i++){float w=k-float(i),e=mod(w,2.)*.5,c=floor(g.x+e)+.5-e,x=abs(g.x-c),y=g.y-w,tip=1.+.5*(1.-pow(2.*x,1.6));if(i==0||y<tip)b=vec3(min(tip-y,(.5-x)*1.3),y,w*7.+c);}
 return b;}
/// То же вокруг тулова: m перьев в кольце. Под крылом листам места нет.
vec3 flank(float m){return scales(vec2(atan(q.x,q.y-.3)*m/6.28318,(20.-q.z)/.95));}
/// Борозды бородок на листе пера: косые к стержню.
float barbs(float u,float t,float k){return noise(vec3((t*k-abs(u)*2.6)*3.,u*.8,floor(aux.y)*3.));}
void leg_(vec3 base,vec3 low){
 // чешуйки: поперечные щитки спереди, кожа по бокам
 c=base*(.88+.2*n1);float v=q.z<.62?length(q.xy-vec2(sign(q.x)*LEG.x,LEG.y))*2.7:q.z*3.1;
 float r=line(fract(v)-.5,.055)*ss(.05,.5,q.z<.62?n.z:n.y+.35);ink=max(ink,r*.55);c=mix(c,low,ss(.35,.75,noise(q*3.1))*.4);c*=1.+.1*ss(.3,.7,noise(q*6.));gloss=.18;fold=vec2(.16,.4);}
`;

// ---------------------------------------------------------------- оперение

/// Кольца пёрышек вокруг тела: `rows` — [высота, сколько, длина, полуширина, (от, до — доля круга от спины через правый бок)].
/// Сидят на поверхности `sdf`, смотрят вниз и чуть наружу (`lift`). `y` — ось тела, `rough` — разброс, `skip` — где не растут (под плечом).
export const ruff = (rows, sdf, bones, kind, { lift = 0.16, y = 0.5, rough = 1, point = 1, thick = 0.1, arch = 0.1, skip } = {}) => (out) => rows.forEach(([z, n, len, wide, from = 0, to = 1], r) => {
  for (let i = 0; i < n; i++) {
    const a = PI + (from + (to - from) * (i + 0.5 * (r % 2) + 0.12 * rough * sin(i * 7.1 + r * 3)) / n) * 2 * PI, { p, n: m } = onto(sdf, [sin(a) * 8, y + cos(a) * 8, z + 0.15 * rough * sin(i * 3.7 + r)], [0, y, z - 0.3]);
    if (skip && skip(abs(p[0]), p[1], p[2]) < 0.3) continue;
    const down = norm(add([0, 0, -1], m, m[2]));
    plume(out, { at: add(p, m, -0.05), dir: add(down, m, lift * (1 + 0.5 * (rough - 1) * sin(i * 5.3 + r))), up: m, len: len * (1 + 0.14 * rough * sin(i * 4.3 + r * 2.2)), wide: wide * (1 + 0.1 * sin(i * 9.7)), thick, arch, lean: 0.08 * rough * sin(i * 3.1 + r), point, root: 0.6, kind, n: r, bones: bones(p), N: 7, K: 8 });
  }
});
/// Перья крыла: шесть вееров маховых (`long` — [длина, полуширина] каждого) и черепица кроющих по рукаву
/// (`rows` — [поперёк рукава, длина, полуширина, вид, сколько]). Виды: 0 — маховые, 1 — вторые, 2 — мелкие.
export const quills = (W, arm, long, rows, old = 3) => (out) => {
  W.spots.forEach((q, i) => {
    const { k, at } = q, up = k.n.map((c) => -c), [len, wide] = long[i], bones = [[q.name + 'R', 1]], first = i < old ? 1 : 0;
    const put = (da, back, lift, l, w, kind, n, more) => plume(out, { at: add(add(at, W.aim(k, SET), back), up, lift), dir: W.aim(k, SET + da), up, len: l, wide: w, arch: 0.05, kind, n, bones, ...more });
    put(-0.13, 0.1, 0.02 + i * 0.012, len * 1.04, wide, first, i, { N: 13, thick: 0.12 });
    put(0.13, 0, -0.08 + i * 0.012, len * 0.96, wide, first, i, { N: 13, thick: 0.12 });
    put(-0.02, -0.1, 0.3, len * 0.66, wide * 1.12, 1, i + 1, { point: 0.15 });
    put(0.2, -0.15, 0.24, len * 0.6, wide * 1.05, 1, i + 2, { point: 0.15 });
    put(-0.12, -0.2, 0.5, len * 0.45, wide * 1.08, 2, i, { point: 0.1 });
    put(0.16, -0.25, 0.46, len * 0.42, wide * 1.02, 2, i + 3, { point: 0.1 });
  });
  // тыл кисти: перья от запястья к пальцам, без них лапа — варежка
  const { HAND } = W;
  for (const [f, list] of [[1.0, [-0.62, 0, 0.62]], [0.35, [-0.95, -0.32, 0.32, 0.9]], [-0.35, [-0.6, 0, 0.6]]]) for (const [j, e] of list.entries()) {
    const c = HAND.place([f, 0, e]), { p, n } = onto(HAND.sdf, add(c, HAND.N, -3), c);
    plume(out, { at: add(p, n, -0.1), dir: add(add(HAND.F, HAND.S, e * 0.16), n, 0.16), up: n, len: 1.75 - 0.1 * abs(e), wide: 0.5, thick: 0.09, arch: 0.08, point: 0.85, root: 0.3, kind: 2, n: j + 1, bones: [['handR', 1]], N: 9, K: 8 });
  }
  // корни утоплены в рукав, концы приподняты — виден только острый край
  rows.forEach(([back, len, wide, kind, count], r) => {
    for (let j = 0; j <= count + 1; j++) {
      const t = -0.23 + (j + (r % 2) * 0.5) * 0.27, first = t < 1, k = W.frame(first ? 'arm' : 'fore'), c = add(k.a, sub(k.b, k.a), first ? t : t - 1), up = k.n.map((e) => -e);
      const { p, n } = onto(arm, add(add(c, up, 3), k.s, back), add(c, k.s, back * 0.8));
      plume(out, { at: add(p, n, -0.16 + 0.03 * r), dir: add(W.aim(k, 0.42), n, 0.3), up: n, len, wide, thick: 0.1, arch: 0.12, point: 0.85, root: 0.3, kind: t < 0.12 ? 2 : kind, n: min(j + r, 9), bones: W.armBones(p), N: 11, K: 8 });
    }
  });
};

// ---------------------------------------------------------------- глаз

/// Глаз птицы смотрит вбок-вперёд: разрез — овал, срезанный бровью, повёрнут на `turn` от носа. `top: [a, b]` — край брови a + b·x.
/// Одна формула и для лепки (`slit`), и для краски (`glsl`): меньше нуля — открыто.
export function look({ at, r, turn, top, rx, rz, drop = 0 }) {
  const c = cos(turn), s = sin(turn);
  const local = (a, y, z) => [(a - at[0]) * c - (y - at[1]) * s, (a - at[0]) * s + (y - at[1]) * c, z - at[2]];
  const slit = (a, y, z) => { const [ex, ef, ez] = local(a, y, z); return max(ez - top[0] - top[1] * ex, (hypot(ex / rx, (ez - drop) / rz) - 1) * min(rx, rz), hypot(ex, ef, ez) - r - 0.4, 0.1 - ef); };
  /// Поднять веко шаром и прорезать: `d` — голова.
  const cut = (d, a, y, z) => { const e = hypot(a - at[0], y - at[1], z - at[2]); return max(-melt(-melt(d, e - r - 0.2, 0.4), slit(a, y, z), 0.1), r + 0.01 - e); };
  const g = (v) => (v < 0 ? `(${v.toFixed(3)})` : v.toFixed(3));
  return {
    slit, cut, ball: (x, y, z) => hypot(abs(x) - at[0], y - at[1], z - at[2]) - r,
    glsl: `const vec3 EYE=${v3(at)};
/// Место в осях глаза: вбок, вверх, наружу.
vec3 inEye(vec3 p){vec2 d=vec2(abs(p.x),p.y)-EYE.xy;return vec3(d.x*${g(c)}-d.y*${g(s)},p.z-EYE.z,d.x*${g(s)}+d.y*${g(c)});}
float slitTop(float x){return ${g(top[0])}+${g(top[1])}*x;}
float slit(vec3 p){vec3 e=inEye(p);return max(max(e.y-slitTop(e.x),(length(vec2(e.x/${g(rx)},(e.y-${g(drop)})/${g(rz)}))-1.)*${g(min(rx, rz))}),-e.z);}
`,
  };
}

// ---------------------------------------------------------------- для страницы (пишется в неё текстом)

/// Глазами птицы: сложенных крыльев не видно, поэтому кисти подняты в низ кадра и машут в такт шагу; бегом — хлопают.
/// Пока идёт рывок, прыжок или толчок и пока в крыле пистолет, поза обычная. `actor.free` ведёт `tune`.
export function ownWings(q, p, gun, a) {
  const o = { ...q }, m = a.move, f = a.fast * m, w = a.ph * TAU, b = sin(a.t * 2.3) * 0.08, free = (a.free ?? 1) * (1 - gun);
  a.mine = true; // `drive` знает, что кадр от первого лица
  for (const s of 'RL') {
    const k = sin(w) * (s === 'R' ? 1 : -1), beat = cos(w * 2);
    Object.assign(o, { ['A' + s + 'x']: 0.7 + 0.5 * f, ['A' + s + 'y']: 4.7 + 0.55 * k * m, ['A' + s + 'z']: 1.9 + b + 0.35 * k * m * (1 - f) + 0.75 * beat * f, ['p' + s + 'x']: 1, ['p' + s + 'y']: -0.3, ['p' + s + 'z']: -0.9, ['u' + s]: 1,
      ['f' + s + 'x']: -0.3 + 0.35 * f, ['f' + s + 'y']: 0.75, ['f' + s + 'z']: 0.65 - 0.35 * beat * f, ['n' + s + 'x']: -0.15, ['n' + s + 'y']: 0.6, ['n' + s + 'z']: -0.75, ['c' + s]: 0.14 - 0.1 * f });
  }
  return blend(q, o, free);
}
/// Плавно подвести `a[k]` к `to`.
export function near(a, k, to, r, dt) { a[k] = (a[k] ?? 0) + (to - (a[k] ?? 0)) * (1 - exp(-r * dt)); }
/// Крыло сложено вдоль бока, концом вниз-назад; `d` — чуть отвести.
export function fold(d = 0) {
  const o = {};
  for (const q of 'RL') Object.assign(o, { ['A' + q + 'x']: 0.45, ['A' + q + 'y']: -3.3 + d, ['A' + q + 'z']: -3.8 + d * 0.5, ['p' + q + 'x']: 0.3, ['p' + q + 'y']: -0.8, ['p' + q + 'z']: 0.6,
    ['u' + q]: 1, ['f' + q + 'x']: -0.12, ['f' + q + 'y']: -0.74, ['f' + q + 'z']: -0.66, ['n' + q + 'x']: -1, ['n' + q + 'y']: 0.1, ['n' + q + 'z']: 0.05, ['c' + q]: 0.04 });
  return o;
}
