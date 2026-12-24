// Батон — голубь с крыши: грудь колесом, голова втянута, изумрудно-лиловый воротник, две полосы на крыле.
import { min, max, abs, hypot, sin, cos, PI, clamp, step, add, sub, norm, melt, carve, egg, cone, tuft, tufts, flip, only, skeleton, PISTOL, MAT } from './kit.mjs';
import { v3, each, plumes, ruff, quills, fold, wing, fanData, turnFans, claw, trunkBones, tailFan, look, ownWings, near, FEATHERS } from './birds.mjs';

// ---------------------------------------------------------------- суставы

const NECK = [0, 0.5, 12.6], SHOULDER = [3.45, 0.7, 9.6], ELBOW = [5.6, 0.2, 7.2], WRIST = [7.6, 0.6, 5.05];
const HIP = [1.75, 0.1, 5.0], KNEE = [1.85, -0.5, 2.75], ANKLE = [1.95, 0.0, 0.6];
const TAIL = [[0, -3.0, 6.2], [0, -4.5, 5.1], [0, -6.0, 4.1], [0, -7.4, 3.3]];
const FINGERS = [
  ['idx', [[1.5, 0, 0.72], [2.7, 0.05, 0.92], [3.9, 0.2, 1.0]], [0.56, 0.52, 0.22]],
  ['mid', [[1.6, 0, 0], [3.0, 0.05, 0], [4.4, 0.25, 0]], [0.6, 0.56, 0.22]],
  ['pin', [[1.5, 0, -0.72], [2.6, 0.05, -0.92], [3.7, 0.2, -1.0]], [0.56, 0.5, 0.22]],
  ['thu', [[0.5, 0.25, 0.85], [1.2, 0.5, 1.55], [2.0, 0.62, 2.0]], [0.52, 0.46, 0.2]],
];
const W = wing({ shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, fingers: FINGERS }), { HAND, F } = W;
const FOOT = claw({ hip: HIP, knee: KNEE, ankle: ANKLE, r: 0.42 });
const JAW = [0, 2.6, 13.75];
const rig = skeleton({
  at: { hips: [0, -0.2, 5.6], spine: [0, -0.1, 6.7], chest: [0, 0.1, 8.0], neck: [0, 0.5, 10.6], head: NECK, ear: [2, 0, 15], shoulder: SHOULDER, elbow: ELBOW, wrist: WRIST, hip: HIP, knee: KNEE, ankle: ANKLE, ball: FOOT.ball },
  hand: HAND, tail: TAIL, knee: -1, heel: FOOT.heel, extra: [...W.extra, { name: 'jaw', parent: 'head', at: JAW }],
});

// ---------------------------------------------------------------- тулово

const HEM = each([0, 1, 2, 3, 4, 5, 6].map((i) => { const a = i / 7 * 2 * PI + 0.2, c = [1.85, 0.0], x = sin(a), y = cos(a); return [[c[0] + x * 0.8, c[1] + y * 0.85, 3.8], [c[0] + x * 0.85, c[1] + y * 0.9, 3.2], [c[0] + x * 0.72, c[1] + y * 0.78, 2.45 + 0.25 * (i % 2)], 0.55]; }));
const torso = (x, y, z) => {
  const a = abs(x);
  let d = melt(egg(x, y, z, 0, -0.2, 6.6, 3.95, 3.8, 3.05), egg(x, y, z, 0, 1.25, 8.8, 3.95, 3.7, 3.3), 1.6);
  d = melt(d, cone(x, y, z, [0, 0.9, 10.0], [0, 0.7, 11.8], 3.35, 2.75), 1.6);
  d = -melt(-d, 11.9 - z, 1.2);
  d = melt(d, cone(x, y, z, [0, -2.6, 6.4], [0, -4.3, 5.2], 1.7, 0.75), 1.2);
  return melt(d, egg(a, y, z, 1.85, 0.0, 4.4, 1.25, 1.35, 1.45), 0.9);
};
const body = (x, y, z) => { const d = torso(x, y, z); return z < 4.6 ? tufts(x, y, z, HEM, d, 0.18) : d; };
const bodyW = trunkBones({ waist: 6.2, breast: 7.8, neck: [9.8, 11.8], thigh: [5.6, 4.2] });

