// Предметы двора в объёме: рисунок с листа, дырки вырезаны, даль тает в цвет неба за ней.
// Что за поверхность, говорит прозрачность вершины (`space::mark`): 0 — небо, 0.7 — контур тушью (видна только
// изнанка оболочки), 0.92 — крона, 0.935 — краска без рисунка, 0.95 — дом, 0.965 — машина (0.9675 — её стёкла), 0.98 — вещь в руках,
// 0.991 — гладкая матовая поверхность, от 0.992 до 0.998 — лепное без рисунка, 1 — вещь во дворе.
// Чушпан (`clay.rs`) и вода «Лужи» (`minigames::luzha`) — в конце, под `@if(CLAY)` и `@if(WATER)`.
// Картинка «как с нагрудной камеры» (`look.rs`) — в самом конце, под `@if(REAL)`.
import bevy_sprite_render::mesh2d::{functions::get_world_from_local, vertex_output::VertexOutput, view_bindings::view};
@if(!CLAY && !WATER)
import bevy_sprite_render::mesh2d::{functions::{mesh2d_position_local_to_world, mesh2d_position_world_to_clip, mesh2d_normal_local_to_world}, vertex_input::{Vertex, decompress_vertex}};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var sheet: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var sheet_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> tint: vec4<f32>;

struct Light {
    // фонари пачками по четыре: где стоят и единица, делённая на радиус
    x: array<vec4<f32>, 6>,
    y: array<vec4<f32>, 6>,
    r: array<vec4<f32>, 6>,
    beam: array<vec4<f32>, 3>,
    decks: vec4<f32>,
    fog: vec4<f32>,
    veil: vec4<f32>,
    reach: array<vec4<f32>, 64>,
    // открытая дорога: 0 — нет, 1 — закат, 2 — ночь; дальность фар; грязь на левой и правой
    day: vec4<f32>,
    // буря: фронт по x, густота, молния (где . насколько), клевок фар
    storm: vec4<f32>,
    // песок у глаз: густота, откуда начинается, сколько пролетел ветер, сила полос
    sand: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var<uniform> light: Light;

fn linear(c: vec3<f32>) -> vec3<f32> {
    return pow(c, vec3<f32>(2.2));
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(12.98, 78.23))) * 43758.5);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x);
    let b = mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x);
    return mix(a, b, u.y);
}

// Вечер: внизу зарево, выше синева.
fn dusk(v: vec3<f32>) -> vec3<f32> {
    let h = max(v.z, 0.0);
    let c = mix(vec3<f32>(0.40, 0.40, 0.37), vec3<f32>(0.075, 0.19, 0.25), smoothstep(0.0, 0.5, h));
    return c + vec3<f32>(0.46, 0.2, 0.03) * exp(-h * 7.0) * (0.6 + 0.4 * v.y);
}

fn sky(v: vec3<f32>) -> vec3<f32> {
    var c = dusk(v);
    let h = v.z;
    let g = vec2<f32>(atan2(v.x, -v.y), h) * 95.0;
    let star = step(0.988, hash(floor(g))) * (1.0 - smoothstep(0.0, 0.34, length(fract(g) - 0.5))) * smoothstep(0.2, 0.5, h);
    let d = dot(v, normalize(vec3<f32>(-0.42, 0.8, 0.5)));
    c = mix(c + star * 0.7, vec3<f32>(1.0, 0.94, 0.79), smoothstep(0.9978, 0.9982, d));
    c += vec3<f32>(0.3, 0.26, 0.16) * pow(max(d, 0.0), 90.0);
    // облака плоскими пятнами, снизу подсвечены
    let p = v.xy / (max(h, 0.0) + 0.22) * vec2<f32>(1.3, 2.3);
    let n = noise(p) * 0.55 + noise(p * 2.1 + 7.0) * 0.3 + noise(p * 4.3) * 0.15;
    let low = noise(p + vec2<f32>(0.0, 0.16)) * 0.55 + noise((p + vec2<f32>(0.0, 0.16)) * 2.1 + 7.0) * 0.3 + noise(p * 4.3) * 0.15;
    let cloud = mix(vec3<f32>(0.2, 0.29, 0.32), vec3<f32>(0.72, 0.47, 0.3), smoothstep(-0.02, 0.1, n - low));
    return mix(c, cloud, smoothstep(0.54, 0.6, n) * 0.62 * smoothstep(0.02, 0.14, h));
}

// ---------------------------------------------------------------- открытая дорога («Не глуши»): закат, ночь, фары и буря

const SUNSET = vec3<f32>(0.956, 0.238, 0.170);
const MOON = vec3<f32>(0.350, -0.600, 0.720);
const LAMP = vec3<f32>(1.0, 0.86, 0.64);

// Лампочки в домах у дороги: светят только на то, что к ним повёрнуто.
fn bulbs(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var e = vec3<f32>(0.0);
    for (var i = 0; i < 6; i++) {
        if light.x[i].w <= 0.0 {
            break;
        }
        let d = light.x[i].xyz - p;
        let far = dot(d, d);
        e += vec3<f32>(1.0, 0.70, 0.40) * light.x[i].w * 1500.0 / (far + 1500.0) * (max(dot(n, d) * inverseSqrt(max(far, 0.01)), 0.0) + 0.06) * smoothstep(17000.0, 7000.0, far);
    }
    return e;
}

fn open_road() -> bool {
    return light.day.x > 0.0;
}

// Насколько стемнело.
fn late() -> f32 {
    return clamp(light.day.x - 1.0, 0.0, 1.0);
}

// Небо без облаков; им же освещено всё вокруг.
fn evening(v: vec3<f32>) -> vec3<f32> {
    let h = max(v.z, 0.0);
    let ahead = 0.5 + 0.5 * dot(v.xy, SUNSET.xy) / max(length(v.xy), 0.001);
    let warm = mix(vec3<f32>(0.23, 0.155, 0.175), vec3<f32>(0.055, 0.085, 0.165), sqrt(smoothstep(0.0, 0.75, h)))
        + vec3<f32>(0.95, 0.36, 0.085) * exp(-h * 6.5) * (0.06 + 0.94 * ahead * ahead * ahead);
    let cold = mix(vec3<f32>(0.024, 0.031, 0.050), vec3<f32>(0.007, 0.011, 0.024), sqrt(smoothstep(0.0, 0.7, h)));
    // последняя полоска зари держится до самой ночи
    let k = late();
    return mix(warm, cold, k) + vec3<f32>(0.10, 0.030, 0.008) * exp(-h * 16.0) * pow(ahead, 6.0) * k * (1.0 - k * 0.7);
}

// Одна фара. Ближний свет: широкий веер со срезом сверху и горячее пятно вдаль. `n` — куда смотрит грань, ноль — воздух.
fn bulb(p: vec3<f32>, n: vec3<f32>, at: vec3<f32>, to: vec2<f32>, dirt: f32) -> f32 {
    let d = p - at;
    let far = dot(d, d);
    let l = d * inverseSqrt(max(far, 1.0));
    let along = dot(l.xy, to);
    if along <= 0.05 {
        return 0.0;
    }
    let side = (l.y * to.x - l.x * to.y) / along;
    let up = l.z / along - light.storm.w;
    let fan = exp(-side * side * 3.6) * smoothstep(0.075, -0.045, up) * smoothstep(-1.6, -0.25, up);
    // На открытой дороге decks.y — дальний свет. Пятно выше и уже,
    // поэтому в пыли лучше видно и сам луч перед водителем.
    let high = light.decks.y;
    let pitch = up + mix(0.02, -0.01, high);
    let spot = exp(-side * side * mix(34.0, 54.0, high) - pitch * pitch * mix(420.0, 130.0, high));
    let open = 1.0 - dirt;
    // грязь съедает сначала дальнее пятно, потом и веер
    let e = (fan * 0.5 * (0.05 + 0.95 * open) + spot * mix(2.6, 4.6, high) * open * open) / (1.0 + far / (light.day.y * light.day.y));
    let facing = select(0.42 + 0.58 * max(-dot(n, l), 0.0), 1.0, dot(n, n) < 0.5) * select(1.0, 0.25, dot(n, l) > 0.25);
    return e * facing;
}

fn headlights(p: vec3<f32>, n: vec3<f32>) -> f32 {
    let to = light.beam[0].zw;
    if dot(to, to) < 0.5 {
        return 0.0;
    }
    let left = vec2<f32>(-to.y, to.x) * 10.8;
    let z = light.decks.x + 15.0;
    // засветло фары едва видны
    return (bulb(p, n, vec3<f32>(light.beam[0].xy + left, z), to, light.day.z) + bulb(p, n, vec3<f32>(light.beam[0].xy - left, z), to, light.day.w)) * mix(0.3, 1.0, late());
}

// Лампочка: место и сила — плафон в кузове и стоп-сигналы.
fn bead(p: vec3<f32>, n: vec3<f32>, at: vec4<f32>, soft: f32) -> f32 {
    let d = at.xyz - p;
    let far = dot(d, d);
    return at.w * soft / (far + soft) * (0.35 + 0.65 * max(dot(n, d) * inverseSqrt(max(far, 0.01)), 0.0)) * smoothstep(9.0 * soft, 2.0 * soft, far);
}

// Стена бури на луче длиной `far`: плоскость поперёк дороги, вверху рваная, внутри — мгла.
fn wall(c: vec3<f32>, dir: vec3<f32>, far: f32) -> vec3<f32> {
    let thick = light.storm.y;
    if thick <= 0.0 {
        return c;
    }
    let eye = view.world_position;
    let gap = eye.x - light.storm.x;
    var start = 0.0;
    var end = far;
    if gap > 0.0 {
        if dir.x > -0.001 {
            return c;
        }
        start = -gap / dir.x;
    } else if dir.x > 0.001 {
        end = min(far, -gap / dir.x);
    }
    if end <= start {
        return c;
    }
    let at = eye + dir * start;
    let clock = light.fog.z;
    // клубы ползут вверх и вбок, крупные медленнее мелких
    let q = vec2<f32>(at.y * 0.00115, at.z * 0.0017) + vec2<f32>(clock * 0.035, -clock * 0.05);
    let puff = noise(q) * 0.5 + noise(q * 2.3 + vec2<f32>(3.1, clock * -0.06)) * 0.3 + noise(q * 5.1 + vec2<f32>(9.7, clock * -0.11)) * 0.2;
    let top = 2700.0 * (0.62 + 0.76 * puff);
    let high = select(1.0, smoothstep(top, top * 0.72, at.z), gap > 0.0);
    let k = late();
    let part = high * (1.0 - exp(-(end - start) * thick));
    let up = clamp(at.z / top, 0.0, 1.0);
    let lump = 0.42 + 1.1 * smoothstep(0.25, 0.75, puff);
    var dust = mix(vec3<f32>(0.150, 0.074, 0.036), vec3<f32>(0.0105, 0.0080, 0.0068), k) * lump;
    dust += vec3<f32>(0.34, 0.125, 0.035) * (1.0 - k) * up * lump * 0.8;
    // молния внутри: видно сами клубы
    let bolt = fract(light.storm.z);
    let spot = (at.y - eye.y - floor(light.storm.z) * 700.0) / 1500.0;
    dust += vec3<f32>(0.55, 0.62, 0.95) * bolt * bolt * 2.2 * lump * lump * (0.12 + exp(-spot * spot * 3.0 - up * 1.5));
    return mix(c, dust, part);
}

// Шум, который по второй оси замкнут в кольцо из `ring` клеток.
fn swirl(p: vec2<f32>, ring: f32) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let x = vec2<f32>(i.x, i.x + 1.0) - 512.0 * floor(vec2<f32>(i.x, i.x + 1.0) / 512.0);
    let y = vec2<f32>(i.y, i.y + 1.0) - ring * floor(vec2<f32>(i.y, i.y + 1.0) / ring);
    return mix(mix(hash(vec2<f32>(x.x, y.x)), hash(vec2<f32>(x.y, y.x)), u.x), mix(hash(vec2<f32>(x.x, y.y)), hash(vec2<f32>(x.y, y.y)), u.x), u.y);
}

