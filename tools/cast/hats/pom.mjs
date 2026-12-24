// Шапка с помпоном: красная вязка столбиками, кремовый зигзаг, широкий отворот в резинку, лохматый помпон.
import { max, min, abs, hypot, sin, cos, atan2, sqrt, egg, tuft, tufts, add, sub, cross, norm, step, only, headgear } from '../kit.mjs';

const COLS = 28, RIBS = 30, POM = [0, -0.15, 6.35];
const wild = (i, k = 1) => sin(i * 12.9898 * k + k * 4.1);
/// Колпак: столбики пухлые, к макушке стянуты через один.
const cap = (x, y, z) => {
  const a = atan2(x, y), r = hypot(x, y), top = step(3.2, 1.6, r);
  const rib = abs(sin(a * COLS / 2)) ** 0.6 * 0.17 * step(0.5, 1.8, r) * (1 - top) + abs(sin(a * COLS / 4)) ** 0.6 * 0.26 * step(0.25, 1.4, r) * top;
  // чуть осел назад и примялся
  const d = egg(x, y + 0.05 * z, z, 0, 0, 1.0, 4.35, 4.45, 4.0) - rib + 0.1 * sin(a * 3 + 1) * step(1.6, 2.6, z) * step(4.6, 3.6, z);
  // ниже — отворот, внутри сплошная: макушка примята под свод
  return max(d, 1.35 - z);
};
/// Отворот: валик в резинку, под ним выглядывает красная изнанка.
const cuff = (x, y, z) => {
  const a = atan2(x, y), r = hypot(x, y), rib = 0.2 * abs(sin(a * RIBS / 2)) ** 0.65, w = 0.05 * sin(a * 5);
  return hypot(max(abs(r - 4.35 - 0.03 * z) - 0.12, 0), max(abs(z - 0.98 - w) - 0.52, 0)) - 0.36 - rib * step(3.9, 4.6, r);
};
const hem = (x, y, z) => { const r = hypot(x, y); return hypot(max(abs(r - 4.2) - 0.1, 0), max(abs(z + 0.05) - 0.12, 0)) - 0.2 - 0.09 * abs(sin(atan2(x, y) * RIBS / 2)) ** 0.7; };

/// Помпон: пряди расходятся от макушки, каждая чуть вразнобой.
const YARN = Array.from({ length: 110 }, (_, i) => {
  const h = 1 - (i + 0.5) / 110 * 2, a = i * 2.39996, s = sqrt(1 - h * h), n = [s * cos(a), s * sin(a), h], u = [-sin(a), cos(a), 0], v = cross(n, u), w = 0.75 * wild(i, 3), t = add(v.map((c) => -c * cos(w)), u, sin(w));
  const R = 1.86 + 0.1 * wild(i, 7), at = (k, j) => add(add(POM, n, R * k), t, j);
  return tuft(at(0.72, -0.35), at(1.0, -0.02), at(1.13, 0.5), 0.36, 0.05);
});
const pom = (x, y, z) => tufts(x, y, z, YARN, egg(x, y, z, ...POM, 1.7, 1.7, 1.65), 0.14);
const pomFlow = (p) => { let near = 1e9, v; for (const s of YARN) { const d = hypot(...sub(p, s.p[3])); if (d < near) { near = d; v = sub(s.p[4], s.p[1]); } } return norm(v); };

export default {
  key: 'pom', name: 'Шапка с помпоном',
  rig: headgear([{ name: 'pom', at: [0, -0.1, 4.7] }]),
  parts: [
    { name: 'колпак', mat: 0, sdf: cap, lo: [-5, -5.2, 1], hi: [5, 5, 5.6], cell: 0.24, bones: only('hat') },
    { name: 'отворот', mat: 1, sdf: cuff, lo: [-5.4, -5.4, -0.3], hi: [5.4, 5.4, 2.2], cell: 0.24, bones: only('hat') },
    { name: 'изнанка', mat: 2, sdf: hem, lo: [-4.9, -4.9, -0.6], hi: [4.9, 4.9, 0.5], cell: 0.3, bones: only('hat') },
    { name: 'помпон', mat: 3, sdf: pom, lo: [-2.6, -2.8, 3.8], hi: [2.6, 2.5, 8.9], cell: 0.175, bones: only('pom'), flow: pomFlow },
  ],
  glsl: {
    common: '', furry: [3], pen: 'float pen(vec3 r,int m,float w){return w;}',
    paint: `
/// Петли: галочки вдоль столбика. u — поперёк него (-1..1), t — ряд.
float loops(float u,float t){return line(abs(fract(t+abs(u)*.55)-.5),.1)*step(abs(u),.93);}
bool paint(){
 if(mat>3)return false;
 float a=atan(q.x,q.y),r=length(q.xy);vec3 red=C(0xb9301f),cream=C(0xf3e3c2);
 if(mat==0){
  // зигзаг вывязан по петлям: ступеньками в полстолбика
  float k=a*${COLS}./2./PI,u=fract(k)*2.-1.,row=.2,m=abs(mod(floor(k*2.)+.5,8.)-4.)-2.,z=(floor(q.z/row+abs(u)*.55)+.5)*row;
  c=mix(red,cream,step(abs(z-3.12-m*.36),.35));
  c*=mix(1.,.74,loops(u,q.z/.27)*ss(1.2,2.2,r));ink=max(ink,line(abs(u)-1.,.09)*ss(2.4,3.2,r)*.85);
 }else if(mat==1){
  float u=fract(a*${RIBS}./2./PI)*2.-1.;c=cream*mix(vec3(.95,.86,.8),vec3(1.),ss(.0,.9,q.z));
  c*=mix(1.,.86,loops(u,q.z/.27));ink=max(ink,line(abs(u)-1.,.1)*step(4.3,r));
 }else if(mat==2){c=red*.85;ink=max(ink,line(fract(a*${RIBS}./2./PI+.5)-.5,.06));}
 else{coat(17.,7.);float d=length(q-vec3(${POM.map((c) => c.toFixed(2))}));c=mix(C(0xd3b688),C(0xf8ebcf),ss(1.45,1.85,d+(h-.5)*.3));strands();fold=vec2(.32,.7);foldH=.35;foldK=.75;ao=mix(ao,1.,.45);return true;}
 c*=.86+.16*n1+.12*n2;fold=vec2(.12,.34);ridge=1.2;soft=.5;rimT=.08;return true;}
`,
  },
  page: {
    sit: { up: 0.15, room: [3.75, 3.2, 2.4, 0] },
    /// Помпон кивает на шаге и отстаёт на повороте.
    swing: (name, d, a) => { const run = min(a.speed / 40, 1.2); return [d[0] * 0.75 + 0.12 * run + sin(a.t * (2 + 16 * run)) * (0.02 + 0.09 * run), d[1] * 0.8]; },
  },
};
