// Рисунки «Жигулей»: развёртка машины, спидометр, стрелка. Рисует браузер (zhiguli.html), отсюда они ложатся в assets/art.
// Запуск (нужен sharp): NODE_PATH=путь/к/node_modules node tools/zhiguli.cjs, открыть http://127.0.0.1:8077
const http = require('http');
const fs = require('fs');
const path = require('path');
const sharp = require('sharp');

const root = path.join(__dirname, '..', 'assets');
http.createServer((req, res) => {
  const url = new URL(req.url, 'http://x');
  if (req.method === 'POST') {
    const parts = [];
    req.on('data', d => parts.push(d)).on('end', async () => {
      const [name, width, height] = ['name', 'w', 'h'].map(k => url.searchParams.get(k));
      const file = path.join(root, 'art', path.basename(name) + '.webp');
      await sharp(Buffer.concat(parts), { raw: { width: +width, height: +height, channels: 4 } }).webp({ quality: 90, alphaQuality: 100, effort: 6 }).toFile(file);
      res.end(`${name} ${Math.round(fs.statSync(file).size / 1024)} КБ`);
    });
    return;
  }
  const font = url.pathname.startsWith('/fonts/') && path.join(root, 'fonts', path.basename(url.pathname));
  res.setHeader('content-type', font ? 'font/ttf' : 'text/html; charset=utf-8');
  fs.createReadStream(font || path.join(__dirname, 'zhiguli.html')).on('error', () => res.writeHead(404).end()).pipe(res);
}).listen(8077, '127.0.0.1');