// Песчаный ветер вокруг глаза. Дует вдоль дороги (ось x), поэтому полосы лежат на трёх трубах вокруг этой оси:
// сбоку они мчатся мимо, по ветру и против него сходятся в точку. Чем гуще песок, тем ближе он прячет всё.
fn sandy(c: vec3<f32>, dir: vec3<f32>, far: f32) -> vec3<f32> {
    let thick = light.sand.x;
    let room = light.sand.y;
    if thick <= 0.0 || far <= room {
        return c;
    }
    let k = late();
    let up = 0.75 + 0.5 * smoothstep(-0.5, 0.9, dir.z);
    let dust = mix(vec3<f32>(0.33, 0.185, 0.085), vec3<f32>(0.030, 0.0205, 0.0125), k) * up;
    let bolt = fract(light.storm.z);
    let glow = vec3<f32>(0.55, 0.62, 0.95) * bolt * bolt * 0.3;
    var o = mix(c, dust + glow, 1.0 - exp((room - far) * thick));
    let off = max(length(dir.yz), 0.001);
    // под конец ближние полосы закрывают и то, что у самых глаз: слепит не ровная краска, а сам ветер
    let blind = smoothstep(0.06, 0.4, thick);
    let around = atan2(dir.y, dir.z) / 6.2831853;
    var tube = 190.0;
    for (var i = 0; i < 3; i++) {
        let t = tube / off;
        let last = select(0.0, blind, i == 2);
        if t > room && (t < far || last > 0.0) {
            let x = (t * dir.x - light.sand.z) / tube;
            let bend = around + 0.012 * sin(x * 0.9 + f32(i) * 2.0);
            let n = swirl(vec2<f32>(x * 0.55, bend * 34.0), 34.0) * 0.6 + swirl(vec2<f32>(x * 1.3 + 40.0, bend * 89.0), 89.0) * 0.4;
            // и у кабины, и у самой вещи полоса сходит на нет, а не обрезана
            let shown = max(exp((room - t) * thick * 0.6) * smoothstep(0.0, 0.35, far / t - 1.0), last * 0.7) * smoothstep(room, room * 1.7 + 1.0, t);
            let a = smoothstep(0.42, 0.85, n) * light.sand.w * shown * smoothstep(0.03, 0.25, off);
            o = mix(o, dust * (0.55 + 1.9 * n) + glow, a * 0.85);
        }
        tube *= 0.36;
    }
    return o;
}

// Всё, что между глазом и вещью: дымка в цвет зари, лучи фар в пыли и буря.
fn open_air(c: vec3<f32>, away: vec3<f32>) -> vec3<f32> {
    let far = length(away);
    let dir = away / max(far, 0.001);
    let gap = view.world_position.x - light.storm.x;
    // чем ближе фронт, тем больше пыли летит впереди него
    let near = smoothstep(1900.0, -150.0, gap) * step(0.0000001, light.storm.y);
    // даль тает в то, что за ней: в сторону бури — в саму бурю, иначе холмы висят поверх неё светлой полосой
    let haze = wall(evening(normalize(vec3<f32>(dir.xy, 0.07))) * 0.85, dir, 1e6);
    let back = step(0.0000001, light.storm.y) * smoothstep(0.04, -0.12, dir.x) * smoothstep(1500.0, 3300.0, far);
    var o = mix(c, haze, max(1.0 - exp(-max(far - 1200.0, 0.0) / mix(light.fog.y, light.fog.y * 0.3, near)), back));
    o = wall(o, dir, far);
    if far > 60.0 && dot(light.beam[0].zw, light.beam[0].zw) > 0.5 {
        let reach = min(far, 1500.0);
        var glow = 0.0;
        var was = 0.0;
        // шесть проб: вблизи чаще
        for (var i = 1; i <= 6; i++) {
            let x = f32(i) / 6.0;
            let t = reach * x * x;
            let p = view.world_position + dir * (was + t) * 0.5;
            glow += headlights(p, vec3<f32>(0.0)) * (t - was) * exp(-t / 1100.0);
            was = t;
        }
        o += LAMP * glow * (0.00016 + 0.0011 * near * near);
    }
    return sandy(o, dir, far);
}

// Небо со всем, что на нём: облака, солнце у горизонта, звёзды, луна и буря за спиной.
fn open_sky(v: vec3<f32>) -> vec3<f32> {
    let k = late();
    let h = max(v.z, 0.0);
    var c = evening(v);
    let to = dot(v, SUNSET);
    c += vec3<f32>(1.0, 0.42, 0.12) * pow(max(to, 0.0), 40.0) * 0.55 * (1.0 - k);
    c = mix(c, vec3<f32>(5.0, 2.6, 0.95), smoothstep(0.99925, 0.99955, to) * (1.0 - smoothstep(0.0, 0.5, k)));
    let g = vec2<f32>(atan2(v.x, -v.y), v.z) * 105.0;
    let twinkle = step(0.987, hash(floor(g))) * (1.0 - smoothstep(0.0, 0.26, length(fract(g) - 0.5)));
    c += vec3<f32>(0.5, 0.56, 0.7) * twinkle * smoothstep(0.05, 0.4, h) * k * k;
    let m = dot(v, MOON);
    c += vec3<f32>(0.05, 0.065, 0.09) * pow(max(m, 0.0), 220.0) * k;
    c = mix(c, vec3<f32>(0.95, 1.0, 1.1) * (0.75 + 0.35 * noise(v.xz * 90.0)), smoothstep(0.99935, 0.99965, m) * k);
    // облака растянуты вдоль горизонта, снизу их поджигает солнце
    let p = v.xy / (h + 0.16) * vec2<f32>(0.75, 1.9);
    let n = noise(p) * 0.52 + noise(p * 2.2 + 7.0) * 0.3 + noise(p * 4.6 + 3.0) * 0.18;
    let ahead = 0.5 + 0.5 * dot(v.xy, SUNSET.xy) / max(length(v.xy), 0.001);
    let lit = mix(vec3<f32>(0.16, 0.10, 0.125), vec3<f32>(0.95, 0.30, 0.105), ahead * ahead * exp(-h * 2.4));
    c = mix(c, mix(lit, vec3<f32>(0.013, 0.017, 0.027), k), smoothstep(0.44, 0.68, n) * 0.8 * smoothstep(0.015, 0.14, h));
    return sandy(wall(c, v, 1e6), v, 1e6);
}

// Свет на поверхность под открытым небом: заря, луна, фары, плафон и стоп-сигналы.
fn outdoors(n: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
    let k = late();
    let up = n.z * 0.5 + 0.5;
    let warm = mix(vec3<f32>(0.052, 0.045, 0.040), vec3<f32>(0.150, 0.146, 0.185), up) + vec3<f32>(0.22, 0.100, 0.044) * pow(0.5 + 0.5 * dot(n, SUNSET), 3.0);
    let cold = mix(vec3<f32>(0.0065, 0.0068, 0.0080), vec3<f32>(0.0190, 0.0265, 0.0430), up);
    let day = 1.0 - k;
    var e = mix(warm, cold, k);
    e += vec3<f32>(1.75, 0.80, 0.30) * smoothstep(0.0, 0.5, dot(n, SUNSET)) * day * day * 0.75;
    e += vec3<f32>(0.026, 0.037, 0.060) * max(dot(n, MOON), 0.0) * k;
    e += LAMP * headlights(p, n) * 2.7;
    e += vec3<f32>(1.0, 0.055, 0.02) * bead(p, n, light.beam[1], 240.0);
    e += vec3<f32>(1.0, 0.66, 0.34) * bead(p, n, light.beam[2], 260.0);
    e += bulbs(p, n);
    let bolt = fract(light.storm.z);
    return e + vec3<f32>(0.24, 0.28, 0.42) * bolt * bolt * (0.3 + 0.7 * max(-n.x, 0.0));
}

// Вблизи точка листа крупнее точки экрана: сглаживаем кубически, иначе видны квадраты и зерно.
fn paint(uv: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(sheet));
    let at = uv * size;
    let step = fwidth(at);
    var bias = 0.3;
    @if(MEDIUM_DETAIL) { bias = 0.9; }
    @if(LOW_DETAIL) { bias = 1.6; }
    var far = textureSampleBias(sheet, sheet_sampler, uv, bias);
    // прозрачностью на листе помечены горящие окна: размытая, она зажигала бы швы между панелями
    @if(MEDIUM_DETAIL || LOW_DETAIL) {
        far.a = textureSampleBias(sheet, sheet_sampler, uv, 0.3).a;
    }
    let blur = smoothstep(0.55, 1.1, max(step.x, step.y));
    if blur >= 1.0 || bias > 1.0 {
        return far;
    }
    let p = at - 0.5;
    let f = fract(p);
    let i = floor(p);
    let w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    let w1 = (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
    let w3 = f * f * f / 6.0;
    let w2 = 1.0 - w0 - w1 - w3;
    let a = w0 + w1;
    let b = w2 + w3;
    let lo = (i - 0.5 + w1 / a) / size;
    let hi = (i + 1.5 + w3 / b) / size;
    let near = (textureSampleLevel(sheet, sheet_sampler, lo, 0.0) * a.x + textureSampleLevel(sheet, sheet_sampler, vec2<f32>(hi.x, lo.y), 0.0) * b.x) * a.y
        + (textureSampleLevel(sheet, sheet_sampler, vec2<f32>(lo.x, hi.y), 0.0) * a.x + textureSampleLevel(sheet, sheet_sampler, hi, 0.0) * b.x) * b.y;
    return mix(near, far, blur);
}

fn four(p: vec3<f32>, h: f32, i: i32) -> vec4<f32> {
    let x = light.x[i] - p.x;
    let y = light.y[i] - p.y;
    return 1.0 - sqrt(x * x + y * y + h * h) * light.r[i];
}

// В паркинге на каждом ярусе свой ряд ламп.
@if(RALLY)
fn height_above_deck(z: f32) -> f32 {
    return z;
}

@if(!RALLY)
fn height_above_deck(z: f32) -> f32 {
    let step = light.decks.w;
    return z - floor((z + 0.5) / max(step, 1.0)) * step;
}

// Тёплые круги под фонарями, подъездами и у ларька: три ступени, край волной, как вырезано ножницами.
fn pools(p: vec3<f32>) -> f32 {
    let h = max(height_above_deck(p.z) - 40.0, 0.0);
    // без цикла: в WebGL он превращается в `while (true)` с флагами, и видеокарта считает его в разы дольше
    let a = max(max(four(p, h, 0), four(p, h, 1)), max(max(four(p, h, 2), four(p, h, 3)), max(four(p, h, 4), four(p, h, 5))));
    var w = max(max(max(a.x, a.y), max(a.z, a.w)), 0.0);
    // сдвиг по высоте разный для x и y: на любой стене и на земле пятна круглые, а не полосы
    w += (noise((p.xy + p.z * vec2<f32>(1.0, -0.7)) * 0.13) - 0.5) * 0.2;
    return smoothstep(0.02, 0.1, w) * 0.34 + smoothstep(0.32, 0.38, w) * 0.33 + smoothstep(0.62, 0.68, w) * 0.33;
}

// Свет фар одной машины: два клина на асфальте и на всём, что впереди; тоже ступенями.
fn cone(p: vec3<f32>, beam: vec4<f32>, base: f32) -> f32 {
    let to = beam.zw;
    if dot(to, to) < 0.5 {
        return 0.0;
    }
    let q = p.xy - beam.xy;
    let along = dot(q, to);
    let side = abs(dot(q, vec2<f32>(-to.y, to.x)));
    let wide = 1.0 - abs(side - 5.0 - along * 0.1) / (5.0 + along * 0.26);
    let far = 1.0 - along / 330.0;
    let reach = min(wide * 1.5, far);
    if along < 0.0 || reach < -0.05 {
        return 0.0;
    }
    let n = (noise(p.xy * 0.13 + p.z * 0.2) - 0.5) * 0.16;
    let height = p.z - base;
    if light.decks.w > 0.0 && abs(height) > 48.0 {
        return 0.0;
    }
    let w = reach + n - max(height - 14.0, 0.0) * 0.02;
    return smoothstep(0.04, 0.09, w) * 0.4 + smoothstep(0.4, 0.45, w) * 0.35 + smoothstep(0.72, 0.77, w) * 0.25;
}

@if(RALLY)
fn beams(p: vec3<f32>) -> f32 {
    return cone(p, light.beam[0], 0.0);
}

@if(!RALLY)
fn beams(p: vec3<f32>) -> f32 {
    return max(cone(p, light.beam[0], light.decks[0]), max(cone(p, light.beam[1], light.decks[1]), cone(p, light.beam[2], light.decks[2])));
}

// То же на грань, что смотрит по `n`: стену, повёрнутую к фарам, видно хорошо, пол — вскользь, а с тыла темно.
// Свет ближний: выше капота он сходит на нет и потолок не трогает.
// У двора нормалей нет, там хватает `beams`; это — для комнат и столбов.
fn shone(p: vec3<f32>, n: vec3<f32>) -> f32 {
    let flat = max(n.z, 0.0) * 0.8;
    let a = cone(p, light.beam[0], light.decks[0]) * max(flat, -dot(n.xy, light.beam[0].zw));
    let b = cone(p, light.beam[1], light.decks[1]) * max(flat, -dot(n.xy, light.beam[1].zw));
    return max(a, max(b, cone(p, light.beam[2], light.decks[2]) * max(flat, -dot(n.xy, light.beam[2].zw)))) * smoothstep(33.0, 21.0, height_above_deck(p.z));
}

