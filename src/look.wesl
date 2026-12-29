// Камера «бодикам» (`look.rs`), пять проходов: `far_small` — глубина вполовину мельче; `yard` — затенение в углах и отражения в лужах, вполовину мельче кадра;
// `glow` — маленькая копия кадра для экспозиции и засветки; `spread` — сама засветка, такая же маленькая;
// `film` — линза, смаз, экспозиция, плёнка и зерно.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

struct Film {
    clip_from_world: mat4x4<f32>,
    world_from_clip: mat4x4<f32>,
    // то же в прошлом кадре — для смаза
    was: mat4x4<f32>,
    // откуда смотрим; часы
    eye: vec4<f32>,
    // какую долю кадра заняла сцена (`sharp.rs`), ближняя плоскость, нагрудная ли камера
    part: vec4<f32>,
    // рыбий глаз, выдержка в ступенях, зерно
    knob: vec4<f32>,
    // мгла у глаз: густота, откуда начинается; что ближе — едет вместе с камерой
    murk: vec4<f32>,
    // открытая дорога: где фургон; w = 1 — лужи на любой высоте, 0 — обычный двор
    road: vec4<f32>,
}

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var depth: texture_depth_multisampled_2d;
@group(0) @binding(3) var<uniform> film: Film;
@group(0) @binding(4) var small: texture_2d<f32>;
// от `yard`: что прибавить к точке сцены, а в прозрачности — на сколько её сначала умножить
@group(0) @binding(5) var extra: texture_2d<f32>;
// от `spread`
@group(0) @binding(6) var halo: texture_2d<f32>;
// от `far_small`
@group(0) @binding(7) var far_copy: texture_2d<f32>;
@group(0) @binding(8) var<uniform> spiral: array<vec4<f32>, 256>;

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(12.98, 78.23))) * 43758.5);
}

