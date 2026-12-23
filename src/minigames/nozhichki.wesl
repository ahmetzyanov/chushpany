// Земля «Ножичков»: хозяева и черты лежат в маленькой картинке (клетка — точка),
// границы сглаживаются здесь, поэтому резкие при любом увеличении.
struct Land {
    // цвет игрока по номеру + 1
    colors: array<vec4<f32>, 11>,
    // полуоси круга, номер своего + 1, черту сейчас перережут
    field: vec4<f32>,
    // время, перемирие
    clock: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> land: Land;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var cells: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var soil: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var soil_sampler: sampler;

const CELL: f32 = 4.0;
const CURB: f32 = 7.0;

// колокол шириной в шесть клеток: зубцы сетки сливаются в ровный край
fn bell(d: f32) -> f32 {
    return exp(-d * d / 3.2);
}

@fragment
fn fragment(@location(2) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(cells));
    let world = (uv - 0.5) * size * CELL;
    // спокойная середина рисунка, отражённая плитка по 160 единиц
    let tile = abs(fract(world / 320.0) * 2.0 - 1.0);
    let ground = textureSample(soil, soil_sampler, (vec2<f32>(420.0, 130.0) + tile * 640.0) / vec2<f32>(1672.0, 941.0)).rgb;
    let k0 = length(world / land.field.xy);
    let rim = k0 * (k0 - 1.0) / max(length(world / (land.field.xy * land.field.xy)), 0.00001);
    let px = max(fwidth(rim), 0.001);

    let last = vec2<i32>(size) - 1;
    let here = textureLoad(cells, clamp(vec2<i32>(uv * size), vec2<i32>(0), last), 0);
    var flash = here.b;
    var best = 0.0;
    var second = 0.0;
    var who = 1u;
    var line = 0.0;
    var tail = 1u;
    if here.a > 0.5 {
        // рядом граница, черта или вспышка
        var own: array<f32, 11>;
        var cut: array<f32, 11>;
        let at = uv * size - 0.5;
        let base = floor(at);
        let part = at - base;
        var wx: array<f32, 6>;
        var wy: array<f32, 6>;
        for (var k = 0; k < 6; k++) {
            wx[k] = bell(f32(k - 2) - part.x);
            wy[k] = bell(f32(k - 2) - part.y);
        }
        flash = 0.0;
        var sum = 0.0;
        for (var y = 0; y < 6; y++) {
            for (var x = 0; x < 6; x++) {
                let d = textureLoad(cells, clamp(vec2<i32>(base) + vec2<i32>(x - 2, y - 2), vec2<i32>(0), last), 0);
                let w = wx[x] * wy[y];
                sum += w;
                own[min(u32(d.r * 255.0 + 0.5), 10u)] += w;
                cut[min(u32(d.g * 255.0 + 0.5), 10u)] += w;
                flash += d.b * w;
            }
        }
        flash /= sum;
        for (var i = 1u; i < 11u; i++) {
            if own[i] > best {
                second = best;
                best = own[i];
                who = i;
            } else {
                second = max(second, own[i]);
            }
            if cut[i] > line {
                line = cut[i];
                tail = i;
            }
        }
        line /= sum;
    } else {
        // середина куска: хозяин один, считать нечего
        who = clamp(u32(here.r * 255.0 + 0.5), 1u, 10u);
        best = min(here.r * 255.0, 1.0);
    }
    let light = dot(ground, vec3<f32>(0.3, 0.5, 0.2));
    var color = land.colors[who].rgb * (0.3 + 3.0 * light);
    color = mix(color, ground * 1.6, 0.18);
    // борозда по границе кусков
    color *= mix(0.22, 1.0, smoothstep(0.04, 0.24, (best - second) / max(best + second, 0.001)));
    color = mix(color, vec3<f32>(1.0, 0.95, 0.75), flash * 0.6);
    // черта: тёмная борозда с полосой цвета хозяина
    var ink = mix(land.colors[tail].rgb, vec3<f32>(1.0), 0.25);
    if land.clock.y > 0.5 {
        // пока резать нельзя — белый пунктир
        ink = mix(ink * 0.25, vec3<f32>(1.0), step(0.4, fract((world.x + world.y) / 9.0)));
    } else if tail == u32(land.field.z) && land.field.w > 0.5 {
        ink = mix(ink, vec3<f32>(1.0, 0.05, 0.03), step(0.5, fract(land.clock.x * 5.0)));
    }
    color = mix(color, color * 0.12, smoothstep(0.15, 0.2, line));
    color = mix(color, ink, smoothstep(0.25, 0.29, line));
    // бордюр
    let stripe = mix(vec3<f32>(0.72, 0.66, 0.55), vec3<f32>(0.34, 0.31, 0.29), smoothstep(CURB * 0.55, CURB * 0.7, rim));
    color *= mix(0.35, 1.0, smoothstep(0.0, 6.0, -rim));
    color = mix(color, stripe, smoothstep(-px, px, rim));
    return vec4<f32>(color, 1.0 - smoothstep(CURB - px, CURB + px, rim));
}
