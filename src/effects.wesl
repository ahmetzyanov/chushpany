// Эффекты своими глазами — по краям экрана — и их значки на полке (`effects_view.rs`). Экран меряем в единицах, которых
// в высоту 540: одинаково на любом окне.
import bevy_ui_render::ui_vertex_output::UiVertexOutput;

// время; −1 — край экрана, иначе номер эффекта на полке; у экрана — веко и удар по домику, у значка — погас ли и что с кольцом
@group(1) @binding(0) var<uniform> now: vec4<f32>;
// у каждого эффекта: сила, возраст, какая доля прошла, сколько всего секунд
@group(1) @binding(1) var<uniform> fx: array<vec4<f32>, 8>;

const PI = 3.14159265;
const TAU = 6.2831853;
const STUN = 0;
const SLOW = 1;
const FLIP = 2;
const SWAP = 3;
const MARKED = 4;
const FAST = 5;
const SAFE = 6;
const DIZZY = 7;

const INK = vec3<f32>(0.0055, 0.0045, 0.0052);
const CHALK = vec3<f32>(0.922, 0.888, 0.807);
const GOLD = vec3<f32>(1.0, 0.521, 0.054);
const ORANGE = vec3<f32>(1.0, 0.15, 0.027);
const MINT = vec3<f32>(0.397, 0.730, 0.473);
const RED = vec3<f32>(1.0, 0.220, 0.147);
const VIOLET = vec3<f32>(0.584, 0.392, 1.0);
const SWEAT = vec3<f32>(0.521, 0.815, 1.0);
const ROPE = vec3<f32>(0.694, 0.479, 0.198);

fn rand(i: f32) -> f32 {
    return fract(sin(i * 12.98) * 43758.5);
}
fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(12.98, 78.23))) * 43758.5);
}
fn pop(t: f32) -> f32 {
    let x = clamp(t, 0.0, 1.0) - 1.0;
    return 1.0 + 2.7 * x * x * x + 1.7 * x * x;
}

// Краска ложится поверх: `d` — сколько до края фигуры (внутри меньше нуля), `soft` — ширина кромки.
fn lay(under: vec4<f32>, d: f32, color: vec3<f32>, a: f32, soft: f32) -> vec4<f32> {
    let k = a * (1.0 - smoothstep(-soft, soft, d));
    return vec4<f32>(under.rgb * (1.0 - k) + color * k, under.a * (1.0 - k) + k);
}
fn rod(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    return length(p - a - ab * clamp(dot(p - a, ab) / dot(ab, ab), 0.0, 1.0));
}
// Звезда остриём вверх.
fn star(at: vec2<f32>, r: f32) -> f32 {
    let k1 = vec2<f32>(0.809017, -0.587785);
    let k2 = vec2<f32>(-k1.x, k1.y);
    var p = vec2<f32>(abs(at.x), -at.y);
    p -= 2.0 * max(dot(k1, p), 0.0) * k1;
    p -= 2.0 * max(dot(k2, p), 0.0) * k2;
    p = vec2<f32>(abs(p.x), p.y - r);
    let ba = 0.48 * vec2<f32>(-k1.y, k1.x) - vec2<f32>(0.0, 1.0);
    let h = clamp(dot(p, ba) / dot(ba, ba), 0.0, r);
    return length(p - ba * h) * sign(p.y * ba.x - p.x * ba.y);
}
fn drop(p: vec2<f32>, r: f32) -> f32 {
    let t = clamp(-p.y / (2.0 * r), 0.0, 1.0);
    return length(p + vec2<f32>(0.0, 2.0 * r * t)) - r * (1.0 - t);
}
// До ближайшего витка спирали, которая каждый радиан отходит на `step`, а всего — на `far` радиан.
fn spiral(p: vec2<f32>, turn: f32, step: f32, far: f32) -> f32 {
    let r = length(p);
    let a = (atan2(p.y, p.x) - turn) / TAU;
    let n = round(r / step / TAU - fract(a)) + fract(a);
    let near = clamp(n, 0.0, floor(far / TAU) + fract(a));
    return abs(r - near * TAU * step);
}
fn poly(p: vec2<f32>, corners: array<vec2<f32>, 6>, n: i32) -> f32 {
    var v = corners;
    var d = dot(p - v[0], p - v[0]);
    var s = 1.0;
    var j = n - 1;
    for (var i = 0; i < n; i++) {
        let e = v[j] - v[i];
        let w = p - v[i];
        let b = w - e * clamp(dot(w, e) / dot(e, e), 0.0, 1.0);
        d = min(d, dot(b, b));
        let c = vec3<bool>((p.y >= v[i].y), (v[j].y > p.y), (e.x * w.y > e.y * w.x));
        if all(c) || !any(c) {
            s = -s;
        }
        j = i;
    }
    return s * sqrt(d);
}
fn bang(p: vec2<f32>, h: f32) -> f32 {
    let bar = poly(p / h, array<vec2<f32>, 6>(vec2<f32>(-0.17, -0.5), vec2<f32>(0.17, -0.5), vec2<f32>(0.09, 0.16), vec2<f32>(-0.09, 0.16), vec2<f32>(0.0), vec2<f32>(0.0)), 4) * h;
    return min(bar, length(p - vec2<f32>(0.0, h * 0.4)) - h * 0.13);
}