// Как в `space.wesl`: по этим числам там темнеют лужи. Там они из таблицы (`space::noise`) и повторяются через 256.
fn dice(at: vec2<f32>) -> f32 {
    let p = at - 256.0 * floor(at / 256.0 + 0.5);
    let q = fract(p.xyx * 0.1031);
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

fn grain(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(dice(i), dice(i + vec2<f32>(1.0, 0.0)), u.x), mix(dice(i + vec2<f32>(0.0, 1.0)), dice(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

// Ровный, без пятен, шум по точкам экрана.
fn speck(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

fn bright(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn far_at(uv: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(depth)) * film.part.xy;
    return max(textureLoad(depth, vec2<i32>(clamp(uv * size, vec2<f32>(0.0), size - 1.0)), 0), 1e-6);
}

// То же, но вполовину мельче: для лучей наугад. Каждый читал бы сглаженную глубину в своём углу кадра, а это
// и есть вся их цена.
fn far_near(uv: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(far_copy));
    return textureLoad(far_copy, vec2<i32>(clamp(uv * size, vec2<f32>(0.0), size - 1.0)), 0).r;
}

fn place(uv: vec2<f32>, z: f32) -> vec3<f32> {
    let w = film.world_from_clip * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, z, 1.0);
    return w.xyz / w.w;
}

// Где точка мира на кадре; z — как далеко от камеры.
fn shown(p: vec3<f32>) -> vec3<f32> {
    let c = film.clip_from_world * vec4<f32>(p, 1.0);
    return vec3<f32>(vec2<f32>(c.x, -c.y) / c.w * 0.5 + 0.5, c.w);
}

// ---------------------------------------------------------------- двор

// Луч по кадру: что отражается. Прозрачность — нашлось ли.
fn mirror(start_at: vec3<f32>, dir: vec3<f32>, start: f32) -> vec4<f32> {
    var t = start;
    var last = 0.0;
    for (var i = 0; i < 28; i++) {
        let s = shown(start_at + dir * t);
        if s.z < film.part.z || any(s.xy < vec2<f32>(0.0)) || any(s.xy > vec2<f32>(1.0)) {
            break;
        }
        let there = film.part.z / far_near(s.xy);
        let behind = s.z - there;
        // ближе — руки и ствол перед глазами: в луже им делать нечего
        if there > 13.0 && behind > 0.0 && behind < (t - last) * 1.6 + 1.5 {
            var lo = last;
            var hi = t;
            var at = s.xy;
            for (var k = 0; k < 5; k++) {
                let mid = (lo + hi) * 0.5;
                let m = shown(start_at + dir * mid);
                if m.z > film.part.z / far_near(m.xy) {
                    hi = mid;
                    at = m.xy;
                } else {
                    lo = mid;
                }
            }
            let edge = min(min(at.x, 1.0 - at.x), min(at.y, 1.0 - at.y));
            return vec4<f32>(textureSampleLevel(scene, smooth_sampler, at, 0.0).rgb, smoothstep(0.0, 0.08, edge));
        }
        last = t;
        t *= 1.27;
    }
    return vec4<f32>(0.0);
}

@fragment
fn far_small(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    return vec4<f32>(far_at(in.uv), 0.0, 0.0, 1.0);
}

@fragment
fn yard(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let px = 1.0 / (vec2<f32>(textureDimensions(depth)) * film.part.xy);
    // ровно в середину точки глубины: на границе двух соседняя строка округлялась в ту же, и по полу шли тёмные полосы
    let uv = (floor(in.uv / px) + 0.5) * px;
    let z = far_at(uv);
    let away = film.part.z / z;
    if away > 2000.0 {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let c = textureSampleLevel(scene, smooth_sampler, uv, 0.0).rgb;
    let p = place(uv, z);
    // нормаль — по тому соседу, что на той же поверхности
    let zl = far_at(uv - vec2<f32>(px.x, 0.0));
    let zr = far_at(uv + vec2<f32>(px.x, 0.0));
    let zu = far_at(uv - vec2<f32>(0.0, px.y));
    let zd = far_at(uv + vec2<f32>(0.0, px.y));
    // В мир переводим только двух выбранных соседей.
    let right = abs(zr - z) < abs(zl - z);
    let down = abs(zd - z) < abs(zu - z);
    let x = (place(uv + vec2<f32>(select(-px.x, px.x, right), 0.0), select(zl, zr, right)) - p) * select(-1.0, 1.0, right);
    let y = (place(uv + vec2<f32>(0.0, select(-px.y, px.y, down)), select(zu, zd, down)) - p) * select(-1.0, 1.0, down);
    let look = normalize(p - film.eye.xyz);
    var n = normalize(cross(x, y));
    n *= -sign(dot(n, look));
    let dot_noise = speck(in.position.xy);

    // углы и щели: сколько вокруг точки занято
    let wide = clamp(away * 0.07, 0.7, 11.0);
    let side = normalize(cross(n, select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.z) > 0.8)));
    let up = cross(n, side);
    var shut = 0.0;
    for (var i = 0; i < 10; i++) {
        let k = (f32(i) + dot_noise) / 10.0;
        let a = f32(i) * 2.399963 + dot_noise * 6.2831853;
        let h = sqrt(1.0 - k * 0.92);
        let r = sqrt(max(1.0 - h * h, 0.0));
        let s = shown(p + n * (away * 0.002 + 0.02) + (side * cos(a) * r + up * sin(a) * r + n * h) * wide * (0.15 + 0.85 * fract(k * 7.0 + dot_noise)));
        let over = s.z - film.part.z / far_near(s.xy);
        shut += step(away * 0.0015, over) * smoothstep(wide * 2.2, wide * 0.6, over);
    }
    let open = pow(clamp(1.0 - shut / 10.0 * 1.15, 0.0, 1.0), 1.4);
    // само светящееся не темнеет
    let clear = exp(-max(length(p - film.eye.xyz) - film.murk.y, 0.0) * film.murk.x);
    let dim = mix(1.0, open, 0.9 * smoothstep(1.6, 0.5, bright(c)) * clear);

    // мокрый асфальт: в лужах — зеркало, вокруг — размытый отсвет
    let hull = p - film.road.xyz;
    let low = select(p.z > -0.5 && p.z < 0.7, hull.z < 4.0 || dot(hull.xy, hull.xy) > 2300.0, film.road.w > 0.5);
    if low && n.z > mix(0.93, 0.82, film.road.w) && away > 4.0 {
        // в степи трава и в тени остаётся травой, а не мокрым асфальтом
        let grass = smoothstep(0.0, mix(0.25, 0.04, film.road.w), (c.g - max(c.r, c.b)) / max(bright(c), 0.001));
        if grass == 1.0 {
            return vec4<f32>(0.0, 0.0, 0.0, dim);
        }
        let q = p.xy * 0.022;
        let wet = smoothstep(0.50, 0.60, grain(q) * 0.6 + grain(q * 2.3 + 17.0) * 0.28 + grain(q * 5.7 + 5.0) * 0.12);
        let shake = mix(0.085, 0.006, wet);
        let bump = vec2<f32>(grain(p.xy * 1.7) - 0.5, grain(p.xy * 1.7 + 40.0) - 0.5) * shake + (vec2<f32>(dot_noise, speck(in.position.yx + 7.0)) - 0.5) * shake * 1.5;
        let m = normalize(vec3<f32>(bump, 1.0));
        var dir = reflect(look, m);
        dir.z = abs(dir.z) + 0.002;
        let seen = mirror(p + vec3<f32>(0.0, 0.0, 0.05), dir, 0.4 + away * 0.01 * (0.6 + 0.8 * dot_noise));
        let slant = 0.03 + 0.97 * pow(1.0 - max(dot(-look, m), 0.0), 5.0);
        let k = clamp(slant * mix(0.45, 1.0, wet), 0.0, 0.95) * seen.a * (1.0 - grass) * clear * mix(1.0, smoothstep(0.82, 0.92, n.z), film.road.w);
        return vec4<f32>(min(seen.rgb, vec3<f32>(3.0)) * k, dim * (1.0 - k));
    }
    return vec4<f32>(0.0, 0.0, 0.0, dim);
}

// ---------------------------------------------------------------- маленькая копия

@fragment
fn glow(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let px = 2.0 / vec2<f32>(textureDimensions(scene));
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < 16; i++) {
        let at = vec2<f32>(f32(i % 4), f32(i / 4)) - 1.5;
        // без обрезки до 0..1 полупрозрачное может увести цвет и ниже нуля
        sum += clamp(textureSampleLevel(scene, smooth_sampler, in.uv + at * px, 0.0).rgb, vec3<f32>(0.0), vec3<f32>(12.0));
    }
    return vec4<f32>(sum / 16.0, 1.0);
}

// Засветка: свет расползается по грязному стеклу. Пятно широкое, мелочей в нём нет, поэтому считаем его здесь,
// а не на каждой точке кадра: там это были 24 чтения. Точек много, чтобы яркий фонарь не рассыпался на крапинки.
@fragment
fn spread(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(small));
    let reach = vec2<f32>(size.y / size.x, 1.0) * 0.17;
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < 256; i++) {
        let tap = spiral[i];
        sum += textureSampleLevel(small, smooth_sampler, in.uv + tap.xy * reach * tap.z * tap.z, 0.0).rgb * tap.w;
    }
    return vec4<f32>(sum / 192.0, 1.0);
}

