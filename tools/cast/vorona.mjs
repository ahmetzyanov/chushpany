// Карга — ворона: растрёпанный загривок, тяжёлый клюв, кулаки в боки и чужой золотой ключик на кольце в клюве.
import { min, max, abs, hypot, sin, cos, PI, clamp, step, add, sub, norm, melt, carve, egg, cone, box, tuft, tufts, flip, only, skeleton, PISTOL, MAT } from './kit.mjs';
import { v3, each, plumes, ruff, quills, fold, wing, fanData, turnFans, claw, trunkBones, tailFan, look, ownWings, near, FEATHERS } from './birds.mjs';

// ---------------------------------------------------------------- суставы

const NECK = [0, 0.4, 12.4], SHOULDER = [2.75, 0.4, 9.7], ELBOW = [5.0, -0.2, 7.3], WRIST = [7.1, 0.2, 5.1];
const HIP = [1.45, 0.0, 5.7], KNEE = [1.6, -0.6, 3.2], ANKLE = [1.75, 0.0, 0.6];
const TAIL = [[0, -2.3, 6.4], [0, -4.1, 5.3], [0, -5.9, 4.3], [0, -7.7, 3.5]];
const FINGERS = [
  ['idx', [[1.5, 0, 0.7], [2.6, 0.05, 0.9], [3.7, 0.2, 1.0]], [0.55, 0.5, 0.2]],
  ['mid', [[1.6, 0, 0], [2.9, 0.05, 0], [4.2, 0.25, 0]], [0.6, 0.55, 0.2]],
  ['pin', [[1.5, 0, -0.7], [2.5, 0.05, -0.9], [3.5, 0.2, -1.0]], [0.55, 0.48, 0.2]],
  ['thu', [[0.5, 0.25, 0.85], [1.2, 0.5, 1.5], [1.9, 0.62, 1.9]], [0.52, 0.45, 0.2]],
];
const W = wing({ shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, fingers: FINGERS }), { HAND, F } = W;
const FOOT = claw({ hip: HIP, knee: KNEE, ankle: ANKLE, r: 0.36, long: [2.2, 2.6, 2.2], hind: 1.5 });
const JAW = [0, 2.5, 13.35], RING = [0, 6.1, 13.0];
const rig = skeleton({
  at: { hips: [0, -0.2, 6.2], spine: [0, -0.1, 7.3], chest: [0, 0.0, 8.6], neck: [0, 0.3, 10.7], head: NECK, ear: [2, 0, 15], shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, hip: HIP, knee: KNEE, ankle: ANKLE, ball: FOOT.ball },
  hand: HAND, tail: TAIL, knee: -1, heel: FOOT.heel, extra: [...W.extra, { name: 'jaw', parent: 'head', at: JAW }, { name: 'ring', parent: 'jaw', at: RING }, { name: 'key', parent: 'ring', at: [0, 6.1, 11.75] }],
});

// ---------------------------------------------------------------- тулово

const HEM = each([0, 1, 2, 3, 4, 5, 6].map((i) => { const a = i / 7 * 2 * PI + 0.2, x = sin(a), y = cos(a), c = [1.6, -0.1]; return [[c[0] + x * 0.75, c[1] + y * 0.8, 4.6], [c[0] + x * 0.85, c[1] + y * 0.9, 3.8], [c[0] + x * 0.7, c[1] + y * 0.75, 2.8 + 0.4 * (i % 2)], 0.5]; }));
const torso = (x, y, z) => {
  const a = abs(x);
  let d = melt(egg(x, y, z, 0, -0.3, 7.1, 2.85, 2.9, 2.6), egg(x, y, z, 0, 0.5, 9.1, 2.95, 2.75, 2.7), 1.5);
  d = melt(d, cone(x, y, z, [0, 0.6, 10.2], [0, 0.45, 12.2], 2.4, 2.0), 1.4);
  d = -melt(-d, 11.9 - z, 1.0);
  d = melt(d, cone(x, y, z, [0, -2.0, 6.8], [0, -3.7, 5.6], 1.4, 0.6), 1.2);
  return melt(d, cone(a, y, z, [1.45, 0, 6.0], [1.6, -0.1, 4.6], 1.35, 0.95), 0.8);
};
const body = (x, y, z) => { const d = torso(x, y, z); return z < 5.4 ? tufts(x, y, z, HEM, d, 0.18) : d; };
const bodyW = trunkBones({ waist: 6.8, breast: 8.3, neck: [10, 11.8], thigh: [6.2, 4.8] });