// ---------------------------------------------------------------- край экрана

// Черта мелом: зерно, рваный край и дрожь семь раз в секунду. `d` — до середины черты.
fn chalk(under: vec4<f32>, p: vec2<f32>, d: f32, a: f32) -> vec4<f32> {
    let beat = floor(now.x * 7.0);
    let grain = hash(floor(p * 1.1) + beat);
    let edge = d + (grain - 0.5) * 2.6;
    let dust = lay(under, d - 7.0, CHALK, a * 0.28, 5.0);
    return lay(dust, edge - 2.7, CHALK, a * (0.62 + 0.38 * step(0.22, grain)), 1.0);
}

fn eyes(at: vec2<f32>, wide: f32) -> vec4<f32> {
    let t = now.x;
    // от ближнего бокового края
    let side = min(at.x, wide - at.x);
    let sign = select(1.0, -1.0, at.x > wide * 0.5);
    var c = vec4<f32>(0.0);

    let dizzy = fx[DIZZY];
    if dizzy.x > 0.0 && side < 100.0 {
        let wave = 22.0 + 16.0 * sin(at.y*0.021 + 2.5*t*sign);
        c = lay(c, side-wave, GOLD, 0.15*dizzy.x, 36.0);
    }
    // полосы ветра по бокам; на весь раунд они приглушены
    let fast = fx[FAST];
    if fast.x > 0.0 && side < 220.0 {
        let calm = select(mix(1.0, 0.3, smoothstep(1.5, 3.0, fast.y)), 1.0, fast.w < 100.0);
        for (var i = 0; i < 8; i++) {
            let n = f32(i) + select(0.0, 8.0, sign < 0.0);
            let h = fract(t * 2.2 + rand(n));
            let y = 540.0 * (0.12 + 0.76 * rand(n + 9.0));
            let slope = (y / 540.0 - 0.45) * 90.0;
            let x = mix(150.0, -40.0, h);
            let d = rod(vec2<f32>(side, at.y), vec2<f32>(x, y + slope * h * 0.5), vec2<f32>(x - 60.0 - 60.0 * h, y + slope * (h + 0.35) * 0.7));
            c = lay(c, d - 2.0 - 2.0 * h, MINT, fast.x * calm * (1.0 - h * h), 0.8);
        }
    }
    // гипноз: по спирали с боков
    let swap = fx[SWAP];
    if swap.x > 0.0 && side < 116.0 {
        let p = vec2<f32>(side + 8.0, at.y - 540.0 * 0.42);
        let d = spiral(p, -t * 1.6, 5.1, 19.0) + max(length(p) - 100.0, 0.0);
        c = lay(c, d - 8.5, INK, swap.x * 0.92, 0.8);
        c = lay(c, d - 4.5, VIOLET, swap.x * 0.92, 0.8);
    }
    // тяжело: пот катится по краям
    let slow = fx[SLOW];
    if slow.x > 0.0 && side < 110.0 {
        for (var i = 0; i < 6; i++) {
            let n = f32(i);
            let h = fract(t * 0.32 + rand(n + 3.0));
            let x = 16.0 + rand(n) * 66.0;
            let r = 11.0 + 5.0 * rand(n + 5.0);
            let p = vec2<f32>(select(at.x, wide - at.x, i % 2 == 1) - x, at.y - 540.0 * (0.1 + h * 0.72));
            let d = drop(p, r);
            let a = slow.x * (1.0 - smoothstep(0.8, 1.0, h));
            c = lay(c, d - r * 0.22, INK, a, 0.8);
            c = lay(c, d, SWEAT, a, 0.8);
            c = lay(c, length(p - vec2<f32>(-r * 0.3, r * 0.15)) - r * 0.2, vec3<f32>(1.0), a * 0.8, 0.8);
        }
    }
    // ведро съехало на глаза: сверху его край с красной полосой
    let flip = fx[FLIP];
    if flip.x > 0.0 && at.y < 130.0 {
        let u = (at.x + 20.0) / (wide + 40.0);
        let y = at.y + 120.0 * (1.0 - smoothstep(0.0, 0.2, flip.y) * flip.x) - 34.0 * (1.0 - 4.0 * u * (1.0 - u));
        c = lay(c, y - 86.0, INK, 1.0, 0.8);
        c = lay(c, y - 78.0, vec3<f32>(0.112, 0.156, 0.147), 1.0, 0.8);
        c = lay(c, y - 66.0, vec3<f32>(0.402, 0.451, 0.456), 1.0, 0.8);
        c = lay(c, y - 58.0, vec3<f32>(0.205, 0.242, 0.250), 1.0, 0.8);
        c = lay(c, y - 36.0, INK, 1.0, 0.8);
        c = lay(c, y - 31.0, ORANGE, 1.0, 0.8);
        c = lay(c, y - 3.0, INK, 1.0, 0.8);
        c = lay(c, y + 2.0, vec3<f32>(0.153, 0.184, 0.191), 1.0, 0.8);
    }
    // засекли: красные углы, как у видоискателя
    let mark = fx[MARKED];
    if mark.x > 0.0 {
        let q = vec2<f32>(side, min(at.y, 540.0 - at.y)) - 12.0 - 7.0 * fract(mark.y * 1.6);
        let d = min(rod(q, vec2<f32>(0.0), vec2<f32>(64.0, 0.0)), rod(q, vec2<f32>(0.0), vec2<f32>(0.0, 64.0)));
        c = lay(c, d - 7.0, INK, mark.x * 0.8, 0.8);
        c = lay(c, d - 4.5, ORANGE, mark.x, 0.8);
    }
    // в домике: меловые стены и скаты крыши, линию стирает время
    let safe = fx[SAFE];
    if safe.x > 0.0 {
        let hit = now.w;
        let mid = wide * 0.5;
        var v = array<vec2<f32>, 8>(
            vec2<f32>(26.0, 550.0), vec2<f32>(26.0, 178.0), vec2<f32>(4.0, 186.0), vec2<f32>(mid - 108.0, 16.0),
            vec2<f32>(mid + 108.0, 16.0), vec2<f32>(wide - 4.0, 186.0), vec2<f32>(wide - 26.0, 178.0), vec2<f32>(wide - 26.0, 550.0),
        );
        let p = at - vec2<f32>(7.0 * hit * sin(t * 60.0), 0.0);
        var all = 0.0;
        for (var i = 0; i < 7; i++) {
            all += distance(v[i], v[i + 1]);
        }
        var been = 0.0;
        var d = 1e3;
        for (var i = 0; i < 7; i++) {
            let e = v[i + 1] - v[i];
            let long = length(e);
            let h = clamp(dot(p - v[i], e) / dot(e, e), 0.0, 1.0);
            let share = (been + h * long) / all;
            // на середине верха — часы, там пусто
            if i != 3 && share > safe.z && share < safe.y / 0.25 {
                d = min(d, length(p - v[i] - e * h));
            }
            been += long;
        }
        c = chalk(c, at, d, safe.x);
        // удар сбивает мел
        for (var i = 0; i < 14 && hit > 0.05; i++) {
            let n = f32(i);
            let q = vec2<f32>(34.0 + rand(n) * 130.0 * (1.0 - hit), 240.0 + (rand(n + 30.0) - 0.5) * 260.0);
            c = lay(c, length(vec2<f32>(side, at.y) - q) - 2.0 - 5.0 * rand(n + 60.0), CHALK, hit * 0.8, 0.8);
        }
    }
    // стан: звёзды плывут по верху и уходят по одной; веки поверх всего
    let stun = fx[STUN];
    if stun.x > 0.0 {
        for (var i = 0; i < 3; i++) {
            let n = f32(i);
            let gone = max((stun.z - (n + 1.0) / 3.0) * stun.w, 0.0);
            let a = t * 2.6 + n * 2.094;
            let z = sin(a);
            let r = pop((stun.y - 0.14 - n * 0.06) / 0.22) * (1.0 - gone / 0.35) * (27.0 + 11.0 * z);
            if gone > 0.35 || stun.y < 0.14 + n * 0.06 || r <= 0.5 {
                continue;
            }
            let spin = sin(t * 4.0 + n) * 0.3;
            let q = at - vec2<f32>(wide * 0.5 + cos(a) * min(300.0, wide * 0.32), 116.0 + z * 30.0 - gone * 260.0);
            let p = vec2<f32>(q.x * cos(spin) + q.y * sin(spin), q.y * cos(spin) - q.x * sin(spin));
            let d = star(p, r);
            let k = stun.x * select(1.0, 0.62, z < -0.25);
            c = lay(c, d - r * 0.2, INK, k, 0.8);
            // грани: свет сверху слева
            let facet = 0.7 + 0.45 * step(0.0, sin(atan2(p.x, -p.y) * 5.0));
            c = lay(c, d, GOLD * facet, k, 0.8);
        }
        let k = pow(now.z, 2.2);
        if k > 0.01 {
            let u = (at.x + 90.0) / (wide + 180.0);
            let bow = 1.0 - 4.0 * u * (1.0 - u);
            let top = mix(-70.0, 324.0, k) + 4.0 + 70.0 * (1.0 - k) * bow;
            let low = mix(610.0, 324.0, k * k) - 4.0 - 46.0 * (1.0 - k) * bow;
            c = lay(c, max(at.y - top, -1e3) , INK * 1.6, 1.0, 26.0 * (1.0 - k * 0.6));
            c = lay(c, low - at.y, INK * 1.6, 1.0, 26.0 * (1.0 - k * 0.6));
        }
    }
    return c;
}

