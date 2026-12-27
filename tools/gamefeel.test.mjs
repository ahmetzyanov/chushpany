// node --test tools/gamefeel.test.mjs
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import model from '../docs/design/gamefeel.js';

const { replay, rules } = model;

test('параметры повтора соответствуют игре', () => {
  const source = name => readFileSync(new URL('../src/minigames/' + name + '.rs', import.meta.url), 'utf8');
  const kit = source('kit'), moves = source('moves');
  for (const [key, value] of Object.entries(rules)) {
    const code = key === 'SPEED' ? moves : kit;
    const constant = code.match(new RegExp('const ' + key + ': f32 = ([\\d.]+);'));
    assert.equal(Number(constant?.[1]), value, key);
  }
});

// Контрольные точки из прогона Body, pushes, walk и shoves на двух чушпанах.
test('разворот вместе с нажатием, заранее и вне досягаемости', () => {
  for (const hz of [30, 60, 120]) {
    const input = { hz, distance: 12 };
    const now = replay(input, false), trial = replay(input, true);
    assert.deepEqual([now.direction, now.hit], [-1, 0]);
    assert.deepEqual([trial.direction, trial.hit], [1, 1]);
    assert.deepEqual(replay({ ...input, turned: true }, false), trial);
    for (const variant of [false, true]) {
      assert.equal(replay({ hz, distance: 15, turned: true }, variant).hit, 0);
    }
    assert.equal(replay({ hz, distance: 10 }, false).hit, 0);
    assert.equal(replay({ hz, distance: 14 }, true).hit, 1);
  }
});

test('край рывка в игре, включая расталкивание на последнем шаге', () => {
  for (const [hz, steps, hit, x, y] of [
    [30, 6, 0, 31, 41],
    [60, 11, 0, 29.625, 39.625],
    [120, 21, 21, 28.875, 39],
  ]) {
    const input = { hz, dash: true, distance: 39 };
    const run = replay(input, false);
    assert.deepEqual([run.steps, run.hit, run.checks], [steps, hit, hit || steps - 1]);
    assert.ok(Math.abs(run.frames[steps].x - x) < 0.001);
    assert.ok(Math.abs(run.frames[steps].y - y) < 0.001);
    assert.ok(replay({ ...input, distance: 38 }, false).hit);
    assert.equal(replay({ ...input, distance: 41 }, false).hit, 0);
  }
});

test('в пробе полный рывок проходит 29,7 единицы при любой из трёх частот', () => {
  for (const hz of [30, 60, 120]) {
    for (let distance = 34; distance <= 45; distance++) {
      const run = replay({ hz, dash: true, distance }, true);
      assert.equal(run.checks, run.steps);
      assert.equal(Boolean(run.hit), distance <= 40);
      if (!run.hit) assert.ok(Math.abs(run.frames.at(-1).x - 29.7) < 0.001);
      for (const { x, y } of run.frames) assert.ok(y - x >= 9.999);
    }
  }
});
