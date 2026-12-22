// Графика для игры из дизайна: docs/design → assets/art. Игра встраивает assets/art в бинарник (build.rs).
// Запуск (нужен sharp): NODE_PATH=путь/к/node_modules node tools/art.cjs
// С --costumes собирает только надетые шапки и Каргу с ключом.
// Атласы чушпанов и реквизита — 75 % (ячейка 240 px), афиши и фоны как есть, SVG растрируются.
const sharp = require('sharp');
const fs = require('fs');
const path = require('path');

const root = path.join(__dirname, '..');
const src = (...p) => path.join(root, 'docs/design', ...p);
const out = (...p) => path.join(root, 'assets/art', ...p);
const webp = { quality: 88, alphaQuality: 92, effort: 6 };
// вектор — без потерь: те же пиксели, что в PNG, на треть легче
const lossless = { lossless: true, quality: 100, effort: 6, exact: true };

async function resize(from, to, w, h) {
  fs.mkdirSync(path.dirname(to), { recursive: true });
  await sharp(from).resize(w, h, { kernel: 'lanczos3' }).webp(webp).toFile(to);
}

async function svg(svgText, to, w, h) {
  fs.mkdirSync(path.dirname(to), { recursive: true });
  await sharp(Buffer.from(svgText), { density: 300 }).resize(w, h, { fit: 'fill' }).webp(lossless).toFile(to);
}

