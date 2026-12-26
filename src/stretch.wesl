// Уменьшенная 3D-сцена из левого верхнего угла кадра — на весь кадр; им же — цвет из настроек (`sharp.rs`).
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
// какую долю кадра заняла сцена и где её последняя точка
struct Filter { rect: vec4<f32>, tone: vec4<f32>, }
@group(0) @binding(2) var<uniform> settings: Filter;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let part = settings.rect;
    let src = textureSampleLevel(scene, smooth_sampler, min(in.uv * part.xy, part.zw), 0.0);
    let tone = settings.tone;
    var c = src.rgb * tone.x;
    // Переносим различие плохо различимых каналов на две оставшиеся оси.
    if tone.z == 1.0 {
        let err = c.r - (1.05 * c.g - 0.05 * c.b);
        c += vec3<f32>(0.0, 0.45, 0.65) * err;
    } else if tone.z == 2.0 {
        let err = c.g - (0.95 * c.r + 0.05 * c.b);
        c += vec3<f32>(0.45, 0.0, 0.65) * err;
    } else if tone.z == 3.0 {
        let err = c.b - (0.1 * c.r + 0.9 * c.g);
        c += vec3<f32>(0.65, 0.45, 0.0) * err;
    }
    // степенью, а не прямой: тени темнеют, но не проваливаются в ноль — в ночном дворе они все там
    c = pow(max(c, vec3<f32>(0.0)) / 0.18, vec3<f32>(1.0 + tone.y * 0.3)) * 0.18;
    return vec4<f32>(c, src.a);
}
