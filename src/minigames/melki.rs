//! «Мелки»: световые мотоциклы мелом. Каждый ведёт за собой линию по клеткам и не может
//! остановиться; врезался в линию или в край — выбыл. Шаги у всех одновременные.
use bevy::prelude::*;

use super::kit::*;
use super::{playing, Game};
use crate::art::Art;
use crate::audio::Sfx;
use crate::common::*;
use crate::flow::HudLine;
use crate::palette;

const G: Game = Game::Melki;
const CELL: f32 = 4.0;
const GW: i32 = 76;
const GH: i32 = 36;
const ORIGIN: Vec2 = Vec2::new(-152.0, -86.0);
/// Клеток в секунду: разгоняются со временем.
const SPEED0: f32 = 8.0;
const SPEED_MAX: f32 = 13.0;

#[derive(Resource, Clone)]
struct St {
    grid: Vec<u8>,
    acc: f32,
    out_at: Vec<Option<f32>>,
    cells: Vec<u32>,
    end: End,
}

impl St {
    fn free(&self, c: IVec2) -> bool {
        c.x >= 0 && c.y >= 0 && c.x < GW && c.y < GH && self.grid[(c.y * GW + c.x) as usize] == 0
    }
    fn mark(&mut self, c: IVec2, who: usize) {
        self.grid[(c.y * GW + c.x) as usize] = who as u8 + 1;
    }
}

fn world(c: IVec2) -> Vec2 {
    ORIGIN + (c.as_vec2() + 0.5) * CELL
}

#[derive(Component, Clone)]
struct Rider {
    i: usize,
    cell: IVec2,
    dir: IVec2,
    want: IVec2,
}

fn want_of(mv: Vec2) -> Option<IVec2> {
    if mv.length() < 0.5 {
        return None;
    }
    Some(if mv.x.abs() > mv.y.abs() { IVec2::new(mv.x.signum() as i32, 0) } else { IVec2::new(0, mv.y.signum() as i32) })
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(G), setup)
        .add_systems(Update, bots.in_set(GameSet::Bots).run_if(playing(G)))
        .add_systems(Update, (logic, finish).chain().in_set(GameSet::Logic).run_if(playing(G)))
        .add_systems(Update, paint.in_set(GameSet::Visual).run_if(super::on_screen(G)));
}

fn setup(mut commands: Commands, art: Res<Art>, roster: Res<Roster>, mut images: ResMut<Assets<Image>>, mut hud: ResMut<HudLine>) {
    let scope = DespawnOnExit(G);
    let n = roster.len();
    let size = Vec2::new(GW as f32, GH as f32) * CELL;
    let center = ORIGIN + size / 2.0;
    crate::scenery::backdrop(&mut commands, "melki", scope.clone());
    // рамка поля мелом
    let paper = palette::CREAM.with_alpha(0.5);
    for (c, sz) in [(Vec2::new(0.0, size.y / 2.0), Vec2::new(size.x, 0.6)), (Vec2::new(0.0, -size.y / 2.0), Vec2::new(size.x, 0.6)), (Vec2::new(size.x / 2.0, 0.0), Vec2::new(0.6, size.y)), (Vec2::new(-size.x / 2.0, 0.0), Vec2::new(0.6, size.y))] {
        commands.spawn((Sprite::from_color(paper, sz), Transform::from_translation((center + c).extend(1.0)), scope.clone()));
    }
    // след мела — одна текстура клетка-в-пиксель, рисует `paint`
    let tex = Image::new_fill(
        bevy::render::render_resource::Extent3d { width: GW as u32, height: GH as u32, depth_or_array_layers: 1 },
        bevy::render::render_resource::TextureDimension::D2,
        &[0, 0, 0, 0],
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::default(),
    );
    commands.spawn((Chalk, Sprite { image: images.add(tex), custom_size: Some(size), ..default() }, Transform::from_translation(center.extend(2.0)), scope.clone()));
    let mut grid = vec![0u8; (GW * GH) as usize];
    for i in 0..n {
        let cx = ((i as i32 + 1) * GW) / (n as i32 + 1);
        let (cy, dir) = if i % 2 == 0 { (5, IVec2::Y) } else { (GH - 6, IVec2::NEG_Y) };
        let cell = IVec2::new(cx, cy);
        grid[(cy * GW + cx) as usize] = i as u8 + 1;
        let e = spawn_critter(&mut commands, &art, &roster, i, world(cell));
        commands.entity(e).insert((Rider { i, cell, dir, want: dir }, scope.clone()));
    }
    commands.insert_resource(St { grid, acc: 0.0, out_at: vec![None; n], cells: vec![1; n], end: End::default() });
    hud.0 = String::new();
}

