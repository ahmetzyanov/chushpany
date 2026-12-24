// Базар — чайка: длинная шея, огромный вечно орущий клюв, чёрные концы крыльев и перепонки.
import { min, max, abs, hypot, sin, cos, PI, clamp, mix, step, add, sub, norm, melt, carve, egg, cone, curve, tuft, tufts, flip, only, skeleton, PISTOL, MAT } from './kit.mjs';
import { v3, each, plumes, ruff, quills, fold, wing, fanData, turnFans, claw, trunkBones, tailFan, look, ownWings, near, FEATHERS } from './birds.mjs';

// ---------------------------------------------------------------- суставы

const NECK = [0, 0.75, 13.0], SHOULDER = [2.75, 0.5, 8.6], ELBOW = [5.0, 0.0, 6.4], WRIST = [7.1, 0.4, 4.3];
const HIP = [1.5, 0.1, 4.7], KNEE = [1.6, -0.5, 2.6], ANKLE = [1.75, 0.0, 0.6];
const TAIL = [[0, -3.4, 6.0], [0, -5.0, 5.4], [0, -6.6, 4.9], [0, -8.1, 4.6]];
const FINGERS = [
  ['idx', [[1.5, 0, 0.7], [2.7, 0.05, 0.9], [3.9, 0.2, 0.98]], [0.54, 0.5, 0.2]],
  ['mid', [[1.6, 0, 0], [3.0, 0.05, 0], [4.5, 0.25, 0]], [0.58, 0.54, 0.2]],
  ['pin', [[1.5, 0, -0.7], [2.6, 0.05, -0.9], [3.7, 0.2, -1.0]], [0.54, 0.48, 0.2]],
  ['thu', [[0.5, 0.25, 0.85], [1.2, 0.5, 1.5], [1.95, 0.62, 1.95]], [0.5, 0.45, 0.2]],
];
const W = wing({ shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, fingers: FINGERS }), { HAND, F } = W;
const FOOT = claw({ hip: HIP, knee: KNEE, ankle: ANKLE, r: 0.38, splay: 0.52, long: [2.4, 2.75, 2.4], hind: 0.9, web: true, toe: 0.8 });
const JAW = [0, 2.1, 14.55];
const rig = skeleton({
  at: { hips: [0, -0.3, 5.4], spine: [0, -0.1, 6.5], chest: [0, 0.3, 7.7], neck: [0, 0.9, 9.9], head: NECK, ear: [2, 0, 15], shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, hip: HIP, knee: KNEE, ankle: ANKLE, ball: FOOT.ball },
  hand: HAND, tail: TAIL, knee: -1, heel: FOOT.heel, extra: [...W.extra, { name: 'jaw', parent: 'head', at: JAW }],
});

// ---------------------------------------------------------------- тулово

const HEM = each([0, 1, 2, 3, 4, 5, 6].map((i) => { const a = i / 7 * 2 * PI + 0.2, x = sin(a), y = cos(a), c = [1.6, 0]; return [[c[0] + x * 0.75, c[1] + y * 0.8, 3.7], [c[0] + x * 0.85, c[1] + y * 0.9, 3.0], [c[0] + x * 0.7, c[1] + y * 0.75, 2.1 + 0.4 * (i % 2)], 0.5]; }));
const torso = (x, y, z) => {
  const a = abs(x);
  let d = melt(egg(x, y, z, 0, -0.5, 6.3, 3.05, 3.5, 2.6), egg(x, y, z, 0, 1.0, 7.7, 3.05, 2.9, 2.75), 1.6);
  d = melt(d, cone(x, y, z, [0, 1.3, 8.9], [0, 0.9, 11.4], 2.35, 1.75), 1.5);
  d = -melt(-d, 11.3 - z, 0.9);
  d = melt(d, cone(x, y, z, [0, -3.0, 6.2], [0, -4.7, 5.5], 1.5, 0.65), 1.2);
  return melt(d, egg(a, y, z, 1.6, 0, 4.2, 1.15, 1.25, 1.4), 0.8);
};
const body = (x, y, z) => { const d = torso(x, y, z); return z < 4.5 ? tufts(x, y, z, HEM, d, 0.18) : d; };
const bodyW = trunkBones({ waist: 5.9, breast: 7.4, neck: [9.0, 11.0], thigh: [5.2, 3.9] });