// ---------------------------------------------------------------- голова

const EYE = [1.42, 2.05, 14.75], EYE_R = 1.35, LOOK = look({ at: EYE, r: EYE_R, turn: 0.55, top: [0.2, 0.42], rx: 1.18, rz: 0.9, drop: -0.05 });
/// Загривок: длинные клочья назад и вверх, чем ниже — тем ближе к шее.
const CREST = [
  tuft([0.1, 0.6, 16.9], [0.1, -1.4, 18.2], [-0.2, -3.9, 19.0], 0.62), tuft([0, -1.6, 15.6], [0.1, -3.7, 15.9], [0.3, -5.9, 15.6], 0.8),
  ...each([
    [[0.75, 0.3, 16.6], [0.95, -1.8, 17.5], [1.0, -4.3, 17.8], 0.66], [[0.5, -1.2, 16.3], [0.6, -3.2, 16.9], [0.5, -5.4, 17.0], 0.7],
    [[1.6, -0.6, 16.0], [2.0, -2.5, 16.2], [2.2, -4.7, 15.9], 0.7], [[1.1, -1.7, 15.0], [1.5, -3.5, 14.9], [1.7, -5.3, 14.2], 0.75],
    [[2.2, -0.4, 14.8], [2.9, -1.9, 14.4], [3.3, -3.5, 13.6], 0.65], [[0.5, -1.8, 14.0], [0.7, -3.4, 13.5], [0.7, -4.9, 12.5], 0.75],
    [[1.7, -1.1, 13.6], [2.3, -2.4, 13.0], [2.6, -3.7, 11.9], 0.65], [[2.1, 0.6, 13.5], [2.8, -0.1, 12.7], [3.1, -0.9, 11.7], 0.55],
  ]),
];
/// Щетинки на основании клюва прикрывают ноздри.
const NOSE = each([[[0.5, 2.7, 14.85], [0.8, 3.9, 14.8], [0.72, 5.0, 14.55], 0.4], [[0.9, 2.5, 14.2], [1.15, 3.5, 14.0], [1.0, 4.4, 13.85], 0.36], [[0.8, 2.4, 13.2], [1.0, 3.3, 13.0], [0.85, 4.2, 12.95], 0.34]]);
const head = (x, y, z) => {
  const a = abs(x);
  let d = egg(x, y, z, 0, 0.6, 14.75, 2.75, 3.0, 2.55);
  d = melt(d, cone(x, y, z, [0, 0.5, 11.3], [0, 0.5, 13.8], 2.35, 2.2), 1.2);
  d = melt(d, egg(a, y, z, 1.2, 1.9, 13.6, 1.35, 1.5, 1.1), 0.9);
  d = melt(d, cone(x, y, z, [0, 2.3, 14.7], [0, 3.6, 14.2], 1.35, 1.05), 0.8);
  d = tufts(x, y, z, CREST, d, 0.35);
  d = tufts(x, y, z, NOSE, d, 0.12);
  d = LOOK.cut(melt(d, cone(a, y, z, [0.4, 3.55, 14.7], [2.5, 1.9, 16.0], 0.55, 0.2), 0.45), a, y, z);
  return max(d, 11.0 - z);
};
const headW = (p) => { const n = step(13.4, 11.6, p[2]); return [['neck', n], ['head', 1 - n]]; };
const MOUTH = (y) => 13.42 - 0.02 * (y - 3) - 0.055 * max(y - 5, 0) ** 2;
const bill = (x, y, z) => {
  const s = x * 1.18;
  let d = melt(cone(s, y, z, [0, 2.9, 14.1], [0, 5.5, 14.2], 1.2, 0.98), cone(s, y, z, [0, 5.5, 14.2], [0, 7.7, 13.45], 0.98, 0.5), 0.4);
  d = melt(d, cone(s, y, z, [0, 7.7, 13.45], [0, 8.75, 12.35], 0.5, 0.08), 0.3);
  return max(d, MOUTH(y) + 0.02 - z);
};
const lower = (x, y, z) => max(melt(cone(x * 1.1, y, z, [0, 2.7, 13.05], [0, 5.6, 12.95], 1.0, 0.58), cone(x * 1.1, y, z, [0, 5.6, 12.95], [0, 7.7, 12.75], 0.58, 0.12), 0.3), z - MOUTH(y) + 0.02);
const tongue = (x, y, z) => egg(x, y, z, 0, 4.9, 13.36, 0.42, 1.7, 0.16);
const ring = (x, y, z) => hypot(hypot(x, z - 12.55) - 0.66, y - 6.1) - 0.1;
const key = (x, y, z) => {
  const u = y - 6.1;
  let d = hypot(max(abs(hypot(u, z - 11.35) - 0.42) - 0.08, 0), max(abs(x) - 0.04, 0)) - 0.07;
  d = min(d, max(hypot(x, u) - 0.12, abs(z - 10.2) - 0.8));
  d = min(d, box(x, u - 0.32, z - 9.55, 0.07, 0.3, 0.13, 0.03), box(x, u - 0.26, z - 9.95, 0.07, 0.24, 0.12, 0.03));
  return min(d, hypot(hypot(x, u) - 0.1, z - 10.85) - 0.1);
};

