// Два выхода Trunk → одна страница. Автозапуск и preload обоих сразу скачали бы две игры.
import assert from 'node:assert/strict';
import { copyFileSync, readFileSync, writeFileSync } from 'node:fs';

const [gpu, gl] = process.argv.slice(2);
function bundle(dir) {
  const files = {};
  const links = [];
  let html = readFileSync(dir + '/index.html', 'utf8');
  html = html.replace(/<link\b[^>]*>/gi, tag => {
    const match = tag.match(/\bhref="\/(chushpany-[0-9a-f]+(?:_bg)?\.(js|wasm))"/);
    if (!match || !/\brel="(?:modulepreload|preload)"/.test(tag)) return tag;
    const [, name, ext] = match;
    assert(!files[ext], 'Duplicate Trunk entry');
    assert(/\bintegrity="sha384-[A-Za-z0-9+/=]+"/.test(tag), 'Missing Trunk integrity');
    links.push(tag);
    files[ext] = '/' + name;
    return '';
  });
  const module = html.match(/<script type="module">[\s\S]*?<\/script>/g);
  assert.equal(module?.length, 1);
  assert(files.js && files.wasm && module[0].includes(files.js) && module[0].includes(files.wasm));
  return { html, files, links, script: module[0] };
}

const a = bundle(gpu), b = bundle(gl);
assert.notEqual(a.files.wasm, b.files.wasm);
for (const file of Object.values(a.files)) {
  for (const suffix of ['', '.br']) copyFileSync(gpu + file + suffix, gl + file + suffix);
}
const launch = `<script type="module">await window.startGame(${JSON.stringify(a.files)}, ${JSON.stringify(b.files)});</script>`;
// publish-v2 проверяет SHA-384 по ссылкам Trunk. В template они не запускают загрузку.
const manifest = `<template>${[...a.links, ...b.links].join('')}</template>`;
writeFileSync(gl + '/index.html', b.html.replace(b.script, manifest + launch));