// ---------------------------------------------------------------- голова

const EYE = [1.72, 2.2, 15.15], EYE_R = 1.45, LOOK = look({ at: EYE, r: EYE_R, turn: 0.5, top: [0.32, 0.4], rx: 1.22, rz: 0.98, drop: -0.02 });
const NAPE = each([
  [[0.6, -1.9, 15.4], [0.9, -3.0, 15.0], [1.0, -3.9, 14.2], 0.7], [[1.7, -1.4, 15.2], [2.4, -2.4, 14.6], [2.7, -3.2, 13.7], 0.7],
  [[2.5, -0.4, 14.4], [3.2, -1.1, 13.6], [3.5, -1.7, 12.7], 0.65], [[1.1, -2.0, 14.2], [1.6, -3.1, 13.5], [1.7, -3.8, 12.6], 0.75], [[0.1, -2.0, 14.4], [0.2, -3.3, 13.7], [0.1, -4.1, 12.8], 0.7],
]);
const head = (x, y, z) => {
  const a = abs(x);
  let d = egg(x, y, z, 0, 0.6, 15.0, 3.2, 3.3, 2.9);
  d = melt(d, cone(x, y, z, [0, 0.75, 11.2], [0, 0.6, 13.9], 3.2, 2.75), 1.4);
  d = melt(d, egg(a, y, z, 1.5, 2.1, 13.7, 1.5, 1.6, 1.2), 0.9);
  d = melt(d, cone(x, y, z, [0, 2.6, 15.0], [0, 4.2, 14.5], 1.3, 0.8), 0.8);
  d = tufts(x, y, z, NAPE, d, 0.5);
  d = LOOK.cut(melt(d, cone(a, y, z, [0.5, 3.75, 15.15], [2.55, 2.3, 16.35], 0.5, 0.16), 0.5), a, y, z);
  return max(d, 10.9 - z);
};
const headW = (p) => { const n = step(13.6, 11.6, p[2]); return [['neck', n], ['head', 1 - n]]; };
/// Надклювье: горбинка, крючок, снизу срезано ровно — там линия рта. Сверху две восковицы.
const MOUTH = (y) => 13.6 - 0.08 * (y - 3.4) - 0.11 * max(y - 5.3, 0) ** 2;
const bill = (x, y, z) => {
  let d = melt(cone(x, y, z, [0, 3.2, 14.2], [0, 5.3, 14.1], 1.15, 0.8), cone(x, y, z, [0, 5.3, 14.05], [0, 6.7, 13.3], 0.78, 0.34), 0.3);
  d = melt(d, cone(x, y, z, [0, 6.7, 13.3], [0, 7.0, 12.45], 0.34, 0.07), 0.25);
  d = max(d, MOUTH(y) + 0.02 - z);
  d = melt(d, egg(abs(x), y, z, 0.48, 4.15, 14.85, 0.6, 1.0, 0.5), 0.12);
  return carve(d, egg(abs(x), y, z, 0.62, 5.05, 14.62, 0.13, 0.34, 0.1), 0.08);
};
const lower = (x, y, z) => max(melt(cone(x, y, z, [0, 3.0, 13.4], [0, 5.3, 13.25], 0.95, 0.5), cone(x, y, z, [0, 5.3, 13.25], [0, 6.25, 12.95], 0.5, 0.15), 0.2), z - MOUTH(y) + 0.02);

// ---------------------------------------------------------------- перья