// ---------------------------------------------------------------- перья

const arm = W.arm([1.75, 1.55, 1.0], 1.75);
const LONG = [[2.7, 0.62], [3.1, 0.62], [3.5, 0.6], [3.9, 0.58], [4.2, 0.54], [4.3, 0.48]];
const COVERTS = [[-0.9, 2.5, 0.66, 1, 7], [-0.35, 2.2, 0.64, 1, 7], [0.25, 1.9, 0.62, 2, 7], [0.85, 1.6, 0.58, 2, 6], [1.4, 1.5, 0.56, 2, 5]];
const whole = (x, y, z) => melt(cone(x, y, z, [0, 0.5, 11.3], [0, 0.5, 13.6], 2.45, 2.25), torso(x, y, z), 1.6);
const NECK_ROWS = [[13.2, 14, 2.0, 0.5], [12.5, 15, 2.2, 0.52], [11.8, 16, 2.2, 0.54]];
const CHEST_ROWS = [[11.9, 14, 2.0, 0.54], [11.1, 17, 2.2, 0.58], [10.2, 18, 2.2, 0.62], [9.2, 18, 2.0, 0.62], [8.2, 18, 1.8, 0.62], [7.2, 17, 1.6, 0.62], [6.3, 16, 1.4, 0.58]];

// ---------------------------------------------------------------- части