// Ночь во дворе: вокруг холодно и темно, под фонарём тепло. Что на листе прозрачно на 0.8, светится само.
fn night(t: vec4<f32>, edge: f32, shade: vec3<f32>, p: vec3<f32>, mark: f32) -> vec3<f32> {
    var glow = smoothstep(0.95, 0.86, t.a);
    // без сглаживания шов между панелями горел бы пунктиром: прозрачность там меняется за одну точку, а у окна ровная
    @if(SINGLE) {
        glow *= smoothstep(0.09, 0.03, edge);
    }
    var c = t.rgb * shade;
    if mark > 0.94 && mark < 0.96 {
        c *= mix(0.8, 0.4, smoothstep(10.0, 150.0, p.z));
    }
    let grey = dot(c, vec3<f32>(0.3, 0.59, 0.11));
    let cold = mix(vec3<f32>(grey), c, 0.88) * vec3<f32>(0.32, 0.43, 0.48);
    let warm = c * vec3<f32>(1.18, 0.86, 0.56);
    let lit = mix(cold, warm, pools(p)) + c * vec3<f32>(0.95, 0.86, 0.6) * beams(p) * 0.8;
    return mix(lit, t.rgb * 1.2, glow);
}

// Машина: краска цвета игрока, две ступени тени, тёплая под фонарём; на верхних гранях и стёклах — небо мазком.
fn coat(t: vec4<f32>, shade: vec3<f32>, normal: vec3<f32>, p: vec3<f32>, own: vec3<f32>, look: vec3<f32>) -> vec3<f32> {
    let n = normalize(normal);
    let painted = smoothstep(0.35, 0.9, t.a);
    var c = t.rgb * shade * mix(vec3<f32>(1.0), tint.rgb, painted);
    let sun = dot(n, vec3<f32>(-0.45, -0.3, 0.84));
    c *= mix(vec3<f32>(0.5, 0.47, 0.56), vec3<f32>(1.0), smoothstep(-0.26, -0.2, sun)) * mix(1.0, 1.16, smoothstep(0.62, 0.66, sun));
    let pool = pools(vec3<f32>(p.xy, 0.0));
    c *= mix(vec3<f32>(0.62, 0.70, 0.78), vec3<f32>(1.22, 1.0, 0.76), pool);
    // отражение: полоса зари у горизонта, рваная, как от кисти
    let r = reflect(look, n);
    let band = r.z + (noise(own.xy * 0.35 + own.z) - 0.5) * 0.08;
    let sheen = smoothstep(0.1, 0.13, band) * smoothstep(0.34, 0.3, band);
    let lacquer = step(0.12, dot(t.rgb, vec3<f32>(0.33)) + painted);
    c += sheen * mix(vec3<f32>(0.05, 0.08, 0.09), vec3<f32>(0.16, 0.11, 0.05), pool) * lacquer;
    // над полосой — горящие окна домов: ползут по капоту и бортам, пока машина едет; вдали не рябят
    let cell = vec2<f32>(atan2(r.y, r.x) * 24.0, r.z * 26.0);
    let q = abs(fract(cell) - 0.5);
    let panes = step(0.66, hash(floor(cell))) * (1.0 - smoothstep(0.26, 0.32, q.x)) * (1.0 - smoothstep(0.3, 0.36, q.y));
    c += panes * smoothstep(0.05, 0.1, r.z) * smoothstep(0.62, 0.5, r.z) * smoothstep(190.0, 70.0, length(p - view.world_position)) * vec3<f32>(0.13, 0.075, 0.02) * lacquer;
    // по краю — холодный кант неба
    c += smoothstep(0.62, 0.8, 1.0 - abs(dot(n, look))) * vec3<f32>(0.02, 0.05, 0.07) * lacquer;
    c += t.rgb * shade * mix(vec3<f32>(1.0), tint.rgb, painted) * vec3<f32>(0.95, 0.86, 0.6) * shone(p, n) * 0.7;
    return c;
}

// «Зелёнка»: светло только там, куда достаёт взгляд из `veil`, — тремя ступенями, как под фонарём; за стеной тень,
// дальше синяя темень. Соседние дома чуть светлее: по ним видно, где забор.
@if(RALLY)
fn veiled(c: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
    return c;
}

@if(!RALLY)
fn veiled(c: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
    if light.veil.z == 0.0 {
        return c;
    }
    // «Двойники», финал: двор погас, светло только под прожекторами
    if light.veil.z < 0.0 {
        return mix(c, c * mix(vec3<f32>(0.14, 0.20, 0.33), vec3<f32>(1.36, 1.27, 1.14), pools(p)), -light.veil.z);
    }
    let q = p.xy - light.veil.xy;
    let r = length(q);
    let a = (atan2(q.y, q.x) / 6.2831853 + 1.0) * 256.0;
    let i = u32(a) % 256u;
    let j = (i + 1u) % 256u;
    let far = mix(light.reach[i / 4u][i % 4u], light.reach[j / 4u][j % 4u], fract(a));
    let w = 1.0 - r / light.veil.z + (noise(p.xy * 0.11 + p.z * 0.07) - 0.5) * 0.16;
    let lit = smoothstep(0.0, 0.05, w) * 0.4 + smoothstep(0.16, 0.21, w) * 0.3 + smoothstep(0.34, 0.39, w) * 0.3;
    let open = 1.0 - smoothstep(0.0, 2.5, r - far);
    let dark = c * mix(vec3<f32>(0.10, 0.15, 0.21), vec3<f32>(0.34, 0.42, 0.50), smoothstep(200.0, 480.0, r));
    return mix(dark, c * mix(vec3<f32>(1.45, 1.22, 0.92), vec3<f32>(0.85, 1.6, 0.55), light.veil.w), lit * open);
}

// Дымка — только на соседних кварталах.
fn misty(c: vec3<f32>, away: vec3<f32>) -> vec3<f32> {
    if open_road() {
        let p = away + view.world_position;
        let k = late();
        let e = mix(vec3<f32>(1.15, 0.92, 0.80), vec3<f32>(0.20, 0.25, 0.36), k) + LAMP * headlights(p, vec3<f32>(0.0)) * 1.9
            + vec3<f32>(1.0, 0.055, 0.02) * bead(p, vec3<f32>(0.0), light.beam[1], 240.0) + vec3<f32>(1.0, 0.66, 0.34) * bead(p, vec3<f32>(0.0), light.beam[2], 260.0);
        return open_air(c * e, away);
    }
    let fog = smoothstep(light.fog.x, light.fog.y, length(away)) * 0.8;
    let haze = linear(dusk(normalize(vec3<f32>(away.xy, 0.0)))) * 0.2;
    return veiled(mix(c, haze, fog), away + view.world_position);
}

// Лепная вещь: свет, тень и кант те же, что на чушпане рядом. `at` — место на самой вещи: по нему рвётся край тени.
fn solid(base: vec3<f32>, normal: vec3<f32>, at: vec2<f32>, p: vec3<f32>, away: vec3<f32>, gloss: f32) -> vec3<f32> {
    let n = normalize(normal);
    let v = -normalize(away);
    let sun = vec3<f32>(-0.5, 0.05, 0.865);
    let jag = noise(at * vec2<f32>(1.1, 2.6)) - 0.5;
    // у больших ровных стен мазок рассыпался бы в крап
    let d = dot(n, sun) + jag * select(0.16, 0.02, open_road());
    let lit = smoothstep(-0.03, 0.05, d - 0.06);
    let warm = pools(vec3<f32>(p.xy, 0.0));
    let dark = mix(vec3<f32>(0.36, 0.32, 0.42), vec3<f32>(0.36, 0.45, 0.62), smoothstep(-0.7, 0.7, n.z));
    let day = mix(vec3<f32>(0.92, 0.88, 0.84), vec3<f32>(1.16, 1.02, 0.84), warm) * mix(0.9, 1.04, smoothstep(-0.1, 0.9, d));
    var c = base * mix(dark, day, lit) * (1.0 + 0.16 * smoothstep(0.72, 0.8, d) * lit);
    let side = 1.0 - max(dot(n, v), 0.0);
    let rim = smoothstep(0.5, 0.62, side * side * (0.72 + 0.4 * n.z)) * smoothstep(-0.35, 0.15, n.z);
    c += rim * mix(vec3<f32>(0.10, 0.16, 0.19), vec3<f32>(0.6, 0.3, 0.08), warm) * (0.25 + 0.9 * dot(c, vec3<f32>(0.4)));
    c += base * vec3<f32>(0.95, 0.86, 0.6) * beams(p) * 0.7;
    if open_road() {
        c += base * bulbs(p, n) * 1.6;
    }
    let shine = max(dot(n, normalize(sun + v)), 0.0);
    return c + gloss * smoothstep(0.955, 0.97, shine) * vec3<f32>(0.95, 0.9, 0.8);
}

// ---------------------------------------------------------------- двор в три приёма (`space::under`)

@if(!CLAY && !WATER)
struct Placed {
    // глубину сравниваем на точное равенство: у всех трёх приёмов она обязана совпасть до бита
    @builtin(position) @invariant position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // место и нормаль на самой вещи, в мировых единицах: по ним кладём зерно, иначе вещь едет, а узор стоит
    @location(3) own: vec3<f32>,
    @location(4) color: vec4<f32>,
    @location(5) @interpolate(flat) instance_index: u32,
    @location(6) own_normal: vec3<f32>,
}

@if(!CLAY && !WATER)
@vertex
fn vertex(vertex: Vertex) -> Placed {
    let raw = decompress_vertex(vertex, vertex.instance_index);
    var out: Placed;
    let model = get_world_from_local(vertex.instance_index);
    out.world_position = mesh2d_position_local_to_world(model, vec4<f32>(raw.position, 1.0));
    out.own = raw.position * vec3<f32>(length(model[0].xyz), length(model[1].xyz), length(model[2].xyz));
    out.own_normal = raw.normal;
    out.position = mesh2d_position_world_to_clip(out.world_position);
    out.world_normal = mesh2d_normal_local_to_world(raw.normal, vertex.instance_index);
    out.uv = raw.uv;
    out.color = raw.color;
    out.instance_index = vertex.instance_index;
    @if(REAL) {
        // туши в этой картинке нет: оболочку сжимаем в точку, чтобы видеокарта её не раскладывала
        if raw.color.a > 0.5 && raw.color.a < 0.9 {
            out.position = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        }
    }
    return out;
}

// Закрывает ли вещь точку экрана целиком. Ответ один на глубину и на края, иначе между ними были бы щели.
@if(!CLAY && !WATER && (DEPTH || EDGE))
fn whole(uv: vec2<f32>, mark: f32) -> bool {
    let a = textureSampleBias(sheet, sheet_sampler, uv, 0.3).a;
    let edge = max(fwidth(a), 0.002);
    let plain = (mark > 0.93 && mark < 0.94) || (mark > 0.97 && mark < 0.974) || (mark > 0.988 && mark < 0.99);
    // у настоящей кроны край рваный: сквозь дырки должно быть видно
    var least = 0.9;
    @if(REAL) {
        least = 0.93;
    }
    return mark >= least && (plain || (a > 0.7 && (a - 0.5) / edge > 0.5));
}

// Сначала одна глубина: дорогой шейдер потом работает только для того, что видно.
@if(DEPTH)
@fragment
fn fragment(in: VertexOutput) {
    if !whole(in.uv, in.color.a) {
        discard;
    }
}

// Сглаживание выключено — долей точки нет: полупрозрачное становится решетом из целых точек.
@if(SINGLE && !REAL)
fn sieve(at: vec2<f32>, seen: f32) {
    let q = vec2<i32>(at) % 2;
    if seen <= (f32(q.x ^ q.y) * 2.0 + f32(q.y) + 0.5) * 0.25 {
        discard;
    }
}

