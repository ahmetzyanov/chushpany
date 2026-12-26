// Фрагмент nginx из docs/SERVER.md: отчёт записан дословно, лишнее отбито, IP не хранится.
// Нет nginx — пропуск; в CI он есть.
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import assert from "node:assert/strict";
import { test } from "node:test";

test("приёмник /crash", { skip: spawnSync("nginx", ["-v"]).error && "нет nginx" }, async () => {
  const doc = readFileSync(new URL("../docs/SERVER.md", import.meta.url), "utf8");
  const [, http, site] = doc.match(/# в http \{ … \}\n([\s\S]*?)# в server \{ … \} сайта\n([\s\S]*?)```/);
  const dir = mkdtempSync(`${tmpdir()}/crash-`), log = `${dir}/crash.log`;
  const temp = ["client_body", "proxy", "fastcgi", "uwsgi", "scgi"].map((t) => `${t}_temp_path ${dir}/${t};`).join(" ");
  const conf = `daemon off; pid ${dir}/pid; events {} http { ${temp} access_log off; ${http} server { listen 127.0.0.1:7716; root ${dir}; ${site} } }`;
  writeFileSync(`${dir}/nginx.conf`, conf.replaceAll("/var/log/chushpany", dir));
  const nginx = spawn("nginx", ["-e", `${dir}/error.log`, "-c", `${dir}/nginx.conf`], { stdio: "inherit" });
  const send = (body, method = "POST") => fetch("http://127.0.0.1:7716/crash", { method, body }).then((r) => r.status);
  try {
    for (let i = 0; i < 50 && !existsSync(`${dir}/pid`); i++) await new Promise((r) => setTimeout(r, 100));
    const report = JSON.stringify({ why: "crash", panic: 'беда "в кавычках"\n\u001b[31m' });
    assert.equal(await send(report), 204);
    assert.equal(await send(undefined, "GET"), 403);
    assert.equal(await send("x".repeat(70_000)), 413);
    const many = await Promise.all(Array.from({ length: 30 }, () => send("x")));
    assert.ok(many.includes(503) && many.includes(204), many.join());
    const lines = readFileSync(log, "utf8").trim().split("\n").map((l) => JSON.parse(l));
    assert.equal(lines[0].body, report);
    // отбитое не занимает диск
    assert.equal(lines.length, 1 + many.filter((s) => s === 204).length);
    assert.ok(!readFileSync(log, "utf8").includes("127.0.0.1"));
  } finally { nginx.kill(); }
});
