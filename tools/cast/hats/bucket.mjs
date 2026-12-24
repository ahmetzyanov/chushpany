// Ведро: перевёрнутое, жестяное, мятое и ржавое; дужка с красной ручкой лежит на загривке и подпрыгивает.
import { max, min, abs, hypot, sin, cos, exp, PI, melt, cone, only, cross, sub, add, norm, clamp, headgear } from '../kit.mjs';

/// Точёное: `ring(угол)` — черта [радиус, высота] сверху по наружной стороне вниз и обратно изнутри; `round` — черта замкнута; `put` — сдвинуть точку.
export function lathe(cols, ring, round, put = (...p) => p) {
  const pos = [], index = [], rows = ring(0).length;
  for (let i = 0; i < cols; i++) { const a = i / cols * 2 * PI; for (const [r, z] of ring(a)) pos.push(put(r * sin(a), r * cos(a), z)); }
  const nor = pos.map(() => [0, 0, 0]), at = (i, k) => (i % cols) * rows + k % rows;
  for (let i = 0; i < cols; i++) for (let k = 0; k < rows - !round; k++)
    for (const t of [[at(i, k), at(i + 1, k), at(i, k + 1)], [at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)]]) {
      const [p, q, s] = t.map((j) => pos[j]), n = cross(sub(q, p), sub(s, p));
      if (hypot(...n) < 1e-7) continue;
      index.push(...t);
      for (const j of t) nor[j] = add(nor[j], n);
    }
  return { pos, nor: nor.map((n) => (hypot(...n) ? norm(n) : [0, 0, 1])), index };
}

const TOP = 5.9, LOW = 4.12, wall = (z) => LOW - 0.19 * z;
/// Вмятины: [угол, высота, глубина, размах].
const DENTS = [[0.75, 3.7, 0.26, 0.42], [-2.5, 2.9, 0.24, 0.5], [2.1, 4.4, 0.2, 0.35], [-1.1, 4.6, 0.16, 0.3]];
const dented = (a, z) => DENTS.reduce((s, [b, h, k, w]) => { const d = Math.atan2(sin(a - b), cos(a - b)); return s + k * exp(-((d / w) ** 2) - (((z - h) / 1.0) ** 2)); }, 0);
const arc = (r, z, R, from, to, n) => Array.from({ length: n + 1 }, (_, i) => { const t = from + (to - from) * i / n; return [r + R * cos(t), z + R * sin(t)]; });
const RIB = 0.95;
const side = [
  [0, TOP - 0.42], [1.3, TOP - 0.4], [2.35, TOP - 0.42], [2.6, TOP - 0.36], ...arc(2.88, TOP - 0.02, 0.17, PI, -0.3, 6),
  ...Array.from({ length: 13 }, (_, i) => [0, TOP - 0.3 - i * (TOP - 0.3 - RIB - 0.3) / 12]).map(([, z]) => [wall(z), z]),
  ...arc(wall(RIB) - 0.02, RIB, 0.2, 1.2, -1.2, 6), [wall(0.6), 0.6], [wall(0.35), 0.35], ...arc(LOW + 0.06, 0.06, 0.2, 1.3, -2.8, 9),
  [LOW - 0.2, 0.3], [wall(2) - 0.18, 2], [wall(4.9) - 0.18, 4.9], [2.6, TOP - 0.6], [0, TOP - 0.6],
];
const ring = (a) => side.map(([r, z]) => [r < 2.7 && z > 5 || z < RIB + 0.3 ? r : r - dented(a, z), z]);

const REACH = 5.7, DROP = 0.3;
/// Ушко: бляха с дыркой, наклёпанная на бок.
const lug = (x, y, z) => {
  const plate = hypot(max(abs(y) - 0.4, abs(z - RIB - 0.25) - 0.6, 0), max(abs(x - 3.98) - 0.12, 0)) - 0.08;
  return melt(plate, hypot(hypot(y, z - RIB) - 0.32, max(abs(x - 4.38) - 0.06, 0)) - 0.15, 0.08);
};
/// Дужка по правой половине: от ушка назад и чуть вниз.
const BOW = Array.from({ length: 13 }, (_, i) => { const t = i / 12 * PI / 2, l = REACH * sin(t) ** 0.8; return [4.66 * cos(t) ** 0.75, -l * cos(DROP), RIB - l * sin(DROP)]; });
const bow = (x, y, z) => {
  x = abs(x);
  let d = cone(x, y, z, [4.2, 0, RIB], BOW[0], 0.13, 0.13);
  for (let i = 0; i < 12; i++) d = min(d, cone(x, y, z, BOW[i], BOW[i + 1], 0.13, 0.13));
  return d;
};
const GRIP = BOW[12];
const grip = (x, y, z) => { const r = hypot(y - GRIP[1], z - GRIP[2]), u = abs(x); return hypot(max(r - 0.36 - 0.07 * cos(u * 1.3) + 0.06 * exp(-(((u - 1.25) / 0.07) ** 2)), 0), max(u - 1.5, 0)) - 0.08; };

