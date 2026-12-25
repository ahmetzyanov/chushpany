// Сколько видеокарта тратит на кадр в браузере:
//   node tools/gpu3d.mjs URL_ДО [URL_ПОСЛЕ] [zhiguli|balkon|nozhichki|futbol|paintball|musorovoz|zelenka|dvoyniki] [3840x2160] [повторов]
// Обе версии открыты разом, каждая в своём Chrome без окна, на паузе сразу после старта (место на нём
// случайное), и меряются через одну: чужая нагрузка бьёт по обеим поровну. Пока меряется одна, вторая не рисует.
// Разрешение нарочно большое: когда кадр влезает в 1/60 с, видеокарта сбрасывает частоту и время врёт.
// FPS=1 — вместо этого кадры в секунду в игре, где за всех боты. SHOT=имя — ещё и снимки имя-0, имя-1.
import { spawn } from 'node:child_process';
import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path';
const args = process.argv.slice(2);
const urls = args.filter((a) => a.startsWith('http'));
// сколько раз нажать «назад» от голосования в окне отладки: место игры с конца `Game::ALL`
const games = { balkon: 1, nozhichki: 2, dvoyniki: 3, futbol: 4, zelenka: 5, zhiguli: 7, paintball: 9, musorovoz: 28 };
const game = args.find((a) => games[a]) || 'zhiguli';
const [W, H] = (args.find((a) => /^\d+x\d+$/.test(a)) || '3840x2160').split('x').map(Number);
const runs = +(args.find((a) => /^\d+$/.test(a)) || 4);
const chrome = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const med = (v, q = 0.5) => [...v].sort((a, b) => a - b)[Math.floor(v.length * q)];
const alive = [];
const kill = () => { for (const [p, dir] of alive.splice(0)) { p.kill('SIGKILL'); fs.rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 }); } };
process.on('exit', kill);
for (const s of ['SIGTERM', 'SIGINT', 'SIGHUP']) process.on(s, () => process.exit(143)); // иначе брошенный Chrome грузит видеокарту дальше
setTimeout(() => { console.error('не уложились в 3 минуты'); process.exit(1); }, 180000).unref();

// В странице: конец кадра ловим микрозадачей после первого рисования, готовность видеокарты — чтением одной точки.
const probe = `(() => {
  const F = window.__f = { n: 0, stop: false, held: [], on: false, ms: [], at: [] }, P = WebGL2RenderingContext.prototype;
  const read = (gl, w, h) => { const old = gl.getParameter(gl.READ_FRAMEBUFFER_BINDING), px = new Uint8Array(w * h * 4);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null); gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, px); gl.bindFramebuffer(gl.READ_FRAMEBUFFER, old); return px; };
  const raf = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (f) => (F.stop ? (F.held.push(f), 0) : raf(f));
  F.go = () => { F.stop = false; for (const f of F.held.splice(0)) raf(f); };
  let open = false;
  for (const k of ['drawArrays', 'drawElements', 'drawArraysInstanced', 'drawElementsInstanced']) { const o = P[k]; P[k] = function (...a) {
    if (!open) { open = true; queueMicrotask(() => { open = false; F.n++; F.at.push(performance.now());
      if (F.on) { const t = performance.now(); read(this, 1, 1); F.ms.push(performance.now() - t); }
      if (F.grab) { F.grab = false; F.px = read(this, F.w = this.drawingBufferWidth, F.h = this.drawingBufferHeight); } }); }
    return o.apply(this, a); }; }
})();`;

