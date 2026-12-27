// Отчёты о падениях (docs/SERVER.md, «Падения») по-человечески: node tools/trace.mjs crash.log [names.txt]
// Имена функций — из артефакта CI, названного как wasm-файл отчёта (качает gh), или из names.txt своей сборки.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';

const [log, own] = process.argv.slice(2);
const known = new Map();

function names(wasm) {
  let file = own;
  // отчёт прислать может кто угодно: в команду и путь пускаем только имя нашего файла
  if (!file && /^chushpany-[0-9a-f]+_bg\.wasm$/.test(wasm)) {
    const dir = `target/names/${wasm}`;
    file = `${dir}/names.txt`;
    if (!existsSync(file)) {
      const run = execFileSync('gh', ['api', `repos/{owner}/{repo}/actions/artifacts?name=${wasm}`, '--jq', '.artifacts[0].workflow_run.id // empty'], { encoding: 'utf8' }).trim();
      if (run) execFileSync('gh', ['run', 'download', run, '-n', wasm, '-D', dir]);
    }
  }
  const map = new Map();
  if (file && existsSync(file)) for (const line of readFileSync(file, 'utf8').split('\n')) {
    const [, n, name] = line.match(/^(\d+):(.*)$/) ?? [];
    // без отпечатков крейтов: chushpany[7977d0f8b1623020]::flow → chushpany::flow
    if (n) map.set(+n, name.replace(/\[[0-9a-f]{12,16}\]/g, ''));
  }
  return map;
}

function trace(stack, wasm) {
  return stack.split('\n').map((line) => {
    const [, n, at = ''] = line.match(/wasm-function\[(\d+)\](:0x[0-9a-f]+)?/) ?? [];
    if (!n) return line;
    const from = line.match(/chushpany-[0-9a-f]+_bg\.wasm/)?.[0] ?? wasm; // Safari файла не называет
    if (!known.has(from)) known.set(from, names(from));
    return `    ${known.get(from).get(+n) ?? '?'}  [${n}]${at}`;
  }).join('\n');
}

const out = [];
for (const line of readFileSync(log, 'utf8').split('\n').filter(Boolean)) {
  let got = '', report;
  try {
    report = JSON.parse(line);
    if (report.got) [got, report] = [report.got, JSON.parse(report.body)];
  } catch { out.push(`не отчёт: ${line.slice(0, 200)}`); continue; }
  // отчёты самого Chrome (убитая вкладка) приходят списком, наши — по одному
  for (const r of [report].flat()) {
    const { log: tail = [], stack, panic, body, ...rest } = { ...r, ...r?.body };
    out.push(`\n=== ${got} ${JSON.stringify(rest)}`);
    if (panic) out.push(panic);
    if (stack) out.push(trace(String(stack), String(rest.wasm)));
    if (tail.length) out.push('  журнал:', ...[tail].flat().map((s) => `  | ${s}`));
  }
}
// без управляющих символов: терминал их исполнит
console.log(out.join('\n').replace(/[\x00-\x08\x0b-\x1f\x7f-\x9f]/g, ''));