// ---------------------------------------------------------------- камера

struct Shot {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) light: f32,
}

// Экспозиция — одна на кадр: замер по сетке, середина важнее.
@vertex
fn film_vertex(@builtin(vertex_index) i: u32) -> Shot {
    var out: Shot;
    out.uv = vec2<f32>(f32(i >> 1u), f32(i & 1u)) * 2.0;
    out.position = vec4<f32>(out.uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    var sum = 0.0;
    var all = 0.0;
    for (var k = 0; k < 96; k++) {
        let at = (vec2<f32>(f32(k % 12), f32(k / 12)) + 0.5) / vec2<f32>(12.0, 8.0);
        let w = 1.3 - length(at - 0.5);
        sum += log2(max(bright(textureSampleLevel(small, smooth_sampler, at, 0.0).rgb), 0.004)) * w;
        all += w;
    }
    // подстраивается не до конца: ночь остаётся ночью
    out.light = 0.165 / pow(clamp(exp2(sum / all), 0.02, 1.2), 0.8) * exp2(film.knob.y);
    return out;
}

fn develop(x: vec3<f32>) -> vec3<f32> {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn exposed(at: vec2<f32>) -> vec3<f32> {
    let more = textureSampleLevel(extra, smooth_sampler, at, 0.0);
    return textureSampleLevel(scene, smooth_sampler, at, 0.0).rgb * more.a + more.rgb;
}

@fragment
fn film_fragment(in: Shot) -> @location(0) vec4<f32> {
    let cam = film.part.w;
    let size = vec2<f32>(textureDimensions(scene));
    let wide = vec2<f32>(size.x / size.y, 1.0);
    // линза: в середине всё на своих местах (сцена и так снята шире — `look.rs`), к краям сжато
    let d = (in.uv * 2.0 - 1.0) * wide;
    let r2 = dot(d, d) / dot(wide, wide);
    let uv = d * (1.0 + film.knob.x * r2) / (1.0 + film.knob.x) / wide * 0.5 + 0.5;

    // смаз от поворота головы; руки со стволом едут вместе с камерой
    let z = far_at(uv);
    let was = film.was * vec4<f32>(place(uv, z), 1.0);
    var go = (uv - (vec2<f32>(was.x, -was.y) / was.w * 0.5 + 0.5)) * 0.35 * smoothstep(film.murk.z, film.murk.z * 1.7, film.part.z / z);
    go *= min(1.0, 0.03 / max(length(go), 1e-5));
    // цвета расходятся к краю
    let split = (uv - 0.5) * r2 * 0.011 * cam;
    let jump = speck(in.position.xy) - 0.5;
    // Одну выборку оставляем ровно на месте первой. При движении длина цикла
    // известна заранее, и видеокарта может начать несколько чтений параллельно.
    var c = vec3<f32>(0.0);
    if cam == 0.0 && dot(go * size, go * size) < 0.25 {
        c = exposed(uv + go * (fract(jump) - 0.5));
    } else {
        var all = vec3<f32>(0.0);
        for (var i = 0; i < 7; i++) {
            let t = (f32(i) + jump * 0.8) / 6.0;
            let w = vec3<f32>(smoothstep(0.35, 0.9, t), 1.0 - abs(t * 2.0 - 1.0) * 0.9, 1.0 - smoothstep(0.1, 0.65, t)) + 0.02 + (1.0 - cam);
            let at = uv + go * (fract(f32(i) * 0.618 + jump) - 0.5) + split * (t * 2.0 - 1.0);
            c += exposed(at) * w;
            all += w;
        }
        c /= all;
    }
    // в глазах двоится: второе изображение плавает рядом
    if film.knob.w > 0.0 {
        let off = uv + vec2<f32>(0.021 * sin(film.eye.w * 1.7 + 1.0), 0.013) * film.knob.w;
        c = mix(c, exposed(off), 0.42 * min(film.knob.w * 3.0, 1.0));
    }
    // Только бодикам перерезчивает картинку. В обычном виде все пять чтений умножались на ноль.
    if cam != 0.0 {
        let px = 1.3 / size;
        let around = (textureSampleLevel(scene, smooth_sampler, uv + vec2<f32>(px.x, 0.0), 0.0).rgb + textureSampleLevel(scene, smooth_sampler, uv - vec2<f32>(px.x, 0.0), 0.0).rgb
            + textureSampleLevel(scene, smooth_sampler, uv + vec2<f32>(0.0, px.y), 0.0).rgb + textureSampleLevel(scene, smooth_sampler, uv - vec2<f32>(0.0, px.y), 0.0).rgb) * 0.25;
        let raw = textureSampleLevel(scene, smooth_sampler, uv, 0.0).rgb;
        c += clamp(raw - around, vec3<f32>(-0.25), vec3<f32>(0.25)) * 0.55 * cam;
    }
    c = max(c, vec3<f32>(0.0));

    c = mix(c, textureSampleLevel(halo, smooth_sampler, uv, 0.0).rgb, mix(0.10, 0.17, cam));

    c *= in.light;
    c *= mix(vec3<f32>(1.0), vec3<f32>(0.95, 1.02, 1.0), cam);
    c = mix(vec3<f32>(bright(c)), c, mix(0.95, 0.80, cam));
    c *= 1.0 - r2 * mix(0.25, 0.55, cam);
    c = develop(c);
    // чёрное у такой камеры серое
    c = mix(c, c * 0.965 + 0.006, cam);

    // зерно: крупнее точки экрана, в темноте гуще, цветное
    var grain_rgb = vec3<f32>(0.0);
    if film.knob.z != 0.0 {
        let cell = floor(in.position.xy / max(size.y / 900.0, 1.0));
        let beat = fract(film.eye.w * 7.13) * 91.7;
        let g = vec3<f32>(hash(cell + beat), hash(cell + beat + 19.1), hash(cell + beat + 47.7)) - 0.5;
        let level = sqrt(bright(c));
        grain_rgb = mix(vec3<f32>(g.x), g, 0.45) * film.knob.z * mix(0.17, 0.035, level);
    }
    c = pow(max(pow(c, vec3<f32>(0.4545)) + grain_rgb, vec3<f32>(0.0)), vec3<f32>(2.2));
    // край стекла
    c *= mix(1.0, smoothstep(1.03, 0.80, sqrt(r2)), cam * clamp(film.knob.x * 4.0, 0.0, 1.0));
    return vec4<f32>(c, 1.0);
}