const arm = W.arm([2.05, 1.8, 1.08], 1.75);
const LONG = [[3.0, 0.7], [3.5, 0.72], [4.0, 0.72], [4.4, 0.68], [4.7, 0.64], [4.5, 0.56]];
const COVERTS = [[-0.95, 2.3, 0.78, 1, 7], [-0.35, 1.9, 0.76, 1, 7], [0.3, 1.6, 0.74, 2, 7], [0.95, 1.4, 0.7, 2, 6], [1.5, 1.3, 0.66, 2, 5]];
const whole = (x, y, z) => melt(cone(x, y, z, [0, 0.75, 11.2], [0, 0.6, 13.9], 3.25, 2.8), torso(x, y, z), 1.8);
const NECK_ROWS = [[13.2, 19, 1.45, 0.52], [12.55, 20, 1.55, 0.54], [11.9, 21, 1.6, 0.56]];
const BELLY_ROWS = [[7.6, 21, 1.7, 0.8], [6.6, 20, 1.7, 0.8], [5.6, 18, 1.6, 0.78]];
const CHEST_ROWS = [[12.0, 18, 1.5, 0.56], [11.2, 22, 1.65, 0.58], [10.4, 23, 1.7, 0.62], [9.5, 23, 1.7, 0.68], [8.6, 23, 1.6, 0.72]];

// ---------------------------------------------------------------- части

const M = { HEAD: 0, BODY: 1, SLEEVE: 2, FEATHER: 3, HAND: 4, LEG: 5, BEAK: 6 };
const down = () => [0, 0.1, -1], nails = FOOT.nails();
const PARTS = [
  { name: 'голова', mat: M.HEAD, head: true, sdf: head, lo: [-4.1, -4.6, 10.7], hi: [4.1, 5, 18.3], cell: 0.13, bones: headW, flow: (p) => norm([p[0] * 0.2, -0.55, -0.6 - 0.3 * step(14, 12, p[2])]) },
  { name: 'глаза', mat: MAT.EYE, head: true, sdf: LOOK.ball, lo: [-3.4, 0.6, 13.5], hi: [3.4, 3.8, 16.8], cell: 0.2, bones: only('head') },
  { name: 'надклювье', mat: M.BEAK, head: true, sdf: bill, lo: [-1.5, 2, 12.2], hi: [1.5, 7.4, 15.7], cell: 0.09, bones: only('head') },
  { name: 'подклювье', mat: M.BEAK, head: true, sdf: lower, lo: [-1.2, 1.9, 12.2], hi: [1.2, 6.6, 13.9], cell: 0.09, bones: only('jaw') },
  { name: 'тулово', mat: M.BODY, sdf: body, lo: [-4.6, -5.4, 2.2], hi: [4.6, 5.4, 13.2], cell: 0.21, bones: bodyW, flow: down },
  { name: 'плечо', mat: M.SLEEVE, twin: true, sdf: arm, lo: [1.2, -2.2, 3.6], hi: [9, 3.2, 12], cell: 0.15, bones: W.armBones, flow: (p) => (p[2] > ELBOW[2] ? W.U : F), aux: W.armAt },
  { name: 'кисть', mat: M.HAND, twin: true, sdf: HAND.sdf, lo: [5.2, -3, -0.8], hi: [12.2, 4.2, 6.8], cell: 0.13, bones: HAND.bones, flow: () => F, aux: (p) => { const l = HAND.local(p); return [l[0], l[2]]; } },
  { name: 'лапа', mat: M.LEG, twin: true, sdf: FOOT.sdf, lo: FOOT.box[0], hi: FOOT.box[1], cell: 0.11, bones: FOOT.bones, flow: () => [0, 1, 0] },
  { name: 'когти', mat: MAT.CLAW, twin: true, tiny: true, sdf: (x, y, z) => tufts(x, y, z, nails, 1e9, 0.01), lo: FOOT.box[0], hi: [FOOT.box[1][0], FOOT.box[1][1], 1], cell: 0.08, bones: FOOT.bones },
  plumes('маховые', M.FEATHER, quills(W, arm, LONG, COVERTS), { twin: true }),
  plumes('хвост', M.FEATHER, (out) => tailFan(out, { pts: TAIL, n: 7, wide: 0.36, len: 5.6, w: 0.8, kind: 4 })),
  plumes('воротник', M.FEATHER, ruff(NECK_ROWS, whole, headW, 5, { lift: 0.25, skip: arm }), { head: true }),
  plumes('манишка', M.FEATHER, ruff(CHEST_ROWS, torso, bodyW, 6, { skip: arm })),
  plumes('пузо', M.FEATHER, ruff(BELLY_ROWS, torso, bodyW, 7, { lift: 0.1, skip: arm })),
  ...PISTOL,
];