@if(!CLAY && !WATER && !DEPTH && !REAL && !CAR_DEPTH)
@fragment
fn fragment(in: Placed, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var p = in.world_position.xyz;
    let away = p - view.world_position;
    let mark = in.color.a;
    let flood = light.fog.w > 0.0;
    var uv = in.uv;
    var normal = in.world_normal;
    var tone = vec3<f32>(1.0);
    if flood && p.z < light.fog.z - 0.05 {
        // отражение: место и нормаль — настоящей вещи, рисунок рябит там, где взгляд входит в воду
        let w = view.world_position + away * ((light.fog.z - view.world_position.z) / away.z);
        let sway = sin(w.y * 1.1 + light.fog.w * 2.1) * sin(w.x * 0.4 - light.fog.w * 1.3) + 0.6 * sin(w.y * 2.7 - light.fog.w * 3.1);
        // вырезное не трогаем: его края уже легли в глубину (`space::under`)
        if mark > 0.94 && mark < 0.96 {
            uv.x += sway * 2.2 / f32(textureDimensions(sheet).x);
        }
        p.z = 2.0 * light.fog.z - p.z;
        normal.z = -normal.z;
        tone = vec3<f32>(0.50, 0.71, 0.77);
    }
    var t = paint(uv);
    let edge = fwidth(t.a);
    @if(EDGE) {
        if whole(in.uv, mark) {
            discard;
        }
    }
    if mark < 0.5 {
        var v = normalize(away);
        if flood {
            v.z = abs(v.z);
        }
        if open_road() {
            return vec4<f32>(open_sky(v), 1.0);
        }
        return vec4<f32>(linear(sky(v) * 0.72), 1.0);
    }
    // контур одного цвета, и видна только изнанка: рисунок с листа ему не нужен
    if mark < 0.9 {
        @if(!SOLID) {
            if front {
                discard;
            }
        }
        @if(SINGLE && !SOLID) {
            sieve(in.position.xy, tint.a);
        }
        return vec4<f32>(misty(in.color.rgb, away), tint.a);
    }
    let car = mark > 0.96 && mark < 0.97;
    let clay = mark > 0.99 && mark < 0.9995;
    if clay || (mark > 0.93 && mark < 0.94) || (mark > 0.97 && mark < 0.974) || (mark > 0.988 && mark < 0.99) {
        t = vec4<f32>(1.0);
    }
    // край вырезки режем в пределах одной точки экрана: сколько закрыто, столько точек сглаживания и займёт
    let cover = clamp((t.a - select(0.5, 0.12, car)) / max(edge, 0.002) + 0.5, 0.0, 1.0);
    var least = 0.1;
    @if(SINGLE) {
        least = 0.5;
    }
    @if(!SOLID) {
        if cover < least {
            discard;
        }
    }
    var c = in.color.rgb;
    // стекло закрывает одну точку сглаживания из четырёх, блик на нём — две, тонировка — три; ровно четвертями, иначе рябит
    let film = select(0.0, 0.75, c.g < 0.5);
    if car && mark > 0.966 {
        let pane = floor(max(select(0.25, 0.5, t.g > 0.1), film) * tint.a * 4.0 + 0.5) * 0.25;
        @if(SINGLE && !SOLID) {
            sieve(in.position.xy, pane);
        }
        return vec4<f32>(misty(coat(t, c, in.world_normal, p, in.own, normalize(away)), away), pane);
    }
    @if(SINGLE && !SOLID) {
        sieve(in.position.xy, tint.a);
    }
    if car {
        c = coat(t, c, in.world_normal, p, in.own, normalize(away));
    } else if clay {
        c = solid(c, normal, in.uv, p, away, clamp((mark - 0.992) / 0.006, 0.0, 1.0));
    } else if mark < 0.93 {
        // крона: три тона пятнами
        let sun = dot(normalize(normal), vec3<f32>(-0.4, -0.25, 0.86)) + (t.r - 0.35) * 1.1;
        let k = 1.0 + 1.3 * smoothstep(0.08, 0.12, sun) + 2.0 * smoothstep(0.62, 0.66, sun);
        c *= k * mix(vec3<f32>(0.31, 0.43, 0.48), vec3<f32>(0.95, 0.68, 0.4), pools(vec3<f32>(p.xy, 0.0)));
    } else if mark > 0.97 && mark < 0.99 {
        // в руках: лист рисован для ночи — света ярче и сочнее, тушь остаётся чёрной
        let lit = t.rgb * 1.55;
        // у лепного рисунка нет: какая вещь сама, без света ламп, — в uv
        let bare = select(lit, c / max(dot(c, vec3<f32>(0.21, 0.72, 0.07)), 0.001) * min(in.uv.x, 1.0), mark < 0.974);
        c = c * max(mix(vec3<f32>(dot(lit, vec3<f32>(0.3, 0.59, 0.11))), lit, 1.12), vec3<f32>(0.0)) + bare * vec3<f32>(0.95, 0.86, 0.6) * shone(p, normal) * 0.6;
    } else {
        c = night(t, edge, c, p, mark);
    }
    return vec4<f32>(misty(c * tone, away), cover * tint.a);
}

// ---------------------------------------------------------------- вода «Лужи»

@if(WATER)
struct Pool {
    // суша: середина, полуось поперёк, часы
    dry: vec4<f32>,
    // волна берега (фазы) и насколько вода прибывает
    wave: vec4<f32>,
    // круги от всплесков: место, возраст 0..1, сила
    rings: array<vec4<f32>, 8>,
}
@if(WATER)
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var<uniform> pool: Pool;

// Сколько до берега; та же формула, что `Puddle::edge`, — по ней игра решает, кто промок.
@if(WATER)
fn shore(p: vec2<f32>) -> f32 {
    let q = (p - pool.dry.xy) / vec2<f32>(1.55, 1.0);
    let a = atan2(q.y, q.x);
    return length(q) - pool.dry.z * (1.0 + 0.07 * sin(3.0 * a + pool.wave.x) + 0.05 * sin(5.0 * a + pool.wave.y) + 0.025 * sin(9.0 * a + pool.wave.z + pool.dry.w * 0.9));
}

@if(WATER)
fn hoop(d: f32, r: f32, wide: f32, fine: f32) -> f32 {
    return 1.0 - smoothstep(wide, wide + fine, abs(d - r));
}

// Капает с крыш и проводов: в каждой клетке своя капля, каждый раз на новом месте.
@if(WATER)
fn drop(p: vec2<f32>, cell: f32, seed: f32, fine: f32) -> f32 {
    let i = floor(p / cell);
    let beat = pool.dry.w * 0.36 + hash(i + seed) * 7.0;
    let age = fract(beat);
    let n = floor(beat);
    let c = (i + 0.32 + 0.36 * vec2<f32>(hash(i + n * 1.7 + seed), hash(i * 1.3 - n * 2.3 + seed))) * cell;
    let d = length(p - c);
    let r = age * cell * 0.31;
    return (hoop(d, r, 0.16, fine) + 0.6 * hoop(d, r * 0.55, 0.1, fine)) * (1.0 - age) * step(0.35, hash(i - seed + n));
}

@if(WATER)
fn wake(p: vec2<f32>, ring: vec4<f32>, fine: f32) -> f32 {
    let d = length(p - ring.xy);
    let r = sqrt(ring.z) * 34.0;
    return (hoop(d, r, 0.45, fine) + 0.7 * hoop(d, r * 0.68, 0.3, fine) + 0.4 * hoop(d, r * 0.4, 0.2, fine)) * (1.0 - ring.z) * ring.w;
}

@if(WATER)
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let away = p - view.world_position;
    let v = normalize(away);
    let t = pool.dry.w;
    let d = shore(p.xy);
    let fine = fwidth(p.x) + fwidth(p.y) + 0.05;
    // плитка асфальта на дне, через одну отражена
    let tile = abs(fract(p.xy / vec2<f32>(560.0, 420.0) + 0.25) * 2.0 - 1.0);
    let bed = textureSample(sheet, sheet_sampler, tile).rgb;
    let warm = pools(p);
    // у берега мелко и видно дно, дальше — тёмная глубина
    var c = mix(bed * vec3<f32>(0.20, 0.33, 0.35), vec3<f32>(0.010, 0.040, 0.050), smoothstep(-2.0, 30.0, d + (noise(p.xy * 0.09) - 0.5) * 14.0));
    c *= mix(vec3<f32>(1.0), vec3<f32>(2.3, 1.7, 1.15), warm);
    // чем положе взгляд, тем чище зеркало
    var a = mix(0.10, 0.62, smoothstep(0.12, 0.85, -v.z));
    a = mix(max(a, 0.72), a, smoothstep(0.0, 13.0, d));
    // рябь: длинные мазки поперёк взгляда ловят небо и фонари
    let across = normalize(vec2<f32>(-v.y, v.x) + vec2<f32>(0.0001, 0.0));
    let q = vec2<f32>(dot(p.xy, across), dot(p.xy, vec2<f32>(-across.y, across.x)));
    let n = noise(vec2<f32>(q.x * 0.045 + t * 0.22, q.y * 0.5 - t * 0.35)) * 0.65 + noise(vec2<f32>(q.x * 0.12 - t * 0.3, q.y * 0.9)) * 0.35;
    let glint = smoothstep(0.70, 0.74, n);
    let sheen = mix(vec3<f32>(0.10, 0.20, 0.23), vec3<f32>(0.62, 0.36, 0.13), warm);
    c = mix(c, sheen, glint * 0.8);
    a = max(a, glint * 0.42);
    let shade = smoothstep(0.30, 0.25, n);
    c = mix(c, vec3<f32>(0.006, 0.022, 0.030), shade * 0.7);
    a = max(a, shade * 0.4);
    // круги: капли и всплески
    let spots = max(drop(p.xy, 24.0, 1.0, fine), drop(p.xy + 11.0, 31.0, 5.0, fine));
    let wakes = max(max(max(wake(p.xy, pool.rings[0], fine), wake(p.xy, pool.rings[1], fine)), max(wake(p.xy, pool.rings[2], fine), wake(p.xy, pool.rings[3], fine))),
        max(max(wake(p.xy, pool.rings[4], fine), wake(p.xy, pool.rings[5], fine)), max(wake(p.xy, pool.rings[6], fine), wake(p.xy, pool.rings[7], fine))));
    let hoops = clamp(max(spots * 0.75, wakes), 0.0, 1.0);
    c = mix(c, mix(vec3<f32>(0.34, 0.55, 0.58), vec3<f32>(0.9, 0.66, 0.36), warm), hoops);
    a = max(a, hoops * 0.85);
    // пена: кромка дышит; пока вода прибывает, она шире и бежит волнами
    let lace = noise(p.xy * 0.42 + vec2<f32>(t * 0.35, -t * 0.2));
    let rise = pool.wave.w;
    let edge = 0.55 + 1.5 * lace * (0.7 + 0.3 * sin(t * 1.7 + p.x * 0.05)) + rise * (1.2 + 2.4 * lace);
    var foam = 1.0 - smoothstep(edge, edge + fine, d);
    let far = 3.0 + fract(t * mix(0.22, 0.7, rise)) * 7.0;
    foam = max(foam, hoop(d, far, 0.22 + rise * 0.35, fine) * smoothstep(0.42, 0.5, lace) * (1.0 - (far - 3.0) / 7.0) * 0.8);
    c = mix(c, mix(vec3<f32>(0.42, 0.56, 0.56), vec3<f32>(0.95, 0.80, 0.56), warm), foam);
    a = max(a, foam * 0.95);
    return vec4<f32>(misty(c, away), a * tint.a);
}

// ---------------------------------------------------------------- лепной чушпан (`clay.rs`)

@if(CLAY)
struct Pose {
    // у кости подряд: поворот и вторая половина двойного кватерниона
    bones: array<vec4<f32>, 128>,
    squash: vec4<f32>,
    lid: f32,
    slide: f32,
    gun: i32,
    // левая лапа отпустила ствол: пальцы больше не огибают цевьё; −1 — отпустила правая
    free: f32,
    // магазин: сдвиг и наклон
    mag: vec4<f32>,
    view_scale: vec2<f32>,
    peek: f32,
    stowed: u32,
}
@if(CLAY)
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var<uniform> pose: Pose;

@if(CLAY)
struct Skin {
    @builtin(instance_index) instance: u32,
    @location(0) place: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) color: vec4<f32>,
    @location(3) extra: vec4<f32>,
    @location(4) bone: vec4<u32>,
    @location(5) weight: vec4<f32>,
    @location(6) lid: vec4<f32>,
}
@if(CLAY)
struct Shown {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @if(!INK || REAL) @location(1) normal: vec3<f32>,
    // цвет и прядь шерсти; открытость, блеск, без света, шерсть
    @if(!INK || REAL) @location(2) color: vec4<f32>,
    @if(!INK || REAL) @location(3) extra: vec4<f32>,
    // цвет века и высота внутри глаза
    @if(!INK) @location(4) lid: vec4<f32>,
    @if(!INK) @location(6) blink: f32,
    // место на неподвижном чушпане: шерсть не плывёт, когда он бежит
    @if(REAL) @location(5) rest: vec3<f32>,
}