async function open(url) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'gpu3d-'));
  const p = spawn(chrome, ['--headless=new', '--mute-audio', '--remote-debugging-port=0', `--user-data-dir=${dir}`, '--no-first-run', '--window-size=1920,1080', '--use-angle=metal', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
  alive.push([p, dir]);
  const ws = await new Promise((ok) => { let b = ''; p.stderr.on('data', (d) => { b += d; const m = b.match(/ws:\/\/\S+/); m && ok(m[0]); }); });
  const page = (await (await fetch(`http://127.0.0.1:${new URL(ws).port}/json`)).json()).find((t) => t.type === 'page');
  const s = new WebSocket(page.webSocketDebuggerUrl); await new Promise((r) => (s.onopen = r));
  let id = 0; const wait = new Map();
  s.onmessage = (m) => { const d = JSON.parse(m.data); wait.get(d.id)?.(d.result); wait.delete(d.id); };
  const send = (method, params = {}) => new Promise((r) => { wait.set(++id, r); s.send(JSON.stringify({ id, method, params })); });
  const js = async (expression) => (await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })).result?.value;
  const size = async (width, height) => { await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false }); };
  const frames = async (n) => { const to = (await js('__f.n')) + n; for (let i = 0; i < 400 && (await js('__f.n')) < to; i++) await sleep(8); };
  const click = async (x, y, n = 1) => { for (let i = 0; i < n; i++) for (const type of ['mouseMoved', 'mousePressed', 'mouseReleased']) { await send('Input.dispatchMouseEvent', { type, x, y, button: type === 'mouseMoved' ? 'none' : 'left', clickCount: 1 }); await frames(2); } };
  const key = async (code, windowsVirtualKeyCode) => { for (const type of ['rawKeyDown', 'keyUp']) { await send('Input.dispatchKeyEvent', { type, key: code, code, windowsVirtualKeyCode }); await frames(2); } };
  const state = (on) => js(on ? '__f.go(),0' : '__f.stop=true,0');
  await send('Page.enable'); await send('Emulation.setFocusEmulationEnabled', { enabled: true }); await size(1920, 1080);
  await send('Page.addScriptToEvaluateOnNewDocument', { source: probe });
  await send('Page.navigate', { url });
  for (let i = 0; i < 300 && !(await js(`!!document.querySelector('#note.ready')`)); i++) await sleep(200);
  await sleep(1500); await js(`document.querySelector('#play').click()`); await sleep(1000);
  // окно отладки (F1): игра, семь ботов, «Играть»; места кнопок — для окна 1920×1080
  await key('F1', 112); await sleep(300);
  await click(406, 168, games[game]);
  await click(820, 252, 4);
  if (process.env.FPS) await click(820, 504); // за человека тоже бот
  await click(464, 926);
  // часть настоящих точек кадра посередине экрана, 1:1 — файл PPM
  const grab = async (f) => { await js('__f.px=null,__f.grab=true,0'); await frames(3); const [w, h] = [900, 500];
    const b = Buffer.from(await js(`(()=>{const o=new Uint8Array(${w * h * 3});for(let y=0;y<${h};y++)for(let x=0;x<${w};x++){const i=(((__f.h+${h}>>1)-1-y)*__f.w+x+(__f.w-${w}>>1))*4;o.set(__f.px.subarray(i,i+3),(y*${w}+x)*3)}return new Promise(r=>{const f=new FileReader();f.onload=()=>r(f.result.split(',')[1]);f.readAsDataURL(new Blob([o]))})})()`), 'base64');
    fs.writeFileSync(`${f}.ppm`, Buffer.concat([Buffer.from(`P6 ${w} ${h} 255\n`), b])); };
  return { url, send, js, size, frames, key, state, grab, ms: [], shot: async (f) => fs.writeFileSync(f, Buffer.from((await send('Page.captureScreenshot')).data, 'base64')) };
}

const pages = await Promise.all(urls.map(open));
await sleep(4500);
if (process.env.FPS) {
  for (const p of pages) for (const q of pages) await q.state(q === p), q === p && (await p.size(W, H), await sleep(6000) /* пока подберётся чёткость (sharp.rs) */, process.env.SHOT && await p.grab(`${process.env.SHOT}-${pages.indexOf(p)}`), await p.js('__f.at=[],0'), await sleep(3000),
    console.log(`${game} ${W}x${H} в игре: ${await p.js('(1000*(__f.at.length-1)/(__f.at.at(-1)-__f.at[0])).toFixed(1)')} кадров/с  ${p.url}`));
  process.exit(0);
}
for (const p of pages) { await p.key('Escape', 27); await sleep(300); if (process.env.SHOT) await p.shot(`${process.env.SHOT}-${pages.indexOf(p)}.png`); /* в 4K снимок виснет */ await p.size(W, H); await sleep(700); }
for (const p of pages) await p.state(false);
for (let i = 0; i < runs; i++) for (const p of pages) {
  await p.state(true); await sleep(250);
  await p.js('__f.ms=[],__f.on=true,0'); await sleep(1500);
  const v = (await p.js('(__f.on=false,__f.ms)')).slice(2);
  p.ms.push(med(v)); await p.state(false);
}
for (const p of pages) console.log(`${game} ${W}x${H}  ${med(p.ms).toFixed(1).padStart(5)} мс на кадр  (${p.ms.map((x) => x.toFixed(1)).join(' ')})  ${p.url}`);
if (pages[1]) console.log(`${((med(pages[1].ms) / med(pages[0].ms) - 1) * 100).toFixed(0)} %`);
process.exit(0);
