// node --test tools/dvoyniki.test.mjs
import { strict as assert } from 'node:assert';
import { test } from 'node:test';

const storage = new Map();
globalThis.window = globalThis;
globalThis.location = { pathname: '/', search: '?dvoyniki=all', reload() {} };
globalThis.sessionStorage = {
  getItem: k => storage.get(k), setItem: (k, v) => storage.set(k, v), removeItem: k => storage.delete(k),
};
globalThis.document = { querySelector: () => ({ width: 1920, height: 1080 }) };
let clock = 0, page = 0;
globalThis.performance = { now: () => clock };
console.table = console.error = () => {};

async function run({ ms = 20, missing = 0, draw = true, scale = 1, end = Infinity } = {}) {
  window.dvoyniki = null;
  globalThis.WebGL2RenderingContext = class { drawArrays() {} createBuffer() {} };
  const bench = await import(`./dvoyniki.js?page=${page++}`);
  const gl = new WebGL2RenderingContext();
  for (let i = 0; i <= 240 + Number(new URLSearchParams(location.search).get("frames") || 180); i++) {
    bench.begin();
    if (i >= end) continue;
    if (bench.mode() === 'dvoyniki') {
      for (const k of ['bots', 'logic', 'scenery']) bench.stage(k, 1);
    }
    if (bench.mode() !== 'zhiguli') bench.stage('animation', 1);
    clock += 4;
    bench.world(i / 60, (bench.mode() === 'dvoyniki' ? bench.count() + 3 : 10) - missing, 2, scale);
    clock += 2;
    bench.prepared();
    if (draw) gl.drawArrays();
    gl.createBuffer();
    clock++;
    bench.submitted();
    clock += (i < 240 ? 100 : typeof ms === "function" ? ms(i - 240) : ms) - 7;
  }
  return window.dvoyniki;
}

test('серия, прогрев и раздельные счётчики времени и числа ботов', async () => {
  for (const bots of [10, 27, 50, 100]) {
    const { results, rows } = await run();
    const r = results.at(-1);
    assert.equal(rows.length, 180);
    assert.deepEqual([r.bots, r.botMs, r.fps, r.p95], [bots, 1, 50, 20]);
    assert.deepEqual([r.main, r.prepare, r.submit, r.draws, r.buffers], [4, 2, 1, 1, 1]);
  }
  assert.equal(storage.size, 0);
});

test('неполная сцена не засчитывается, длинные кадры остаются в замере', async () => {
  for (const fault of [{ missing: 1 }, { draw: false }, { scale: 0.75 }]) assert.ok((await run(fault)).error);
  const { results: [r] } = await run({ ms: 40 });
  assert.deepEqual([r.fps, r.worst, r.over33], [25, 40, 180]);
});

test('остальные объёмные игры проверяют десять участников и собственные этапы', async () => {
  for (const game of ['balkon', 'futbol', 'luzha', 'musorovoz', 'paintball', 'petarda', 'taburetki', 'zelenka', 'zhiguli']) {
    location.search = '?cast=' + game;
    const { results: [r] } = await run();
    assert.deepEqual([r.game, r.bots, r.fps], [game, 9, 50]);
    assert.equal(r.animation, game === 'zhiguli' ? undefined : 1);
    assert.equal(r.logic, undefined);
    assert.ok((await run({ missing: 1 })).error);
  }
  location.search = '?cast=unknown';
  assert.equal((await import('./dvoyniki.js?invalid')).count(), 0);
});

test('обычный запуск сборки не требует активного замера', async () => {
  location.search = '';
  const bench = await import('./dvoyniki.js?menu');
  assert.equal(bench.count(), 0);
  bench.stage('animation', 1);
});

test('1% и 0,1% low учитывают редкие задержки и исключают прогрев', async () => {
  location.search = '?cast=zhiguli&frames=1000';
  const { results: [r], rows } = await run({ ms: i => i === 999 ? 100 : i < 9 ? 40 : 10 });
  assert.equal(rows.length, 1000);
  assert.deepEqual([r.low1, r.low01, r.over33, r.p95], [1000 / 46, 10, 10, 10]);
  location.search = '?cast=zhiguli';
  assert.equal((await run()).results[0].low01, undefined);
});

test('раннее окончание раунда не даёт склеить две части замера', async () => {
  location.search = '?dvoyniki=all&frames=1000';
  const result = await run({ end: 800 });
  assert.ok(result.error);
  assert.equal(result.rows.length, 560);
  assert.equal(storage.size, 0);
});

test('длина замера не меняет старт и решения ботов', async () => {
  for (const [bots, seed] of [[10, 42], [27, 0], [50, 42], [100, 0]]) {
    for (const frames of [180, 1000]) {
      location.search = `?dvoyniki=${bots}&frames=${frames}`;
      const bench = await import(`./dvoyniki.js?page=${page++}`);
      assert.deepEqual([bench.count(), bench.decisions()], [bots, seed]);
    }
  }
});
