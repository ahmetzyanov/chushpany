//! Метки живут только на экране. По сети передаём точку в мире, у каждого своя камера.
use super::{Conn, Net, proto::ToServer};
use crate::{
    art::{Art, ArtLoader, CHARACTERS},
    common::{Critter, Roster, Teams},
    flow::{AppState, Paused},
    lobby::LobbySim,
    look::Look,
    minigames::{Game, Mode, balkon::{self, view::Cast}, paintball, petarda3d, surf},
    palette,
    ui::Modal,
};
use bevy::{
    camera::visibility::{NoFrustumCulling, RenderLayers}, prelude::*, render::render_resource::AsBindGroup,
    shader::ShaderRef, sprite_render::{Material2d, Material2dPlugin}, window::{CursorOptions, PrimaryWindow},
};

pub(super) fn plugin(app: &mut App) {
    app.add_message::<Marker>();
    if app.get_sub_app(bevy::render::RenderApp).is_none() { return; }
    bevy::asset::embedded_asset!(app, "pointer.wesl");
    app.add_plugins(Material2dPlugin::<Pointer>::default())
        .add_systems(PreUpdate, click.after(crate::flow::read_input))
        .add_systems(PostUpdate, (place, attach, animate).chain().before(bevy::ui::UiSystems::Layout).before(TransformSystems::Propagate));
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct Pointer {
    #[uniform(0)]
    rim: LinearRgba,
}

impl Material2d for Pointer {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(bevy::asset::AssetPath::from_path_buf(bevy::asset::embedded_path!("pointer.wesl")).with_source("embedded"))
    }
    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }
}

#[derive(Message, Clone, Copy)]
pub(super) struct Marker {
    pub slot: u8,
    pub at: Vec3,
}

#[derive(Component)]
struct Pin {
    mark: Marker,
    hand: Entity,
    age: f32,
}

#[derive(Component)]
struct PendingHand(usize);

// В плоской игре модели может ещё не быть, например при старте прямо в раунде.
fn attach(
    mut commands: Commands,
    pending: Query<(Entity, &PendingHand)>,
    cast: Option<ResMut<Cast>>,
    mut loader: ResMut<ArtLoader>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cache: Local<[Option<Handle<Mesh>>; CHARACTERS.len()]>,
) {
    if pending.is_empty() { return; }
    let Some(mut cast) = cast else { commands.init_resource::<Cast>(); return };
    let mut loaded = false;
    for (e, hand) in &pending {
        let mesh = if let Some(mesh) = &cache[hand.0] {
            mesh.clone()
        } else {
            let key = CHARACTERS[hand.0].key;
            if !cast.models.contains_key(key) {
                cast.want(key, &mut loader);
                if !loaded { loaded = cast.load_one(&mut images); }
            }
            let Some(model) = cast.models.get(key) else { continue };
            cache[hand.0].insert(meshes.add(model.pointer())).clone()
        };
        commands.entity(e).insert(Mesh2d(mesh)).remove::<PendingHand>();
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct Players<'w> {
    net: Res<'w, Net>,
    state: Res<'w, State<AppState>>,
    game: Res<'w, State<Game>>,
    lobby: Option<Res<'w, LobbySim>>,
    roster: Res<'w, Roster>,
    teams: Option<Res<'w, Teams>>,
}

impl Players<'_> {
    /// Одна проверка при отправке и получении. Без состава команд чужое не показываем.
    fn player(&self, slot: u8) -> Option<(usize, Color)> {
        match self.state.get() {
            AppState::Lobby => {
                let (i, p) = self.lobby.as_ref()?.people().enumerate().find(|(_, p)| p.slot == slot)?;
                Some((p.character as usize, palette::player_color(i)))
            }
            AppState::MiniGame => {
                let i = self.roster.index_of(slot)?;
                let p = &self.roster.players[i];
                if self.game.get().info().mode == Mode::Teams {
                    let team = &self.teams.as_ref()?.0;
                    if team.get(i)? != team.get(self.roster.index_of(self.net.slot)?)? {
                        return None;
                    }
                }
                (!p.is_bot).then_some((p.character, p.color))
            }
            _ => None,
        }
    }

    fn recipients(&self) -> Vec<u8> {
        if *self.state.get() == AppState::Lobby {
            return self.lobby.iter().flat_map(|l| l.people()).map(|p| p.slot).filter(|&s| s != self.net.slot).collect();
        }
        self.roster.players.iter().filter_map(|p| p.slot).filter(|&s| s != self.net.slot && self.player(s).is_some()).collect()
    }
}

