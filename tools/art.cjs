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

// Ключ Карги. На исходном листе он нарисован перед клювом и ни на чём не висит: стираем его вместе с тушью,
// дорисовываем под ним кончик клюва, на клюв надеваем колечко, а ключ вешаем вниз. Во сне ключа нет.
// Координаты — ячейка 320: что стереть; верх и низ клюва у стёртого места, кончик; наклон ключа;
// [где под ключом была не пустота, а чёрные перья].
const KEYS = [
  { box: [207, 112, 270, 176], beak: [[210, 152], [210, 163], [231, 168]], swing: 4 },
  { box: [205, 108, 262, 170], beak: [[204, 153], [211, 163], [229, 166]], swing: -4, coat: '205,108 262,108 262,172 205,172' },
  { box: [176, 106, 226, 167], beak: [[176, 155], [186, 164], [198, 163]], swing: 16 },
  { box: [146, 140, 182, 197], beak: [[147, 192], [154, 200], [173, 179]], swing: -6, speck: [178, 185] },
  { box: [236, 144, 292, 203], beak: [[237, 179], [238, 189], [256, 195]], swing: 22 },
  { box: [226, 152, 280, 212], beak: [[227, 186], [227, 197], [244, 203]], swing: 14 },
  { box: [229, 140, 280, 191], beak: [[227, 173], [229, 185], [246, 189]], swing: 8 },
  { box: [234, 136, 286, 193], beak: [[233, 167], [234, 178], [251, 184]], swing: 22 },
  { box: [231, 147, 286, 206], beak: [[232, 182], [233, 193], [250, 199]], swing: 12 },
  { box: [229, 146, 277, 203], beak: [[229, 179], [230, 189], [247, 195]], swing: 6 },
  { box: [193, 98, 234, 154], beak: [[185, 155], [186, 164], [205, 167]], swing: -8, coat: '239,103 217,131 207,139 196,142 200,162 242,162' },
];
async function karga() {
  const file = src('art/cast/vorona.webp');
  const { data, info } = await sharp(file).ensureAlpha().raw().toBuffer({ resolveWithObject: true });
  const wipe = Buffer.alloc(info.width * info.height * 4);
  const at = (x, y) => (y * info.width + x) * 4;
  const cell = i => [i % 4 * 320, Math.floor(i / 4) * 320];
  KEYS.forEach(({ box, speck }, i) => {
    const [ox, oy] = cell(i);
    if (speck) for (let v = -4; v <= 4; v++) for (let u = -4; u <= 4; u++) wipe[at(ox + speck[0] + u, oy + speck[1] + v) + 3] = 255;
    for (let y = box[1]; y < box[3]; y++) for (let x = box[0]; x < box[2]; x++) {
      const p = at(ox + x, oy + y);
      // золото, а вокруг него — тушь
      if (data[p + 1] - data[p + 2] < 32 || data[p + 3] < 90) continue;
      for (let v = -5; v <= 5; v++) for (let u = -5; u <= 5; u++) {
        if (u * u + v * v < 27) wipe[at(ox + x + u, oy + y + v) + 3] = 255;
      }
    }
  });
  const raw = { raw: { width: info.width, height: info.height, channels: 4 } };
  const mask = await sharp(wipe, raw).png().toBuffer();
  const sheet = body => Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${info.width}" height="${info.height}">${body}</svg>`);
  const each = f => KEYS.map((k, i) => `<g transform="translate(${cell(i)})">${f(k)}</g>`).join('');
  const ink = '#1b1718';
  const coat = await sharp(sheet(each(k => k.coat ? `<polygon points="${k.coat}" fill="${ink}"/>` : '')))
    .composite([{ input: mask, blend: 'dest-in' }]).png().toBuffer();
  const keys = sheet(each(({ beak: [a, b, tip], swing }) => {
    const mid = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
    const on = k => [mid[0] + (tip[0] - mid[0]) * k, mid[1] + (tip[1] - mid[1]) * k];
    const [x, y] = on(0.5);
    const tilt = Math.atan2(tip[1] - mid[1], tip[0] - mid[0]) * 57.3;
    const ring = (sweep, w, c) => `<path d="M0 -7.5A3.6 7.5 0 0 ${sweep} 0 7.5" fill="none" stroke="${c}" stroke-width="${w}"/>`;
    const half = sweep => `<g transform="translate(${x} ${y}) rotate(${tilt})">${ring(sweep, 6.4, ink)}${ring(sweep, 2.8, '#efb92f')}</g>`;
    const key = (w, c) => `<g fill="none" stroke="${c}" stroke-width="${w}" stroke-linejoin="round" stroke-linecap="square">
      <circle cx="-4.2" cy="5" r="3.7"/><circle cx="4.2" cy="5" r="3.7"/><path d="M0 9V31M0 24.5H6.5M0 30.5H8.5"/></g>`;
    // к уцелевшему клюву — внахлёст
    const back = p => [p[0] - (tip[0] - mid[0]) * 0.25, p[1] - (tip[1] - mid[1]) * 0.25];
    const edge = `L${a}Q${on(0.6)[0] + 1} ${on(0.6)[1] - 6} ${tip}Q${on(0.5)[0]} ${on(0.5)[1] + 5} ${b}`;
    return `${half(0)}<path d="M${back(a)}${edge}L${back(b)}" fill="#8f8a8f"/>
      <path d="M${a}${edge}" fill="none" stroke="${ink}" stroke-width="4" stroke-linejoin="round"/>
      ${half(1)}
      <g transform="translate(${x} ${y + 7}) rotate(${swing})">${key(8.4, ink)}${key(3.6, '#efb92f')}</g>`;
  }));
  const clean = await sharp(file).ensureAlpha().composite([{ input: mask, blend: 'dest-out' }]).png().toBuffer();
  const whole = await sharp(clean).composite([{ input: coat }, { input: keys }]).png().toBuffer();
  await sharp(whole).resize(960, 720, { kernel: 'lanczos3' }).webp(webp).toFile(out('cast/vorona.webp'));
}

