import bevy_ui_render::ui_vertex_output::UiVertexOutput;
@group(1) @binding(0) var<uniform> cursor: vec4<f32>;
const INK = vec3<f32>(0.006, 0.012, 0.014);
const PAPER = vec3<f32>(1.0, 0.83, 0.53);
const GOLD = vec3<f32>(1.0, 0.52, 0.055);

fn stroke(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let v = b - a;
    return length(p - a - v * clamp(dot(p - a, v) / dot(v, v), 0.0, 1.0));
}
fn hand(p: vec2<f32>) -> f32 {
    var d = length(p - vec2<f32>(0.0, 5.0)) - 13.0;
    for (var i = 0; i < 4; i++) {
        let x = f32(i) - 1.5;
        d = min(d, stroke(p, vec2<f32>(x * 6.2, 1.0), vec2<f32>(x * 7.8, -19.0 + x*x*2.1)) - 2.9);
    }
    return min(d, stroke(p, vec2<f32>(-8.0, 9.0), vec2<f32>(-19.0, -3.0)) - 3.9);
}
fn picture(i: i32, p: vec2<f32>, fg: vec3<f32>, bg: vec3<f32>) -> vec3<f32> {
    var d = 99.0;
    var detail = 99.0;
    let x = p.x;
    let y = p.y;
    let q = vec2<f32>(0.88*x - 0.47*y, 0.47*x + 0.88*y);
    if i == 0 {
        d = min(hand(q), min(stroke(p, vec2<f32>(17.0, -17.0), vec2<f32>(22.0, -23.0)), stroke(p, vec2<f32>(20.0, -8.0), vec2<f32>(29.0, -10.0))) - 1.8);
    } else if i == 1 {
        d = max(abs(x)-11.0, abs(y)-20.0) - 2.0;
        detail = min(abs(abs(y)-16.5)-1.1, abs(y + 0.52*x)-4.0);
        d = min(d, length(p - vec2<f32>(18.0, -20.0)) - 2.6);
        d = min(d, length(p - vec2<f32>(21.0, -11.0)) - 1.6);
    } else if i == 2 {
        let front = hand((q - vec2<f32>(7.0, 3.0))*1.1);
        d = min(front, max(-front + 2.7, hand((p+vec2<f32>(5.0, 0.0))*1.1)));
        d = min(d, stroke(p, vec2<f32>(17.0, -14.0), vec2<f32>(24.0, -22.0))-1.7);
    } else if i == 3 {
        d = min(length(p - vec2<f32>(-9.0, 15.0)), length(p - vec2<f32>(15.0, 8.0))) - 7.2;
        d = min(d, max(abs(x - 9.0) - 14.6, abs(y + 15.0 + x*0.27) - 4.8));
        d = min(d, max(abs(abs(x-9.0)-12.0)-2.6, abs(y+3.0+x*0.27)-16.0));
    } else if i == 4 {
        let palm = hand((q-vec2<f32>(3.0, 6.0))*1.18);
        d = min(palm, max(2.5 - palm, abs(length(p)-21.0)-2.0));
        d = min(d, stroke(p, vec2<f32>(9.0, -10.0), vec2<f32>(15.0, -8.0))-1.7);
    } else if i == 5 {
        d = stroke(q, vec2<f32>(-19.0, 6.0), vec2<f32>(17.0, 6.0)) - 6.7;
        detail = min(abs(q.x+9.0)-2.4, abs(q.x-15.0)-1.5);
        d = min(d, max(abs(y+16.0)-10.0, abs(x-20.0-2.8*sin(y*0.36))-1.8));
    } else if i == 6 {
        // Крестики вместо глаз и высунутый язык.
        d = abs(length(p)-20.0)-2.0;
        let eye = abs(abs(x)-8.0);
        d = min(d, max(abs(eye-abs(y+5.0))-2.1, max(eye, abs(y+5.0))-4.6));
        d = min(d, stroke(p, vec2<f32>(-9.0,6.0),vec2<f32>(9.0,6.0))-1.7);
        d = min(d, stroke(p, vec2<f32>(4.0,7.0),vec2<f32>(4.0,13.0))-3.5);
    } else if i == 7 {
        // Морда в профиль, свист.
        let h = p + vec2<f32>(7.0,0.0);
        d = abs(length(h)-17.0)-2.0;
        d = min(d, stroke(h,vec2<f32>(2.0,-6.0),vec2<f32>(7.0,-8.0))-2.2);
        d = min(d, abs(length(h-vec2<f32>(11.0,5.0))-2.8)-1.5);
        d = min(d, length(p-vec2<f32>(20.0,-4.0))-4.0);
        d = min(d, stroke(p,vec2<f32>(23.0,-4.0),vec2<f32>(23.0,-20.0))-1.6);
        d = min(d, stroke(p,vec2<f32>(23.0,-20.0),vec2<f32>(28.0,-17.0))-2.0);
    } else {
        // Сидит на корточках, локти на коленях.
        d = length(p-vec2<f32>(-3.0,-15.0))-7.5;
        d = min(d,stroke(p,vec2<f32>(-6.0,-4.0),vec2<f32>(-13.0,11.0))-5.0);
        d = min(d,stroke(p,vec2<f32>(-6.0,-5.0),vec2<f32>(15.0,-1.0))-3.0);
        d = min(d,stroke(p,vec2<f32>(-12.0,12.0),vec2<f32>(8.0,6.0))-4.0);
        d = min(d,stroke(p,vec2<f32>(8.0,6.0),vec2<f32>(1.0,19.0))-3.6);
        d = min(d,stroke(p,vec2<f32>(1.0,19.0),vec2<f32>(12.0,19.0))-3.0);
    }
    return mix(bg, fg, 1.0-smoothstep(-0.8, 0.8, max(d, -detail)));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let p = (in.uv-0.5)*510.0;
    let r = length(p);
    let step = cursor.w;
    let count = i32(round(6.2831853/step));
    let i = round(atan2(p.x, -p.y)/step);
    let sector = (i32(i) + count) % count;
    let axis = vec2<f32>(sin(i*step), -cos(i*step));
    let selected = sector == i32(cursor.z);
    let edge = dot(p, axis)*sin(step*0.5) - abs(dot(p, vec2<f32>(axis.y,-axis.x)))*cos(step*0.5);
    let outer = select(233.0, 246.0, selected);
    var c = vec4<f32>(INK, 0.0);
    if r < 85.0 {
        c = vec4<f32>(select(INK, GOLD, r > 81.0), 0.96);
    } else if r < outer && r > 94.0 && edge > 2.0 {
        let fg = select(PAPER, INK, selected);
        let bg = select(vec3<f32>(0.036,0.042,0.040), GOLD, selected);
        let icon = p-axis*168.0+vec2<f32>(0.0, 14.0);
        let color = picture(sector, icon, fg, bg);
        c = vec4<f32>(select(color, INK, r > outer-4.0 || edge < 5.0 || r < 97.0), select(0.94,1.0,selected));
        if r > outer-9.0 && r < outer-5.0 && edge > 8.0 { c = vec4<f32>(select(PAPER*0.46, INK, selected), 1.0); }
    }
    if cursor.z >= 0.0 && length(p - normalize(cursor.xy)*69.0) < 6.0 {
        c = vec4<f32>(GOLD, 1.0);
    }
    return c;
}
