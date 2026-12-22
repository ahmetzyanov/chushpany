// Замер загрузки веб-версии: node webperf.mjs URL [мбит/с, 0 — без ограничения] [повторов]
// Свой headless Chrome с пустым профилем: сеть, длинные задачи главного потока, когда готово меню.
import { spawn } from 'node:child_process';
import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path';
const [url, mbit = '0', runs = '3'] = process.argv.slice(2);
const chrome = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
// COLD=1: система и Chrome помнят собранные шейдеры между запусками, а у нового игрока их нет.
// Дописываем в каждый шейдер ни на что не влияющую строку со случайным числом — собирается с нуля.
const cold = `{const r=1000+Math.random()*9000,P=WebGL2RenderingContext.prototype,o=P.shaderSource;P.shaderSource=function(s,t){
  const line=/gl_Position/.test(t)?'if(gl_VertexID==-'+Math.round(r*1000)+'){gl_Position=vec4(1.0);return;}':'if(gl_FragCoord.x<-'+r.toFixed(4)+')discard;';
  return o.call(this,s,t.replace(/void main\\(\\) *\\{/,(m)=>m+line));};}`;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function run() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'webperf-'));
  const p = spawn(chrome, ['--headless=new', '--mute-audio', '--remote-debugging-port=0', `--user-data-dir=${dir}`, '--no-first-run', '--window-size=1280,720', '--use-angle=metal', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
  const ws = await new Promise((ok) => { let b = ''; p.stderr.on('data', (d) => { b += d; const m = b.match(/ws:\/\/\S+/); m && ok(m[0]); }); });
  const port = new URL(ws).port;
  const page = (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === 'page');
  const s = new WebSocket(page.webSocketDebuggerUrl); await new Promise((r) => (s.onopen = r));
  let id = 0; const wait = new Map();
  s.onmessage = (m) => { const d = JSON.parse(m.data); wait.get(d.id)?.(d.result); wait.delete(d.id); };
  const send = (method, params = {}) => new Promise((r) => { wait.set(++id, r); s.send(JSON.stringify({ id, method, params })); });
  const js = async (expression) => (await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true })).result.value;
  await send('Page.enable'); await send('Network.enable'); await send('Performance.enable');
  if (+mbit) await send('Network.emulateNetworkConditions', { offline: false, latency: 40, downloadThroughput: mbit * 125000, uploadThroughput: mbit * 125000 });
  await send('Page.addScriptToEvaluateOnNewDocument', { source: `window.__lt=[];${process.env.COLD ? cold : ''}{let n=0;const P=WebGL2RenderingContext.prototype;for(const k of ['drawArrays','drawElements','drawArraysInstanced','drawElementsInstanced']){const o=P[k];P[k]=function(...a){if(!n++)requestAnimationFrame(()=>{if(n>12)window.__menu??=performance.now();n=0});return o.apply(this,a)}}}new PerformanceObserver(l=>l.getEntries().forEach(e=>__lt.push([Math.round(e.startTime),Math.round(e.duration)]))).observe({type:'longtask',buffered:true});performance.setResourceTimingBufferSize(999);
    new MutationObserver((_, o) => { if (document.querySelector('canvas')) { window.__canvas = performance.now(); o.disconnect(); } }).observe(document, { childList: true, subtree: true });` });
  for (let seen = +(process.env.AGAIN || 0); seen >= 0; seen--) { // AGAIN=2 — мерить третий заход тем же браузером
    await send('Page.navigate', { url: 'about:blank' });
    await sleep(300);
    await send('Page.navigate', { url });
    const t0 = Date.now(); let last = '', still = 0;
    while (Date.now() - t0 < 60000 && still < 6) { // тихо 3 с — загрузка кончилась
      await sleep(500);
      const n = await js(`performance.getEntriesByType('resource').length + ' ' + !!window.__canvas`);
      still = n === last && n.endsWith('true') ? still + 1 : 0; last = n;
    }
  }
  const r = await js(`({canvas:window.__canvas,lt:__lt,menu:window.__menu,res:performance.getEntriesByType('resource').map(r=>({n:r.name.split('/').pop(),s:r.startTime,e:r.responseEnd,b:r.encodedBodySize,t:r.transferSize}))})`);
  // упавшая игра грузится «мгновенно»: такой замер — не замер
  if (await js(`!!document.querySelector('.fail')`) || !r.menu) { p.kill(); throw new Error('игра не запустилась или не дошла до меню'); }
  const m = Object.fromEntries((await send('Performance.getMetrics')).metrics.map((x) => [x.name, x.value]));
  const out = process.env.SHOT; if (out) fs.writeFileSync(out, Buffer.from((await send('Page.captureScreenshot')).data, 'base64'));
  s.close(); p.kill(); await sleep(300); fs.rmSync(dir, { recursive: true, force: true });
  // меню на экране — первый кадр, где рисований больше дюжины: заставка рисует до 6 раз, меню — 23
  const boot = r.res.filter((x) => x.e <= r.menu);
  return { canvas: r.canvas, menu: r.menu, all: Math.max(...r.res.map((x) => x.e)), bootMB: boot.reduce((a, x) => a + x.b, 0) / 1e6, allMB: r.res.reduce((a, x) => a + x.b, 0) / 1e6,
    worst: Math.max(0, ...r.lt.map((x) => x[1])), blocked: r.lt.reduce((a, x) => a + x[1], 0), script: m.TaskDuration * 1000, lt: r.lt, res: r.res };
}
const all = []; for (let i = 0; i < +runs; i++) all.push(await run());
const med = (k) => all.map((x) => x[k]).sort((a, b) => a - b)[all.length >> 1];
console.log(url, mbit === '0' ? 'без ограничения' : mbit + ' Мбит/с', Object.fromEntries(['canvas', 'menu', 'all', 'bootMB', 'allMB', 'worst', 'blocked', 'script'].map((k) => [k, +med(k).toFixed(k.endsWith('MB') ? 2 : 0)])));
if (process.env.V) console.log(JSON.stringify(all.map((x) => x.lt)));
if (process.env.NET) for (const x of all.at(-1).res) console.log(Math.round(x.s), Math.round(x.e), Math.round(x.b / 1000) + 'КБ', x.t ? '' : 'из кэша', x.n);
