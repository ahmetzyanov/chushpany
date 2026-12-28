// Положение кончика пальца — в координатах экрана, сама кисть — объёмная.
// Глубина у ближней плоскости: пальцы закрывают друг друга, двор их не перекрывает.
import bevy_sprite_render::mesh2d::{functions::get_world_from_local, view_bindings::view, vertex_input::{Vertex, decompress_vertex}};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> rim: vec4<f32>;

struct Hand {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec4<f32>,
}

@vertex
fn vertex(v: Vertex) -> Hand {
    let raw = decompress_vertex(v, v.instance_index);
    let model = get_world_from_local(v.instance_index);
    let p = (model * vec4<f32>(raw.position, 0.0)).xyz;
    var out: Hand;
    out.position = vec4<f32>(model[3].xy + 2.0 * p.xy / view.viewport.zw, 0.98 + p.z * 0.00001, 1.0);
    out.normal = normalize((model * vec4<f32>(raw.normal, 0.0)).xyz);
    out.color = raw.color;
    return out;
}

@fragment
fn fragment(in: Hand) -> @location(0) vec4<f32> {
    let n = normalize(in.normal);
    let key = max(dot(n, vec3<f32>(-0.55, 0.61, 0.57)), 0.0);
    let edge = pow(1.0 - abs(n.z), 3.0);
    let gloss = pow(max(dot(n, vec3<f32>(-0.31, 0.34, 0.88)), 0.0), 22.0);
    let base = pow(in.color.rgb, vec3<f32>(2.2)) * (0.6 + in.color.a * 0.55);
    let lit = base * (0.53 + 1.12 * key) + vec3<f32>(0.14 * gloss);
    return vec4<f32>(lit + edge * (vec3<f32>(0.32) + rim.rgb * 0.7), 1.0);
}
