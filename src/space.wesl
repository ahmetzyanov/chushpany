// Предметы двора в объёме: рисунок с листа, дырки вырезаны, даль тает в цвет неба за ней.
// У вершин с прозрачностью 0 вместо рисунка небо, с 0.7 — контур тушью: видна только изнанка оболочки.
// Есть нормаль — вещь лепная (`figure`): свет считаем здесь, в две ступени. Нет — он уже в цвете вершины.
import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::view};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var sheet: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var sheet_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> tint: vec4<f32>;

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
    return mix(near, far, smoothstep(0.55, 1.1, max(step.x, step.y)));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let t = paint(in.uv);
    let away = in.world_position.xyz - view.world_position;
    if in.color.a < 0.5 {
        return vec4<f32>(linear(sky(normalize(away))), 1.0);
    }
    let ink = in.color.a < 0.9;
    if (ink && front) || (!ink && t.a < 0.5) {
        discard;
    }
    var c = in.color.rgb;
    if !ink {
        if dot(in.world_normal, in.world_normal) > 0.1 {
            let n = normalize(in.world_normal);
            let light = dot(n, vec3<f32>(-0.5, -0.12, 0.86));
            let edge = fwidth(light) + 0.02;
            c *= t.rgb * mix(vec3<f32>(0.5, 0.55, 0.62), vec3<f32>(1.08, 1.04, 0.98), smoothstep(-0.12 - edge, -0.12 + edge, light)) * tint.rgb;
        } else {
            // листы рисованы для ночи: света ярче и сочнее, тушь остаётся чёрной
            let lit = t.rgb * 1.55;
            let grey = dot(lit, vec3<f32>(0.3, 0.59, 0.11));
            c *= max(mix(vec3<f32>(grey), lit, 1.12), vec3<f32>(0.0));
        }
    }
    // дымка — только на соседних кварталах
    let fog = smoothstep(430.0, 1300.0, length(away)) * 0.8;
    let haze = linear(dusk(normalize(vec3<f32>(away.xy, 0.0)))) * 0.45;
    return vec4<f32>(mix(c, haze, fog), 1.0);
}