@if(CLAY)
fn turned(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

/// Лапа упёрлась в оружие и дальше почти не идёт. Совсем останавливать нельзя: длинный коготь
/// сплющится в лист, и сквозь него полосами полезет изнанка.
@if(CLAY)
fn press(x: f32, wall: f32) -> f32 {
    return min(x, mix(wall, x, 0.05));
}

@if(CLAY)
@vertex
fn vertex(in: Skin) -> Shown {
    // без цикла: см. `pools`
    let b = in.bone * 2u;
    let q0 = pose.bones[b.x];
    // Жёстким вершинам хватает одной кости. Нормализацию оставляем и для них.
    var q = q0 * in.weight.x;
    var u = pose.bones[b.x + 1u] * in.weight.x;
    if any(in.weight.yzw != vec3<f32>(0.0)) {
        let w1 = in.weight.y * select(1.0, -1.0, dot(pose.bones[b.y], q0) < 0.0);
        let w2 = in.weight.z * select(1.0, -1.0, dot(pose.bones[b.z], q0) < 0.0);
        let w3 = in.weight.w * select(1.0, -1.0, dot(pose.bones[b.w], q0) < 0.0);
        q = q + pose.bones[b.y] * w1 + pose.bones[b.z] * w2 + pose.bones[b.w] * w3;
        u = u + pose.bones[b.y + 1u] * w1 + pose.bones[b.z + 1u] * w2 + pose.bones[b.w + 1u] * w3;
    }
    let long = length(q);
    q /= long;
    u /= long;
    // Номер из tools/guns.mjs лежит в четвёртом байте нормали: 32 + ствол·27 + ход·9 + поверхность.
    let material = in.normal.w * 127.0;
    let armed = i32(material + 0.5) - 32;
    var local = in.place.xyz * 32.767;
    var facing = in.normal.xyz;
    if armed >= 0 {
        let motion = (armed % 27) / 9;
        let weapon = u32(armed / 27);
        if (pose.stowed & (1u << weapon)) != 0u {
            // Крепления в конце палитры. Затвор и магазин движутся только в лапах.
            let slot = (60u + weapon) * 2u;
            q = pose.bones[slot];
            u = pose.bones[slot + 1u];
            local *= 0.68;
        } else if motion == 1 {
            local.y -= pose.slide;
        } else if motion == 2 {
            // магазин качается вокруг передней губы, пистолетный — вокруг середины
            let k = vec2<f32>(cos(pose.mag.w), sin(pose.mag.w));
            let mouth = select(vec3<f32>(0.0, 3.0, 0.0), vec3<f32>(0.0, -0.3, -1.5), armed / 27 == 1);
            let r = local - mouth;
            local = mouth + pose.mag.xyz + vec3<f32>(r.x, r.y * k.x - r.z * k.y, r.y * k.y + r.z * k.x);
            facing = vec3<f32>(facing.x, facing.y * k.x - facing.z * k.y, facing.y * k.y + facing.z * k.x);
        }
    }
    var p = turned(q, local) + 2.0 * (q.w * u.xyz - u.w * q.xyz + cross(q.xyz, u.xyz));
    // У лап разная длина пальцев и когтей. В осях оружия огибаем рукоять и цевьё,
    // оставляя затвору место для отката. Кости кистей из skeleton в kit.mjs.
    if pose.gun != 0 && material < -0.5 {
        let right = material > -1.5;
        let left = !right;
        let slot = u32(abs(pose.gun));
        let rot = pose.bones[slot];
        let dual = pose.bones[slot + 1u];
        let origin = 2.0 * (rot.w * dual.xyz - dual.w * rot.xyz + cross(rot.xyz, dual.xyz));
        var hand = turned(vec4<f32>(-rot.xyz, rot.w), p - origin);
        let loose = hand;
        if left && pose.gun > 0 {
            // Ладонь под цевьём, пальцы ложатся по бокам.
            let around = smoothstep(4.52, 5.38, hand.y);
            hand.x = mix(press(hand.x, -0.74), hand.x, around);
            hand.z = press(hand.z, 0.1 + 1.02 * smoothstep(0.51, 0.84, abs(hand.x)));
        } else if right || (abs(hand.x) < 2.5 && abs(hand.y) < 2.8) {
            hand.z = press(hand.z, -0.07 + 0.39 * smoothstep(0.6, 0.91, abs(hand.x)));
            let fore = hand.y - 0.25 * hand.z;
            let side = 0.55 * (1.0 - smoothstep(0.4, 0.74, fore));
            hand.x = select(press(hand.x, -side), -press(-hand.x, -side), right);
            if pose.gun > 0 {
                hand.y = press(hand.y, 2.24);
            }
        }
        p = origin + turned(rot, mix(hand, loose, clamp(select(-pose.free, pose.free, left), 0.0, 1.0)));
    }
    let foot = vec3<f32>(0.0, 0.0, pose.squash.w);
    p = (p - foot) * pose.squash.xyz + foot;
    let model = get_world_from_local(in.instance);
    var out: Shown;
    let normal = normalize((model * vec4<f32>(turned(q, facing) / pose.squash.xyz, 0.0)).xyz);
    out.world = (model * vec4<f32>(p, 1.0)).xyz;
    @if(INK) {
        // издали тушь толще, иначе пропадёт
        let away = view.world_position - out.world;
        let far = length(away);
        // лапы перед глазами мельче своего роста, и тушь на них тоже
        let w = (0.125 + 0.001 * far) * length(model[0].xyz);
        out.world += normal * w * in.extra.x * 2.0 * (1.0 - 0.28 * normal.z) - away / far * w * 0.75;
    }
    out.position = view.clip_from_world * vec4<f32>(out.world, 1.0);
    out.position = vec4<f32>(out.position.xy * pose.view_scale, out.position.zw);
    @if(REAL) {
        out.rest = in.place.xyz * 32.767;
    }
    // Обычный контур рисуется одним цветом. Мех в режиме REAL использует все поля.
    @if(!INK || REAL) {
        out.normal = normal;
        out.color = vec4<f32>(linear(in.color.rgb), in.color.a);
        @if(!INK) {
            // У «Дохлика» приоткрывается один глаз. Сторону определяем до поворота головы.
            let peek = select(0.0, abs(pose.peek), in.place.x * pose.peek > 0.0);
            out.blink = max(0.0, pose.lid - peek);
            out.lid = vec4<f32>(linear(in.lid.rgb), in.lid.a);
        }
        out.extra = vec4<f32>(in.place.w, in.extra.yzw);
        // У оружия вместо открытости и меха — поверхность с открытостью и место до отката; в пряди — блеск и кромка.
        if armed >= 0 {
            let surface = armed % 9;
            out.extra = vec4<f32>(-1.0 - f32(surface * 2) - clamp(in.place.w, 0.02, 1.0), in.place.xyz * 32.767);
            out.color = vec4<f32>(select(linear(in.color.rgb), in.color.rgb, surface > 5), in.extra.y + in.extra.z * 2.0);
            @if(SOLID) {
                // стекло коллиматора прозрачно, а тут прозрачного нет: издали его всё равно не видно
                if surface == 8 {
                    out.position = vec4<f32>(0.0, 0.0, 0.0, 1.0);
                }
            }
        }
    }
    return out;
}

// Веко опускается сверху, нижнее чуть поднимается навстречу; край у них тёмный. `pose.lid`: 0 — глаз открыт, 1 — закрыт.
@if(CLAY && !INK)
fn eyelid(open: vec3<f32>, lid: vec4<f32>, blink: f32) -> vec3<f32> {
    let top = 1.06 - blink * 1.12;
    let low = blink * 0.2 - 0.03;
    let shut = max(smoothstep(top - 0.025, top + 0.025, lid.a), 1.0 - smoothstep(low - 0.02, low + 0.02, lid.a));
    let a = (lid.a - top + 0.03) / 0.045;
    let b = (lid.a - low) / 0.03;
    let edge = max(exp(-a * a), 0.7 * exp(-b * b)) * step(0.02, blink) * smoothstep(0.02, 0.12, distance(open, lid.rgb));
    return mix(open, lid.rgb, shut) * (1.0 - 0.75 * edge);
}

// Череп трафаретом: `at` — место на картинке, 0..1.
@if(CLAY)
fn skull(at: vec2<f32>, soft: f32) -> f32 {
    let q = (at - 0.5) * 2.0;
    let p = vec2<f32>(abs(q.x), q.y);
    var d = (length((p - vec2<f32>(0.0, 0.22)) / vec2<f32>(0.78, 0.68)) - 1.0) * 0.68;
    let jaw = abs(p - vec2<f32>(0.0, -0.42)) - vec2<f32>(0.40 - 0.10 * (1.0 - smoothstep(-0.75, -0.3, p.y)), 0.36);
    d = min(d, length(max(jaw, vec2<f32>(0.0))) + min(max(jaw.x, jaw.y), 0.0) - 0.06);
    let e = p - vec2<f32>(0.33, 0.08);
    d = max(d, (1.0 - length(vec2<f32>(0.94 * e.x - 0.34 * e.y, 0.34 * e.x + 0.94 * e.y) / vec2<f32>(0.27, 0.21))) * 0.21);
    // нос, зубы, скулы
    d = max(d, -max(p.x - 0.11 * (1.0 - smoothstep(-0.30, -0.06, p.y)), abs(p.y + 0.19) - 0.12));
    let teeth = min(p.x, min(abs(p.x - 0.14), abs(p.x - 0.26)));
    d = max(d, -max(teeth - 0.018, abs(p.y + 0.62) - 0.17));
    d = max(d, 0.05 - max(abs(p.x - 0.42), abs(p.y + 0.30)));
    return 1.0 - smoothstep(-soft, soft, d);
}

// Краска ствола. `sheen` — блеск, у кромки ещё и плюс два; `part` — вдвое больший номер поверхности (порядок — в tools/guns.mjs) и открытость; `fine` — точка экрана на картинке.
@if(CLAY)
fn gun(n: vec3<f32>, v: vec3<f32>, p: vec3<f32>, base: vec3<f32>, sheen: f32, part: f32, fine: f32) -> vec4<f32> {
    let s = i32(part * 0.5);
    let ao = clamp(part - f32(s * 2), 0.0, 1.0);
    let edge = step(1.5, sheen);
    let gloss = sheen - edge * 2.0;
    let r = reflect(-v, n);
    let up = r.z;
    if s == 5 {
        return vec4<f32>(base * 1.6, 1.0);
    }
    if s == 7 {
        // трафарет потёрт
        let stencil = skull(base.rg, fine) * smoothstep(0.2, 0.42, noise(p.yz * 5.0 + p.x * 5.0) + 0.42 * noise(p.yz * 23.0));
        return vec4<f32>(mix(vec3<f32>(0.009, 0.0095, 0.011), vec3<f32>(0.50, 0.49, 0.45), stencil) * (0.35 + 0.65 * max(n.z * 0.5 + 0.6, 0.0)) * (0.5 + 0.5 * ao), 1.0);
    }
    if s == 8 {
        // стекло коллиматора: два косых блика, а когда смотришь прямо сквозь него — ничего
        let k = fract((base.r * 0.9 + base.g * 0.55) * 1.1 + 0.3 * r.x);
        let glare = step(0.34, k) * step(k, 0.46) + step(0.52, k) * step(k, 0.56);
        return vec4<f32>(0.10, 0.17, 0.21, glare * step(abs(dot(n, v)), 0.965));
    }
    // двор вечером: синее небо, тёплая полоса окон только вскользь, внизу асфальт
    let sky = mix(vec3<f32>(0.010, 0.011, 0.012), vec3<f32>(0.050, 0.082, 0.110), smoothstep(-0.1, 0.8, up));
    let belt = (up - 0.08) * 6.0;
    let warm = vec3<f32>(0.60, 0.27, 0.07) * (0.5 + 0.5 * sin(atan2(r.y, r.x) * 3.0 + 0.6)) * exp(-belt * belt);
    // длинный холодный отсвет сверху: по нему читается форма
    let strip = smoothstep(0.55, 0.63, up) * (1.0 - smoothstep(0.84, 0.95, up));
    let fres = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 4.0);
    if s == 6 {
        // линза: синее просветление, янтарная дуга, блик ползёт за взглядом
        let q = (base.rg - 0.5) * 2.0;
        let l = length(q);
        let w = smoothstep(-0.5, 0.7, q.y - 0.4 * q.x + v.z);
        let glint = pow(max(0.0, 1.0 - distance(q, vec2<f32>(-0.36, 0.4) + v.xz * 0.25)), 6.0);
        let arc = 1.0 - smoothstep(0.0, 0.10, abs(length(q - vec2<f32>(0.25, -0.3)) - 1.02));
        let c = mix(vec3<f32>(0.004, 0.005, 0.012), vec3<f32>(0.05, 0.13, 0.20), w) + vec3<f32>(0.35, 0.10, 0.03) * arc * 0.5 * (1.0 - l) + vec3<f32>(0.8, 0.9, 1.0) * glint * 0.8;
        return vec4<f32>(c * (1.0 - 0.75 * l * l), 1.0);
    }
    let grain = noise(p.xy * 38.0 + p.z * 31.0);
    var c = base * (0.30 + 0.60 * max(n.z * 0.6 + 0.5, 0.0));
    var shine = gloss;
    if s == 0 {
        // матовое воронение
        c *= 0.85 + 0.3 * grain;
        shine *= 0.8 + 0.35 * grain;
    } else if s == 2 {
        // точёная сталь
        shine *= 0.75 + 0.5 * noise(vec2<f32>(p.y * 3.0, (p.x + p.z) * 40.0));
    } else if s == 4 {
        // насечка на рукоятках ромбом
        let q = vec2<f32>(p.y - 0.28 * p.z, p.z) * 7.5;
        let f = abs(fract(vec2<f32>(q.x + q.y, q.x - q.y)) - 0.5);
        let t = 1.0 - smoothstep(0.2, 0.46, max(f.x, f.y));
        c *= 0.35 + 1.5 * t;
        shine *= 0.4 + 1.6 * t;
    } else {
        c *= 0.75 + 0.4 * grain;
    }
    let hard = smoothstep(0.25, 0.85, gloss);
    c += sky * (0.5 + 0.9 * gloss) * (shine + 0.5 * fres) + warm * (0.05 * shine + 0.55 * fres * gloss) + vec3<f32>(0.26, 0.34, 0.41) * strip * shine * (0.30 + 0.75 * hard);
    c *= mix(0.10, 1.0, smoothstep(0.05, 0.9, ao));
    // кромка: тонкая холодная нитка сверху, местами вытерта до металла
    let worn = smoothstep(0.5, 0.85, noise(p.yz * 4.0 + p.x * 3.0)) * select(0.2, 1.0, s == 0 || s == 2);
    c += edge * vec3<f32>(0.052, 0.064, 0.075) * (0.10 + 1.1 * max(n.z * 0.75 + 0.25, 0.0)) * (0.45 + 0.5 * gloss + 1.1 * worn) * smoothstep(0.2, 0.7, ao);
    return vec4<f32>(c, 1.0);
}