// ---------------------------------------------------------------- голова

const EYE = [1.3, 1.75, 15.55], EYE_R = 1.25, LOOK = look({ at: EYE, r: EYE_R, turn: 0.5, top: [0.24, 0.46], rx: 1.12, rz: 0.92, drop: 0 });
const CREST = [
  tuft([0, 0.4, 17.4], [0.1, -1.2, 18.0], [-0.1, -2.9, 18.1], 0.45), tuft([0, -1.2, 16.2], [0.1, -2.6, 16.2], [0.2, -4.0, 15.7], 0.6),
  ...each([
    [[0.7, -0.2, 17.0], [0.9, -1.7, 17.3], [1.0, -3.2, 17.1], 0.5], [[1.3, -0.6, 16.2], [1.7, -1.9, 16.1], [1.9, -3.2, 15.5], 0.5],
    [[0.6, -1.3, 15.2], [0.8, -2.6, 14.9], [0.9, -3.7, 14.2], 0.6], [[1.9, -0.2, 15.0], [2.5, -1.1, 14.6], [2.8, -2.0, 13.8], 0.5],
    [[1.3, -0.9, 14.2], [1.8, -1.9, 13.7], [2.0, -2.7, 12.9], 0.55], [[1.7, 0.8, 13.9], [2.3, 0.4, 13.2], [2.5, -0.1, 12.4], 0.48],
  ]),
];
const head = (x, y, z) => {
  const a = abs(x);
  let d = egg(x, y, z, 0, 0.55, 15.4, 2.45, 2.7, 2.35);
  d = melt(d, cone(x, y, z, [0, 0.85, 11.4], [0, 0.6, 14.3], 1.85, 1.9), 1.1);
  d = melt(d, egg(a, y, z, 1.1, 1.6, 14.2, 1.25, 1.3, 1.1), 0.8);
  d = melt(d, cone(x, y, z, [0, 1.9, 15.5], [0, 2.9, 15.6], 1.2, 0.9), 0.6);
  d = tufts(x, y, z, CREST, d, 0.35);
  d = LOOK.cut(melt(d, cone(a, y, z, [0.4, 3.1, 15.5], [2.3, 1.7, 16.75], 0.5, 0.16), 0.45), a, y, z);
  return max(d, 11.0 - z);
};
const headW = (p) => { const n = step(13.9, 11.8, p[2]); return [['neck', n], ['head', 1 - n]]; };
/// Надклювье — одна плавная дуга с крюком на конце: [y, z, толщина]. Обе половины выдолблены — внутри нёбо и язык.
const MOUTH = (y) => 14.5 + 0.22 * (y - 2.6) - 0.12 * max(y - 5.2, 0) ** 2;
const ARC = [[2.4, 15.1, 1.15], [4.2, 15.52, 1.04], [5.9, 15.8, 0.93], [7.35, 15.66, 0.8], [8.35, 14.95, 0.55], [8.8, 14.0, 0.28], [8.82, 13.2, 0.06]];
const BILL = Array.from({ length: 55 }, (_, i) => curve(ARC, i / 9));
const bill = (x, y, z) => {
  let d = 1e9;
  for (let i = 0; i < 54; i++) { const [a, b, r] = BILL[i], [e, f, s] = BILL[i + 1]; d = min(d, cone(x, y, z, [0, a, b], [0, e, f], r, s)); }
  d = max(d, MOUTH(y) + 0.02 - 1.5 * max(y - 7.5, 0) ** 1.4 - z); // крюк свисает ниже линии рта
  d = carve(d, cone(x, y, z, [0, 2.4, MOUTH(2.4) - 0.1], [0, 7.2, MOUTH(7.2) - 0.05], 0.85, 0.42), 0.06);
  return carve(d, egg(abs(x), y, z, 0.95, 4.5, 15.95, 0.16, 0.55, 0.13), 0.08);
};
const lower = (x, y, z) => {
  let d = max(melt(cone(x, y, z, [0, 2.2, 14.1], [0, 5.6, 14.55], 1.12, 0.74), cone(x, y, z, [0, 5.6, 14.55], [0, 7.6, 14.45], 0.74, 0.22), 0.4), z - MOUTH(y) + 0.02);
  return carve(d, cone(x, y, z, [0, 2.2, MOUTH(2.2) + 0.1], [0, 6.4, MOUTH(6.4) + 0.12], 0.86, 0.42), 0.06);
};
/// Глотка: сплющенный мешок по линии рта. Верх держит голова, низ — челюсть, поэтому клюв открылся — растянулась тёмная стенка.
const maw = (x, y, z) => { const e = abs(z - MOUTH(y)), a = -melt(-(abs(x) - mix(0.95, 0.62, clamp((y - 2.4) / 2.8))), 0.3 - e, 0.12); return max(-melt(-a, 4.1 + 1.5 * min(e / 0.28, 1) ** 1.4 - y, 0.1), 0.5 - y); }; // спереди вырез: растянутый край прогнут внутрь
const mawW = (p) => { const k = step(-0.14, 0.14, p[2] - MOUTH(p[1])); return [['head', k], ['jaw', 1 - k]]; };
/// Язык горбом над челюстью — виден и сбоку.
const LICK = Array.from({ length: 13 }, (_, i) => curve([[2.8, 14.4, 0.3], [3.9, 14.85, 0.34], [4.9, 15.15, 0.37], [5.7, 15.15, 0.33], [6.2, 14.92, 0.22]], i / 3));
const tongue = (x, y, z) => {
  let d = 1e9;
  for (let i = 0; i < 12; i++) { const [a, b, r] = LICK[i], [e, f, s] = LICK[i + 1]; d = min(d, cone(x * 0.55, y, z, [0, a, b], [0, e, f], r, s)); }
  return d + 0.12 * max(1 - abs(x) / 0.16, 0);
};

