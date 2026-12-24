// Кепка: бейсболка тёмно-зелёной ткани — шесть клиньев, люверсы, пуговка, кремовый щиток, длинный выгнутый козырёк, сзади вырез с ремешком.
import { max, min, abs, hypot, sin, cos, atan2, carve, melt, egg, only, step, clamp, PI, headgear } from '../kit.mjs';
import { lathe } from './bucket.mjs';

const R = 4.2;
/// Купол без швов: спереди стоит выше, назад скошен.
const bowl = (x, y, z) => (((hypot(x, y - 0.1 * z) / R) ** 2.5 + (max(z, 0) / 4.05) ** 2.5) ** 0.4 - 1) * 4.1;
const dome = (x, y, z) => {
  const a = atan2(x, y - 0.1 * z), r = hypot(x, y - 0.1 * z), b = bowl(x, y, z);
  let d = b - 0.17 * abs(sin(a * 3)) ** 0.55 * step(0.5, 2.6, r);
  // ткань присборена у края
  d -= 0.05 * sin(a * 11 + 2 * sin(a * 2)) * Math.exp(-(((z - 0.75) / 0.45) ** 2)) * step(1.5, -1.5, y);
  d = carve(d, max(b + 0.32, y + 1.6, abs(x) - 2.7, z - 2.6), 0.08); // пусто только за вырезом
  d = carve(d, z + 0.22, 0.12);
  return y < 0 ? carve(d, hypot(x, max(z - 0.55, 0)) - 1.45, 0.16) : d;
};
/// Козырёк: выгнут поперёк, чем дальше от лба, тем круче; смотрит чуть вниз. Точён вокруг [0, 2.6]: радиус края под углом `a`.
const reach = (a) => min(((abs(sin(a)) / 3.95) ** 2.4 + (abs(cos(a)) / 5.6) ** 2.4) ** (-1 / 2.4), cos(a) < 0 ? -1.5 / cos(a) : 9);
const visor = (x, y, z) => [x, y + 2.6, z + 0.5 - x * x * (0.055 + 0.06 * step(1, 5, y + 2.6)) - 0.1 * (y - 1) - 0.02 * max(y - 1, 0) ** 2];
const slab = (a) => { const r = reach(a), up = [0, 0.3, 0.55, 0.75, 0.9].map((k) => k * r); return [...up.map((u) => [u, 0.13]), [r - 0.13, 0.13], [r - 0.04, 0.09], [r, 0], [r - 0.04, -0.09], [r - 0.13, -0.13], ...up.toReversed().map((u) => [u, -0.13])]; };
const button = (x, y, z) => egg(x, y, z, 0, 0.4, 4.12, 0.58, 0.58, 0.34);
/// Щиток-нашивка лежит на передних клиньях.
const shield = (x, y, z) => {
  const wide = 1.08 * sin(clamp((z - 0.8) / 1.5) * PI / 2), top = 2.95 + 0.07 * cos(x * 6);
  return y < 0 ? 1 : hypot(max(max(abs(x) - wide, (z - top) * 0.9, 0.86 - z) + 0.07, 0), max(abs(bowl(x, y, z) - 0.17) - 0.05, 0)) - 0.08;
};
const strap = (x, y, z) => hypot(max(abs(hypot(x, y) - R - 0.02) - 0.02, 0), max(abs(z - 0.16) - 0.24, 0), max(abs(x) - 1.9, 0), max(y, 0)) - 0.09;
const buckle = (x, y, z) => hypot(max(abs(x - 0.45) - 0.3, 0), max(abs(z - 0.16) - 0.36, 0), max(abs(hypot(x, y) - R - 0.17) - 0.03, 0)) - 0.09;

