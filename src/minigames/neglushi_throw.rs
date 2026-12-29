//! Бросок задаётся удержанием одной кнопки. Дальше летит та же самая вещь с тем же номером, содержимым и патронами.
use super::*;

impl Ware {
    fn speed(self) -> f32 {
        match self {
            Ware::Door(..) => 4.8,
            Ware::Wheel(_) | Ware::Battery => 5.7,
            Ware::Case(..) => 6.3,
            Ware::Jack => 7.2,
            Ware::Can(fill) | Ware::Water(fill) => 10. - 3. * fill,
            Ware::Gun(Weapon::Ak | Weapon::Rifle, _) => 8.5,
            _ => 11.5,
        }
    }
}

impl Run {
    pub(super) fn box_in_reach(&self, i: usize, k: u16) -> bool {
        let m = &self.crew[i];
        m.on && !m.down
            && m.stand == Stand::Aboard
            && !self.ware(i).is_some_and(Ware::big)
            && self.things.get(k as usize).is_some_and(|t| {
                matches!(t.ware, Ware::Case(..))
                    && t.at == At::Cargo
                    && t.z <= 0.05
                    && t.thrown.is_none()
                    && self.eye(i).0.distance(t.pos.extend(FLOOR + 0.15)) < REACH
            })
    }

    pub(in super::super) fn throws(&mut self, its: &mut [Intent], dt: f32) {
        for (i, it) in its.iter_mut().enumerate() {
            if it.alt && self.crew[i].wind == 0. && self.escape(i) {
                it.alt = false;
            }
            let m = &mut self.crew[i];
            m.follow = (m.follow - dt * 4.5).max(0.);
            let cancel = !m.on || m.down || m.item.is_none() || m.grip.is_some() || m.busy > 0. || m.stand == Stand::Seat(0) || self.table.seated(i);
            if cancel || m.cancelled {
                m.cancelled = it.throw_held;
                m.wind = 0.;
                continue;
            }
            if !it.throw_held && m.wind == 0. {
                continue;
            }
            // E отменяет замах вплоть до отпускания X. Ни он, ни ЛКМ в тот же такт больше не сработают.
            let abort = it.alt;
            m.spent |= it.action_held;
            (it.action, it.alt, it.reload, it.ads, it.main, it.side, it.knife) = (false, false, false, false, false, false, false);
            if abort {
                m.wind = 0.;
                m.cancelled = it.throw_held;
            } else if it.throw_held {
                m.wind = (m.wind + dt * 1.6).min(1.);
            } else {
                self.toss(i);
            }
        }
    }

    fn toss(&mut self, i: usize) {
        self.stow(i);
        let Some(k) = self.lose(i) else { return };
        let m = &self.crew[i];
        let ware = self.things[k as usize].ware;
        let speed = ware.speed() * (0.48 + 0.52 * m.wind);
        let (eye, aim) = self.ray(i, m.look);
        let extra = aim * speed + Vec3::Z * 1.35;
        let local = self.van.axes().transpose() * extra;
        let mut t = Thing { at: At::World, thrown: Some(i as u8), ..self.things[k as usize] };
        let side = m.stand == Stand::Seat(1) && self.van.doors[1].open() && local.y < -speed * 0.5;
        if matches!(m.stand, Stand::Aboard | Stand::Seat(_)) && !side {
            // До выхода из кузова считаем в машине, иначе пришлось бы вычитать её скорость каждый такт.
            t.at = At::Cargo;
            t.pos = m.pos.clamp(Vec2::new(TAIL + 0.12, -0.55), Vec2::new(WALL - 0.08, 0.55));
            t.z = (m.feet() + m.tall() - FLOOR - 0.18).max(0.1);
            t.vel = local.truncate() + m.pace;
            t.vz = local.z;
            t.yaw = wrap(m.look.x - self.van.yaw);
        } else {
            t.pos = if side { self.van.world(Vec2::new(0.63, -1.05)) } else { eye.truncate() };
            t.z = (eye.z - self.road.up(t.pos) - 0.18).max(0.12);
            let inherited = if m.rides() { self.van.flow(m.pos) + turn(m.pace, self.van.yaw) } else { m.pace + m.vel };
            t.vel = inherited + extra.truncate();
            t.vz = extra.z;
            t.yaw = m.look.x;
        }
        self.things[k as usize] = t;
        (self.crew[i].wind, self.crew[i].follow) = (0., 1.);
        self.say(Fx::Draw(i as u8));
    }

    /// Удар в корпус, не сквозь борт. Учитываем скорость относительно ног и высоту тела.
    pub(super) fn hit_with(&mut self, k: usize) {
        let t = self.things[k];
        let Some(owner) = t.thrown else { return };
        if t.ware.speed() > 7.2 || t.vel.length_squared() < 1. {
            return;
        }
        for (i, m) in self.crew.iter().enumerate() {
            if i == owner as usize || !m.on || m.down || self.table.seated(i) {
                continue;
            }
            let feet = match (t.at, m.stand) {
                (At::World, Stand::Ground) => m.feet(),
                (At::Cargo, Stand::Aboard) => m.feet() - FLOOR,
                _ => continue,
            };
            if t.z + 0.26 < feet || t.z > feet + m.tall() || t.pos.distance(m.pos) > R + t.ware.wide() {
                continue;
            }
            let dv = t.vel - m.pace - m.vel;
            if dv.length() > 4.2 && (m.pos - t.pos).dot(dv) > 0. {
                self.things[k].thrown = None;
                self.things[k].vel *= -0.25;
                self.fall(i, dv.clamp_length_max(6.) * 0.45);
                break;
            }
        }
    }
}

/// Брошенную вещь можно поймать в проёме или отправить прямо в кузов.
/// Низкая вещь упирается в порог, а летящая выше крыши не бьётся о бампер.
pub(super) fn catch_at_tail(van: &Van, road: &Road, t: &mut Thing) -> bool {
    let local = van.local(t.pos);
    if local.x > TAIL + 0.5 || local.x < -HULL.x - t.ware.wide() || local.y.abs() > 0.63 {
        return false;
    }
    let vel = turn(t.vel - van.flow(local), -van.yaw);
    let z = van.inside(t.pos.extend(road.up(t.pos) + t.z)).z;
    if vel.x <= 0. || !(FLOOR..1.78).contains(&z) || !van.doors[leaf(local.y)].open() {
        return false;
    }
    (t.at, t.pos, t.z, t.vel) = (At::Cargo, local.max(Vec2::new(TAIL, -0.63)), z - FLOOR, vel);
    t.yaw = wrap(t.yaw - van.yaw);
    true
}
