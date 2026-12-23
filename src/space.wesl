// Предметы двора в объёме: рисунок с листа, дырки вырезаны, даль тает в цвет неба за ней.
// Что за поверхность, говорит прозрачность вершины (`space::mark`): 0 — небо, 0.7 — контур тушью (видна только
// изнанка оболочки), 0.92 — крона, 0.935 — краска без рисунка, 0.95 — дом, 0.965 — машина, 0.98 — вещь в руках, 1 — вещь во дворе или, если есть нормаль,
// лепной чушпан (`figure`).
import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::view};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var sheet: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var sheet_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> tint: vec4<f32>;

struct Light {
    // фонари пачками по четыре: где стоят и единица, делённая на радиус
    x: array<vec4<f32>, 6>,
    y: array<vec4<f32>, 6>,
    r: array<vec4<f32>, 6>,
    beam: vec4<f32>,
    fog: vec4<f32>,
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

// Вблизи точка листа крупнее точки экрана: сглаживаем кубически, иначе видны квадраты и зерно.
fn paint(uv: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(sheet));
    let at = uv * size;
    let step = fwidth(at);
    let far = textureSampleBias(sheet, sheet_sampler, uv, 0.3);
    let blur = smoothstep(0.55, 1.1, max(step.x, step.y));
    if blur >= 1.0 {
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

// Тёплые круги под фонарями, подъездами и у ларька: три ступени, край волной, как вырезано ножницами.
fn pools(p: vec3<f32>) -> f32 {
    let h = max(p.z - 40.0, 0.0);
    // без цикла: в WebGL он превращается в `while (true)` с флагами, и видеокарта считает его в разы дольше
    let a = max(max(four(p, h, 0), four(p, h, 1)), max(max(four(p, h, 2), four(p, h, 3)), max(four(p, h, 4), four(p, h, 5))));
    var w = max(max(max(a.x, a.y), max(a.z, a.w)), 0.0);
    // сдвиг по высоте разный для x и y: на любой стене и на земле пятна круглые, а не полосы
    w += (noise((p.xy + p.z * vec2<f32>(1.0, -0.7)) * 0.13) - 0.5) * 0.2;
    return smoothstep(0.02, 0.1, w) * 0.34 + smoothstep(0.32, 0.38, w) * 0.33 + smoothstep(0.62, 0.68, w) * 0.33;
}

// Свет фар: два клина на асфальте и на всём, что впереди; тоже ступенями.
fn beams(p: vec3<f32>) -> f32 {
    let to = light.beam.zw;
    if dot(to, to) < 0.5 {
        return 0.0;
    }
    let q = p.xy - light.beam.xy;
    let along = dot(q, to);
    let side = abs(dot(q, vec2<f32>(-to.y, to.x)));
    let wide = 1.0 - abs(side - 5.0 - along * 0.1) / (5.0 + along * 0.26);
    let far = 1.0 - along / 330.0;
    let reach = min(wide * 1.5, far);
    if along < 0.0 || reach < -0.05 {
        return 0.0;
    }
    let n = (noise(p.xy * 0.13 + p.z * 0.2) - 0.5) * 0.16;
    let w = reach + n - max(p.z - 14.0, 0.0) * 0.02;
    return smoothstep(0.04, 0.09, w) * 0.4 + smoothstep(0.4, 0.45, w) * 0.35 + smoothstep(0.72, 0.77, w) * 0.25;
}

// Ночь во дворе: вокруг холодно и темно, под фонарём тепло. Что на листе прозрачно на 0.8, светится само.
fn night(t: vec4<f32>, shade: vec3<f32>, p: vec3<f32>, mark: f32) -> vec3<f32> {
    let glow = smoothstep(0.95, 0.86, t.a);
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
fn coat(t: vec4<f32>, shade: vec3<f32>, normal: vec3<f32>, p: vec3<f32>, look: vec3<f32>) -> vec3<f32> {
    let n = normalize(normal);
    let painted = smoothstep(0.35, 0.9, t.a);
    var c = t.rgb * shade * mix(vec3<f32>(1.0), tint.rgb, painted);
    let sun = dot(n, vec3<f32>(-0.45, -0.3, 0.84));
    c *= mix(vec3<f32>(0.5, 0.47, 0.56), vec3<f32>(1.0), smoothstep(-0.26, -0.2, sun)) * mix(1.0, 1.16, smoothstep(0.62, 0.66, sun));
    let pool = pools(vec3<f32>(p.xy, 0.0));
    c *= mix(vec3<f32>(0.62, 0.70, 0.78), vec3<f32>(1.22, 1.0, 0.76), pool);
    // отражение: полоса зари у горизонта, рваная, как от кисти
    let r = reflect(look, n);
    let band = r.z + (noise(p.xy * 0.35 + p.z) - 0.5) * 0.08;
    let sheen = smoothstep(0.1, 0.13, band) * smoothstep(0.34, 0.3, band);
    c += sheen * mix(vec3<f32>(0.05, 0.08, 0.09), vec3<f32>(0.16, 0.11, 0.05), pool) * step(0.12, dot(t.rgb, vec3<f32>(0.33)) + painted);
    return c;
}

// Дымка — только на соседних кварталах.
fn misty(c: vec3<f32>, away: vec3<f32>) -> vec3<f32> {
    let fog = smoothstep(light.fog.x, light.fog.y, length(away)) * 0.8;
    let haze = linear(dusk(normalize(vec3<f32>(away.xy, 0.0)))) * 0.2;
    return mix(c, haze, fog);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let p = in.world_position.xyz;
    let away = p - view.world_position;
    let mark = in.color.a;
    if mark < 0.5 {
        return vec4<f32>(linear(sky(normalize(away)) * 0.72), 1.0);
    }
    // контур одного цвета, и видна только изнанка: рисунок с листа ему не нужен
    if mark < 0.9 {
        if front {
            discard;
        }
        return vec4<f32>(misty(in.color.rgb, away), tint.a);
    }
    var t = paint(in.uv);
    let edge = fwidth(t.a);
    let car = mark > 0.96 && mark < 0.97;
    if mark > 0.93 && mark < 0.94 {
        t = vec4<f32>(1.0);
    }
    // край вырезки режем в пределах одной точки экрана: сколько закрыто, столько точек сглаживания и займёт
    let cover = clamp((t.a - select(0.5, 0.12, car)) / max(edge, 0.002) + 0.5, 0.0, 1.0);
    if cover < 0.1 {
        discard;
    }
    var c = in.color.rgb;
    if car {
        c = coat(t, c, in.world_normal, p, normalize(away));
    } else if mark < 0.93 {
        // крона: три тона пятнами
        let sun = dot(normalize(in.world_normal), vec3<f32>(-0.4, -0.25, 0.86)) + (t.r - 0.35) * 1.1;
        let k = 1.0 + 1.3 * smoothstep(0.08, 0.12, sun) + 2.0 * smoothstep(0.62, 0.66, sun);
        c *= k * mix(vec3<f32>(0.31, 0.43, 0.48), vec3<f32>(0.95, 0.68, 0.4), pools(vec3<f32>(p.xy, 0.0)));
    } else if dot(in.world_normal, in.world_normal) > 0.1 {
        // чушпан: чистый цвет, тень тёплым тоном и клиньями штриха, по краю блик фонаря
        let n = normalize(in.world_normal);
        let light = dot(n, vec3<f32>(-0.5, -0.12, 0.86));
        let e = fwidth(light) + 0.02;
        let q = in.uv * vec2<f32>(textureDimensions(sheet));
        let wide = smoothstep(-0.3, -0.95, light);
        let s = abs(fract((q.y + noise(q * 0.12) * 4.0) / 7.0) - 0.5) * 2.0;
        let line = smoothstep(wide * 0.45 + 0.03, wide * 0.45 - 0.05, s) * step(0.02, wide) * step(0.2, fwidth(q.x) + fwidth(q.y));
        c *= pow(t.rgb, vec3<f32>(0.94)) * (0.94 + 0.12 * noise(q * 0.7)) * tint.rgb;
        c *= mix(vec3<f32>(0.60, 0.50, 0.52), vec3<f32>(1.12, 1.07, 0.98), smoothstep(-0.12 - e, -0.12 + e, light));
        c = mix(c, vec3<f32>(0.012, 0.008, 0.007), line * 0.7);
        let rim = pow(1.0 - abs(dot(n, normalize(away))), 3.0) * smoothstep(0.1, 0.5, n.z + 0.3 * n.x);
        c += rim * vec3<f32>(0.28, 0.18, 0.07);
    } else if mark > 0.97 && mark < 0.99 {
        // в руках: лист рисован для ночи — света ярче и сочнее, тушь остаётся чёрной
        let lit = t.rgb * 1.55;
        c *= max(mix(vec3<f32>(dot(lit, vec3<f32>(0.3, 0.59, 0.11))), lit, 1.12), vec3<f32>(0.0));
    } else {
        c = night(t, c, p, mark);
    }
    return vec4<f32>(misty(c, away), cover * tint.a);
}