// ---------------------------------------------------------------- значок на полке

// Беда — восьмиугольник, как «стоп»; польза — круг; защита — домик: различается и без цвета.
fn frame(what: i32, p: vec2<f32>) -> f32 {
    let r = 22.0;
    if what == FAST {
        return length(p) - r;
    }
    if what == SAFE {
        return poly(p / r, array<vec2<f32>, 6>(vec2<f32>(-0.86, 0.86), vec2<f32>(-0.86, -0.18), vec2<f32>(0.0, -1.04), vec2<f32>(0.86, -0.18), vec2<f32>(0.86, 0.86), vec2<f32>(0.0)), 5) * r;
    }
    let q = abs(p);
    return max(max(q.x, q.y), (q.x + q.y) * 0.70711) - r * 0.96;
}

fn icon(under: vec4<f32>, what: i32, at: vec2<f32>) -> vec4<f32> {
    let p = at / 12.5;
    let e = 0.06;
    var c = under;
    if what == DIZZY {
        let a = now.x * 2.5;
        let ring = abs(length(p*vec2<f32>(1.0,1.8))-0.9)-0.072;
        let dot = length(p-vec2<f32>(0.9*cos(a),0.5*sin(a)))-0.23;
        return lay(c, min(dot,ring), GOLD, 1.0, e);
    }
    if what == STUN {
        let d = star(p, 1.08);
        c = lay(c, d - 0.2, INK, 1.0, e);
        return lay(c, d, GOLD * (0.7 + 0.45 * step(0.0, sin(atan2(p.x, -p.y) * 5.0))), 1.0, e);
    }
    if what == SLOW {
        let rope = min(min(rod(p, vec2<f32>(0.0, -0.3), vec2<f32>(-0.1, -0.85)), rod(p, vec2<f32>(-0.1, -0.85), vec2<f32>(0.45, -0.95))), rod(p, vec2<f32>(0.45, -0.95), vec2<f32>(0.4, -0.4)));
        c = lay(c, rope - 0.09, ROPE, 1.0, e);
        c = lay(c, poly(p, array<vec2<f32>, 6>(vec2<f32>(-1.0, 0.1), vec2<f32>(-0.5, -0.3), vec2<f32>(1.0, -0.3), vec2<f32>(1.0, 0.4), vec2<f32>(0.5, 0.8), vec2<f32>(-1.0, 0.8)), 6), ORANGE, 1.0, e);
        let line = min(min(rod(p, vec2<f32>(-0.95, 0.1), vec2<f32>(0.5, 0.1)), rod(p, vec2<f32>(0.5, 0.1), vec2<f32>(0.95, -0.27))), rod(p, vec2<f32>(0.5, 0.1), vec2<f32>(0.5, 0.75)));
        return lay(c, line - 0.07, INK, 1.0, e);
    }
    if what == FLIP {
        let half = 0.75 + 0.173 * p.y;
        c = lay(c, max(abs(p.x) - half, abs(p.y) - 0.8), vec3<f32>(0.402, 0.451, 0.456), 1.0, e);
        c = lay(c, max(abs(p.x) - half, abs(p.y - 0.02) - 0.36), ORANGE, 1.0, e);
        // правая стрелка — та же левая, вверх ногами
        let q = select(p, -p, p.x > 0.0);
        let line = min(rod(q, vec2<f32>(-0.36, 0.5), vec2<f32>(-0.36, -0.45)), rod(vec2<f32>(abs(q.x + 0.36), q.y), vec2<f32>(0.0, -0.5), vec2<f32>(0.26, -0.22)));
        return lay(c, line - 0.09, INK, 1.0, e);
    }
    if what == SWAP {
        return lay(c, spiral(p, -now.x * 2.0, 0.068, 14.5) + max(length(p) - 1.0, 0.0) - 0.1, VIOLET, 1.0, e);
    }
    if what == MARKED {
        let d = bang(p, 1.75);
        c = lay(c, d - 0.16, INK, 1.0, e);
        return lay(c, d, ORANGE, 1.0, e);
    }
    if what == FAST {
        return lay(c, poly(p, array<vec2<f32>, 6>(vec2<f32>(0.35, -1.05), vec2<f32>(-0.7, 0.2), vec2<f32>(-0.08, 0.2), vec2<f32>(-0.35, 1.05), vec2<f32>(0.7, -0.22), vec2<f32>(0.08, -0.22)), 6), MINT, 1.0, e);
    }
    let q = vec2<f32>(abs(p.x), p.y);
    let house = min(min(rod(q, vec2<f32>(0.5, -0.02), vec2<f32>(0.5, 0.72)), rod(q, vec2<f32>(0.5, 0.72), vec2<f32>(0.0, 0.72))), rod(q, vec2<f32>(0.78, 0.06), vec2<f32>(0.0, -0.66)));
    return lay(c, house - 0.1, CHALK, 1.0, e);
}

