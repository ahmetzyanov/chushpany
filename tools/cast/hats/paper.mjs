// Кулёк из газеты: сложенный треугольник, вокруг — поднятый отворот-лодочка, колонки строчек, серые картинки.
// Бумага плоская и с острыми сгибами, поэтому не лепится, а складывается из листов: каждый лист — сетка f(u, v).
import { min, sin, cos, PI, mix, add, sub, cross, dot, norm, only, headgear } from '../kit.mjs';

/// К краям листа сетка гуще: сгиб острый.
const ease = (t) => 0.5 - 0.5 * cos(PI * t);
const TOP = 7, A = 6, B = 4.75, WA = 6.35, WB = 4.9, THICK = 0.15;
/// Листы → сетка. `out` — примерно куда смотрит лицо листа в этом месте, `dim` — 1 у изнанки.
const fold = (...sheets) => () => {
  const pos = [], nor = [], index = [];
  for (const [f, nu, nv, out, dim = 0] of sheets) {
    const base = pos.length, e = 1e-3, n = (u, v) => { const c = norm(cross(sub(f(min(u + e, 1), v), f(u - (u + e > 1 ? e : 0), v)), sub(f(u, min(v + e, 1)), f(u, v - (v + e > 1 ? e : 0))))); return dot(c, out(f(u, v))) < 0 ? c.map((k) => -k) : c; };
    for (let j = 0; j <= nv; j++) for (let i = 0; i <= nu; i++) { const u = nu > 1 ? ease(i / nu) : i, v = nv > 1 ? ease(j / nv) : j; pos.push(Object.assign(f(u, v), { dim })); nor.push(n(u, v)); }
    for (let j = 0; j < nv; j++) for (let i = 0; i < nu; i++) {
      const a = base + j * (nu + 1) + i, b = a + 1, c = a + nu + 1, d = c + 1, way = dot(cross(sub(pos[b], pos[a]), sub(pos[c], pos[a])), nor[a]) > 0;
      index.push(...(way ? [a, b, d, a, d, c] : [a, d, b, a, c, d]));
    }
  }
  // на общих краях листов нормаль одна: контур не рвётся
  const seams = new Map();
  pos.forEach((p, i) => { const k = p.map((c) => Math.round(c * 200)); seams.set(k + '', [...(seams.get(k + '') ?? []), i]); });
  for (const at of seams.values()) if (at.length > 1) { const n = norm(at.reduce((a, i) => add(a, nor[i]), [0, 0, 0])); for (const i of at) nor[i] = n; }
  return { pos, nor, index };
};

/// Грань шатра: от сгиба посередине (u = 0) к острому концу, от вершины вниз. Чуть надута и помята.
const face = (sx, sy) => [(u, v) => {
  const s = mix(0.012, 0.94, v), bump = 0.16 * sin(u * PI) * sin(v * 9 + u * 5 + sx + sy * 2) * v;
  return [sx * A * s * u, sy * (B * s * (1 - u) * (1 + (0.4 + 0.35 * s) * u) + bump), TOP * (1 - s)];
}, 12, 16, () => [sx * 0.5, sy, 0.6]];
/// Отворот: t — вдоль (-1..1), w — высота, `k` — насколько внутрь. Края чуть врозь, концы вздёрнуты, верх неровный.
const LOW = -0.2, HIGH = 1.85;
const rim = (sy, t, w, k = 0) => {
  const s = (1 + 0.03 * w) * (1 - k / WB), x = WA * s * t, high = (w - LOW) / (HIGH - LOW);
  return [x, sy * (WB * s * (1 - t * t) + 0.07 * sin(t * 13 + 1) * sin(high * 5) * (1 - t * t)), w + 0.55 * t * t + 0.05 * sin(t * 17 + sy) * high];
};
const outward = (sy) => (p) => [p[0] * 0.4, sy * 3, 0], inward = (sy) => (p) => [-p[0] * 0.4, -sy * 3, 0], both = (f) => [f(1), f(-1)];
/// Подвёрнутый угол поверх отворота: справа спереди, слева сзади, край косой.
const slant = (sy, w) => sy * (0.28 + 0.12 * (w - 0.8));
const lap = (sy) => [(u, v) => { const w = mix(LOW - 0.02, HIGH + 0.03, v); return rim(sy, mix(slant(sy, w), sy, u), w, -0.12 * (1 - u ** 8)); }, 16, 5, outward(sy)];
const lapEdge = (sy) => [(u, v) => { const w = mix(LOW - 0.02, HIGH + 0.03, v); return rim(sy, slant(sy, w), w, -0.12 * u); }, 1, 5, () => [-sy, 0, 0]];

