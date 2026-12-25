// Глубина двора заранее (`space::under`): дорогой шейдер (`space.wesl`) потом работает только для того, что видно.
// Берём лишь то, что закрывает точку экрана целиком; края вырезок, контур и небо дорисует он сам.
import bevy_sprite_render::mesh2d::vertex_output::VertexOutput;

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var sheet: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var sheet_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) {
    let a = textureSampleBias(sheet, sheet_sampler, in.uv, 0.3).a;
    let edge = max(fwidth(a), 0.002);
    let whole = a > 0.7 && (a - 0.5) / edge > 0.5;
    let mark = in.color.a;
    let plain = (mark > 0.93 && mark < 0.94) || (mark > 0.97 && mark < 0.974);
    @if(REAL) {
        // у настоящей кроны край рваный: сквозь дырки должно быть видно
        if mark < 0.93 {
            discard;
        }
    }
    if mark < 0.9 || !(plain || whole) {
        discard;
    }
}
