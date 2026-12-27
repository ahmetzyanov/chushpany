// Два чушпана на одной прямой, второй стоит. Начинаем с готовым действием,
// без стен, задержки сети и других игроков. Один кадр массива = один такт логики.
// Порядок операций и числа из src/minigames/kit.rs и moves.rs.
const rules = {
  SPEED: 70, PUSH_R: 15, BODY_R: 5, STUN: 1,
  DASH_T: 0.18, DASH_V: 165, HIT_DIST: 11, KNOCK: 130, FRICTION: 5,
};

function replay({ dash, distance, hz, turned }, trial) {
  const f = Math.fround, dt = f(1 / hz), r = rules;
  // В «Табуретках» pushes вызывается до walk. Только в пробе направление
  // обновляем до толчка. Место проверки, радиус и длительность оглушения те же.
  const direction = dash || turned || trial ? 1 : -1;
  let x = 0, y = distance, vx = 0, vy = 0;
  let left = dash ? f(r.DASH_T) : 0;
  let hit = 0, checks = 0, steps = 0;
  const frames = [{ x, y }];
  const decay = f(Math.exp(f(-r.FRICTION * dt)));

  for (let tick = 1; tick <= hz; tick++) {
    if (!dash && tick === 1 && y < r.PUSH_R && (y < 2 * r.BODY_R || direction > 0)) {
      hit = tick;
      vy = r.KNOCK;
    }

    const dashing = left > 0;
    if (dashing) {
      // walk даёт полную скорость на весь такт. В пробе ограничиваем
      // последнюю часть пути остатком 180 мс, иначе на 30 Гц выйдет 33 ед.
      const duration = trial ? Math.min(left, dt) : dt;
      x = f(x + f(r.DASH_V * duration));
      left = f(left - dt);
      steps++;
    } else {
      // При повороте вправо игрок делает один шаг и отпускает клавишу.
      x = f(x + f((tick === 1 ? r.SPEED : vx) * dt));
    }
    y = f(y + f(vy * dt));
    vx = f(vx * decay);
    vy = f(vy * decay);

    // common::separate для пары на оси X.
    const overlap = f(2 * r.BODY_R - f(y - x));
    if (overlap > 0) {
      x = f(x - overlap / 2);
      y = f(y + overlap / 2);
    }

    // shoves идёт после walk. В пробе проверяем и тот такт, где истёк таймер.
    if (dashing && (trial || left > 0)) {
      checks++;
      if (f(y - x) < r.HIT_DIST) {
        hit = tick;
        left = 0;
        vx = -25;
        vy = r.KNOCK;
      }
    }
    frames.push({ x, y });
  }
  return { direction, hit, steps, checks, frames };
}

if (typeof module !== 'undefined') module.exports = { replay, rules };