fn badge(what: i32, p: vec2<f32>) -> vec4<f32> {
    let d = frame(what, p);
    let waits = now.w > 1.5;
    var tone = RED;
    if what == FAST {
        tone = MINT;
    } else if what == SAFE {
        tone = CHALK;
    }
    var c = lay(vec4<f32>(0.0), d - 3.6, INK, 0.9, 0.7);
    c = lay(c, abs(d) - 2.3, vec3<f32>(0.7), 0.17, 0.7);
    // сколько ещё: рамка тает по часовой от верха
    let round = fract(atan2(p.x, -p.y) / TAU);
    if waits {
        // ещё не сработало: пунктир
        c = lay(c, abs(d) - 2.3, tone, step(0.45, fract(round * 12.0 + now.x * 0.25)), 0.7);
    } else if now.w < 0.5 {
        c = lay(c, abs(d) - 2.3, select(tone, CHALK, now.z > 0.5), step(fx[what].z, round), 0.7);
    }
    let on = icon(c, what, p * select(1.0, 1.12, waits));
    return select(on, mix(c, on, 0.55), waits);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    var c: vec4<f32>;
    if now.y < 0.0 {
        let wide = 540.0 * in.size.x / in.size.y;
        c = eyes(in.uv * vec2<f32>(wide, 540.0), wide);
    } else {
        c = badge(i32(now.y), (in.uv - 0.5) * 52.0);
    }
    // копили с уже умноженной прозрачностью, а интерфейс ждёт отдельно
    return vec4<f32>(c.rgb / max(c.a, 1e-4), c.a);
}