// ---------------------------------------------------------------- краска

const glsl = {
  common: LOOK.glsl + `const vec3 LEG=${v3(ANKLE)};\n`,
  furry: [0, 1],
  pen: `float pen(vec3 r,int m,float w){if(m==3)w*=.5;if(m==4)w*=.8;if(m==5||m==6)w*=.75;
 if(m==0)w=mix(-.05,w,step(2.05,length(vec3(abs(r.x),r.yz)-EYE)));return w;}`,
  paint: FEATHERS + W.glsl + `
const int SLATE=0x59668a,PEARL=0xb4b8c6,DARK=0x343845;
/// Воротник переливается: изумруд ↔ лиловый по высоте и по углу к глазу.
vec3 sheen(float z){float e=ss(-.35,.35,sin(z*2.1+dot(n,v)*3.2+n1*1.4)),g=1.-max(dot(n,v),0.);
 vec3 a=mix(C(0x2f9a80),C(0x57c79a),ss(.2,.8,e)),b=mix(C(0x6b5490),C(0x9a78b4),ss(.2,.8,e));return mix(a,b,ss(10.9,9.8,z+(g-.4)*1.2+(e-.5)*.5));}
void face(){coat(11.,4.);float near=length(vec3(abs(q.x),q.yz)-EYE),z=q.z+(h-.5)*.5;
 c=mix(C(SLATE),C(0x7482a6),ss(15.,17.6,q.z)*.7);c=mix(c,C(0x465273),ss(.2,-1.6,q.y)*.5);
 vec3 t=tiles(vec2(atan(q.x,q.y-.5)*3.1,(18.-q.z)*1.3));c*=mix(1.,.8,ss(.12,.02,t.x)*ss(2.,.5,q.y));
 c=mix(c,sheen(q.z),cut(12.5-z+.35*sin(atan(q.x,q.y)*15.)));
 strands();
 vec3 e=inEye(q);float s=slit(q);
 if(e.z>-.2){c=mix(c,C(0xb3afc2),ss(.42,.34,s)*step(e.y,slitTop(e.x)-.1)*.8); // светлое веко снизу
  float b=e.y-slitTop(e.x),k=clamp((e.x+1.75)/3.7,0.,1.),w=.7*pow(1.-k,.75)*ss(0.,.15,k)+.08*(h-.5);c=mix(c,C(0x1d2236),cut(w-b)*step(-.05,b)*step(.001,k)); // бровь: к виску сходит на нет
  ink=max(ink,ss(.17,.12,s));}
 // угол рта: ухмылка на щеке
 float x=abs(q.x),m=q.z-13.52-.3*(x-1.)*(x-1.);if(q.y>1.8)ink=max(ink,line(m,.065*(1.4-.4*x))*step(.7,x)*step(x,2.1));
 if(near<2.3)foldK=0.;rimK=ss(1.8,2.6,near);rimT=.08;fold=vec2(.22,.48);foldH=0.;}
void trunk(){coat(9.,3.6);float a=atan(q.x,q.y-.2),z=q.z+(h-.5)*.7;
 c=mix(C(0xa7abbb),C(0xd2d3da),ss(8.,5.,q.z)*ss(-1.5,1.5,q.y));c=mix(c,C(0x7f8499),ss(-1.,-3.5,q.y)*.7);
 float up=ss(4.4,5.2,q.z);vec3 s=flank(20.),k=c;strands();c=mix(c,k*mix(.78,1.08,ss(.2,1.3,s.y)),up);float row=q.z+s.y*.95;c=mix(c,sheen(q.z),ss(9.9,10.1,row+.5*hash(vec3(s.z))));ink=max(ink,ss(.06,.02,s.x)*.8*up);rimT=.1;fold=vec2(.2,.5);foldH=0.;}
void shoulder_(){coat(10.,4.);vec3 s=sleeve();c=mix(C(0xa3a8ba),C(0xcdd0da),ss(.2,1.3,s.y))*(.95+.1*hash(vec3(s.z)));ink=max(ink,ss(.07,.03,s.x)*.75);fold=vec2(.2,.5);foldH=0.;rimT=.06;}
void feather(){vec4 g=quill();float u=g.x,t=g.y,k=g.z,id=g.w,w=abs(u);
 coat(9.,4.);soft=.2;float b=barbs(u,t,14.),e=.05*sin(u*7.+id*2.);ridge=0.;foldK=0.;
 if(k<.5){ // маховые: тёмные, у корня светлее
  c=mix(C(0x6d7284),C(0x2b2e3a),ss(.25,.8,t+e+(b-.5)*.12));}
 else if(k<1.5){ // вторые: серые, поперёк чёрная полоса — на сложенном крыле их две
  c=mix(C(0xa6aabb),C(0x8b90a4),ss(.4,1.,t));c=mix(c,C(0x24262f),cut(t-.62+e+(b-.5)*.07)*(1.-cut(t-.86+e)));}
 else if(k<2.5){c=mix(C(0xb9bdca),C(0xced1da),ss(.3,.9,t));c=mix(c,C(0x474b5c),ss(.86,.94,t+w*w*.12)*.9);}
 else if(k<4.5){ // хвост: сизый с чёрной каймой
  c=mix(C(0x7c8298),C(0x9498a9),t);c=mix(c,C(0x22242d),cut(t-.74+e+(b-.5)*.06)*(1.-cut(t-.95)));}
 else{ // воротник и манишка
  float z=k<5.5?12.9-id*.65:(11.7-id*.82);c=sheen(z-t*.9);
  if(k<5.5&&id<.5)c=mix(C(SLATE),c,ss(.55,.8,t+e));
  if(k>5.5)c=mix(c,C(0xaaaebe),ss(3.,4.7,id+t*.9));
  if(k>6.5)c=mix(C(0xa9acba),C(0xdcdce0),ss(.1,.9,t))*(.94+.12*hash(vec3(id,floor(q.x*2.),floor(q.y*2.))));
 c*=mix(.7,1.16,ss(.05,.9,t));}
 c*=.84+.3*b;c*=mix(1.,.74,ss(.55,1.,w)*.6);
 ink=max(ink,line(u,k>4.5?.045:.05)*ss(.98,.8,t)*.6);
 // бородки расходятся: пара щелей на краю
 if(k<4.5)ink=max(ink,line(fract(t*3.+w*.55+id*.37)-.5,.02)*ss(.45,.7,w)*ss(.3,.5,t)*.8);
 rimK=.3;rimT=.05;}
void hand(){coat(10.,4.);float f=aux.x,s=aux.y,side=ss(1.12,1.28,s-.2*(f-1.2))*step(f,2.4);
 // пальцы — концы перьев: свой стержень у каждого, бородки вкось, концы тёмные
 float mid=abs(s)<.38+.05*f?0.:sign(s)*mix(.6,1.02,ss(1.2,3.9,f)),u=(s-mid)*1.7,b=noise(vec3((f*1.5-abs(u)*1.3)*3.4,u*.6,mid*5.));
 c=mix(C(0xa9aebf),C(0x2b2e3a),ss(1.7,3.,f+(b-.5)*.9+side*.3));c*=.86+.28*b;
 float open=ss(1.,1.7,f)*(1.-side);ink=max(ink,line(u,.045)*open*.7);ink=max(ink,line(fract(f*.8+abs(u)*.7+mid)-.5,.02)*ss(.3,.6,abs(u))*open*.7);
 strands();fold=vec2(.12,.34);foldH=0.;}
void beak(){gloss=.75;c=mix(C(0x8d8a92),C(0x4a4851),ss(4.2,6.,q.y));c*=.92+.16*n1;
 float up=ss(14.42,14.52,q.z+.12*n1)*ss(5.35,5.15,q.y-.4*(q.z-14.6));c=mix(c,C(0xf1e6d2)*(.9+.15*n2),up); // восковица
 float e=max(q.y-5.3,0.),m=q.z-(13.6-.08*(q.y-3.4)-.11*e*e);ink=max(ink,line(m,.055));
 ink=max(ink,1.-ss(.1,.2,length((vec3(abs(q.x),q.yz)-vec3(.62,5.07,14.62))*vec3(1.,.42,1.4))));fold=vec2(.2,.45);}
bool paint(){
 if(mat==0)face();else if(mat==1)trunk();else if(mat==2)shoulder_();else if(mat==3)feather();else if(mat==4)hand();
 else if(mat==5)leg_(C(0xe8792b),C(0xb84a1c));
 else if(mat==6)beak();
 else if(mat==24){c=C(0x2f2a2e);gloss=.6;}
 else if(mat==20){ink=ss(-.1,-.05,slit(q));eye(EYE,slitTop(inEye(q).x),-.98,.6,.27,C(0xffa726),C(0xe2551a),C(0x4d5877));}
 else return false;
 return true;}`,
};

