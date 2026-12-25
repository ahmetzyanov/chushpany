// Предметы двора в объёме: рисунок с листа, дырки вырезаны, даль тает в цвет неба за ней.
// Что за поверхность, говорит прозрачность вершины (`space::mark`): 0 — небо, 0.7 — контур тушью (видна только
// изнанка оболочки), 0.92 — крона, 0.935 — краска без рисунка, 0.95 — дом, 0.965 — машина (0.9675 — её стёкла), 0.98 — вещь в руках,
// от 0.992 до 0.998 — лепное без рисунка, 1 — вещь во дворе.
// Чушпан (`clay.rs`) и вода «Лужи» (`minigames::luzha`) — в конце, под `@if(CLAY)` и `@if(WATER)`.
import bevy_sprite_render::mesh2d::{functions::get_world_from_local, vertex_output::VertexOutput, view_bindings::view};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var sheet: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var sheet_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> tint: vec4<f32>;

struct Light {
    // фонари пачками по четыре: где стоят и единица, делённая на радиус
    x: array<vec4<f32>, 6>,
    y: array<vec4<f32>, 6>,
    r: array<vec4<f32>, 6>,
    beam: array<vec4<f32>, 3>,
    fog: vec4<f32>,
    veil: vec4<f32>,
    reach: array<vec4<f32>, 64>,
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

// Свет фар одной машины: два клина на асфальте и на всём, что впереди; тоже ступенями.
fn cone(p: vec3<f32>, beam: vec4<f32>) -> f32 {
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
    let w = reach + n - max(p.z - 14.0, 0.0) * 0.02;
    return smoothstep(0.04, 0.09, w) * 0.4 + smoothstep(0.4, 0.45, w) * 0.35 + smoothstep(0.72, 0.77, w) * 0.25;
}

fn beams(p: vec3<f32>) -> f32 {
    return max(cone(p, light.beam[0]), max(cone(p, light.beam[1]), cone(p, light.beam[2])));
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
    let lacquer = step(0.12, dot(t.rgb, vec3<f32>(0.33)) + painted);
    c += sheen * mix(vec3<f32>(0.05, 0.08, 0.09), vec3<f32>(0.16, 0.11, 0.05), pool) * lacquer;
    // над полосой — горящие окна домов: ползут по капоту и бортам, пока машина едет; вдали не рябят
    let cell = vec2<f32>(atan2(r.y, r.x) * 24.0, r.z * 26.0);
    let q = abs(fract(cell) - 0.5);
    let panes = step(0.66, hash(floor(cell))) * (1.0 - smoothstep(0.26, 0.32, q.x)) * (1.0 - smoothstep(0.3, 0.36, q.y));
    c += panes * smoothstep(0.05, 0.1, r.z) * smoothstep(0.62, 0.5, r.z) * smoothstep(190.0, 70.0, length(p - view.world_position)) * vec3<f32>(0.13, 0.075, 0.02) * lacquer;
    // по краю — холодный кант неба
    c += smoothstep(0.62, 0.8, 1.0 - abs(dot(n, look))) * vec3<f32>(0.02, 0.05, 0.07) * lacquer;
    return c;
}

// «Зелёнка»: светло только там, куда достаёт взгляд из `veil`, — тремя ступенями, как под фонарём; за стеной тень,
// дальше синяя темень. Соседние дома чуть светлее: по ним видно, где забор.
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
    let d = dot(n, sun) + jag * 0.16;
    let lit = smoothstep(-0.03, 0.05, d - 0.06);
    let warm = pools(vec3<f32>(p.xy, 0.0));
    let dark = mix(vec3<f32>(0.36, 0.32, 0.42), vec3<f32>(0.36, 0.45, 0.62), smoothstep(-0.7, 0.7, n.z));
    let day = mix(vec3<f32>(0.92, 0.88, 0.84), vec3<f32>(1.16, 1.02, 0.84), warm) * mix(0.9, 1.04, smoothstep(-0.1, 0.9, d));
    var c = base * mix(dark, day, lit) * (1.0 + 0.16 * smoothstep(0.72, 0.8, d) * lit);
    let side = 1.0 - max(dot(n, v), 0.0);
    let rim = smoothstep(0.5, 0.62, side * side * (0.72 + 0.4 * n.z)) * smoothstep(-0.35, 0.15, n.z);
    c += rim * mix(vec3<f32>(0.10, 0.16, 0.19), vec3<f32>(0.6, 0.3, 0.08), warm) * (0.25 + 0.9 * dot(c, vec3<f32>(0.4)));
    c += base * vec3<f32>(0.95, 0.86, 0.6) * beams(p) * 0.7;
    let shine = max(dot(n, normalize(sun + v)), 0.0);
    return c + gloss * smoothstep(0.955, 0.97, shine) * vec3<f32>(0.95, 0.9, 0.8);
}

