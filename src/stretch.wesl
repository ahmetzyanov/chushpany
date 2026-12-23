// Уменьшенная 3D-сцена из левого верхнего угла кадра — на весь кадр (`sharp.rs`).
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
// какую долю кадра заняла сцена и где её последняя точка
@group(0) @binding(2) var<uniform> part: vec4<f32>;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    return textureSampleLevel(scene, smooth_sampler, min(in.uv * part.xy, part.zw), 0.0);
}
