// Восьмиклинка: пухлый твидовый блин в ёлочку, восемь клиньев, пуговка, короткий козырёк.
import { max, min, abs, hypot, sin, cos, atan2, PI, melt, carve, egg, only, step, headgear } from '../kit.mjs';

const R = 4;
/// Клинья надуты между швами.
const dome = (x, y, z) => {
  const a = atan2(x, y), r = hypot(x, y), puff = 0.2 * abs(sin(a * 4)) ** 0.7 * step(0.6, 3.2, r);
  let d = egg(x, y - 0.15, z - 0.05 * y, 0, -0.25, 1.85, 5.15, 5.2, 1.75) - puff;
  // складка: твид провис на околыш сзади и по бокам
  d -= 0.1 * sin(a * 9 + 1.7 * sin(a * 3)) * Math.exp(-(((z - 0.75) / 0.5) ** 2));
  const band = hypot(max(abs(r - R - 0.02) - 0.1, 0), max(abs(z - 0.3) - 0.42, 0)) - 0.12;
  d = carve(d, max(r - R + 0.05, z - 2.2), 0.3);
  return melt(d, band, 0.22);
};
/// Козырёк: выгнут поперёк и смотрит чуть вниз.
const visor = (x, y, z) => {
  const top = 0.42 - 0.062 * x * x - 0.2 * (y - 3.6) - 0.03 * (y - 3.6) ** 2, edge = (hypot(x / 3.35, (y - 3.0) / 3.7) - 1) * 3.3;
  return hypot(max(edge + 0.14, 0), max(abs(z - top) * 0.86 - 0.02, 0)) - 0.14 + max(0, R - 0.35 - hypot(x, y));
};
const button = (x, y, z) => egg(x, y, z, 0, -0.15, 3.72, 0.52, 0.52, 0.3);

export default {
  key: 'vos', name: 'Восьмиклинка',
  rig: headgear(),
  parts: [
    { name: 'колпак', mat: 0, sdf: dome, lo: [-5.8, -5.9, -0.6], hi: [5.8, 5.6, 4.1], cell: 0.15, bones: only('hat') },
    { name: 'козырёк', mat: 1, sdf: visor, lo: [-3.8, 1.2, -1.8], hi: [3.8, 7.1, 1], cell: 0.11, bones: only('hat') },
    { name: 'пуговка', mat: 0, sdf: button, lo: [-0.8, -0.9, 3.2], hi: [0.8, 0.6, 4.2], cell: 0.09, bones: only('hat') },
  ],
  glsl: {
    common: '', furry: [], pen: 'float pen(vec3 r,int m,float w){return w;}',
    paint: `
/// Ёлочка: столбики косых штрихов, соседние наклонены навстречу. p — место на ткани.
float tweed(vec2 p){float k=floor(p.x),u=fract(p.x);return cut(abs(fract(p.y+(mod(k,2.)<.5?u:1.-u)*.8)-.5)-.26);}
bool paint(){
 if(mat>1)return false;
 float a=atan(q.x,q.y),r=length(q.xy);vec3 light=C(0xdebf84),dark=C(0xa27a45);
 if(mat==1){c=mix(dark,light,tweed(vec2(q.x*2.9,q.y*3.6)));ink=max(ink,line(length(vec2(q.x/3.35,(q.y-3.)/3.7))-.9,.012)*.8);if(n.z<-.2)c=C(0x4a3524);else if(length(vec2(q.x/3.35,(q.y-3.)/3.7))>.955)c=C(0x8a5f34);}
 else{
  float w=fract(a*4./PI),seam=min(w,1.-w)*r*PI/4.; // восемь клиньев
  bool band=q.z<.72&&r<4.6;
  // по меридиану: от околыша вверх через край блина к пуговке
  float up=r>2.6?atan(q.z-1.85,(r-2.6)*.75)*2.1:3.3+2.6-r;
  vec2 p=band?vec2(a*12.,q.z*3.6):vec2((w-.5)*r*2.4,up*3.6);
  c=mix(dark,light,tweed(p));
  if(!band&&r>.5){c=mix(c,C(0xf2dcae),line(seam-.12,.05)*.6);ink=max(ink,line(seam,.055));}
  if(q.z>3.45&&r<.6)c=C(0xc9a261)*(.9+.2*n2);
 }
 c*=.9+.2*n1;fold=vec2(.12,.34);rimT=.1;return true;}
`,
  },
  page: { sit: { up: 0.1, room: [3.75, 3.0, 2.6, 0] } },
};