// ---------------------------------------------------------------- перья

const arm = W.arm([1.75, 1.6, 1.0], 1.75);
const LONG = [[2.9, 0.66], [3.3, 0.68], [3.9, 0.68], [4.6, 0.64], [5.1, 0.6], [5.2, 0.52]];
const COVERTS = [[-0.95, 2.3, 0.76, 1, 7], [-0.35, 1.9, 0.74, 2, 7], [0.3, 1.7, 0.72, 2, 7], [0.95, 1.5, 0.68, 2, 6], [1.45, 1.4, 0.62, 2, 5]];
const whole = (x, y, z) => melt(cone(x, y, z, [0, 0.85, 11.0], [0, 0.6, 14.0], 1.95, 1.95), torso(x, y, z), 1.6);
const NECK_ROWS = [[13.7, 12, 1.7, 0.5], [13.0, 13, 1.8, 0.52], [12.2, 14, 1.9, 0.54], [11.5, 15, 1.9, 0.56]];
const CHEST_ROWS = [[11.2, 14, 1.8, 0.56], [10.5, 16, 1.9, 0.6], [9.6, 18, 1.9, 0.66], [8.7, 19, 1.9, 0.7], [7.7, 20, 1.8, 0.74], [6.7, 20, 1.7, 0.76], [5.7, 18, 1.6, 0.76]];

// ---------------------------------------------------------------- части