export default {
  key: 'cap', name: 'Кепка',
  rig: headgear(),
  parts: [
    { name: 'тулья', mat: 0, sdf: dome, aux: (p) => [bowl(...p), 0], lo: [-4.8, -4.8, -0.6], hi: [4.8, 5.1, 4.5], cell: 0.18, bones: only('hat') },
    { name: 'козырёк', mat: 1, mesh: () => lathe(88, slab, false, visor), aux: (p) => [p[2] - visor(p[0], p[1] - 2.6, 0)[2], 0], bones: only('hat') },
    { name: 'пуговка', mat: 0, sdf: button, lo: [-0.8, -0.4, 3.6], hi: [0.8, 1.2, 4.7], cell: 0.1, bones: only('hat') },
    { name: 'щиток', mat: 2, sdf: shield, lo: [-1.4, 3, 0.5], hi: [1.4, 5, 3.4], cell: 0.1, bones: only('hat') },
    { name: 'ремешок', mat: 3, sdf: strap, lo: [-2.3, -4.7, -0.4], hi: [2.3, -3.3, 0.7], cell: 0.1, bones: only('hat') },
    { name: 'пряжка', mat: 4, sdf: buckle, lo: [-0.2, -4.8, -0.5], hi: [1.1, -4, 0.8], cell: 0.09, bones: only('hat') },
  ],
  glsl: {
    common: '', furry: [], pen: 'float pen(vec3 r,int m,float w){return m==3?w*.7:w;}',
    paint: `
float dots(vec2 p,float t){p=mat2(.7,.7,-.7,.7)*p;return 1.-cut(length(fract(p)-.5)-.62*sqrt(clamp(t,0.,1.)));}
/// Стежки: пунктир вдоль s на расстоянии d от черты.
float stitch(float d,float s){return line(d,.042)*cut(abs(fract(s)-.5)-.17);}
bool paint(){
 if(mat>4)return false;
 if(mat==4){vec2 b=abs(vec2(q.x-.45,q.z-.16))-vec2(.17,.23);c=C(0xe2a431);gloss=.6;ink=max(ink,line(max(b.x,b.y),.035));return true;}
 vec3 green=C(0x2b5345),cream=C(0xf0dfb6);float cloth=.84+.2*n1+.14*n2;
 if(mat==2){ // щиток
  float w=1.08*sin(clamp((q.z-.8)/1.5,0.,1.)*PI/2.),e=min((w-abs(q.x))*.85,2.95+.07*cos(q.x*6.)-q.z);
  c=C(0xf4e4bb)*(.9+.16*n1);c=mix(c,C(0xc9a96c),cut(.52-e+.35*(n1-.5))*step(.3,fract((q.x+q.z)*4.))*.55*step(q.x,.3*q.z-.4));
  ink=max(ink,line(e-.2,.028)*.75);rimK=.6;return true;}
 if(mat==3){c=green*.62*cloth;c=mix(c,cream,stitch(abs(q.z-.16)-.2,q.x*3.4)*.85);
  ink=max(ink,1.-cut(length(vec2(fract(q.x*2.2)-.5,(q.z-.16)*2.2))-.17));return true;}
 if(mat==1){
  float e=(1.-pow(pow(abs(q.x)/3.95,2.4)+pow(abs(q.y-2.6)/5.6,2.4),1./2.4))*4.,s=atan(q.x,q.y-1.5)*11.;
  c=green*cloth;
  if(aux.x<0.&&e>.1){c=C(0x16332c);ink=max(ink,line(fract(e*1.4)-.5,.05)*.5);}
  else{ // двойная строчка и светлый кант
   c=mix(c,cream,stitch(e-.62,s)*.95);c=mix(c,cream,stitch(e-.92,s+.5)*.95);
   c*=1.-.35*ss(5.2,4.1,length(q.xy))*step(0.,q.y);
   c=mix(c,cream*(.88+.2*n2),cut(.17-e));ink=max(ink,line(e-.2,.03));}
  fold=vec2(.3,.6);return true;}
 vec2 p=vec2(q.x,q.y-.1*q.z);float a=atan(p.x,p.y),r=length(p),w=fract(a*3./PI+.5)-.5,s=w*PI/3.*r,top=step(4.02,q.z)*step(length(vec2(q.x,q.y-.4)),.7);
 c=green*cloth;
 if(top>.5){c*=1.12;fold=vec2(.5,.8);return true;} // пуговка
 bool hole=q.y<0.&&length(vec2(q.x,max(q.z-.55,0.)))<1.78;
 if(!hole){
  float up=step(.75,r);
  c=mix(c,cream,stitch(abs(s)-.2,q.z*2.6+r*.9)*.8*up);
  ink=max(ink,line(s,.05)*step(.35,r));
  // растр у края, складки от швов
  ink=max(ink,dots(vec2(a*4.2,q.z)*6.,.55*ss(1.9,.1,q.z)*ss(.3,.75,noise(q*.9+4.))+.3*ss(.6,-.9,cos(a))*ss(3.2,.8,q.z)-.12)*.75);
  float k=noise(vec3(floor(a*3./PI+.5),3.,1.)),t=ss(2.1+k,.4,q.z);ink=max(ink,cut(.16*t*t*(.6+.8*k)-abs(s-.34-.5*t*k-.08*sin(q.z*3.)))*step(.3,t)*step(q.y,2.5)*step(.5,q.z)*.9);
  // люверсы
  vec2 g=vec2((.5-abs(w))*PI/3.*r,(q.z-2.95)*1.3);float o=length(g);c=mix(c,cream,1.-cut(o-.24));ink=max(ink,1.-cut(o-.12));ink=max(ink,line(o-.25,.035));
  c=mix(c,cream,stitch(q.z-.22,a*9.)*.8*step(q.y,3.));
 }else{c=mix(c,cream,line(length(vec2(q.x,max(q.z-.55,0.)))-1.62,.06)*.9);ink=max(ink,line(length(vec2(q.x,max(q.z-.55,0.)))-1.74,.03));}
 // изнанка за вырезом тёмная
 if(aux.x<-.2)c=C(0x1a3a32);
 fold=vec2(.14,.4);foldK=.8;rimT=.05;return true;}
`,
  },
  page: { sit: { up: 0.05, tilt: 0.07, room: [3.65, 3.4, 2.4, 0] } },
};