@if(CLAY && !REAL)
@fragment
fn fragment(in: Shown) -> @location(0) vec4<f32> {
    let ink = vec3<f32>(0.011, 0.0075, 0.0065);
    let away = in.world - view.world_position;
    @if(SINGLE) {
        sieve(in.position.xy, tint.a);
    }
    @if(INK) {
        return vec4<f32>(misty(ink, away), tint.a);
    }
    @else {
        let n = normalize(in.normal);
        let v = -normalize(away);
        // производные — только до ветвлений
        let fine = max(length(fwidth(in.color.rg)), 0.012);
        let ao = in.extra.x;
        if ao < 0.0 {
            let c = gun(n, v, in.extra.yzw, in.color.rgb, in.color.a, -ao - 1.0, fine);
            @if(!SOLID) {
                if c.a < 0.5 {
                    discard;
                }
            }
            return vec4<f32>(misty(c.rgb, away), tint.a);
        }
        let fur = in.extra.w;
        // свет сверху-сбоку, край тени рвётся по прядям
        let d = dot(n, vec3<f32>(-0.5, 0.05, 0.865));
        let jag = (in.color.a - 0.5) * mix(0.2, 0.5, fur);
        let lit = smoothstep(-0.05, 0.05, d - 0.06 + jag);
        let warm = pools(vec3<f32>(in.world.xy, 0.0));
        let dark = mix(vec3<f32>(0.36, 0.32, 0.42), vec3<f32>(0.36, 0.45, 0.62), smoothstep(-0.7, 0.7, n.z));
        let day = mix(vec3<f32>(0.92, 0.88, 0.84), vec3<f32>(1.16, 1.02, 0.84), warm) * mix(0.9, 1.04, smoothstep(-0.1, 0.9, d));
        let own = eyelid(in.color.rgb, in.lid, in.blink);
        var c = own;
        c *= mix(dark, day, lit);
        c *= mix(vec3<f32>(0.34, 0.29, 0.40), vec3<f32>(1.0), smoothstep(0.05, 0.66, ao + jag * 0.3));
        c *= 1.0 + 0.18 * smoothstep(0.72, 0.8, d + jag * 0.5) * lit;
        c = mix(c, c * vec3<f32>(1.12, 0.86, 0.74), (1.0 - abs(lit * 2.0 - 1.0)) * 0.7);
        let hatch = smoothstep(0.5, -0.35, d + 0.06) * (1.0 - lit * 0.75) + smoothstep(0.5, 0.1, ao) * 0.6;
        c = mix(c, ink, fur * smoothstep(0.33, 0.2, in.color.a) * smoothstep(0.1, 0.75, hatch) * 0.62);
        // фонари сзади обводят край
        let side = 1.0 - max(dot(n, v), 0.0);
        let rim = smoothstep(0.5, 0.62, side * side * (0.72 + 0.4 * n.z) + jag * 0.08) * smoothstep(-0.35, 0.15, n.z);
        c += rim * mix(vec3<f32>(0.10, 0.16, 0.19), vec3<f32>(0.6, 0.3, 0.08), warm) * smoothstep(0.1, 0.5, ao) * (0.25 + 0.9 * dot(c, vec3<f32>(0.4)));
        c += own * vec3<f32>(0.95, 0.86, 0.6) * beams(in.world) * 0.7 * smoothstep(0.05, 0.5, ao);
        let shine = max(dot(n, normalize(vec3<f32>(-0.5, 0.05, 0.865) + v)), 0.0);
        c += in.extra.y * smoothstep(0.3, 0.6, ao) * smoothstep(0.965, 0.975, shine) * vec3<f32>(0.95, 0.9, 0.8);
        c = mix(c, own, in.extra.z);
        // краска ярче единицы (зелёнка) ложится ровно на любую шерсть, хоть на рыжую
        c = mix(c, vec3<f32>(dot(c, vec3<f32>(0.4, 0.5, 0.1))), clamp((tint.g - 1.0) * 1.6, 0.0, 0.8)) * tint.rgb;
        return vec4<f32>(misty(c, away), tint.a);
    }
}

// ---------------------------------------------------------------- «бодикам» (`look.rs`)
// Тот же двор без туши и ступеней: фонари светят с убыванием, у поверхностей шероховатость и бугры, цвет не упирается
// в единицу — до экрана его доводит `look.wesl`. Работает только на компьютере, поэтому циклы можно.

@if(REAL)
const SODIUM = vec3<f32>(1.0, 0.57, 0.24);
// На какой высоте висит фонарь.
@if(REAL)
const POLE = 46.0;