const M = { HEAD: 0, BODY: 1, SLEEVE: 2, FEATHER: 3, HAND: 4, LEG: 5, BEAK: 6, MAW: 7, TONGUE: 8 };
const down = () => [0, 0.1, -1], nails = FOOT.nails(0.5, 0.15), wild = { lift: 0.26, rough: 1.8, skip: arm, y: 0.8 };
const PARTS = [
  { name: 'голова', mat: M.HEAD, head: true, sdf: head, lo: [-3.4, -4.8, 10.8], hi: [3.4, 4.4, 18.9], cell: 0.13, bones: headW, flow: (p) => norm([p[0] * 0.2, -0.65, -0.45 - 0.4 * step(14, 12, p[2])]) },
  { name: 'глаза', mat: MAT.EYE, head: true, sdf: LOOK.ball, lo: [-2.8, 0.3, 14.1], hi: [2.8, 3.2, 17], cell: 0.18, bones: only('head') },
  { name: 'надклювье', mat: M.BEAK, head: true, sdf: bill, lo: [-1.5, 1.0, 12.9], hi: [1.5, 9.1, 17.4], cell: 0.1, bones: only('head') },
  { name: 'подклювье', mat: M.BEAK, head: true, sdf: lower, lo: [-1.4, 0.9, 12.7], hi: [1.4, 8.1, 15.4], cell: 0.1, bones: only('jaw') },
  { name: 'глотка', mat: M.MAW, head: true, ink: false, tiny: true, sdf: maw, lo: [-1.2, 0.2, 13.4], hi: [1.2, 5.9, 15.8], cell: 0.08, bones: mawW },
  { name: 'язык', mat: M.TONGUE, head: true, tiny: true, sdf: tongue, lo: [-0.9, 2.1, 13.8], hi: [0.9, 6.9, 16.1], cell: 0.09, bones: only('jaw') },
  { name: 'тулово', mat: M.BODY, sdf: body, lo: [-3.9, -5.7, 1.7], hi: [3.9, 4.5, 12], cell: 0.2, bones: bodyW, flow: down },
  { name: 'плечо', mat: M.SLEEVE, twin: true, sdf: arm, lo: [0.7, -2.6, 2.8], hi: [8.6, 2.9, 11], cell: 0.15, bones: W.armBones, flow: (p) => (p[2] > ELBOW[2] ? W.U : F), aux: W.armAt },
  { name: 'кисть', mat: M.HAND, twin: true, sdf: HAND.sdf, lo: [4.8, -3, -1.6], hi: [12, 4, 6], cell: 0.13, bones: HAND.bones, flow: () => F, aux: (p) => { const l = HAND.local(p); return [l[0], l[2]]; } },
  { name: 'лапа', mat: M.LEG, twin: true, sdf: FOOT.sdf, lo: FOOT.box[0], hi: FOOT.box[1], cell: 0.11, bones: FOOT.bones, flow: () => [0, 1, 0] },
  { name: 'когти', mat: MAT.CLAW, twin: true, tiny: true, sdf: (x, y, z) => tufts(x, y, z, nails, 1e9, 0.01), lo: FOOT.box[0], hi: [FOOT.box[1][0], FOOT.box[1][1], 1], cell: 0.08, bones: FOOT.bones },
  plumes('маховые', M.FEATHER, quills(W, arm, LONG, COVERTS, 3), { twin: true }),
  plumes('хвост', M.FEATHER, (out) => tailFan(out, { pts: TAIL, n: 7, wide: 0.36, len: 5.2, w: 0.74, kind: 4, point: 0.4 })),
  plumes('шея', M.FEATHER, ruff(NECK_ROWS, whole, headW, 5, wild), { head: true }),
  plumes('грудь', M.FEATHER, ruff(CHEST_ROWS, torso, bodyW, 6, { ...wild, lift: 0.17 })),
  ...PISTOL,
];

// ---------------------------------------------------------------- краска