const M = { HEAD: 0, BODY: 1, SLEEVE: 2, FEATHER: 3, HAND: 4, LEG: 5, BEAK: 6, TONGUE: 7 };
const down = () => [0, 0.1, -1], nails = FOOT.nails(0.75, 0.17), wild = { lift: 0.3, rough: 2, skip: arm };
const PARTS = [
  { name: 'голова', mat: M.HEAD, head: true, sdf: head, lo: [-4.0, -6.6, 10.8], hi: [4.0, 5.6, 19.6], cell: 0.13, bones: headW, flow: (p) => norm([p[0] * 0.2, -0.75, -0.3 - 0.5 * step(14, 12, p[2])]) },
  { name: 'глаза', mat: MAT.EYE, head: true, sdf: LOOK.ball, lo: [-3, 0.5, 13.2], hi: [3, 3.6, 16.3], cell: 0.2, bones: only('head') },
  { name: 'надклювье', mat: M.BEAK, head: true, sdf: bill, lo: [-1.4, 1.6, 12.1], hi: [1.4, 9.1, 15.5], cell: 0.1, bones: only('head') },
  { name: 'подклювье', mat: M.BEAK, head: true, sdf: lower, lo: [-1.2, 1.6, 11.9], hi: [1.2, 8.1, 13.6], cell: 0.1, bones: only('jaw') },
  { name: 'язык', mat: M.TONGUE, head: true, tiny: true, sdf: tongue, lo: [-0.7, 3, 13], hi: [0.7, 6.8, 13.7], cell: 0.09, bones: only('jaw') },
  { name: 'кольцо', mat: MAT.GOLD, head: true, tiny: true, sdf: ring, lo: [-0.95, 5.8, 11.6], hi: [0.95, 6.4, 13.5], cell: 0.07, bones: only('ring') },
  { name: 'ключ', mat: MAT.GOLD, head: true, tiny: true, sdf: key, lo: [-0.4, 5.4, 8.7], hi: [0.4, 7.0, 12.1], cell: 0.06, bones: only('key') },
  { name: 'тулово', mat: M.BODY, sdf: body, lo: [-3.8, -4.9, 2.4], hi: [3.8, 4.2, 12.6], cell: 0.2, bones: bodyW, flow: down },
  { name: 'плечо', mat: M.SLEEVE, twin: true, sdf: arm, lo: [0.7, -2.6, 3.6], hi: [8.6, 2.7, 12], cell: 0.15, bones: W.armBones, flow: (p) => (p[2] > ELBOW[2] ? W.U : F), aux: W.armAt },
  { name: 'кисть', mat: M.HAND, twin: true, sdf: HAND.sdf, lo: [4.8, -3, -0.8], hi: [11.8, 3.8, 6.8], cell: 0.13, bones: HAND.bones, flow: () => F, aux: (p) => { const l = HAND.local(p); return [l[0], l[2]]; } },
  { name: 'лапа', mat: M.LEG, twin: true, sdf: FOOT.sdf, lo: FOOT.box[0], hi: FOOT.box[1], cell: 0.11, bones: FOOT.bones, flow: () => [0, 1, 0] },
  { name: 'когти', mat: MAT.CLAW, twin: true, tiny: true, sdf: (x, y, z) => tufts(x, y, z, nails, 1e9, 0.01), lo: FOOT.box[0], hi: [FOOT.box[1][0], FOOT.box[1][1], 1], cell: 0.08, bones: FOOT.bones },
  plumes('маховые', M.FEATHER, quills(W, arm, LONG, COVERTS, 2), { twin: true }),
  plumes('хвост', M.FEATHER, (out) => tailFan(out, { pts: TAIL, n: 7, wide: 0.42, len: 6.2, w: 0.72, kind: 4, point: 0.6 })),
  plumes('загривок', M.FEATHER, ruff(NECK_ROWS, whole, headW, 5, wild), { head: true }),
  plumes('грудь', M.FEATHER, ruff(CHEST_ROWS, torso, bodyW, 6, { ...wild, lift: 0.2 })),
  ...PISTOL,
];

// ---------------------------------------------------------------- краска