(async () => {
  fs.mkdirSync(out('cast'), { recursive: true });
  fs.mkdirSync(out('props'), { recursive: true });
  await karga();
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

  // плакаты выбора вида — как есть
  fs.mkdirSync(out('views'), { recursive: true });
  for (const f of fs.readdirSync(src('art/views'))) fs.copyFileSync(src('art/views', f), out('views', f));

  // фоны 1672×941 — как есть
  fs.mkdirSync(out('maps'), { recursive: true });
  for (const f of fs.readdirSync(src('art/maps'))) fs.copyFileSync(src('art/maps', f), out('maps', f));
  for (const [from, to] of [['yard', 'vyshibaly'], ['square', 'petarda'], ['cover', 'cover'], ['cellar', 'cellar'], ['roof', 'roof']]) {
    fs.copyFileSync(src('art', from + '.webp'), out('maps', to + '.webp'));
  }

  // Векторный реквизит с привязками к координатам игровых объектов.
  for (const name of ['rope', 'hill', 'goal', 'ticket', 'ticket3d']) {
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

  // пиктограммы из <defs> демо: 8 в ряд по 96 px, порядок = ui::Icon. Белые красит игра, цветные (check и всё от stick до behind) — как есть
  const html = fs.readFileSync(path.join(root, 'docs/DESIGN.html'), 'utf8');
  const defs = html.match(/<defs>([\s\S]*?)<\/defs>/)[1];
  const icons = ['star', 'cap', 'play', 'solo', 'people', 'book', 'gear', 'next', 'back', 'check', 'close', 'audio',
    'mute', 'full', 'pause', 'skull', 'duel', 'teams', 'heart', 'clock', 'menu', 'copy',
    'stick', 'dpad', 'arrow', 'undo', 'hanger', 'bolt', 'bulb', 'jump', 'ball', 'push', 'eye', 'behind', 'bot'];
  const strip = `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 192 ${Math.ceil(icons.length / 8) * 24}"><defs>${defs}</defs>` +
    icons.map((id, i) => `<use href="#${id}" x="${(i % 8) * 24}" y="${Math.floor(i / 8) * 24}" width="24" height="24" fill="#fff"/>`).join('') + '</svg>';
  await svg(strip, out('icons.webp'), 768, Math.ceil(icons.length / 8) * 96);

  // обрывок бумаги под подсказкой в подвале, с жёсткой тенью
  const torn = 'M2 8 20 1 46 7 86 2 128 7 172 1 212 6 236 2 233 28 238 52 232 72 238 88 200 92 158 87 112 92 70 88 30 92 6 87 9 62 2 40Z';
  await svg(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 244 98"><path d="${torn}" transform="translate(5 5)" fill="#091416"/><path d="${torn}" fill="#ffeac0"/></svg>`, out('scrap.webp'), 488, 196);
  console.log('готово:', out());
})();
