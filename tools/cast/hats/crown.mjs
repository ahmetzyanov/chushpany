// Корона: вырезана ножницами из жёлтой консервной банки — острые светлые зубцы, рёбра жёсткости, ржавчина, рваный низ.
import { max, abs, hypot, sin, cos, exp, PI, step, only, headgear } from '../kit.mjs';
import { lathe } from './bucket.mjs';

const N = 9, STEP = 2 * PI / N;
/// Зубцы: высота края под углом `a`; передний чуть выше остальных.
const HIGH = [4.5, 4.0, 4.15, 3.85, 4.1, 4.05, 3.9, 4.2, 3.95], LOWS = [2.0, 2.15, 1.95, 2.2, 2.05, 2.1, 1.95, 2.15, 2.05];
const top = (a) => { const u = ((a / STEP) % N + N) % N, i = Math.floor(u), f = u - i, lo = LOWS[i]; return f < 0.5 ? HIGH[i] + (lo - HIGH[i]) * f * 2 : lo + (HIGH[(i + 1) % N] - lo) * (f * 2 - 1); };
/// Низ рваный: волна и вырванные куски [угол, глубина, размах].
const RIPS = [[-0.42, 0.42, 0.13], [0.38, 0.5, 0.1], [1.7, 0.4, 0.16], [2.75, 0.55, 0.12], [-2.2, 0.45, 0.14], [-1.3, 0.3, 0.1]];
const low = (a) => -0.12 + 0.05 * sin(a * 7) + RIPS.reduce((s, [b, h, w]) => s + h * max(1 - abs(Math.atan2(sin(a - b), cos(a - b))) / w, 0) ** 0.7, 0);
/// Банка: рёбра жёсткости, кверху расходится, зубцы чуть отогнуты.
const wide = (z) => 4.02 + 0.035 * max(z, 0) + 0.05 * max(z - 1.9, 0) ** 1.6 + [0.75, 1.15, 1.55].reduce((s, h) => s + 0.09 * exp(-(((z - h) / 0.11) ** 2)), 0);
const T = 0.17, ROWS = 26;
const ring = (a) => {
  const t = top(a), b = low(a), z = (k) => b + (t - b) * k, up = Array.from({ length: ROWS + 1 }, (_, i) => z(i / ROWS));
  // снаружи сверху вниз, изнутри снизу вверх; у краёв фаска
  const mid = (h) => wide(h) - T / 2;
  return [[mid(t) + 0.04, t], ...up.toReversed().map((h, i) => [wide(h), i ? (i === ROWS ? h + 0.05 : h) : h - 0.09]), [mid(b), b], ...up.map((h, i) => [wide(h) - T, i ? (i === ROWS ? h - 0.09 : h) : h + 0.05]), [mid(t) - 0.04, t]];
};
/// Развёртка края: сколько до него по жести.
const rim = ([x, y, z]) => (top(Math.atan2(x, y)) - z) * 0.6;

export default {
  key: 'crown', name: 'Корона из банки',
  rig: headgear(),
  parts: [
    { name: 'банка', mat: 0, mesh: () => lathe(N * 16, ring, true), aux: (p) => [rim(p), hypot(p[0], p[1]) - wide(p[2]) + T / 2], bones: only('hat') },
  ],
  glsl: {
    common: '', furry: [], pen: 'float pen(vec3 r,int m,float w){return w;}',
    paint: `
float dots(vec2 p,float t){p=mat2(.7,.7,-.7,.7)*p;return 1.-cut(length(fract(p)-.5)-.62*sqrt(clamp(t,0.,1.)));}
bool paint(){
 if(mat!=0)return false;
 float a=atan(q.x,q.y),big=noise(q*.8+3.),mid=noise(q*2.2),fine=noise(q*6.5);vec2 p=vec2(a*4.2,q.z);vec3 light=C(0xfff0cc);
 if(aux.y<0.){ // изнанка: серо-синий металл, жёлтые отсветы
  float g=ss(.45,.62,noise(vec3(a*2.2,1.,4.))+.12*(n2-.5));
  c=mix(C(0x5d7480),C(0xd99a26),g)*(.85+.25*n1);
  ink=max(ink,dots(p*5.5,.62-.26*q.z+.5*(big-.5))*.85);ink=max(ink,line(fract((q.z-.95)/.4)-.5,.07)*step(.55,q.z)*step(q.z,1.75)*.6);
 }else{
  c=C(0xeaa417)*(.88+.18*n1+.08*n2);
  // блики поперёк рёбер и тени под ними
  float rib=fract((q.z-.55)/.4),in_=step(.55,q.z)*step(q.z,1.75),u=a-.12*q.z,shine=1.-cut(abs(fract(u/1.257+.62)-.5)*1.257*4.2-.26-.3*(fine-.5))+(1.-cut(abs(fract(u/1.257+.5)-.5)*1.257*4.2-.07));
  c=mix(c,light,max(line(rib-.62,.1)*in_*step(.35,noise(vec3(a*6.,q.z*2.,1.))),min(shine,1.)*.85)*.9);
  ink=max(ink,line(rib-.02,.09)*in_*step(.3,noise(vec3(a*5.,q.z*3.,7.)))*.8);
  c=mix(c,C(0x5f7681),cut(noise(vec3(a*2.6,q.z*3.5,11.))-.66)*in_*.85);
  ink=max(ink,dots(p*5.5,.55*ss(.5,.75,big)+.35*ss(.9,-.1,q.z)-.18)*.7);
  // ржавчина: потёки от вырезов между зубцами и пятна у рваного низа
  float e=mid*.5+fine*.25+ss(.75,-.05,q.z)*.36-.74;
  for(int i=0;i<4;i++){vec3 k=vec3[4](vec3(.35,1.5,.3),vec3(1.05,.9,.2),vec3(2.44,1.6,.3),vec3(-1.75,1.2,.26))[i];
   float t=(2.5-q.z)/k.y,d=atan(sin(a-k.x),cos(a-k.x))*4.2+.35*(noise(vec3(q.z*2.6,float(i),5.))-.5);if(t>0.)e=max(e,k.z*(1.-t*t*.8)*(.55+.9*fine)-abs(d)-.3*max(t-.8,0.));}
  c=mix(c,mix(C(0xb8482a),C(0x74301c),ss(.5,.65,fine)),cut(e));ink=max(ink,line(e,.012)*.6);
 }
 // резаный край: светлый кант и тушь под ним
 c=mix(c,light,cut(.17-aux.x));ink=max(ink,line(aux.x-.2,.04)*.9);
 gloss=.35;rimK=.7;return true;}
`,
  },
  page: { sit: { up: 0.1, room: [3.68, 3.4, 3, 2.9] } },
};