const glsl = {
  common: LOOK.glsl + `const vec3 LEG=${v3(ANKLE)};\n`,
  furry: [0, 1],
  pen: `float pen(vec3 r,int m,float w){if(m==3)w*=.45;if(m==4)w*=.8;if(m==5||m==6||m==7)w*=.75;if(m==22)w*=.7;
 if(m==0)w=mix(-.05,w,step(1.95,length(vec3(abs(r.x),r.yz)-EYE)));return w;}`,
  paint: FEATHERS + W.glsl + `
/// Чёрное перо живёт блеском: тёмный низ, синий и лиловый отлив там, где свет скользит.
vec3 coal(float k){float g=1.-max(dot(n,v),0.),e=ss(.2,.75,.5+.5*sin(dot(n,vec3(1.3,.7,1.9))*2.4+n1*1.6));
 vec3 a=mix(C(0x15151d),C(0x303347),k);return mix(a,mix(C(0x3c4c78),C(0x4c4270),e),(.18+.4*g)*ss(.15,.8,k));}
void face(){coat(11.,4.);float near=length(vec3(abs(q.x),q.yz)-EYE);
 float hi=ss(.6,.68,hair(q+3.,f,1.7));c=coal(.3+.4*ss(.3,.8,h));strands();c=mix(c,C(0x5a6180),hi*.75*ss(.25,.5,h)*ss(1.7,2.3,near)); // редкие широкие блики, как тушью по чёрному
 vec3 e=inEye(q);float s=slit(q);
 if(e.z>-.2){c=mix(c,C(0x7b7e92),ss(.4,.32,s)*step(e.y,slitTop(e.x)-.05)*.9); // серая кожа под глазом
  float b=e.y-slitTop(e.x),k=clamp((e.x+1.7)/3.5,0.,1.);
  float lit_=cut(.42*pow(1.-k,.6)*ss(0.,.2,k)-abs(b-.75-.1*k))*step(.001,k);c=mix(c,C(0x737890),lit_*.7);h=mix(h,max(h,.4),lit_); // бровь подсвечена: чёрное на чёрном не видно
  c=mix(c,C(0x13131b),ss(.45,.2,b)*step(0.,b)*ss(1.9,1.5,abs(e.x)));
  ink=max(ink,ss(.17,.12,s));}
 if(near<2.9)foldK=0.;rimK=1.3*ss(1.6,2.4,near)+.2;rimT=-.04;fold=vec2(.2,.45);foldH=0.;}
void trunk(){coat(9.,3.6);float up=ss(5.2,6.,q.z);vec3 s=flank(18.);c=coal(mix(ss(.3,.8,h)*.8,mix(.15,.7,ss(.2,1.3,s.y)),up));vec3 k=c;strands();c=mix(c,mix(k,C(0x6f789c),ss(.2,.08,s.x)*.5),up);ink=max(ink,ss(.06,.02,s.x)*.8*up);rimK=1.3;rimT=0.;fold=vec2(.2,.5);foldH=0.;}
void shoulder_(){coat(10.,4.);vec3 s=sleeve();c=coal(mix(.2,.75,ss(.2,1.3,s.y)));c=mix(c,C(0x6f789c),ss(.2,.08,s.x)*.55);ink=max(ink,ss(.06,.02,s.x)*.8);rimK=1.3;fold=vec2(.2,.5);foldH=0.;}
void feather(){vec4 g=quill();float u=g.x,t=g.y,k=g.z,id=g.w,w=abs(u),b=barbs(u,t,14.);
 coat(9.,4.);soft=.2;ridge=0.;foldK=0.;
 float side=ss(-.15,.25,u),lit=mix(.25,.72,side)*ss(-.1,.5,t)+(b-.5)*.35;
 if(k<.5)lit*=.75;if(k>1.5&&k<2.5)lit+=.18;c=coal(clamp(lit,0.,1.));
 // светлая кромка пера: без неё чёрное слипается
 float edge=ss(.62,.9,max(w,ss(.7,1.,t)*(.55+.5*w)))*(.55+.6*b);c=mix(c,k<.5?C(0x4a5070):C(0x6f789c),edge*(k>3.5&&k<4.5?.55:.7)*ss(.12,.4,t));
 c*=mix(.62,1.12,ss(0.,.6,t));
 c=mix(c,C(0x7c86aa),line(u,.05)*ss(.98,.7,t)*ss(.1,.3,t)*.55);
 if(k<4.5)ink=max(ink,line(fract(t*3.+w*.55+id*.37)-.5,.025)*ss(.45,.7,w)*ss(.3,.5,t)*.8);
 rimK=.5;rimT=-.02;}
void hand(){coat(10.,4.);float f=aux.x,s=aux.y,side=ss(1.12,1.28,s-.2*(f-1.2))*step(f,2.4);
 float mid=abs(s)<.38+.05*f?0.:sign(s)*mix(.6,1.02,ss(1.2,3.8,f)),u=(s-mid)*1.7,b=noise(vec3((f*1.5-abs(u)*1.3)*3.4,u*.6,mid*5.));
 c=mix(C(0x5a5f78),C(0x2a2c3a),ss(1.9,3.6,f+(b-.5)*.9+side*.3));c*=.84+.32*b;
 float open=ss(1.,1.7,f)*(1.-side);c=mix(c,C(0x8089a8),line(u,.05)*open*.6);strands();rimK=1.2;fold=vec2(.12,.34);foldH=0.;}
void beak(){gloss=.8*ss(4.6,5.6,q.y);c=mix(C(0x8b8e9e),C(0x4b4e5d),ss(5.2,8.6,q.y));c=mix(c,C(0x5c5f70),ss(14.,14.9,q.z)*ss(6.5,4.,q.y)*.6);c*=.9+.2*noise(q*vec3(3.,1.,5.));
 float e=max(q.y-5.,0.),m=q.z-(13.42-.02*(q.y-3.)-.055*e*e),in_=ss(.045,.03,abs(m));ink=max(ink,line(m,.075)*(1.-in_));if(in_>0.){c=mix(c,C(0x4a1620),in_);gloss*=1.-in_;}
 fold=vec2(.2,.45);}
bool paint(){
 if(mat==0)face();else if(mat==1)trunk();else if(mat==2)shoulder_();else if(mat==3)feather();else if(mat==4)hand();
 else if(mat==5){leg_(C(0x5b6074),C(0x33364a));}
 else if(mat==6)beak();
 else if(mat==7){c=C(0xd7757c)*(.9+.2*n1);gloss=.5;ink=max(ink,line(q.x,.04)*.6);}
 else if(mat==24){c=C(0x1d1d26);gloss=.7;}
 else if(mat==20){ink=ss(-.1,-.05,slit(q));eye(EYE,slitTop(inEye(q).x),-.92,.5,.3,C(0x8a5a2a),C(0x4a2a18),C(0x767a90));}
 else return false;
 return true;}`,
};