export default {
  key: 'golub', name: 'Батон', alt: 'Голубь Батон', rig, parts: PARTS, glsl,
  page: {
    fans: fanData(W), lay: [0.1, -0.76, -0.62], eye: [0, 1.5, 2.2], face: 14.2, mid: 8.6,
    moves: {
      idle(t, a) {
        const b = sin(t * 2.3), beat = t * 0.8, k = floor(beat), jerk = (i) => sin(i * 12.9898) * 0.5 + sin(i * 4.1) * 0.5, g = mix(jerk(k - 1), jerk(k), step(0, 0.12, beat - k));
        return pose({ hz: -0.45 + b * 0.05, hx: sin(t * 0.8) * 0.12, hp: 0.06, sp: 0.05 + b * 0.025, gp: 0.05 + 0.05 * jerk(k + 40), gw: g * 0.4 + 0.05, gr: g * 0.1, ex: g * 0.3,
          FRx: 2.3, FLx: 2.35, FRy: -0.2, FLy: 0.5, FRw: 0.35, FLw: 0.35, FRk: 0.15, FLk: 0.15, ...a.rig.page.fold(b * 0.06), tp: 0.05 + b * 0.02, tw: 0.4 });
      },
      walk(ph, a) {
        const p = walk(ph), u = ph * 2 - floor(ph * 2);
        a.bob = mix(-0.55, 0.75, step(0, 0.3, u) * step(1, 0.35, u));
        return pose({ ...p, FRy: p.FRy * 0.75, FLy: p.FLy * 0.75, ...a.rig.page.fold(0.1 * sin(ph * TAU * 2)), hp: 0.03, sp: 0.02, sw: p.sw * 0.3, hw: p.hw * 0.7, hr: p.hr * 1.5, gp: 0.05, gw: 0, gr: 0, tw: 0.5, tp: p.tp + 0.05 });
      },
      crouch: (t, ph, move, a) => ({ ...crouch(t, ph, move), ...a.rig.page.fold(0.15 * sin(t * 2.6)), hp: -0.1, sp: -0.12, tp: 0.1 }),
      run(ph, a) {
        // два шага бегом — и подлёт: взмах, лапы поджаты
        const p = run(ph), g = step(-0.1, 0.7, sin(ph * TAU / 2.5)), f = ph * TAU * mix(1, 2, g), c = cos(f), s = sin(f), k = mix(0.75, 1, g), o = {};
        for (const q of 'RL') Object.assign(o, { ['A' + q + 'x']: 3.6 + 0.9 * abs(s), ['A' + q + 'y']: -1.6 - 0.5 * s, ['A' + q + 'z']: 0.6 + 3.6 * c * k, ['p' + q + 'x']: 0.3, ['p' + q + 'y']: -1, ['p' + q + 'z']: 0.2,
          ['u' + q]: 1, ['f' + q + 'x']: 0.9, ['f' + q + 'y']: -0.45, ['f' + q + 'z']: 0.55 * sin(f + 0.9) * -1 + 0.1, ['n' + q + 'x']: -0.2, ['n' + q + 'y']: -0.25, ['n' + q + 'z']: -1, ['c' + q]: 0.02 });
        const air = { FRy: mix(p.FRy, -1.6, g), FLy: mix(p.FLy, -1.2, g), FRz: mix(p.FRz, 1.5, g), FLz: mix(p.FLz, 1.2, g), FRa: mix(p.FRa, -0.9, g), FLa: mix(p.FLa, -0.7, g) };
        a.bob = 0.4;
        return pose({ ...p, ...air, ...o, hp: -0.28, sp: -0.1, sw: 0, hw: p.hw * 0.4, gp: -0.02, up: g * 2.6 + g * 0.5 * -c, tp: 0.2 + 0.1 * c, tu: 0, tw: 0.3 });
      },
    },
    pace: { walk: { cycle: 0.8, reach: 3.0, stance: 0.6 } },
    tune(p, a, dt) {
      const shot = a.shot?.name, t = a.shot?.t ?? 0;
      const land = shot === 'jump' ? step(0.8, 0.9, t) * step(1.22, 1.06, t) : 0; // крылья в стороны: кончики не уходят в площадку
      for (const s of 'RL') { p['A' + s + 'z'] += 2.6 * land; p['A' + s + 'x'] += 1.2 * land; }
      a.rig.page.near(a, 'fan', shot === 'jump' ? step(0.1, 0.25, t) * step(1.05, 0.9, t) : shot === 'dash' ? step(0.1, 0.2, t) * step(0.7, 0.5, t) * 0.8 : shot === 'push' ? 0.45 : a.fast * a.move * (1 - a.sit) * (1 - a.gun), 16, dt);
      a.rig.page.near(a, 'beak', shot === 'push' && t > 0.3 && t < 0.6 ? 0.45 : shot === 'jump' && t > 0.25 && t < 0.8 ? 0.35 : 0, 22, dt);
      a.rig.page.near(a, 'peck', a.move > 0.3 ? a.bob ?? 0 : 0, 24, dt);
      a.rig.page.near(a, 'free', a.shot ? 0 : 1, 14, dt);
    },
    drive(put, k) {
      const { Q, P, B, actor } = k, at = add(P[B.head], qrot(Q[B.head], [0, (actor.peck ?? 0) * 0.55, 0]));
      put(B.neck, Q[B.neck], add(P[B.neck], qrot(Q[B.chest], [0, (actor.peck ?? 0) * 0.25, 0])));
      put(B.head, Q[B.head], at);
      put(B.jaw, qmul(Q[B.head], euler(-(actor.beak ?? 0), 0, 0)));
      actor.rig.page.turnFans(put, k);
    },
    fold,
    turnFans, near, own: ownWings,
  },
};