const glsl = {
  common: LOOK.glsl + `const vec3 LEG=${v3(ANKLE)};\n`,
  furry: [0, 1],
  pen: `float pen(vec3 r,int m,float w){if(m==3)w*=.5;if(m==4)w*=.8;if(m==5||m==6||m==8)w*=.75;
 if(m==0)w=mix(-.05,w,step(1.85,length(vec3(abs(r.x),r.yz)-EYE)));return w;}`,
  paint: FEATHERS + W.glsl + `
void face(){coat(11.,4.);float near=length(vec3(abs(q.x),q.yz)-EYE);
 c=mix(C(0xcfd2da),C(0xf4f1e8),ss(.15,.6,h));c=mix(c,C(0x9298a8),ss(.62,.72,hair(q+3.,f,1.5))*ss(.5,-1.5,q.y)*.6);strands();
 vec3 e=inEye(q);float s=slit(q);
 if(e.z>-.2){c=mix(c,C(0xa7abb8),ss(.4,.3,s)*step(e.y,slitTop(e.x)-.05)*.75);
  float b=e.y-slitTop(e.x),k=clamp((e.x+1.55)/3.2,0.,1.),w=.62*pow(1.-k,.7)*ss(0.,.12,k)+.09*(h-.5);c=mix(c,C(0x1d1c22),cut(w-b)*step(-.05,b)*step(.001,k)); // чёрная бровь
  ink=max(ink,ss(.17,.12,s));}
 if(near<2.1)foldK=0.;rimK=.8*ss(1.6,2.3,near);rimT=.06;
 float my=q.z-14.5-.22*(q.y-2.6);if(q.y>2.4&&abs(q.x)<.93&&abs(my)<.85){c=C(0x2c0e16);ink=0.;foldK=0.;rimK=0.;} // под клювом — уже глотка
 fold=vec2(.2,.45);foldH=0.;}
void trunk(){coat(9.,3.6);c=mix(C(0xc3c7d1),C(0xf2efe6),ss(.15,.6,h));c=mix(c,C(0xaab0be),ss(0.,-3.5,q.y)*.4);float up=ss(4.2,5.,q.z);vec3 s=flank(18.),k=c;strands();c=mix(c,k*mix(.8,1.05,ss(.2,1.3,s.y)),up);ink=max(ink,ss(.06,.02,s.x)*.8*up);rimK=.8;rimT=.06;fold=vec2(.2,.5);foldH=0.;}
void shoulder_(){coat(10.,4.);vec3 s=sleeve();c=mix(C(0x7f8491),C(0xa6aab5),ss(.2,1.3,s.y))*(.95+.1*hash(vec3(s.z)));ink=max(ink,ss(.07,.03,s.x)*.75);fold=vec2(.2,.5);foldH=0.;rimT=.04;}
void feather(){vec4 g=quill();float u=g.x,t=g.y,k=g.z,id=g.w,w=abs(u),b=barbs(u,t,14.),e=.05*sin(u*7.+id*2.);
 coat(9.,4.);soft=.2;ridge=0.;foldK=0.;
 if(k<.5){ // маховые: чёрные концы, на самом кончике белая крапина
  c=mix(C(0x8d919d),C(0x1f1f28),cut(t-.38+e+(b-.5)*.12));c=mix(c,C(0xf3efe4),cut(t-.86+e*.6+.1*w));}
 else if(k<1.5){c=mix(C(0x878c99),C(0x9ba0ab),t);c=mix(c,C(0xf1eee5),cut(t-.74+e+(b-.5)*.06));}
 else if(k<2.5){c=mix(C(0x7f8491),C(0xa3a7b2),ss(0.,.9,t));c=mix(c,C(0xc9ccd3),ss(.6,.95,w)*ss(.3,.6,t)*.5);}
 else if(k<4.5){c=C(0xf1eee5);c=mix(c,C(0x22222b),cut(t-.72+e+(b-.5)*.06)*(1.-cut(t-.93)));}
 else{ // грудь и шея: белое с серыми мазками
  float r=hash(vec3(floor(q.x*1.7),floor(q.y*1.7),id+k*3.));c=mix(C(0xd9dbe0),C(0xf7f4ea),ss(.1,.8,t));
  c=mix(c,C(0x8d93a4),step(k<5.5?.62:.8,r)*ss(.5,.62,noise(vec3(u*3.,t*2.2,r*40.)))*.85);
  c*=mix(.74,1.06,ss(.05,.8,t));}
 c*=.88+.22*b;c*=mix(1.,.8,ss(.6,1.,w)*.6);
 ink=max(ink,line(u,.04)*ss(.98,.8,t)*(k<.5?.3:.45));
 if(k<4.5)ink=max(ink,line(fract(t*3.+w*.55+id*.37)-.5,.02)*ss(.45,.7,w)*ss(.3,.5,t)*.8);
 rimK=.28;rimT=.05;}
void hand(){coat(10.,4.);float f=aux.x,s=aux.y,side=ss(1.12,1.28,s-.2*(f-1.2))*step(f,2.4);
 float mid=abs(s)<.38+.05*f?0.:sign(s)*mix(.6,1.02,ss(1.2,3.9,f)),u=(s-mid)*1.7,b=noise(vec3((f*1.5-abs(u)*1.3)*3.4,u*.6,mid*5.));
 c=mix(C(0x9ba0ac),C(0x1f1f28),cut(f-2.35+(b-.5)*.7+side*1.2));c*=.86+.28*b;c=mix(c,C(0xf1ede2),cut(f-(abs(mid)>.3?3.62:4.2)+(b-.5)*.25+side*3.));
 float open=ss(1.,1.7,f)*(1.-side);ink=max(ink,line(u,.045)*open*.6);strands();fold=vec2(.12,.34);foldH=0.;}
void beak(){gloss=.8;rimK=.3;float e=max(q.y-5.2,0.),m=q.z-(14.5+.22*(q.y-2.6)-.12*e*e-1.5*pow(max(q.y-7.5,0.),1.4)),x=abs(q.x),y=q.y;
 c=mix(C(0xf08a1c),C(0xffa92e),ss(-.3,.9,m+.3*n1));c=mix(c,C(0xc9501a),ss(6.6,8.6,y)*.55);c=mix(c,C(0xd8661a),ss(3.6,2.4,y)*.6);c*=.92+.16*noise(q*vec3(3.,1.,5.));
 // красное пятно на подклювье
 c=mix(c,C(0xd2261c),cut(.52-length(vec2(y-6.25,(m+.42)*1.15))+.06*sin(y*9.))*step(m,0.));
 // внутри: выдолбленное нёбо и дно
 float w=mix(.93,.5,ss(2.4,7.2,y))-.04,in_=step(x,w)*step(abs(m),mix(.72,.3,ss(2.6,7.,y)))*step(y,m>0.?7.35:6.75)*step(.0,m>0.?-dot(vec3(0,0,1),n)+.9:1.);
 if(in_>.5){c=mix(C(0x5e1a24),C(0x2c0e16),ss(5.6,2.8,y));gloss=.25;ink=max(ink,line(fract(y*1.6)-.5,.05)*step(0.,m)*.35);}
 ink=max(ink,line(m,.05)*step(w-.02,x));
 ink=max(ink,1.-ss(.1,.22,length((vec3(x,q.yz)-vec3(.95,4.5,15.95))*vec3(.6,.32,1.3))));fold=vec2(.16,.4);}
bool paint(){
 if(mat==0)face();else if(mat==1)trunk();else if(mat==2)shoulder_();else if(mat==3)feather();else if(mat==4)hand();
 else if(mat==5)leg_(C(0xf2932a),C(0xc85a1c));
 else if(mat==6)beak();
 else if(mat==7){c=mix(C(0x43121c),C(0x1c090f),ss(.2,.9,n1));foldK=0.;rimK=0.;}
 else if(mat==8){c=mix(C(0xf07a80),C(0xffa3a0),ss(.3,.8,n1+.3*n.z))*mix(.6,1.1,ss(3.2,4.4,q.y));gloss=.6;ink=max(ink,line(q.x,.05)*ss(6.2,5.4,q.y)*.7);}
 else if(mat==24){c=C(0x3a2a20);gloss=.6;}
 else if(mat==20){ink=ss(-.1,-.05,slit(q));eye(EYE,slitTop(inEye(q).x),-.93,.46,.24,C(0xffe08a),C(0xf0a52c),C(0xb4b8c4));}
 else return false;
 return true;}`,
};