export default {
  key: 'bucket', name: 'Ведро',
  rig: headgear([{ name: 'handle', at: [0, 0, RIB] }]),
  parts: [
    { name: 'ведро', mat: 0, mesh: () => lathe(96, ring), aux: (p) => [hypot(p[0], p[1]) - wall(p[2]) + dented(Math.atan2(p[0], p[1]), p[2]), 0], bones: only('hat') },
    { name: 'ушки', mat: 1, twin: true, sdf: lug, lo: [3.6, -0.9, 0.1], hi: [5, 0.9, 2.2], cell: 0.08, bones: only('hat') },
    { name: 'дужка', mat: 2, sdf: bow, lo: [-5.1, -6, -1.3], hi: [5.1, 0.4, 1.3], cell: 0.09, bones: only('handle') },
    { name: 'ручка', mat: 3, sdf: grip, lo: [-1.8, -6.2, -1.5], hi: [1.8, -4.7, 0], cell: 0.1, bones: only('handle') },
  ],
  glsl: {
    common: '', furry: [], pen: 'float pen(vec3 r,int m,float w){return m==2?w*.8:w;}',
    paint: `
/// Растр: точки тем крупнее, чем больше t.
float dots(vec2 p,float t){p=mat2(.7,.7,-.7,.7)*p;return 1.-cut(length(fract(p)-.5)-.62*sqrt(clamp(t,0.,1.)));}
bool paint(){
 vec3 light=C(0xf1e3c2);
 if(mat==2){c=mix(C(0xb9b7a6),light,ss(.2,.7,n.z))*(.9+.2*n1);gloss=.8;return true;}
 if(mat==1){c=C(0x93a4a8)*(.85+.25*n1);ink=max(ink,1.-cut(length(vec2(abs(q.y)-.27,q.z-1.62))-.08));gloss=.6;return true;}
 if(mat==3){c=C(0xd2482a)*(.88+.2*noise(q*vec3(1.5,9.,9.)));ink=max(ink,line(abs(q.x)-1.2,.045));gloss=.5;return true;}
 if(mat!=0)return false;
 float a=atan(q.x,q.y),r=length(q.xy);vec2 p=vec2(a*3.6,q.z);
 float big=noise(vec3(q*.75)),mid=noise(q*2.1+5.),fine=noise(q*6.5);
 c=C(0x587480)*(.84+.22*n1+.1*n2);
 bool in_=aux.x<-.1&&q.z<5.35;if(in_){c=C(0x2b3942);return true;}
 bool lid=q.z>5.3&&r<2.72;
 if(lid){c=mix(C(0x86a0a8),C(0x5d7884),ss(-1.5,1.5,q.x+q.y+n1));ink=max(ink,dots(q.xy*5.,.5-.22*(q.x+q.y)-.3*n1)*.75);ink=max(ink,line(r-2.5,.05)*.7);
  c=mix(c,light,line(q.x-.7*q.y+.3,.22+.2*(n1-.5))*.75*step(r,2.2));}
 else{
  // блики: широкая полоса и тонкая рядом, края рваные
  float s=0.,k=0.;for(int i=0;i<4;i++){float b=float(i)*1.5708-.52+.3*sin(float(i)*2.),d=(atan(sin(a-b),cos(a-b)))*3.6+.12*(noise(vec3(q.z*3.,float(i),1.))-.5);
   s=max(s,max(1.-cut(abs(d)-.2-.05*n2),1.-cut(abs(d-.55)-.06)));k=max(k,1.-cut(abs(d+.1)-.75));}
  float tone=ss(.1,1.,abs(fract((a+.52)/1.5708)-.5)*-2.+1.);
  c=mix(c,C(0x9db3b6),k*.6);c=mix(c,light,s*step(.28,fine)*.95);
  ink=max(ink,dots(p*6.2,(tone*.6-.24+.5*(big-.5)))*.8*(1.-k));
 }
 // ржавчина: пятна от краёв и потёки вниз
 float near=max(ss(3.6,5.7,q.z),max(ss(1.9,.9,q.z),0.))*.2+.13*ss(.7,.2,abs(abs(a)-1.57)),drip=noise(vec3(a*7.,q.z*.7,3.))*.3,e=big*.5+mid*.34+fine*.16+near+drip*.4-(lid?.87:.875);
 c=mix(c,mix(C(0xb9502a),C(0x7c3520),ss(.45,.6,fine)),cut(e));ink=max(ink,line(e,.012)*.55);
 float speck=noise(q*4.3+9.);c=mix(c,C(0xa84a28),cut(speck-.89));
 // светлый кант дна и обода
 float edge=max(ss(5.66,5.72,q.z)*ss(2.68,2.74,r),max(1.-cut(q.z-.22),1.-cut(abs(q.z-.95)-.1)));
 c=mix(c,light*(.86+.2*n2),edge*step(.3,noise(q*3.)+.12)*.95);
 ink=max(ink,max(line(q.z-.29,.04),max(line(q.z-1.19,.035),line(q.z-.72,.035))));
 if(!lid)ink=max(ink,line(q.z-5.62,.04));
 // шов вдоль затылка
 float seam=abs(abs(a)-PI)*r;if(!lid){ink=max(ink,line(seam-.16,.03)*step(1.2,q.z)*step(q.z,5.6));c=mix(c,C(0x9db3b6),(1.-cut(seam-.12))*step(1.2,q.z)*.7);}
 gloss=.35;rimK=.8;return true;}
`,
  },
  page: {
    sit: { up: -0.05, room: [3.6, 4.4, 2.3, 0] },
    /// Дужка лежит на загривке: вниз ей некуда, от толчка подлетает; на бегу её треплет.
    swing(name, d, actor) { const run = clamp(actor.speed / 40, 0, 1); return [-abs(d[0]) * 1.3 - run * (0.16 + 0.1 * sin(actor.t * 19)), clamp(d[1] * 0.12, -0.06, 0.06)]; },
  },
};
