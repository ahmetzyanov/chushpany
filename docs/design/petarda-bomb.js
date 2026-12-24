// Петарда: модель, движения и числа — единственный источник. Отсюда рисует демо в PETARDA.html,
// и отсюда же это поедет в игру (скрипт перепишет таблицу в .rs, как tools/balkon.cjs пишет balkon_art.rs).
// Единицы — игровые. Оси бомбы: x вправо, y вперёд (куда смотрит морда), z вверх, ноль в центре шара.
// Конечности по порядку: правая рука, левая рука, правая нога, левая нога. У каждой [сустав, кончик].
(() => {
  const m = ([x, y, z]) => [-x, y, z];
  /// кадр: высота центра над землёй, крен, конечности
  const f = (z, ar, al, lr, ll, roll = 0) => ({ z, roll, l: [ar, [m(al[0]), m(al[1])], lr, [m(ll[0]), m(ll[1])]] });

  // бег: правая нога впереди → проходит → левая впереди → проходит
  const fore = [[3.2, 3.5, -5.5], [2.6, 5.5, -9]], back = [[2.8, -2.5, -6], [2.4, -6, -7.5]];
  const under = [[2.8, 1, -6], [2.2, 0, -9]], lifted = [[3, 3, -4.5], [2.4, -1, -6]];
  const up = [[6.5, 1.5, 1], [7.5, 4.5, 3.5]], down = [[6.5, -1.5, -1], [6.5, -4.5, -2]], side = [[7, 0, -1], [8.5, 1, -3]];
  const run = [f(9, down, up, fore, back), f(10.2, side, side, under, lifted), f(9, up, down, back, fore), f(10.2, side, side, lifted, under)];

  const stand = [[6, 1, -1], [7, 2, -4]], leg = [[3.5, 1, -5], [3, 1, -9]];
  const idle = [f(9, stand, stand, leg, leg), f(9.5, stand, stand, leg, leg)];

  const bent = [[6.5, 2, -1], [3, 3.5, -5.5]];
  const crouch = [f(6, side, side, bent, bent), f(5.5, side, side, bent, bent)];

  const leap = [f(9, [[6, 4, 3], [5, 9, 4]], [[6, 4, 3], [5, 9, 4]], [[4, -3, -4], [4, -8, -5]], [[4, -3, -4], [4, -8, -5]])];

  // на лице: всё загребает назад, за голову жертвы
  const hugA = [[8.5, 2, 3.5], [5.5, 9, 2]], hugL = [[7.5, 2, -5], [3.5, 8.5, -4.5]];
  const cling = [f(9, hugA, hugA, hugL, hugL), f(9, [[8.8, 2, 3.8], [5.3, 9.3, 1.6]], hugA, hugL, [[7.8, 2, -5.3], [3.3, 8.8, -4.2]])];

  // в руке: дрыгается
  const kick = [
    f(9, [[7, 1, 3], [8, 3, 7]], [[6.5, 2, -2], [9, 4, -1]], [[3, 4, -5], [2, 7, -7]], [[3, -1, -6], [4, -4, -9]]),
    f(9, [[6.5, 2, -2], [9, 4, -1]], [[7, 1, 3], [8, 3, 7]], [[3, -1, -6], [4, -4, -9]], [[3, 4, -5], [2, 7, -7]]),
  ];

  const flat = [[7, 0, 3], [10, 1, 5]], splay = [[5, 1, -5], [8, 2, -8]];
  const daze = [f(4, flat, side, splay, leg, 1.35), f(4, [[7, 0, 2.5], [10, 1.6, 4]], side, splay, leg, 1.3)];

  window.BOMB = {
    r: 4, limb: 0.42,
    shoulders: [[3.6, 0, 0.6], [-3.6, 0, 0.6], [1.8, 0, -3.3], [-1.8, 0, -3.3]],
    clips: {
      idle: { fps: 2, frames: idle }, run: { fps: 11, frames: run }, crouch: { fps: 14, frames: crouch }, leap: { fps: 1, frames: leap },
      cling: { fps: 7, frames: cling }, kick: { fps: 9, frames: kick }, daze: { fps: 5, frames: daze },
    },
    nums: {
      walk: 55, sprint: 1.5, stamina: 3, bomb: 1.2, fuse: 12, rip: 1.2,
      crouch: 0.35, leapT: 0.3, leapFrom: 28, daze: 1, ignore: 1.5, throwV: 120, throwUp: 38,
    },
  };
})();