#[allow(clippy::too_many_arguments)]
fn click(
    players: Players,
    conn: NonSend<Conn>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<(&Window, &CursorOptions), With<PrimaryWindow>>,
    cams: Query<(&Camera, &GlobalTransform, &Projection), With<Camera2d>>,
    look: Res<Look>,
    paused: Res<Paused>,
    modals: Query<(), With<Modal>>,
    arena: Option<Res<paintball::Arena>>,
    race: Option<Res<surf::Race>>,
    bodies: Query<(&Critter, &Transform)>,
    mut marks: MessageWriter<Marker>,
) {
    let slot = players.net.slot;
    if !mouse.just_pressed(MouseButton::Middle) || paused.0 || !modals.is_empty() || players.net.catching_up() || players.player(slot).is_none() {
        return;
    }
    let Ok((window, cursor)) = windows.single() else { return };
    let Ok((cam, tf, projection)) = cams.single() else { return };
    if !window.focused { return; }
    let pos = if cursor.visible {
        let Some(pos) = window.cursor_position() else { return };
        pos
    } else {
        window.size() * 0.5
    };
    let at = if matches!(projection, Projection::Orthographic(_)) {
        let Ok(p) = cam.viewport_to_world_2d(tf, pos) else { return };
        p.extend(0.)
    } else {
        let Ok(ray) = cam.viewport_to_world(tf, look.unbent(pos, window.size())) else { return };
        let (from, dir) = (ray.origin, *ray.direction);
        let distance = match players.game.get() {
            _ if *players.state.get() == AppState::Lobby => players.lobby.as_ref().and_then(|s| s.marker(slot, from, dir)),
            Game::Paintball => arena.as_ref().zip(players.roster.me()).map(|(a, me)| a.marker(from, dir, me, &bodies)),
            Game::Balkon => Some(balkon::ray(from, dir, 1000.).0),
            Game::Petarda => Some(petarda3d::marker(from, dir)),
            Game::Surf => race.as_ref().map(|r| r.marker(from, dir)),
            Game::Glide => Some(440.), // один пролёт до следующего обруча
            _ => paintball::strike(&[], from, dir, 1000.).map(|hit| hit.0),
        };
        from + dir * distance.filter(|&d| d > 0.).unwrap_or(160.)
    };
    marks.write(Marker { slot, at });
    if let Some(socket) = &conn.0 {
        let to = players.recipients();
        if !to.is_empty() {
            socket.send(ToServer::Marker { to, at: (at * 16.).round().as_ivec3().to_array() }.encode());
        }
    }
}

fn place(mut commands: Commands, players: Players, art: Res<Art>, mut materials: ResMut<Assets<Pointer>>, mut marks: MessageReader<Marker>, pins: Query<(Entity, &Pin)>) {
    if marks.is_empty() { return; }
    // Одна метка на игрока, даже если за кадр пришло несколько.
    let mut latest = std::collections::BTreeMap::new();
    for &mark in marks.read() {
        latest.insert(mark.slot, mark);
    }
    for (e, pin) in &pins {
        if latest.contains_key(&pin.mark.slot) {
            commands.entity(pin.hand).despawn();
            commands.entity(e).despawn();
        }
    }
    for mark in latest.into_values() {
        let Some((index, color)) = players.player(mark.slot) else { continue };
        let ring = ImageNode::new(art.ring_hd.clone()).with_color(color);
        let hand = commands.spawn((
            PendingHand(index), Transform::default(), Visibility::Hidden, NoFrustumCulling, RenderLayers::layer(crate::mirrors::EYES),
            MeshMaterial2d(materials.add(Pointer { rim: color.to_linear() })), DespawnOnExit(*players.state.get()),
        )).id();
        commands.spawn((
            Pin { mark, hand, age: 0. }, ring, Node { position_type: PositionType::Absolute, ..default() },
            GlobalZIndex(-1), DespawnOnExit(*players.state.get()),
        ));
    }
}

const LIFE: f32 = 2.5;