@if(!CLAY && !WATER)
@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    var p = in.world_position.xyz;
    let away = p - view.world_position;
    let mark = in.color.a;
    let flood = light.fog.w > 0.0;
    if mark < 0.5 {
        var v = normalize(away);
        if flood {
            v.z = abs(v.z);
        }
        return vec4<f32>(linear(sky(v) * 0.72), 1.0);
    }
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
    // контур одного цвета, и видна только изнанка: рисунок с листа ему не нужен
    if mark < 0.9 {
        if front {
            discard;
        }
        return vec4<f32>(misty(in.color.rgb, away), tint.a);
    }
    var t = paint(uv);
    let edge = fwidth(t.a);
    let car = mark > 0.96 && mark < 0.97;
    let clay = mark > 0.99 && mark < 0.9995;
    if clay || (mark > 0.93 && mark < 0.94) {
        t = vec4<f32>(1.0);
    }
    // край вырезки режем в пределах одной точки экрана: сколько закрыто, столько точек сглаживания и займёт
    let cover = clamp((t.a - select(0.5, 0.12, car)) / max(edge, 0.002) + 0.5, 0.0, 1.0);
    if cover < 0.1 {
        discard;
    }
    var c = in.color.rgb;
    // стекло закрывает одну точку сглаживания из четырёх, блик на нём — две; ровно четвертями, иначе рябит
    if car && mark > 0.966 {
        return vec4<f32>(misty(coat(t, c, in.world_normal, p, normalize(away)), away), floor(select(0.25, 0.5, t.g > 0.1) * tint.a * 4.0 + 0.5) * 0.25);
    }
    if car {
        c = coat(t, c, in.world_normal, p, normalize(away));
    } else if clay {
        c = solid(c, normal, in.uv, p, away, (mark - 0.992) / 0.006);
    } else if mark < 0.93 {
        // крона: три тона пятнами
        let sun = dot(normalize(normal), vec3<f32>(-0.4, -0.25, 0.86)) + (t.r - 0.35) * 1.1;
        let k = 1.0 + 1.3 * smoothstep(0.08, 0.12, sun) + 2.0 * smoothstep(0.62, 0.66, sun);
        c *= k * mix(vec3<f32>(0.31, 0.43, 0.48), vec3<f32>(0.95, 0.68, 0.4), pools(vec3<f32>(p.xy, 0.0)));
    } else if mark > 0.97 && mark < 0.99 {
        // в руках: лист рисован для ночи — света ярче и сочнее, тушь остаётся чёрной
        let lit = t.rgb * 1.55;
        c *= max(mix(vec3<f32>(dot(lit, vec3<f32>(0.3, 0.59, 0.11))), lit, 1.12), vec3<f32>(0.0));
    } else {
        c = night(t, c, p, mark);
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
    // левая лапа отпустила ствол: пальцы больше не огибают цевьё
    free: f32,
    // магазин: сдвиг и наклон
    mag: vec4<f32>,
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
    @location(1) normal: vec3<f32>,
    // цвет и прядь шерсти; открытость, блеск, без света, шерсть
    @location(2) color: vec4<f32>,
    @location(3) extra: vec4<f32>,
}

@if(CLAY)
fn turned(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}

