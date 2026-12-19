// Графика для игры из дизайна: docs/design → assets/art. Игра встраивает assets/art в бинарник (src/assets.rs).
// Запуск (нужен sharp): NODE_PATH=путь/к/node_modules node tools/art.cjs
// Атласы чушпанов и реквизита — 75 % (ячейка 240 px), афиши и фоны как есть, SVG растрируются.
const sharp = require('sharp');
const fs = require('fs');
const path = require('path');

const root = path.join(__dirname, '..');
const src = (...p) => path.join(root, 'docs/design', ...p);
const out = (...p) => path.join(root, 'assets/art', ...p);
const webp = { quality: 88, alphaQuality: 92, effort: 6 };

async function resize(from, to, w, h) {
  fs.mkdirSync(path.dirname(to), { recursive: true });
  await sharp(from).resize(w, h, { kernel: 'lanczos3' }).webp(webp).toFile(to);
}

async function svg(svgText, to, w, h) {
  fs.mkdirSync(path.dirname(to), { recursive: true });
  await sharp(Buffer.from(svgText), { density: 300 }).resize(w, h, { fit: 'fill' }).png().toFile(to);
}

(async () => {
  for (const f of fs.readdirSync(src('art/cast'))) await resize(src('art/cast', f), out('cast', f), 960, 720);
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
    await sharp(path.join(__dirname, 'art', name + '.svg')).png().toFile(out(name + '.png'));
  }

  // Плакат окна: зерно и рваная кромка запекаются один раз.
  await sharp(src('art/panel.svg')).webp({ ...webp, quality: 90 }).toFile(out('panel.webp'));

  // знак игры
  await svg(fs.readFileSync(src('art/wordmark.svg'), 'utf8'), out('wordmark.png'), 1164, 333);
  // метки ларька: 20 по 32 → 20 по 96
  await svg(fs.readFileSync(src('art/badges.svg'), 'utf8'), out('badges.png'), 384, 480);

  // мазок кисти под активной строкой: маска из style.css
  const css = fs.readFileSync(src('style.css'), 'utf8');
  const mask = decodeURIComponent(css.match(/mask:url\("data:image\/svg\+xml,([^"]+)"\)/)[1]);
  await svg(mask, out('brush.png'), 1000, 180);

  // пиктограммы из <defs> демо: белые 64 px в ряд, порядок = ui::Icon
  const html = fs.readFileSync(path.join(root, 'docs/DESIGN.html'), 'utf8');
  const defs = html.match(/<defs>([\s\S]*?)<\/defs>/)[1];
  const icons = ['star', 'cap', 'play', 'solo', 'people', 'book', 'gear', 'next', 'back', 'check', 'close', 'audio',
    'mute', 'full', 'pause', 'skull', 'duel', 'teams', 'heart', 'clock', 'menu'];
  const n = icons.length;
  const strip = `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 ${n * 24} 24"><defs>${defs}</defs>` +
    icons.map((id, i) => `<use href="#${id}" x="${i * 24}" width="24" height="24" fill="#fff"/>`).join('') + '</svg>';
  await svg(strip, out('icons.png'), n * 64, 64);
  console.log('готово:', out());
})();
