// Силуэт сквозь то, что его закрыло (`space::Ghost3d`): рисунок вещи полупрозрачно, по краю — белый кант.
import bevy_sprite_render::mesh2d::{vertex_output::VertexOutput, view_bindings::view};

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // оболочка контура (`mark` 0.7) тут не нужна: край и так белый
    if !front || in.color.a < 0.9 {
        discard;
    }
    let look = normalize(view.world_position - in.world_position.xyz);
    let rim = smoothstep(0.62, 0.5, dot(normalize(in.world_normal), look));
    return vec4<f32>(mix(in.color.rgb, vec3<f32>(1.0), rim), mix(0.72, 1.0, rim));
}