export default {
  key: 'chayka', name: 'Базар', alt: 'Чайка Базар', rig, parts: PARTS, glsl,
  page: {
    fans: fanData(W), lay: [0.08, -0.8, -0.58], eye: [0, 1.9, 1.3], face: 14.8, mid: 8.8,
    /// Крик 0..1: стоя — порциями, на ходу — на каждый шаг.
    yell(a) {
      const u = a.t * 0.42 + 0.45, k = u - floor(u), stand = step(0.42, 0.5, k) * step(0.97, 0.88, k) * (0.82 + 0.18 * sin(a.t * 24)), go = 0.45 + 0.55 * sin(a.ph * TAU * 2 + 0.6);
      return mix(stand, clamp(go), clamp(a.move * 1.4)) * (1 - 0.75 * a.sit);
    },
    moves: {
      idle(t, a) {
        const b = sin(t * 2.4), y = a.rig.page.yell(a), k = sin(t * 0.55);
        return pose({ hz: -0.42 + b * 0.05, hx: sin(t * 0.8) * 0.12, hp: 0.02 - y * 0.1, sp: 0.02 + b * 0.02 - y * 0.12, gp: 0.12 + y * 0.2, gw: 0.12 + k * 0.32, gr: y * 0.06 * sin(t * 19), ex: k * 0.2,
          FRx: 2.0, FLx: 2.1, FRy: -0.2, FLy: 0.5, FRw: 0.3, FLw: 0.3, ...a.rig.page.fold(b * 0.05 + y * 0.5), tp: 0.05 + y * 0.15, tw: 0.4 });
      },
      walk(ph, a) {
        const p = walk(ph), y = a.rig.page.yell(a), s = sin(ph * TAU + 0.15);
        return pose({ ...p, FRy: p.FRy * 0.8, FLy: p.FLy * 0.8, ...a.rig.page.fold(0.12 * sin(ph * TAU * 2) + 0.2 * y), hx: s * 0.5, hr: s * 0.13, hp: 0, sp: -0.05 * y, sw: p.sw * 0.3, gp: 0.05 + 0.18 * y, gw: 0, gr: -s * 0.05, tw: 0.6, tp: 0.1 });
      },
      run(ph, a) {
        // шея вытянута вперёд, крылья подняты и загребают
        const p = run(ph), w = ph * TAU, o = {};
        for (const q of 'RL') { const c = cos(w * 2), s = sin(w * 2); Object.assign(o, { ['A' + q + 'x']: 3.6, ['A' + q + 'y']: -1.6 - 0.5 * s, ['A' + q + 'z']: 1.3 + 1.7 * c, ['p' + q + 'x']: 0.3, ['p' + q + 'y']: -1, ['p' + q + 'z']: 0.2, ['u' + q]: 1, ['f' + q + 'x']: 0.85, ['f' + q + 'y']: -0.5, ['f' + q + 'z']: 0.25 - 0.4 * s, ['n' + q + 'x']: -0.25, ['n' + q + 'y']: -0.2, ['n' + q + 'z']: -1, ['c' + q]: 0.03 }); }
        return pose({ ...p, ...o, sw: p.sw * 0.25, hp: -0.42, sp: -0.25, gp: 0.02 + 0.12 * a.rig.page.yell(a), tp: 0.3, tw: 0.4 });
      },
      crouch: (t, ph, move, a) => ({ ...crouch(t, ph, move), ...a.rig.page.fold(0.15 * sin(t * 2.6)), hp: -0.12, sp: -0.2, gp: -0.02, tp: 0.15 }),
    },
    pace: { walk: { cycle: 0.86, reach: 3.2, stance: 0.6 } },
    tune(p, a, dt) {
      const land = a.shot?.name === 'jump' ? step(0.8, 0.9, a.shot.t) * step(1.22, 1.06, a.shot.t) : 0; // крылья в стороны: кончики не уходят в площадку
      for (const s of 'RL') { p['A' + s + 'z'] += 2.6 * land; p['A' + s + 'x'] += 1.2 * land; }
      const { near, yell } = a.rig.page, shot = a.shot?.name, t = a.shot?.t ?? 0, loud = shot === 'push' ? step(0.2, 0.32, t) * step(0.85, 0.6, t) : shot === 'jump' ? step(0.1, 0.25, t) * step(1.1, 0.9, t) : shot === 'dash' ? step(0.05, 0.15, t) * step(0.75, 0.55, t) : yell(a);
      near(a, 'fan', shot === 'jump' ? step(0.1, 0.25, t) * step(1.05, 0.9, t) : shot === 'dash' ? step(0.1, 0.2, t) * step(0.7, 0.5, t) * 0.8 : shot === 'push' ? 0.45 : 0.9 * a.fast * a.move * (1 - a.sit) * (1 - a.gun), 16, dt);
      near(a, 'beak', 0.95 + 0.22 * loud - 0.2 * a.gun, 26, dt); near(a, 'long', loud * (0.9 + 0.5 * a.fast * a.move), 12, dt);
      near(a, 'free', a.shot ? 0 : 1, 14, dt);
    },
    drive(put, k) {
      const { Q, P, B, REST, actor } = k, up = qrot(Q[B.neck], norm(sub(REST[B.head], REST[B.neck]))), far = actor.mine ? 0 : (actor.long ?? 0) * 0.85; // от первого лица кадр не прыгает от крика
      actor.mine = false;
      put(B.neck, Q[B.neck], add(P[B.neck], up, far * 0.3));
      put(B.head, Q[B.head], add(P[B.head], up, far));
      put(B.jaw, qmul(Q[B.head], euler(-(actor.beak ?? 0.95), 0, 0)));
      actor.rig.page.turnFans(put, k);
    },
    fold, turnFans, near, wings: ownWings, own: (q, p, gun, a) => ({ ...a.rig.page.wings(q, p, gun, a), gz: q.gz + 1.1 * gun }), // шея длинная — пистолет выше, чтобы попал в кадр
  },
};