export default {
  key: 'paper', name: 'Кулёк из газеты',
  rig: headgear(),
  parts: [
    { name: 'шатёр', mat: 0, mesh: fold(face(1, 1), face(-1, 1), face(1, -1), face(-1, -1)), bones: only('hat') },
    { name: 'отворот', mat: 1, mesh: fold(
      ...both((s) => [(u, v) => rim(s, u * 2 - 1, mix(LOW, HIGH, v)), 32, 6, outward(s)]),
      ...both((s) => [(u, v) => rim(s, u * 2 - 1, HIGH, v * THICK), 32, 1, () => [0, 0, 1]]),
      ...both((s) => [(u, v) => rim(s, u * 2 - 1, LOW, v * THICK), 32, 1, () => [0, 0, -1]]),
      ...both(lap), ...both(lapEdge),
      ...both((s) => [(u, v) => rim(s, u * 2 - 1, mix(LOW, HIGH, v), THICK), 32, 6, inward(s), 1]),
      ...both((s) => [(u, v) => { const [x, y, z] = rim(s, u * 2 - 1, 1.2, THICK); return [x * mix(0.5, 1, v), y * mix(0.5, 1, v), z]; }, 32, 1, () => [0, 0, 1], 1])), bones: only('hat'), aux: (p) => [p.dim, 0] },
  ],
  glsl: {
    common: '', furry: [], pen: 'float pen(vec3 r,int m,float w){return w*.95;}',
    paint: `
/// Полоса газеты: p — место на листе. Клетки — заголовок, картинка или строчки разной длины.
void news(vec2 p,float seed){
 vec2 g=vec2(1.75,1.32),k=floor(p/g),u=(p-k*g);k+=seed;float w=hash(vec3(k,3.)),in_=step(.1,u.y)*step(u.y,g.y-.1);
 vec3 grey=C(0x7f8890);u.x-=.12;float wide=g.x-.24;in_*=step(0.,u.x);
 if(w<.17){ // картинка: пятна в растре, рамка
  float b=step(u.x,wide)*in_,t=noise(vec3(p*1.6,seed))*.7+noise(vec3(p*4.,seed))*.3;
  float dot_=length(fract(mat2(.8,.6,-.6,.8)*p*9.)-.5);
  c=mix(c,mix(C(0xb4bab8),C(0x4f5b66),1.-ss(.0,.09,dot_-ss(.3,.7,t)*.62)),b);
  ink=max(ink,b*.8*(1.-step(.03,min(min(u.x,wide-u.x),min(u.y-.1,g.y-.1-u.y)))));
 }else{
  float big=step(w,.36),t=(u.y-.1)/(g.y-.2)*(big>.5?3.:5.),row=floor(t),len=wide*(.6+.4*hash(vec3(k*7.+row,1.)));
  if(big>.5&&row<.5)len=0.;
  float bar=line(abs(fract(t)-.5),big>.5?.27:.2)*step(u.x,len)*in_*step(.08,fract(u.x*(big>.5?.9:1.1)+hash(vec3(row,k)))); // просветы — слова
  c=mix(c,big>.5?C(0x4b4f55):grey,bar*.9);
 }
}
bool paint(){
 if(mat>1)return false;
 c=mix(C(0xead9b6),C(0xf6ebd3),ss(.25,.7,n1))*(.95+.08*n2);float x=q.x,side=q.y>0.?x:-x;
 float f=noise(q*.9+4.)-.5; // заломы
 if(mat==0){
  float m=sign(side)*.42;news(mat2(cos(m),sin(m),-sin(m),cos(m))*vec2(side,q.z)*1.12+20.,q.y>0.?step(0.,side)*5.:11.+step(0.,side)*3.);
  ink=max(ink,line(x,.05));ink=max(ink,line(f+.03*noise(q*4.),.004)*.5*step(q.z,5.6));c*=1.-.14*step(0.,side);
  c*=mix(vec3(.55,.5,.56),vec3(1.),ss(-.1,.5,q.z-1.75-.55*x*x/40.)); // от отворота тень
 }else if(aux.x>.5)c*=mix(vec3(.36,.32,.38),vec3(.86,.82,.82),ss(.5,1.9,q.z-.55*x*x/40.));
 else{
  float w=q.z-.55*x*x/40.,l=side-${(WA).toFixed(2)}*(.28+.12*(w-.8));
  news(vec2(side*.98+30.+step(0.,l)*.7,(w+.2)*1.14+step(0.,l)*.4),q.y>0.?0.:7.);
  c*=mix(vec3(.82,.78,.82),vec3(1.),max(ss(0.,-.03,l),ss(0.,.5,l)));
  ink=max(ink,line(l,.045));ink=max(ink,line(side+3.4+.5*w,.018)*.5);ink=max(ink,line(f+.03*noise(q*4.),.003)*.4);
 }
 n=normalize(n+.3*(vec3(noise(q*.8),noise(q*.8+5.),noise(q*.8+9.))-.5)); // бумага мятая
 ridge=0.;soft=.25;rimT=.1;rimK=.7;return true;}
`,
  },
  page: { sit: { up: 0.1, room: [3.7, 5.0, 1.15, 0] } },
};