// Игровые слои в координатах исходного листа 4×3. В wardrobe предметы остаются целыми.
function atlasSvg(content, cell = 320) {
  return Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="960" height="720"
    viewBox="0 0 ${4 * cell} ${3 * cell}">${content}</svg>`);
}

async function hats() {
  // Дальнее ухо и ручка ведра уходят за голову (ячейки 8 и 11).
  // У шапки и пилотки виден только передний край, без изнанки.
  const front = atlasSvg(`
    <path d="M0 0H320V145L143 159L130 234L95 320H0Z"/>
    <rect x="320" width="640" height="320"/>
    <path transform="translate(960 0)" d="M0 0H320V216L261 209Q160 243 59 209L0 216Z"/>
    <rect y="320" width="320" height="320"/>
    <path transform="translate(320 320)" d="M0 0H320V285L275 291Q221 244 53 292L0 320Z"/>
    <path transform="translate(640 320)" d="M0 0H320V251L257 234L210 237L35 281H0Z"/>`);
  const source = await sharp(src('art/props/wardrobe.webp')).resize(960, 720).png().toBuffer();
  const back = await sharp(source).composite([{ input: front, blend: 'dest-out' }]).png().toBuffer();
  const layers = [{ input: front, blend: 'dest-in' }];
  for (const left of [0, 720]) {
    const input = await sharp(back).extract({ left, top: 0, width: 240, height: 240 }).png().toBuffer();
    layers.push({ input, left, top: 480 });
  }
  await sharp(source).composite(layers).webp(webp).toFile(out('props/hats.webp'));
}

// Дужка ключа на кончике клюва Карги, в координатах игровых кадров. Во сне ключа нет.
function keyHooks() {
  const links = [
    [186, 92, 192, 80], [180, 89, 185, 77], [155, 88, 158, 78], [123, 113, 121, 97],
    [204, 116, 210, 105], [196, 123, 201, 113], [196, 113, 201, 103], [200, 111, 205, 101],
    [201, 120, 206, 109], [196, 119, 202, 107], [162, 81, 165, 70],
  ];
  return atlasSvg(links.map(([x, y, b, t], i) => `
    <g transform="translate(${i % 4 * 240} ${Math.floor(i / 4) * 240})" fill="none" stroke-linecap="round">
      <path d="M${x} ${y}L${b} ${t}q2 -4 5 1" stroke="#211a18" stroke-width="5.6"/>
      <path d="M${x - 1} ${y + 2}L${b} ${t}q2 -4 5 1" stroke="#efc54b" stroke-width="2.8"/>
    </g>`).join(''), 240);
}

(async () => {
  fs.mkdirSync(out('cast'), { recursive: true });
  fs.mkdirSync(out('props'), { recursive: true });
  await sharp(src('art/cast/vorona.webp')).resize(960, 720).composite([{ input: keyHooks() }]).webp(webp).toFile(out('cast/vorona.webp'));
  await hats();
  if (process.argv.includes('--costumes')) return;
  for (const f of fs.readdirSync(src('art/cast'))) {
    if (f !== 'vorona.webp') await resize(src('art/cast', f), out('cast', f), 960, 720);
  }
  for (const f of fs.readdirSync(src('art/props'))) await resize(src('art/props', f), out('props', f), 960, 720);
  await resize(src('art/cast.webp'), out('portraits0.webp'), 1152, 768);
  await resize(src('art/more.webp'), out('portraits1.webp'), 1152, 768);
  // Первая строка — исходные четыре товара, дальше — 4×4 в порядке ShopItem.
  const goods = await sharp(src('art/goods.webp')).resize(720, 720).png().toBuffer();
  const tiles = await Promise.all([0, 1, 2, 3].map(async i => ({
    input: await sharp(goods).extract({ left: i % 2 * 360, top: Math.floor(i / 2) * 360, width: 360, height: 360 }).png().toBuffer(),
    left: i * 360, top: 0,
  })));
  await sharp(src('art/goods-extra.webp')).extend({ top: 360, background: '#00000000' })
    .composite(tiles).webp(webp).toFile(out('goods.webp'));

  // афиши: 17 отдельных и три первые из общего листа (границы ≈ 0, 591, 1183, 1774, запас 2 px внутрь)
  for (const f of fs.readdirSync(src('art/posters'))) await resize(src('art/posters', f), out('posters', f), 576, 864);
  const tri = [['luzha', 0, 591], ['vyshibaly', 591, 1183], ['petarda', 1183, 1774]];
  for (const [key, a, b] of tri) {
    await sharp(src('art/posters.webp')).extract({ left: a + 2, top: 2, width: b - a - 4, height: 883 })
      .resize(576, 864, { fit: 'cover' }).webp(webp).toFile(out('posters', key + '.webp'));
  }

  // фоны 1672×941 — как есть
  fs.mkdirSync(out('maps'), { recursive: true });
  for (const f of fs.readdirSync(src('art/maps'))) fs.copyFileSync(src('art/maps', f), out('maps', f));
  for (const [from, to] of [['yard', 'vyshibaly'], ['square', 'petarda'], ['cover', 'cover'], ['cellar', 'cellar'], ['roof', 'roof']]) {
    fs.copyFileSync(src('art', from + '.webp'), out('maps', to + '.webp'));
  }

  // Векторный реквизит с привязками к координатам игровых объектов.
  for (const name of ['rope', 'hill', 'goal', 'ticket']) {
    await sharp(path.join(__dirname, 'art', name + '.svg')).webp(lossless).toFile(out(name + '.webp'));
  }

  // Плакат окна: зерно и рваная кромка запекаются один раз.
  await sharp(src('art/panel.svg')).webp({ ...webp, quality: 90 }).toFile(out('panel.webp'));

  // знак игры
  await svg(fs.readFileSync(src('art/wordmark.svg'), 'utf8'), out('wordmark.webp'), 1164, 333);
  // метки ларька: 20 по 32 → 20 по 96
  await svg(fs.readFileSync(src('art/badges.svg'), 'utf8'), out('badges.webp'), 384, 480);

  // мазок кисти под активной строкой: маска из style.css
  const css = fs.readFileSync(src('style.css'), 'utf8');
  const mask = decodeURIComponent(css.match(/mask:url\("data:image\/svg\+xml,([^"]+)"\)/)[1]);
  await svg(mask, out('brush.webp'), 1000, 180);

  // пиктограммы из <defs> демо: белые 64 px в ряд, порядок = ui::Icon
  const html = fs.readFileSync(path.join(root, 'docs/DESIGN.html'), 'utf8');
  const defs = html.match(/<defs>([\s\S]*?)<\/defs>/)[1];
  const icons = ['star', 'cap', 'play', 'solo', 'people', 'book', 'gear', 'next', 'back', 'check', 'close', 'audio',
    'mute', 'full', 'pause', 'skull', 'duel', 'teams', 'heart', 'clock', 'menu', 'copy'];
  const n = icons.length;
  const strip = `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 ${n * 24} 24"><defs>${defs}</defs>` +
    icons.map((id, i) => `<use href="#${id}" x="${i * 24}" width="24" height="24" fill="#fff"/>`).join('') + '</svg>';
  await svg(strip, out('icons.webp'), n * 64, 64);
  console.log('готово:', out());
})();