@if(REAL)
fn bright(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// Те же `hash` и `noise`, но без синусов: здесь их десятки на точку экрана.
@if(REAL)
fn dice(p: vec2<f32>) -> f32 {
    let q = fract(p.xyx * 0.1031);
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

// Числа `dice` в целых точках (`space::noise`).
@if(REAL && !CLAY && !WATER)
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var table: texture_2d<f32>;
@if(REAL && !CLAY && !WATER)
@group(constants::MATERIAL_BIND_GROUP) @binding(6) var table_sampler: sampler;

@if(REAL)
fn grain(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    // то же, что ниже, но смешивает сама картинка: одно чтение вместо четырёх подсчётов
    @if(!CLAY && !WATER) {
        return textureSampleLevel(table, table_sampler, (i + u + 0.5) / 256.0, 0.0).r;
    }
    @else {
        return mix(mix(dice(i), dice(i + vec2<f32>(1.0, 0.0)), u.x), mix(dice(i + vec2<f32>(0.0, 1.0)), dice(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
    }
}

@if(REAL)
fn fbm(p: vec2<f32>) -> f32 {
    return grain(p) * 0.6 + grain(p * 2.3 + 17.0) * 0.28 + grain(p * 5.7 + 5.0) * 0.12;
}

// Небо в сумерки без облаков; им же освещено всё, на что не светит фонарь. Копия — в `look.wesl`.
@if(REAL)
fn heaven(v: vec3<f32>) -> vec3<f32> {
    let h = max(v.z, 0.0);
    let c = mix(vec3<f32>(0.27, 0.27, 0.30), vec3<f32>(0.055, 0.085, 0.145), sqrt(smoothstep(0.0, 0.8, h)));
    return c + vec3<f32>(0.34, 0.14, 0.045) * exp(-h * 8.0) * (0.25 + 0.75 * smoothstep(-0.3, 1.0, v.y));
}

@if(REAL)
fn firmament(v: vec3<f32>) -> vec3<f32> {
    let h = max(v.z, 0.0);
    let n = fbm(v.xy / (h + 0.2) * 0.9 + 3.0);
    let under = mix(vec3<f32>(0.075, 0.08, 0.095), vec3<f32>(0.25, 0.17, 0.13), exp(-h * 5.0));
    return mix(heaven(v), under, smoothstep(0.36, 0.7, n) * 0.85 * smoothstep(0.0, 0.12, h));
}

// Свет источников: рассеянный и блик.
@if(REAL)
struct Lit {
    wide: vec3<f32>,
    spark: vec3<f32>,
}

// На трассе 18 фонарей (Track::lamps), одна пара фар и нет помещений.
// Пять групп с постоянными индексами дают GPU загрузить свет без цикла.
// В последней группе пустые места выключены радиусом, как в остальных играх.
@if(REAL)
fn lit_four(lx: vec4<f32>, ly: vec4<f32>, radius: vec4<f32>, p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, nv: f32, a2: f32) -> vec2<f32> {
    let x = lx - p.x;
    let y = ly - p.y;
    let z = POLE - height_above_deck(p.z);
    let d2 = x * x + y * y + z * z;
    // дальше полутора радиусов пятна фонарь не достаёт; не достаёт вся пачка — она из другой комнаты
    let q = d2 * radius * radius * 0.4;
    if all(q >= vec4<f32>(1.0)) {
        return vec2<f32>(0.0);
    }
    let reach = clamp(1.0 - q * q, vec4<f32>(0.0), vec4<f32>(1.0));
    let inv = inverseSqrt(d2);
    let nl = (x * n.x + y * n.y + z * n.z) * inv;
    let e = reach * reach * 2000.0 / (d2 + 300.0) * clamp(nl, vec4<f32>(0.0), vec4<f32>(1.0));
    let nh = (nl + nv) * inverseSqrt(max(2.0 + 2.0 * (x * v.x + y * v.y + z * v.z) * inv, vec4<f32>(0.01)));
    let k = nh * nh * (a2 - 1.0) + 1.0;
    return vec2<f32>(dot(e, vec4<f32>(1.0)), dot(e * a2 / (k * k), vec4<f32>(1.0)));
}

@if(REAL)
fn lamps(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, rough: f32) -> Lit {
    let a = max(rough * rough, 0.03);
    let a2 = a * a;
    let nv = max(dot(n, v), 0.0);
    var lit = vec2<f32>(0.0);
    @if(RALLY) {
        lit = lit_four(light.x[0], light.y[0], light.r[0], p, n, v, nv, a2)
            + lit_four(light.x[1], light.y[1], light.r[1], p, n, v, nv, a2)
            + lit_four(light.x[2], light.y[2], light.r[2], p, n, v, nv, a2)
            + lit_four(light.x[3], light.y[3], light.r[3], p, n, v, nv, a2)
            + lit_four(light.x[4], light.y[4], light.r[4], p, n, v, nv, a2);
    }
    @else {
        for (var i = 0; i < 6; i++) {
            if light.r[i].x > 1.0 {
                break;
            }
            lit += lit_four(light.x[i], light.y[i], light.r[i], p, n, v, nv, a2);
        }
    }
    return Lit(SODIUM * lit.x * 1.7, SODIUM * min(lit.y * 0.4, 6.0));
}

// Фонарик у камеры: белый, с горячей серединой; ствол и лапы перед самым носом не выжигает.
@if(REAL)
fn torch(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, rough: f32) -> Lit {
    @if(TORCH) {
        // фонарик у глаз, а не за зеркалом: у камеры зеркала ближняя граница — само стекло, дальше четырёх единиц
        if view.clip_from_view[3].z > 4.0 {
            return Lit(vec3<f32>(0.0), vec3<f32>(0.0));
        }
        let to = view.world_position + view.world_from_view[0].xyz * 1.6 - view.world_from_view[1].xyz * 1.4 - p;
        let d2 = dot(to, to);
        let l = to * inverseSqrt(d2);
        let c = dot(l, view.world_from_view[2].xyz);
        // в комнате, где горит свет, его почти не видно
        let need = select(1.0, 0.07 - 0.93 * light.veil.z, light.veil.w > 0.5 && light.veil.z <= 0.0);
        let e = (smoothstep(0.84, 0.97, c) * 0.35 + smoothstep(0.95, 0.992, c)) * 9500.0 / (d2 + 1500.0) * smoothstep(4.0, 30.0, sqrt(d2)) * max(dot(n, l), 0.0) * need;
        let a = max(rough * rough, 0.03);
        let nh = max(dot(n, normalize(l + v)), 0.0);
        let k = nh * nh * (a * a - 1.0) + 1.0;
        return Lit(vec3<f32>(0.90, 0.97, 1.0) * e, vec3<f32>(0.90, 0.97, 1.0) * e * 0.24 * a * a / (k * k));
    }
    @else {
        return Lit(vec3<f32>(0.0), vec3<f32>(0.0));
    }
}

// Свет на поверхность: небо сверху, фонари, фонарик и фары; к краю всё понемногу зеркалит.
@if(REAL)
fn surface(base: vec3<f32>, n: vec3<f32>, p: vec3<f32>, away: vec3<f32>, rough: f32, f0: f32, ao: f32) -> vec3<f32> {
    let v = -normalize(away);
    if open_road() {
        let r = reflect(-v, n);
        // матовое (хвоя, трава, глина) неба не отражает: иначе против солнца лес рыжий, а не зелёный
        let matte = mix(1.0, 0.2, smoothstep(0.5, 0.72, rough));
        let fres = (f0 + (max(1.0 - rough, f0) - f0) * pow(1.0 - max(dot(n, v), 0.0), 5.0)) * matte;
        // у горизонта вместо неба — тёмный лес
        let around = mix(evening(vec3<f32>(r.xy, 0.0)) * 0.18, evening(r), smoothstep(0.02, 0.26, r.z));
        // фара в глянце: блик тянется к лампе
        let shine = LAMP * headlights(p, vec3<f32>(0.0)) * pow(max(dot(r, vec3<f32>(-light.beam[0].zw, 0.12)), 0.0), mix(90.0, 6.0, rough)) * 5.0;
        return base * outdoors(n, p) * mix(ao, 1.0, 0.25) + (around * (1.0 - rough * 0.6) * ao + shine) * fres;
    }
    let a = lamps(p, n, v, rough);
    let b = torch(p, n, v, rough);
    let fres = f0 + (max(1.0 - rough, f0) - f0) * pow(1.0 - max(dot(n, v), 0.0), 5.0);
    let sky = mix(vec3<f32>(0.045, 0.040, 0.038), vec3<f32>(0.125, 0.140, 0.175), n.z * 0.5 + 0.5);
    let r = reflect(-v, n);
    // у горизонта вместо неба — тёмные дома
    let around = mix(vec3<f32>(0.045, 0.042, 0.044), heaven(r), smoothstep(0.12, 0.34, r.z));
    let beam = vec3<f32>(1.0, 0.93, 0.78) * beams(p) * 1.6;
    return base * (sky * ao + (a.wide + beam) * mix(ao, 1.0, 0.5) + b.wide) + (around * (1.0 - rough * 0.6) * ao + a.spark + b.spark) * fres;
}

// Воздух: даль тает в цвет неба у горизонта, вокруг фонарей светится сырость.
@if(REAL)
fn halo_four(lx: vec4<f32>, ly: vec4<f32>, radius: vec4<f32>, dir: vec3<f32>, far: f32) -> f32 {
    let x = lx - view.world_position.x;
    let y = ly - view.world_position.y;
    let z = POLE - height_above_deck(view.world_position.z);
    let b = x * dir.x + y * dir.y + z * dir.z;
    let inv = inverseSqrt(max(x * x + y * y + z * z - b * b, vec4<f32>(9.0)));
    // вместо арктангенса — похожее без него
    let s = (far - b) * inv;
    let t = b * inv;
    return dot((s * inverseSqrt(1.0 + s * s) + t * inverseSqrt(1.0 + t * t)) * 1.5 * inv * step(radius, vec4<f32>(1.0)), vec4<f32>(1.0));
}

@if(REAL)
fn air(c: vec3<f32>, away: vec3<f32>) -> vec3<f32> {
    if open_road() {
        return open_air(c, away);
    }
    let far = length(away);
    let dir = away / far;
    var halo = 0.0;
    @if(RALLY) {
        halo = halo_four(light.x[0], light.y[0], light.r[0], dir, far)
            + halo_four(light.x[1], light.y[1], light.r[1], dir, far)
            + halo_four(light.x[2], light.y[2], light.r[2], dir, far)
            + halo_four(light.x[3], light.y[3], light.r[3], dir, far)
            + halo_four(light.x[4], light.y[4], light.r[4], dir, far);
    }
    @else {
        for (var i = 0; i < 6; i++) {
            if light.r[i].x > 1.0 {
                break;
            }
            halo += halo_four(light.x[i], light.y[i], light.r[i], dir, far);
        }
    }
    let haze = heaven(normalize(vec3<f32>(dir.xy, 0.1))) * 0.38;
    return veiled(mix(c, haze, 1.0 - exp(-far * 1.1 / light.fog.y)) + SODIUM * halo * 0.07, away + view.world_position);
}

// Бугры по высоте `h`: рисунок листа и зерно становятся рельефом.
@if(REAL)
fn relief(n: vec3<f32>, p: vec3<f32>, h: f32) -> vec3<f32> {
    let x = dpdx(p);
    let y = dpdy(p);
    let r1 = cross(y, n);
    let r2 = cross(n, x);
    let det = dot(x, r1);
    let slope = (dpdx(h) * r1 + dpdy(h) * r2) / select(min(det, -1e-7), max(det, 1e-7), det > 0.0);
    // круче не бывает: иначе швы рисунка сверкают
    return normalize(n - slope * min(1.0, 0.8 / max(length(slope), 1e-4)));
}

@if(REAL)
fn hash3(p: vec3<f32>) -> f32 {
    let q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

@if(REAL)
fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p) + 200.0;
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let e = vec2<f32>(0.0, 1.0);
    let a = mix(mix(hash3(i), hash3(i + e.yxx), u.x), mix(hash3(i + e.xyx), hash3(i + e.yyx), u.x), u.y);
    let b = mix(mix(hash3(i + e.xxy), hash3(i + e.yxy), u.x), mix(hash3(i + e.xyy), hash3(i + e.yyy), u.x), u.y);
    return mix(a, b, u.z);
}

// Листва: ближайший листок — какой он (0..1) и как далеко его середина.
@if(REAL)
fn leafage(q: vec2<f32>) -> vec2<f32> {
    let i = floor(q);
    var best = vec2<f32>(0.0, 9.0);
    for (var k = 0; k < 9; k++) {
        let c = i + vec2<f32>(f32(k % 3), f32(k / 3)) - 1.0;
        let id = dice(c);
        let a = id * 6.2831853;
        let d = q - c - vec2<f32>(id, dice(c + 7.3));
        // листок вытянут и повёрнут как попало
        let r = length(vec2<f32>(d.x * cos(a) + d.y * sin(a), (d.y * cos(a) - d.x * sin(a)) * 1.7)) - id * 0.25;
        if r < best.y {
            best = vec2<f32>(id, r);
        }
    }
    return best;
}

// Зерно по той плоскости, в которую смотрит грань; мельче точки экрана — ровное.
@if(REAL)
fn grit(q: vec2<f32>, width: f32, f: f32) -> f32 {
    return mix(grain(q * f), 0.5, smoothstep(0.4, 1.1, width * f));
}

// Комната: свет ламп и тени запечены в цвет вершины `baked`; здесь — бугры, грязь, лужи на полу, блики ламп и фонарик.
@if(REAL)
fn indoors(paper: vec3<f32>, bare: vec3<f32>, fine: f32, wet: f32, n: vec3<f32>, baked: vec3<f32>, flat_n: vec3<f32>, p: vec3<f32>, away: vec3<f32>) -> vec3<f32> {
    let v = -normalize(away);
    let floor = flat_n.z > 0.9 && height_above_deck(p.z) < 0.2;
    let along = select(p.x + p.y, p.x, floor);
    let up = select(p.z, p.y, floor);
    let dirt = 0.72 + 0.56 * fbm(vec2<f32>(along, up) * 0.3);
    var base = mix(vec3<f32>(bright(paper)), paper, 0.86) * dirt * (0.86 + 0.28 * fine) * mix(1.0, 0.42, wet);
    let rough = mix(0.62, 0.09, wet);
    let a = lamps(p, n, v, rough);
    let b = torch(p, n, v, rough);
    // бугор, повёрнутый к лампам, светлее, от них — темнее
    let bump = clamp(1.0 + 1.6 * dot(n - flat_n, normalize(vec3<f32>(-0.45, -0.35, 0.7))), 0.45, 1.6);
    let fres = 0.04 + (1.0 - rough - 0.04) * pow(1.0 - max(dot(n, v), 0.0), 5.0);
    // куда свет не попал, там и блеска нет
    let open = smoothstep(0.1, 0.8, bright(baked));
    // пол на листе зеленоват, а под фарами — серый бетон
    let grey = select(bare, mix(vec3<f32>(bright(bare)), bare, 0.3), floor);
    let beam = grey * vec3<f32>(1.0, 0.93, 0.78) * shone(p, flat_n) * bump * dirt * 2.2;
    return base * baked * 2.3 * bump + bare * b.wide + beam + (a.spark * open + b.spark + baked * 0.5) * fres;
}

@if(!CLAY && !WATER)
fn coverage(alpha: f32, edge: f32, car: bool, plain: bool) -> f32 {
    return select(clamp((alpha - select(0.5, 0.12, car)) / max(edge, 0.002) + 0.5, 0.0, 1.0), 1.0, plain);
}

@if(!CLAY && !WATER)
fn pane_coverage(green: f32, glass: f32) -> f32 {
    // Тонировка закрывает три точки сглаживания из четырёх.
    let film = select(0.0, 0.75, green < 0.5);
    return floor(max(select(0.25, 0.5, glass > 0.1), film) * tint.a * 4.0 + 0.5) * 0.25;
}

// Для каждой точки MSAA оставляем глубину ближайшей детали. Наклейки, тонировка
// и прозрачность на старте должны закрывать ровно те же точки, что в цветном проходе.
@if(CAR_DEPTH)
@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let mark = in.color.a;
    let car = mark > 0.96 && mark < 0.97;
    let plain = (mark > 0.988 && mark < 0.9995) || (mark > 0.93 && mark < 0.94);
    let t = paint(in.uv);
    let cover = coverage(t.a, fwidth(t.a), car, plain);
    if mark < 0.9 || cover < 0.1 {
        discard;
    }
    let alpha = select(cover * tint.a, pane_coverage(in.color.g, t.g), car && mark > 0.966);
    return vec4<f32>(0.0, 0.0, 0.0, alpha);
}

@if(!CLAY && !WATER && !DEPTH && REAL && !CAR_DEPTH)
@fragment
fn fragment(in: Placed, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var p = in.world_position.xyz;
    let away = p - view.world_position;
    let v = -normalize(away);
    let mark = in.color.a;
    // Сплошное уже закрашено вторым приёмом. Сразу бросаем только целые четвёрки точек: на Vulkan после `discard`
    // у соседей пропадают производные, поэтому точка с живым соседом доживает до рельефа.
    @if(EDGE) {
        let gone = whole(in.uv, mark);
        let one = select(0.0, 1.0, gone);
        let two = max(one - abs(dpdxFine(one)), 0.0);
        if two - abs(dpdyFine(two)) > 0.5 {
            discard;
        }
    }
    @if(RALLY) let flood = false;
    @if(!RALLY) let flood = light.fog.w > 0.0;
    let car = mark > 0.96 && mark < 0.97;
    let clay = mark > 0.99 && mark < 0.9995;
    let moulded = mark > 0.97 && mark < 0.974;
    let plain = clay || moulded || (mark > 0.93 && mark < 0.94) || (mark > 0.988 && mark < 0.99);
    // у коробок нормали нет — берём у самой грани
    let face = cross(dpdx(p), dpdy(p));
    let near = face * -sign(dot(face, away));
    // а на изнанке нормаль смотрит от нас: свет считаем с той стороны, которую видно
    var n = normalize(select(near, in.world_normal * select(1.0, -1.0, dot(in.world_normal, near) < 0.0), dot(in.world_normal, in.world_normal) > 0.5));
    var t = paint(in.uv);
    let soft = textureSampleBias(sheet, sheet_sampler, in.uv, 3.5).rgb;
    let edge = fwidth(t.a);
    let cover = coverage(t.a, edge, car, plain);

    // тушь на рисунке — то, что намного темнее своего окружения: закрашиваем окружением
    // на открытой дороге земля любой высоты и уклона; у неё, в отличие от коробок, есть своя нормаль
    let ground = mark > 0.9995 && select(n.z > 0.9 && abs(p.z) < 0.7, dot(in.world_normal, in.world_normal) > 0.5, open_road());
    @if(RALLY) let room = false;
    @if(!RALLY) let room = mark > 0.97 && mark < 0.978;
    // трещины в асфальте и швы кирпича — тоже тушь, но они к месту
    // а наклейки на машине (низ листа, `tools/zhiguli.html`, левее них — колесо) — напечатаны, их не трогаем
    let ink = smoothstep(0.6, 0.2, bright(t.rgb) / max(bright(soft), 0.001)) * select(1.0, 0.25, ground || room) * select(1.0, 0.0, car && in.uv.y > select(0.556, 0.656, in.uv.x < 0.117));
    var base = select(mix(t.rgb, soft * 0.75, ink * 0.8), vec3<f32>(1.0), plain);
    var h = bright(base) * 0.5;
    var tone = vec3<f32>(1.0);
    // земля и комната — в мире: их лужи обязаны совпасть с `look.wesl`; остальное носит узор на себе
    let still = ground || room;
    var own = select(in.own, p, still);
    let side = select(select(cross(dpdx(in.own), dpdy(in.own)), in.own_normal, dot(in.own_normal, in.own_normal) > 0.5), n, still);
    if !room && flood && p.z < light.fog.z - 0.05 {
        p.z = 2.0 * light.fog.z - p.z;
        n.z = -n.z;
        // отражение запечено в ту же сетку: узор на нём — от настоящей вещи
        own = p;
        tone = vec3<f32>(0.42, 0.55, 0.60);
    }
    // WebGPU: производные считаем до выхода любой точки из группы, включая небо и вырезки.
    let a = abs(side);
    let q = select(select(own.xz, own.yz, a.x > a.y), own.xy, a.z > max(a.x, a.y));
    let width = max(fwidth(q.x), fwidth(q.y));
    let fine = grit(q, width, 5.0) * 0.5 + grit(q, width, 13.0) * 0.5;
    var wet_floor = 0.0;
    var height = 0.0;
    var bump = false;
    var rough = 0.72;
    var f0 = 0.04;
    var ao = 1.0;
    var glow = vec3<f32>(0.0);
    var seen = cover;
    if room {
        // Та же формула, что у луж в look.wesl.
        if n.z > 0.9 && height_above_deck(p.z) < 0.2 {
            wet_floor = smoothstep(0.50, 0.60, fbm(p.xy * 0.022));
        }
        height = (h * 0.75 + fine * 0.03) * (1.0 - wet_floor) * smoothstep(240.0, 50.0, length(away));
    } else {
        base *= in.color.rgb;
        base = mix(vec3<f32>(bright(base)), base, 0.74);
    }
    if car {
        let painted = smoothstep(0.35, 0.9, t.a);
        base *= mix(vec3<f32>(1.0), tint.rgb, painted);
        // лак, под ним пыль по низу
        let dust = smoothstep(9.0, 1.0, p.z - select(0.0, light.decks.x, open_road())) * (0.4 + 0.6 * grit(q, width, 0.8));
        base = mix(base * 0.8, vec3<f32>(0.10, 0.085, 0.07), dust * 0.5);
        rough = mix(0.16, 0.6, dust);
        f0 = 0.06;
    } else if clay && mark < 0.9915 {
        // На гладкой обшивке мелкое зерно в нормалях давало бегущие блики при движении камеры.
        base *= 0.96 + 0.08 * fine;
    } else if clay {
        rough = mix(0.72, 0.18, min((mark - 0.992) / 0.006, 1.0));
        height = fine * 0.05;
        bump = true;
        if open_road() && mark > 0.9985 {
            // вода: рябь бежит двумя слоями, у берега — рваная пена
            let clock = light.fog.z;
            let w = vec2<f32>(fbm(p.xy * 0.16 + vec2<f32>(clock * 0.5, clock * 0.22)), fbm(p.yx * 0.13 + vec2<f32>(9.0 - clock * 0.36, clock * 0.41)));
            let calm = smoothstep(2600.0, 200.0, length(away));
            n = normalize(n + vec3<f32>(w - 0.5, 0.0) * 0.42 * calm);
            let shoal = in.uv.x;
            let foam = smoothstep(0.62, 0.95, shoal + (w.x - 0.5) * 0.9) * smoothstep(0.42, 0.58, fbm(p.xy * 0.45 + vec2<f32>(-clock * 0.3, clock * 0.2)));
            base = mix(mix(base, base * 2.6 + vec3<f32>(0.030, 0.034, 0.022), smoothstep(0.15, 0.9, shoal)), vec3<f32>(0.42, 0.42, 0.38), foam * 0.8);
            rough = mix(0.05, 0.8, foam);
            f0 = 0.05;
            bump = false;
        }
    } else if mark >= 0.9 && mark < 0.93 {
        // крона: листья пятнами, край рваный, внутри темно
        let one = leafage(q * 0.62);
        let small = smoothstep(0.5, 1.6, width);
        let leaf = mix(smoothstep(0.55, 0.0, one.y) * (0.45 + 0.55 * one.x), 0.42, small) * (0.55 + 0.9 * grain(q * 0.16));
        let facing = abs(dot(n, v));
        seen = smoothstep(0.0, 0.10, leaf - (0.42 - facing * 0.9));
        // каждый листок смотрит чуть в свою сторону
        n = normalize(n + (vec3<f32>(one.x, fract(one.x * 7.7), fract(one.x * 13.1)) - 0.5) * 1.3 * (1.0 - small));
        base = mix(vec3<f32>(bright(in.color.rgb)), in.color.rgb, 0.7) * (0.25 + 1.5 * leaf);
        ao = smoothstep(0.02, 0.5, leaf) * (0.45 + 0.55 * smoothstep(-0.6, 0.6, n.z));
        rough = 0.6;
    } else if mark > 0.97 && mark < 0.99 {
        rough = 0.45;
        glow = base * 0.12;
        // знак эффекта светит сам: днём и ночью он одного цвета
        if mark > 0.983 {
            glow = base * (0.65 + 0.35 * n.z);
            base *= 0.08;
        }
    } else if mark >= 0.9 {
        // шов листа тоже полупрозрачен, но прозрачность там меняется за одну точку; горящее окно — ровное
        let shine = select(smoothstep(0.95, 0.86, t.a) * smoothstep(0.09, 0.03, edge), 0.0, plain);
        glow = t.rgb * shine * 3.2;
        base *= 1.0 - shine;
        if ground {
            let grass = smoothstep(0.0, 0.02, base.g - max(base.r, base.b) * 1.08);
            // асфальт: щебень, а в низинах стоит вода (та же формула — в `look.wesl`)
            let wet = smoothstep(0.50, 0.60, fbm(p.xy * 0.022)) * (1.0 - grass) * smoothstep(0.82, 0.92, n.z);
            let tar = mix(vec3<f32>(bright(base)), base, 0.45) * (0.55 + 0.9 * fine) * mix(0.8, 0.3, wet);
            let turf = grit(q, width, 1.7) * 0.5 + fine * 0.5;
            base = mix(tar, base * (0.2 + 1.3 * turf), grass);
            rough = mix(mix(0.78, 0.09, wet), 0.9, grass);
            h = mix((fine * 0.16 + h) * (1.0 - wet), turf * 0.8, grass);
        } else if mark > 0.94 && mark < 0.96 {
            // панель: потёки сверху вниз; тёмные окна — стекло
            let along = select(p.x, p.y, abs(n.x) > abs(n.y));
            let pane = smoothstep(0.030, 0.012, bright(soft)) * (1.0 - shine);
            base = mix(base * (0.55 + 0.75 * fbm(vec2<f32>(along * 0.35, p.z * 0.035))), base, pane) * 0.9;
            rough = mix(0.85, 0.12, pane);
            h *= 0.6;
        } else {
            // ржавчина и грязь пятнами
            base *= 0.6 + 0.65 * fbm(vec2<f32>(own.x + own.y, own.z) * 0.35);
            rough = 0.62;
            h = h * 0.6 + fine * 0.015;
        }
        height = h * smoothstep(260.0, 60.0, length(away));
        bump = true;
    }
    let bumped = relief(n, p, height);
    @if(EDGE) {
        if gone {
            discard;
        }
    }
    if mark < 0.5 {
        if open_road() {
            return vec4<f32>(open_sky(-v), 1.0);
        }
        return vec4<f32>(firmament(vec3<f32>(-v.xy, select(-v.z, abs(v.z), flood))), 1.0);
    }
    @if(!SOLID) {
        if mark < 0.9 || cover < 0.1 || seen < 0.1 {
            discard;
        }
    }
    if room {
        // у лепного рисунка нет: какая вещь сама, без света ламп, — в uv
        let bare = select(base, in.color.rgb / max(bright(in.color.rgb), 0.001) * min(in.uv.x, 1.0), moulded);
        return vec4<f32>(air(indoors(base, bare, fine, wet_floor, bumped, in.color.rgb, n, p, away), away), cover * tint.a);
    }
    if car && mark > 0.966 {
        return vec4<f32>(air(surface(base * 0.3, n, p, away, 0.06, 0.08, 1.0), away), pane_coverage(in.color.g, t.g));
    }
    n = select(n, bumped, bump);
    return vec4<f32>(air((surface(base, n, p, away, rough, f0, ao) + glow) * tone, away), seen * tint.a);
}

@if(CLAY && REAL)
@fragment
fn fragment(in: Shown, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let away = in.world - view.world_position;
    let v = -normalize(away);
    let fur = in.extra.w;
    var n = normalize(in.normal);
    let fine = max(length(fwidth(in.color.rg)), 0.012);
    // пряди: тонкие поперёк, длинные вдоль тела
    let q = (in.rest + vec3<f32>(0.0, 0.0, grain(in.rest.xy * 0.9 + 50.0))) * vec3<f32>(8.0, 8.0, 3.2);
    let blur = smoothstep(0.5, 1.5, length(fwidth(q)));
    @if(INK) {
        // оболочка туши становится ворсом: торчит только по краю чушпана
        if in.extra.x < 0.0 || fur < 0.35 || abs(dot(n, v)) > 0.6 {
            discard;
        }
    }
    // При полном размытии обе октавы всё равно заменяются на 0.5.
    // Производные q выше считаются до discard, рельеф — после сборки пряди.
    var strand = 0.5;
    if blur < 1.0 {
        strand = mix(noise3(q) * 0.55 + noise3(q * 2.2 + 9.0) * 0.45, 0.5, blur);
    }
    @if(INK) {
        let side = normalize(n - v * dot(n, v));
        return vec4<f32>(air(surface(in.color.rgb * (0.5 + strand), side, in.world, away, 0.8, 0.04, 0.8), away), smoothstep(0.35, 0.72, mix(strand, 0.55, blur)) * tint.a);
    }
    @else {
        let fur_normal = relief(n, in.world, strand * 0.06 * fur);
        if in.extra.x < 0.0 {
            let c = gun(n, v, in.extra.yzw, in.color.rgb, in.color.a, -in.extra.x - 1.0, fine);
            @if(!SOLID) {
                if c.a < 0.5 {
                    discard;
                }
            }
            let part = -in.extra.x - 1.0;
            let ao = select(0.0, clamp(part - floor(part * 0.5) * 2.0, 0.0, 1.0), front);
            let a = lamps(in.world, n, v, 0.4);
            let b = torch(in.world, n, v, 0.4);
            return vec4<f32>(air(c.rgb * 1.3 + (c.rgb * 1.5 * (a.wide + b.wide) + (a.spark + b.spark) * 0.10) * ao, away), tint.a);
        }
        // изнанка (`Clay::specialize`): в рукаве и на срезе у самого глаза темно, но не дыра
        if !front {
            return vec4<f32>(air(in.color.rgb * tint.rgb * 0.04, away), tint.a);
        }
        n = fur_normal;
        let own = eyelid(in.color.rgb, in.lid, in.blink);
        let base = own * mix(1.0, 0.45 + 1.0 * strand, fur * 0.85);
        let ao = mix(0.2, 1.0, smoothstep(0.05, 0.7, in.extra.x)) * mix(1.0, smoothstep(0.1, 0.6, strand), fur * 0.4);
        let gloss = clamp(in.extra.y * 1.6, 0.0, 1.0);
        var c = surface(base, n, in.world, away, mix(mix(0.6, 0.82, fur), 0.10, gloss), 0.04, ao);
        // ворс по краю ловит свет
        let rim = pow(1.0 - max(dot(n, v), 0.0), 3.0) * fur * ao;
        c += rim * (base * heaven(vec3<f32>(n.xy, abs(n.z))) + c * 0.8);
        c = mix(c, own, in.extra.z);
        c = mix(c, vec3<f32>(dot(c, vec3<f32>(0.4, 0.5, 0.1))), clamp((tint.g - 1.0) * 1.6, 0.0, 0.8)) * tint.rgb;
        return vec4<f32>(air(c, away), tint.a);
    }
}
