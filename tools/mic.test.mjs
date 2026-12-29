// Микрофон страницы: закрывается вместе с дорожками, отказ не ошибка, пропавшее устройство открывается заново.
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import assert from "node:assert/strict";
import { test } from "node:test";

const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
const source = html.match(/<script id="game-mic">([\s\S]*?)<\/script>/)[1];
const settle = () => new Promise((r) => setImmediate(r));

function page({ deny = false } = {}) {
  const t = { asked: [], tracks: [], contexts: [], nodes: [], timers: [], heard: [] };
  const window = {};
  class AudioContext {
    sampleRate = 48000; state = "running"; destination = {};
    audioWorklet = { addModule: async () => {} };
    constructor() { t.contexts.push(this); }
    createMediaStreamSource() { return { connect: (n) => n }; }
    async close() { this.state = "closed"; }
  }
  class AudioWorkletNode {
    port = {};
    constructor() { t.nodes.push(this); }
    connect(n) { return n; }
  }
  const getUserMedia = async (want) => {
    t.asked.push(want.audio);
    if (deny) throw Object.assign(new Error("нет"), { name: "NotAllowedError" });
    const track = { live: true, stop() { this.live = false; } };
    t.tracks.push(track);
    return { getTracks: () => [track] };
  };
  runInNewContext(source, {
    window, AudioContext, AudioWorkletNode, Blob, URL, console: { info() {} },
    navigator: { mediaDevices: { getUserMedia } }, setTimeout: (f) => t.timers.push(f),
  });
  t.mic = window.chushpanyMic((pcm, rate) => t.heard.push([pcm, rate]));
  return t;
}

test("голос идёт до stop, дальше ни звука и дорожка погашена", async () => {
  const t = page();
  await settle();
  assert.ok(t.asked[0].echoCancellation && t.asked[0].noiseSuppression && t.asked[0].autoGainControl);
  t.nodes[0].port.onmessage({ data: "кусок" });
  t.mic.stop();
  t.nodes[0].port.onmessage({ data: "поздно" });
  assert.deepEqual(t.heard, [["кусок", 48000]]);
  assert.ok(!t.tracks[0].live && t.contexts[0].state === "closed");
});

test("выключили, пока спрашивали разрешение: микрофон не остаётся открытым", async () => {
  const t = page();
  t.mic.stop();
  await settle();
  assert.ok(!t.tracks[0].live && !t.contexts.length);
});

test("отказ — тишина, и больше не спрашиваем", async () => {
  const t = page({ deny: true });
  await settle();
  t.mic.stop();
  assert.equal(t.asked.length, 1);
  assert.equal(t.timers.length, 0);
});

test("вынули наушники — берём другой микрофон, но не после stop", async () => {
  const t = page();
  await settle();
  t.tracks[0].onended();
  t.timers.shift()();
  await settle();
  assert.ok(!t.tracks[0].live && t.tracks[1].live && t.contexts[0].state === "closed");
  t.tracks[1].onended();
  t.mic.stop();
  t.timers.shift()();
  await settle();
  assert.equal(t.asked.length, 2);
});
