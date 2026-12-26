// Проверяем фактический DOM Pointer Lock независимо от WebGPU и кадров wasm.
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import assert from "node:assert/strict";
import { test } from "node:test";

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const source = html.match(/<script id="game-cursor">([\s\S]*?)<\/script>/)[1];

function harness({ promise = false } = {}) {
  const listeners = new Map();
  const emit = (type, e = {}) => {
    for (const f of listeners.get(type) ?? []) f(e);
  };
  let requests = 0;
  let exits = 0;
  let reject;
  const canvas = {
    style: {},
    requestPointerLock() {
      requests++;
      if (promise) return new Promise((_, r) => { reject = r; });
    },
  };
  const document = {
    pointerLockElement: null,
    querySelector: () => canvas,
    addEventListener(type, f) {
      if (!listeners.has(type)) listeners.set(type, []);
      listeners.get(type).push(f);
    },
    exitPointerLock() {
      exits++;
      document.pointerLockElement = null;
      emit("pointerlockchange");
    },
  };
  const navigator = { userActivation: { isActive: false } };
  const window = {};
  runInNewContext(source, { document, navigator, window });
  const sync = (want = true, hide = false) => window.chushpanyCursor(want, hide);
  const click = (e = {}) => emit("pointerdown", { isTrusted: true, button: 0, target: canvas, ...e });
  const grant = () => {
    document.pointerLockElement = canvas;
    emit("pointerlockchange");
  };
  const escape = () => {
    document.pointerLockElement = null;
    emit("pointerlockchange");
  };
  return { canvas, document, navigator, sync, click, grant, escape,
    fail: () => emit("pointerlockerror"), reject: () => reject(new Error("denied")),
    requests: () => requests, exits: () => exits };
}

test("Esc: запросившая захват игра не принимает движения незахваченной мыши", () => {
  const h = harness();
  assert.equal(h.sync(), false);
  assert.equal(h.requests(), 0);
  h.click();
  assert.equal(h.requests(), 1);
  assert.equal(h.sync(), false, "ожидающий запрос не захват");
  h.grant();
  assert.equal(h.sync(), true);
  assert.equal(h.canvas.style.cursor, "none");
  h.escape();
  assert.equal(h.sync(), false);
  assert.equal(h.canvas.style.cursor, "");
  assert.equal(h.requests(), 1, "не запираем снова каждый кадр");
  h.click();
  h.grant();
  assert.equal(h.requests(), 2);
  assert.equal(h.sync(), true);
});

test("отказ браузера не блокирует повторный настоящий клик", () => {
  const h = harness();
  h.sync();
  h.click();
  h.click();
  assert.equal(h.requests(), 1, "один запрос в ожидании");
  h.fail();
  assert.equal(h.sync(), false);
  h.click({ isTrusted: false });
  h.click({ button: 2 });
  h.click({ target: {} });
  assert.equal(h.requests(), 1);
  h.click();
  h.grant();
  assert.equal(h.requests(), 2);
  assert.equal(h.sync(), true);
});

test("Promise rejection без события тоже разрешает повторный захват", async () => {
  const h = harness({ promise: true });
  h.sync();
  h.click();
  h.reject();
  await Promise.resolve();
  assert.equal(h.sync(), false);
  h.click();
  assert.equal(h.requests(), 2);
  h.grant();
  assert.equal(h.sync(), true);
});

test("меню или смена состояния отпускают мышь, даже если запрос завершился позже", () => {
  const h = harness();
  h.sync();
  h.click();
  assert.equal(h.sync(false), false);
  h.grant();
  assert.equal(h.exits(), 1);
  assert.equal(h.document.pointerLockElement, null);
  h.click();
  assert.equal(h.requests(), 1);
  h.sync();
  h.click();
  h.grant();
  assert.equal(h.sync(), true);
  assert.equal(h.sync(false), false);
  assert.equal(h.exits(), 2);
});

test("прицел стрелка в Балконе прячет курсор, но не запирает его", () => {
  const h = harness();
  assert.equal(h.sync(false, true), false);
  h.click();
  assert.equal(h.requests(), 0);
  assert.equal(h.canvas.style.cursor, "none");
  h.sync(false, false);
  assert.equal(h.canvas.style.cursor, "");
});

test("вход в режим с действующей активацией пытается захватить мышь один раз", () => {
  const h = harness();
  h.navigator.userActivation.isActive = true;
  assert.equal(h.sync(), false);
  assert.equal(h.requests(), 1);
  h.fail();
  assert.equal(h.sync(), false);
  assert.equal(h.requests(), 1);
  h.click();
  assert.equal(h.requests(), 2);
});