#[derive(Component, Clone)]
struct Chalk;

/// Перерисовать текстуру мела, когда в сетке что-то поменялось.
fn paint(st: Option<Res<St>>, roster: Res<Roster>, q: Query<&Sprite, With<Chalk>>, mut images: ResMut<Assets<Image>>, mut last: Local<Vec<u8>>) {
    let (Some(st), Ok(s)) = (st, q.single()) else { return };
    if *last == st.grid {
        return;
    }
    last.clone_from(&st.grid);
    let Some(mut img) = images.get_mut(&s.image) else { return };
    let Some(data) = img.data.as_mut() else { return };
    for (k, &who) in st.grid.iter().enumerate() {
        let (x, y) = (k as i32 % GW, k as i32 / GW);
        let px = (((GH - 1 - y) * GW + x) * 4) as usize;
        let c = match who {
            0 => [0; 4],
            w => {
                let c = roster.players.get(w as usize - 1).map_or(palette::CREAM, |p| p.color).to_srgba();
                [(c.red * 255.0) as u8, (c.green * 255.0) as u8, (c.blue * 255.0) as u8, 230]
            }
        };
        data[px..px + 4].copy_from_slice(&c);
    }
}

#[allow(clippy::too_many_arguments)]
fn logic(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<RoundClock>,
    intents: Res<Intents>,
    roster: Res<Roster>,
    mut st: ResMut<St>,
    mut rng: ResMut<GameRng>,
    mut sfx: MessageWriter<Sfx>,
    mut hud: ResMut<HudLine>,
    mut q: Query<(&mut Rider, &mut Transform, &mut Critter)>,
) {
    let dt = time.delta_secs().min(0.1);
    let mut list: Vec<_> = q.iter_mut().collect();
    list.sort_by_key(|x| x.0.i);
    if st.end.over() {
        return;
    }
    for (r, _, _) in list.iter_mut() {
        if let Some(w) = want_of(intents.get(r.i).mv) {
            if w != -r.dir {
                r.want = w;
            }
        }
    }
    // разгон до максимума к ~33 с: лимит раунда 35
    let speed = (SPEED0 + clock.elapsed * 0.15).min(SPEED_MAX);
    st.acc += dt * speed;
    let mut steps = 0;
    while st.acc >= 1.0 && steps < 3 {
        st.acc -= 1.0;
        steps += 1;
        let alive: Vec<usize> = (0..list.len()).filter(|&k| st.out_at[list[k].0.i].is_none()).collect();
        let next: Vec<IVec2> = alive
            .iter()
            .map(|&k| {
                let r = &mut list[k].0;
                if r.want != -r.dir {
                    r.dir = r.want;
                }
                r.cell + r.dir
            })
            .collect();
        let mut crashed = vec![false; alive.len()];
        for a in 0..alive.len() {
            crashed[a] = !st.free(next[a]) || (0..alive.len()).any(|b| b != a && next[b] == next[a]);
        }
        for (a, &k) in alive.iter().enumerate() {
            let (r, tf, c) = &mut list[k];
            if crashed[a] {
                st.out_at[r.i] = Some(clock.elapsed);
                c.anim = Anim::Fail;
                burst(&mut commands, &mut rng, pos(tf), roster.players[r.i].color, 10, 50.0, 25.0);
                sfx.write(Sfx::Fail);
            } else {
                r.cell = next[a];
                st.mark(next[a], r.i);
                st.cells[r.i] += 1;
            }
        }
    }
    for (r, tf, c) in list.iter_mut() {
        if st.out_at[r.i].is_some() {
            continue;
        }
        let p = world(r.cell);
        tf.translation.x = p.x;
        tf.translation.y = p.y;
        c.anim = Anim::Run;
        if r.dir.x != 0 {
            c.facing_left = r.dir.x < 0;
        }
    }
    let alive = st.out_at.iter().filter(|o| o.is_none()).count();
    if alive <= 1 || clock.time_up() {
        st.end.mark(&clock);
        for (r, _, c) in list.iter_mut() {
            if st.out_at[r.i].is_none() {
                c.anim = Anim::Win;
            }
        }
        sfx.write(Sfx::Win);
    }
    hud.0 = match roster.me() {
        Some(m) if st.out_at[m].is_some() => format!("Ты врезался · в игре {alive}"),
        _ => format!("В игре: {alive}"),
    };
}

