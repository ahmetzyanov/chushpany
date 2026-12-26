// Чёрный ящик страницы: одна запись на беду, прощание с Ctrl, пропавшая вкладка и живая соседняя.
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import assert from "node:assert/strict";
import { test } from "node:test";

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const source = html.match(/<script id="crash-box">([\s\S]*?)<\/script>/)[1];

/** Вкладка: `store` — общий localStorage, `held` — замки живых вкладок. */
function tab(store = {}, held = new Set()) {
  const on = {}, sent = [], mine = [];
  const storage = Object.defineProperties(store, {
    getItem: { value: (k) => store[k] ?? null, configurable: true },
    setItem: { value: (k, v) => { store[k] = v; }, configurable: true },
    removeItem: { value: (k) => { delete store[k]; }, configurable: true },
  });
  const locks = {
    request(k, opts, f = opts) {
      if (held.has(k)) return f(null);
      if (opts === f) { held.add(k); mine.push(k); }
      f({});
    },
  };
  const window = {};
  const console = { log() {}, info() {}, warn() {}, error() {} };
  const g = {
    window, console, performance, document: { hidden: false }, innerWidth: 1, innerHeight: 1, devicePixelRatio: 1, localStorage: storage,
    navigator: { locks, userAgent: "ua", sendBeacon: (url, b) => { assert.equal(url, "/crash"); sent.push(JSON.parse(b)); return true; } },
    addEventListener: (ev, f) => (on[ev] ??= []).push(f), setInterval() {},
  };
  runInNewContext(source, g);
  return { window, console, sent, emit: (ev, e) => on[ev].forEach((f) => f(e)), kill: () => mine.forEach((k) => held.delete(k)) };
}

test("падение: одна запись с паникой, журналом и без кода подвала", () => {
  const store = {}, t = tab(store);
  let stack;
  t.window.chushpanyBox.onpanic = (s) => { stack = s; };
  t.window.chushpanyScene = "MiniGame Petarda";
  for (let i = 0; i < 80; i++) t.console.log("строка", i);
  t.console.warn("Сеть: Подвала с кодом 0386 нет. Проверь цифры");
  t.console.warn("Сеть: Ты уже в подвале 0386: можно только в одном");
  t.console.error("panicked at src/flow.rs:1:2:\nбеда\n\nStack:\n\nError\n  at x");
  t.window.chushpanyBox.send("crash", { msg: "unreachable", stack: "at https://x/#0386:1:2" });
  t.emit("pagehide");
  assert.match(stack, /at x/);
  assert.equal(t.sent.length, 1);
  const [r] = t.sent;
  assert.equal(r.why, "crash");
  assert.equal(r.scene, "MiniGame Petarda");
  assert.match(r.panic, /src\/flow\.rs:1:2:\nбеда$/);
  assert.equal(r.log.length, 50);
  assert.ok(!JSON.stringify(r).includes("0386"));
  assert.deepEqual(Object.keys(store), []);
});

test("закрытие вкладки: видно зажатый Ctrl", () => {
  const t = tab();
  t.emit("keydown", { ctrlKey: true });
  t.emit("pagehide");
  assert.deepEqual(t.sent.map((r) => [r.why, r.ctrl]), [["closed", true]]);
});

test("убитую вкладку находит следующая, живую не трогает", () => {
  const store = {}, held = new Set();
  const dead = tab(store, held);
  dead.kill();
  const live = tab(store, held);
  assert.deepEqual(live.sent.map((r) => r.why), ["vanished"]);
  const third = tab(store, held);
  assert.deepEqual(third.sent, []);
  assert.equal(Object.keys(store).length, 2);
});