fn animate(
    mut commands: Commands,
    time: Res<Time<Real>>,
    scale: Res<UiScale>,
    look: Res<Look>,
    cams: Query<(&Camera, &Transform, &Projection), With<Camera2d>>,
    mut pins: Query<(Entity, &mut Pin, &mut Node, &mut ImageNode, &mut Visibility)>,
    mut hands: Query<(&mut Transform, &mut Visibility), (With<MeshMaterial2d<Pointer>>, Without<Camera2d>, Without<Pin>)>,
) {
    let Ok((cam, tf, projection)) = cams.single() else { return };
    let Some(screen) = cam.logical_viewport_size() else { return };
    let from = GlobalTransform::from(*tf);
    for (e, mut pin, mut node, mut image, mut vis) in &mut pins {
        pin.age += time.delta_secs();
        let t = pin.age;
        if t >= LIFE {
            commands.entity(pin.hand).despawn();
            commands.entity(e).despawn();
            continue;
        }
        let Ok((mut hand, mut shown)) = hands.get_mut(pin.hand) else { continue };
        let Ok(mut p) = cam.world_to_viewport(&from, pin.mark.at) else {
            *vis = Visibility::Hidden;
            *shown = Visibility::Hidden;
            continue;
        };
        *vis = Visibility::Inherited;
        *shown = Visibility::Inherited;
        let pop = (1. - t / 0.2).max(0.).powi(2);
        let fade = ((LIFE - t) / 0.35).min(1.);
        let bob = 5. * (1. + (t * 10.).cos());
        let tip = p - Vec2::Y * (4. + bob + pop * 26.) * scale.0;
        hand.translation = ((tip / screen - 0.5) * Vec2::new(2., -2.)).extend(0.);
        hand.rotation = Quat::from_rotation_x(0.06 + bob * 0.012) * Quat::from_rotation_y(-0.63 + (t * 3.8).sin() * 0.62);
        hand.scale = Vec3::splat(100. * scale.0 * cam.target_scaling_factor().unwrap_or(1.) * fade.sqrt().max(0.01));
        if matches!(projection, Projection::Perspective(_)) {
            p = look.bent(p, screen);
        }
        let p = p / scale.0;
        let size = Vec2::new(88., 38.) * (1. + pop * 0.55);
        let corner = p - size * 0.5;
        (node.left, node.top) = (px(corner.x), px(corner.y));
        (node.width, node.height) = (px(size.x), px(size.y));
        image.color.set_alpha(fade);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{common::PlayerInfo, net::proto::Joined};
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn audience_follows_slots_and_round_teams() {
        let mut w = World::new();
        let mut net = Net::default();
        net.slot = 8;
        w.insert_resource(net);
        let mut lobby = LobbySim::new(default(), 42);
        let mut roster = Roster::default();
        for (i, slot) in [6, 8, 2, 9].into_iter().enumerate() {
            lobby.join(&Joined { slot, name: "Тест".into(), character: i as u8, hat: 0 });
            roster.players.push(PlayerInfo {
                name: "Тест".into(), character: i, hat: 0, is_bot: false, caps: 0, mess: 0,
                color: palette::player_color(i), slot: Some(slot), you: slot == 8,
            });
        }
        w.insert_resource(lobby);
        w.insert_resource(roster);
        w.insert_resource(State::new(AppState::MiniGame));
        w.insert_resource(State::new(Game::Futbol));
        let recipients = |w: &mut World| w.run_system_once(|p: Players| p.recipients()).unwrap();
        assert!(recipients(&mut w).is_empty());
        w.insert_resource(Teams(vec![1, 0, 0, 1]));
        for game in Game::ALL {
            w.insert_resource(State::new(game));
            let expected = if game.info().mode == Mode::Teams { vec![2] } else { vec![6, 2, 9] };
            assert_eq!(recipients(&mut w), expected, "{game:?}");
        }
        w.insert_resource(State::new(Game::Paintball));
        w.run_system_once(|p: Players| {
            assert!(p.player(6).is_none());
            assert_eq!(p.player(2), Some((2, palette::player_color(2))));
            assert!(p.player(8).is_some());
        }).unwrap();
        w.insert_resource(State::new(AppState::Lobby));
        w.resource_mut::<LobbySim>().leave(6);
        assert_eq!(recipients(&mut w), [2, 9]);
        w.run_system_once(|p: Players| {
            assert_eq!(p.player(2), Some((2, palette::player_color(1))));
            assert!(p.player(6).is_none());
        }).unwrap();
    }
}