fn finish(clock: Res<RoundClock>, roster: Res<Roster>, mut st: ResMut<St>, mut out: MessageWriter<RoundOver>) {
    if !st.end.due(&clock) {
        return;
    }
    let mut r = by_survival(&st.out_at, |_| 0.0);
    let best: Vec<usize> = roster.ids().filter(|&i| r.places[i] == 0).collect();
    r.note = Some(format!("Дорисовал до конца: {}", names(&roster, best)));
    out.write(r);
}

/// Сколько клеток достижимо из `from` (не больше `limit`).
fn room(st: &St, from: IVec2, limit: usize) -> usize {
    if !st.free(from) {
        return 0;
    }
    let mut seen = vec![false; (GW * GH) as usize];
    let mut stack = vec![from];
    seen[(from.y * GW + from.x) as usize] = true;
    let mut n = 0;
    while let Some(c) = stack.pop() {
        n += 1;
        if n >= limit {
            break;
        }
        for d in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
            let m = c + d;
            if st.free(m) && !seen[(m.y * GW + m.x) as usize] {
                seen[(m.y * GW + m.x) as usize] = true;
                stack.push(m);
            }
        }
    }
    n
}

/// Боты: прямо, налево или направо — куда больше места; рядом с чужой головой осторожнее.
/// Сонные иногда смотрят только на клетку вперёд.
fn bots(roster: Res<Roster>, skill: Res<BotSkill>, st: Res<St>, mut intents: ResMut<Intents>, mut rng: ResMut<GameRng>, q: Query<&Rider>) {
    let mut riders: Vec<(usize, IVec2, IVec2)> = q.iter().map(|r| (r.i, r.cell, r.dir)).collect();
    riders.sort_by_key(|x| x.0);
    for &(i, cell, dir) in &riders {
        if !roster.players[i].is_bot {
            continue;
        }
        if st.out_at[i].is_some() || st.end.over() {
            intents.set(i, Intent::default());
            continue;
        }
        let sk = skill.get(i);
        let shallow = rng.chance((1.0 - sk) * 0.25);
        let options = [dir, IVec2::new(-dir.y, dir.x), IVec2::new(dir.y, -dir.x)];
        let mut best = (f32::MIN, dir);
        for (k, &d) in options.iter().enumerate() {
            let nx = cell + d;
            let mut score = if !st.free(nx) {
                -1000.0
            } else if shallow {
                10.0
            } else {
                room(&st, nx, 160) as f32
            };
            if riders.iter().any(|&(j, c, _)| j != i && st.out_at[j].is_none() && (c - nx).abs().element_sum() <= 1) {
                score -= 40.0;
            }
            score += if k == 0 { 3.0 } else { 0.0 } + rng.range(0.0, 1.0 + (1.0 - sk) * 30.0);
            if score > best.0 {
                best = (score, d);
            }
        }
        intents.set(i, Intent { mv: best.1.as_vec2(), ..default() });
    }
}

/// Всё состояние модуля — для предсказания (`net::shadow`). Новый компонент или ресурс — сюда же.
pub(crate) fn sim_types(r: &mut crate::net::shadow::Reg) {
    r.comp::<Rider>();
    r.comp::<Chalk>();
    r.res::<St>();
}