export default {
  key: 'vorona', name: 'Карга', alt: 'Ворона Карга', rig, parts: PARTS, glsl,
  page: {
    fans: fanData(W), lay: [0.14, -0.6, -0.8], eye: [0, 1.5, 2.3], face: 14.2, mid: 8.8,
    moves: {
      idle(t, a) {
        // косится: замерла — и рывком другим глазом
        const b = sin(t * 2.1), beat = t * 0.62, k = floor(beat), side = (i) => (sin(i * 12.9898) > 0 ? 1 : -1) * (0.55 + 0.45 * abs(sin(i * 4.1))), g = mix(side(k - 1), side(k), step(0, 0.09, beat - k)), tilt = step(0.5, 0.56, beat - k) * step(0.98, 0.9, beat - k);
        return pose({ hz: -0.4 + b * 0.05, hx: sin(t * 0.7) * 0.2, hr: sin(t * 0.7) * 0.03, sp: 0.02 + b * 0.02, gp: 0.05 - tilt * 0.05, gw: g * 0.5 + 0.1, gr: g * 0.12 + tilt * g * 0.2, ex: -g * 0.75, lid: 0.16 + 0.12 * tilt,
          FRx: 2.1, FLx: 2.2, FRy: -0.3, FLy: 0.6, FRw: 0.4, FLw: 0.3, ...a.rig.page.hips(b * 0.05), tp: b * 0.03, tw: 0.5 });
      },
      walk(ph, a) {
        // вразвалку: таз валится на опорную лапу, крылья в боки
        const p = walk(ph), w = ph * TAU, s = sin(w + 0.15);
        return pose({ ...p, FRy: p.FRy * 0.85, FLy: p.FLy * 0.85, ...a.rig.page.hips(0.1 * cos(2 * w)), hx: s * 0.75, hr: s * 0.2, sr: -s * 0.16, sw: p.sw * 0.5, hw: p.hw * 1.5, gr: -s * 0.05, gw: 0.12, gp: 0.05 + 0.05 * cos(2 * w), ex: -0.35, lid: 0.16, tw: 0.9 });
      },
      run(ph, a) {
        const p = run(ph), w = ph * TAU, o = {};
        for (const [q, m] of [['R', 1], ['L', -1]]) { const c = cos(w - 0.25) * m; Object.assign(o, { ['A' + q + 'x']: 2.6, ['A' + q + 'y']: -3.4 + 0.7 * c, ['A' + q + 'z']: -0.6 + 1.1 * c, ['p' + q + 'x']: 0.6, ['p' + q + 'y']: -1, ['p' + q + 'z']: 0.3, ['u' + q]: 1, ['f' + q + 'x']: 0.42, ['f' + q + 'y']: -0.85, ['f' + q + 'z']: 0.1 + 0.25 * c, ['n' + q + 'x']: -0.5, ['n' + q + 'y']: 0.1, ['n' + q + 'z']: -0.85, ['c' + q]: 0.05 }); }
        return pose({ ...p, ...o, sw: p.sw * 0.4, hp: -0.36, gp: -0.02, tp: 0.25 });
      },
      crouch: (t, ph, move, a) => ({ ...crouch(t, ph, move), ...a.rig.page.fold(0.15 * sin(t * 2.6)), hp: -0.2, sp: -0.2, tp: 0.1 }),
    },
    pace: { walk: { cycle: 1.0, reach: 3.4, stance: 0.6 } },
    /// Кулаки в боки.
    hips: (d = 0) => {
      const o = {};
      for (const q of 'RL') Object.assign(o, { ['A' + q + 'x']: 1.15, ['A' + q + 'y']: 0.5 + d, ['A' + q + 'z']: -3.0, ['p' + q + 'x']: 1, ['p' + q + 'y']: -0.9, ['p' + q + 'z']: 0.1,
        ['u' + q]: 1, ['f' + q + 'x']: -0.55, ['f' + q + 'y']: 0.7, ['f' + q + 'z']: -0.45, ['n' + q + 'x']: -0.7, ['n' + q + 'y']: -0.65, ['n' + q + 'z']: -0.1, ['c' + q]: 0.92 });
      return o;
    },
    tune(p, a, dt) {
      const land = a.shot?.name === 'jump' ? step(0.8, 0.9, a.shot.t) * step(1.22, 1.06, a.shot.t) : 0; // крылья в стороны: кончики не уходят в площадку
      for (const s of 'RL') { p['A' + s + 'z'] += 2.6 * land; p['A' + s + 'x'] += 1.2 * land; }
      const { near } = a.rig.page, shot = a.shot?.name, t = a.shot?.t ?? 0;
      near(a, 'fan', shot === 'jump' ? step(0.1, 0.25, t) * step(1.05, 0.9, t) : shot === 'dash' ? step(0.1, 0.2, t) * step(0.7, 0.5, t) * 0.8 : shot === 'push' ? 0.5 : 0.7 * a.fast * a.move * (1 - a.sit) * (1 - a.gun), 14, dt);
      near(a, 'beak', shot === 'push' && t > 0.3 && t < 0.6 ? 0.4 : shot === 'jump' && t > 0.25 && t < 0.8 ? 0.3 : 0.07 + 0.03 * sin(a.t * 2.1), 20, dt);
      near(a, 'free', a.shot ? 0 : 1, 14, dt);
      p.gz -= 0.6 * a.gun; p.gx += 0.45 * a.gun; // пистолет ниже и правее, чтобы ключ висел рядом, а не в баке
      // ключ — маятник: отстаёт от головы и качается сам
      const w = a.key ??= { x: 0, y: 0, vx: 0, vy: 0, yaw: p.gw, z: 0 }, pull = clamp((a.d.hv?.[1] ?? 0) * 0.03, -0.6, 0.6), spin = clamp((p.gw - w.yaw) / max(dt, 1e-3) * 0.08, -1, 1);
      w.yaw = p.gw; w.vx += (-60 * (w.x - pull) - 3.2 * w.vx + 5 * a.move * sin(a.ph * TAU * 2)) * dt; w.vy += (-60 * (w.y + spin) - 3.2 * w.vy + 6 * a.move * sin(a.ph * TAU)) * dt; w.x = clamp(w.x + w.vx * dt, -0.9, 0.9); w.y = clamp(w.y + w.vy * dt, -0.9, 0.9);
    },
    drive(put, k) {
      const { Q, B, actor } = k, w = actor.key ?? { x: 0, y: 0 }, level = euler(0, 0, k.p.gw);
      put(B.jaw, qmul(Q[B.head], euler(-(actor.beak ?? 0), 0, 0)));
      // кольцо сидит в клюве, а ключ всегда висит отвесно
      put(B.ring, slerp(Q[B.jaw], qmul(level, euler(w.x * 0.5, w.y * 0.5, 0)), 0.7));
      put(B.key, qmul(level, euler(w.x, w.y, 0.5)));
      actor.rig.page.turnFans(put, k);
    },
    fold, turnFans, near, own: ownWings,
  },
};