@if(CLAY)
@vertex
fn vertex(in: Skin) -> Shown {
    // без цикла: см. `pools`
    let b = in.bone * 2u;
    let q0 = pose.bones[b.x];
    let w1 = in.weight.y * select(1.0, -1.0, dot(pose.bones[b.y], q0) < 0.0);
    let w2 = in.weight.z * select(1.0, -1.0, dot(pose.bones[b.z], q0) < 0.0);
    let w3 = in.weight.w * select(1.0, -1.0, dot(pose.bones[b.w], q0) < 0.0);
    var q = q0 * in.weight.x + pose.bones[b.y] * w1 + pose.bones[b.z] * w2 + pose.bones[b.w] * w3;
    var u = pose.bones[b.x + 1u] * in.weight.x + pose.bones[b.y + 1u] * w1 + pose.bones[b.z + 1u] * w2 + pose.bones[b.w + 1u] * w3;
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
        if motion == 1 {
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
            hand.x = mix(min(hand.x, -0.74), hand.x, around);
            hand.z = min(hand.z, 0.1 + 1.02 * smoothstep(0.51, 0.84, abs(hand.x)));
        } else if right || (abs(hand.x) < 2.5 && abs(hand.y) < 2.8) {
            hand.z = min(hand.z, -0.07 + 0.39 * smoothstep(0.6, 0.91, abs(hand.x)));
            let fore = hand.y - 0.25 * hand.z;
            let side = 0.55 * (1.0 - smoothstep(0.4, 0.74, fore));
            hand.x = select(min(hand.x, -side), max(hand.x, side), right);
            if pose.gun > 0 {
                hand.y = min(hand.y, 2.24);
            }
        }
        p = origin + turned(rot, mix(hand, loose, select(0.0, pose.free, left)));
    }
    let foot = vec3<f32>(0.0, 0.0, pose.squash.w);
    p = (p - foot) * pose.squash.xyz + foot;
    let model = get_world_from_local(in.instance);
    var out: Shown;
    out.normal = normalize((model * vec4<f32>(turned(q, facing) / pose.squash.xyz, 0.0)).xyz);
    out.world = (model * vec4<f32>(p, 1.0)).xyz;
    @if(INK) {
        // издали тушь толще, иначе пропадёт
        let away = view.world_position - out.world;
        let far = length(away);
        // лапы перед глазами мельче своего роста, и тушь на них тоже
        let w = (0.125 + 0.001 * far) * length(model[0].xyz);
        out.world += out.normal * w * in.extra.x * 2.0 * (1.0 - 0.28 * out.normal.z) - away / far * w * 0.75;
    }
    out.position = view.clip_from_world * vec4<f32>(out.world, 1.0);
    out.color = vec4<f32>(linear(mix(in.color.rgb, in.lid.rgb, pose.lid)), in.color.a);
    out.extra = vec4<f32>(in.place.w, in.extra.yzw);
    // У оружия вместо открытости и меха — поверхность с открытостью и место до отката; в пряди — блеск и кромка.
    if armed >= 0 {
        let surface = armed % 9;
        out.extra = vec4<f32>(-1.0 - f32(surface * 2) - clamp(in.place.w, 0.02, 1.0), in.place.xyz * 32.767);
        out.color = vec4<f32>(select(linear(in.color.rgb), in.color.rgb, surface > 5), in.extra.y + in.extra.z * 2.0);
    }
    return out;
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

@if(CLAY)
@fragment
fn fragment(in: Shown) -> @location(0) vec4<f32> {
    let ink = vec3<f32>(0.011, 0.0075, 0.0065);
    let away = in.world - view.world_position;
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
            if c.a < 0.5 {
                discard;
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
        var c = in.color.rgb;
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
        c += in.color.rgb * vec3<f32>(0.95, 0.86, 0.6) * beams(in.world) * 0.7 * smoothstep(0.05, 0.5, ao);
        let shine = max(dot(n, normalize(vec3<f32>(-0.5, 0.05, 0.865) + v)), 0.0);
        c += in.extra.y * smoothstep(0.3, 0.6, ao) * smoothstep(0.965, 0.975, shine) * vec3<f32>(0.95, 0.9, 0.8);
        c = mix(c, in.color.rgb, in.extra.z);
        // краска ярче единицы (зелёнка) ложится ровно на любую шерсть, хоть на рыжую
        c = mix(c, vec3<f32>(dot(c, vec3<f32>(0.4, 0.5, 0.1))), clamp((tint.g - 1.0) * 1.6, 0.0, 0.8)) * tint.rgb;
        return vec4<f32>(misty(c, away), tint.a);
    }
}
