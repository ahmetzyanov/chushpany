// Импортирует только wasm с фичей dvoyniki-bench. ?dvoyniki=all или отдельное число ботов.
const query = new URLSearchParams(location.search);
const param = query.get('dvoyniki');
const cast = param === null && query.get('cast');
const modes = ['balkon', 'futbol', 'luzha', 'musorovoz', 'paintball', 'petarda', 'taburetki', 'zelenka', 'zhiguli'];
export function mode() { return cast || 'dvoyniki'; }
const cases = [10, 27, 50, 100];
const frames = query.get('frames') === '1000' ? 1000 : 180;
const key = 'dvoyniki:' + frames + ':' + location.pathname;
const previous = param === 'all' ? JSON.parse(sessionStorage.getItem(key) || '[]') : [];
const bots = modes.includes(cast) ? 9 : param === 'all' ? cases[previous.length] : Number(param);
// Отдельное зерно решений после создания двора. Иначе у этих двух толп
// соперники находят друг друга до конца длинного прогона.
export function decisions() { return bots === 10 || bots === 50 ? 42 : 0; }
const expected = bots + (cast ? 1 : 3);
export function count() {
  return Number.isInteger(bots) && bots >= 1 && bots <= 100 ? bots : 0;
}

let frame, fullAt;
const rows = [];
const now = () => performance.now();
export function begin() {
  const start = now();
  if (!window.dvoyniki && (rows.length || frame?.seconds >= 4)) {
    const previous = rows.at(-1);
    if (frame.submit === undefined || !(frame.seconds >= 4) ||
        (previous && Math.abs(frame.seconds - previous.seconds - 1 / 60) > 0.001)) {
      rejectRun('Раунд прерван или пропущен игровой кадр');
    } else {
      frame.ms = start - frame.start;
      rows.push(frame);
      if (rows.length === frames) report();
    }
  }
  frame = { start, buffers: 0, draws: 0 };
}
export function stage(name, ms) {
  if (frame) frame[name === 'bots' ? 'botMs' : name] = ms;
}
export function world(seconds, ready, visible, scale) {
  if (ready === expected) fullAt ??= seconds;
  Object.assign(frame, { seconds, ready, visible, scale, main: now() - frame.start });
}
export function prepared() {
  if (frame?.main !== undefined) frame.prepare = now() - frame.start - frame.main;
}
export function submitted() {
  if (frame?.prepare !== undefined) frame.submit = now() - frame.start - frame.main - frame.prepare;
}

function observe(proto, method, field) {
  const original = proto[method];
  proto[method] = function (...args) {
    if (frame) frame[field]++;
    return original.apply(this, args);
  };
}
if (count()) {
  if (window.GPUDevice) {
    observe(GPUDevice.prototype, 'createBuffer', 'buffers');
    for (const method of ['draw', 'drawIndexed']) observe(GPURenderPassEncoder.prototype, method, 'draws');
  }
  observe(WebGL2RenderingContext.prototype, 'createBuffer', 'buffers');
  for (const method of ['drawArrays', 'drawElements', 'drawArraysInstanced', 'drawElementsInstanced'])
    observe(WebGL2RenderingContext.prototype, method, 'draws');
}

function rejectRun(error) {
  sessionStorage.removeItem(key);
  window.dvoyniki = { error, bots, rows };
  console.error(window.dvoyniki);
}

function report() {
  const canvas = document.querySelector('canvas');
  const mean = name => rows.reduce((sum, f) => sum + f[name], 0) / rows.length;
  const times = rows.map(f => f.ms).sort((a, b) => a - b);
  const fields = ['ms', 'main', 'prepare', 'submit', 'buffers', 'draws', 'visible'];
  if (!cast) fields.push('botMs', 'logic', 'animation', 'scenery');
  else if (cast !== 'zhiguli') fields.push('animation');
  if (!canvas || rows.some(f => f.ready !== expected || !f.visible || !f.draws || f.scale !== 1 || f.seconds > 4.1 + frames / 60 ||
      fields.some(k => !Number.isFinite(f[k])))) {
    return rejectRun('Неполная сцена или замер');
  }
  // FPS по среднему времени худших кадров. В короткой серии нет даже одного полного 0,1%.
  const low = n => 1000 * n / times.slice(-n).reduce((sum, ms) => sum + ms, 0);
  const result = { game: mode(), bots, frames,
    ...(frames === 1000 ? { low1: low(10), low01: low(1) } : {}), fullAt, width: canvas.width, height: canvas.height, fps: 1000 / mean('ms'),
    worst: times.at(-1), over33: times.filter(t => t > 1000 / 30).length,
    p95: times[Math.ceil(times.length * 0.95) - 1], ...Object.fromEntries(fields.map(k => [k, mean(k)])) };
  const results = [...previous, result];
  console.table(results);
  window.dvoyniki = { results, rows };
  if (param === 'all' && results.length < cases.length) {
    sessionStorage.setItem(key, JSON.stringify(results));
    location.reload();
  } else {
    sessionStorage.removeItem(key);
  }
}
