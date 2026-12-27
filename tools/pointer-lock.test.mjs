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
    hasFocus: () => true,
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
  const window = { addEventListener: document.addEventListener };
  let time = 0;
  runInNewContext(source, { document, navigator, window, performance: { now: () => time } });
  const sync = (want = true, hide = false) => window.chushpanyCursor(want, hide);
  const click = (e = {}) => {
    let consumed = false;
    emit("pointerdown", { isTrusted: true, button: 0, target: canvas, stopImmediatePropagation() { consumed = true; }, preventDefault() {}, ...e });
    return consumed;
  };
  const grant = () => {
    document.pointerLockElement = canvas;
    emit("pointerlockchange");
  };
  const escape = () => {
    document.pointerLockElement = null;
    emit("pointerlockchange");
  };
  return { canvas, document, navigator, sync, click, grant, escape, emit, pause: window.chushpanyPause,
    advance: dt => time += dt,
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

test("50 циклов Escape: одна пауза, первый клик только возвращает мышь", () => {
  const h = harness();
  h.sync(); h.click(); h.grant();
  for (let n = 0; n < 50; n++) {
    h.escape();
    h.escape();
    assert.equal(h.pause(), true);
    assert.equal(h.pause(), false);
    h.sync(false);
    h.sync();
    assert.equal(h.click(), true);
    h.grant();
    assert.equal(h.click(), false);
  }
});

test("смена экрана, отказ, потеря фокуса и скрытая вкладка без лишней паузы", () => {
  const h = harness();
  h.sync(); h.click(); h.fail();
  assert.equal(h.pause(), false);
  h.click(); h.grant(); h.sync(false); h.sync();
  assert.equal(h.pause(), false);
  h.click(); h.grant(); h.emit("blur"); h.escape(); h.emit("focus");
  assert.equal(h.pause(), false);
  h.click(); h.grant(); h.document.hidden = true; h.escape(); h.document.hidden = false;
  assert.equal(h.pause(), false);
});

test("Escape после снятия захвата не закрывает только что открытое меню", () => {
  const h = harness();
  let filtered = 0;
  const esc = { key: "Escape", stopImmediatePropagation() { filtered++; } };
  h.sync(); h.click(); h.grant(); h.escape();
  assert.equal(h.pause(), true);
  h.sync(false);
  h.advance(30);
  h.emit("keydown", esc);
  assert.equal(filtered, 1);
  h.emit("keyup", esc);
  h.emit("keydown", esc);
  assert.equal(filtered, 1, "следующее нажатие сразу работает");
  h.sync(); h.click(); h.grant(); h.escape();
  h.advance(100);
  h.emit("keydown", esc);
  assert.equal(filtered, 1, "браузер забрал keyup");
});

test("отложенный выход из блокировки после закрытия меню не открывает его снова", () => {
  const h = harness();
  h.sync(); h.click(); h.grant();
  h.document.exitPointerLock = () => { h.document.pointerLockElement = null; };
  h.sync(false); h.sync();
  h.emit("pointerlockchange");
  assert.equal(h.pause(), false);
  assert.equal(h.click(), true);
  h.grant(); h.escape();
  assert.equal(h.pause(), true);
});
