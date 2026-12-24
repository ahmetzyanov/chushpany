# Мастерская двора

[Дизайн игры](../../DESIGN.md) · [Каталог](../DESIGN.html#kit) · [Иллюстрации](art/)

## Вторая серия

[Запросы ImageGen и ссылки на каждый лист](PROMPTS.md) · [Привязки фигур](costumes.js) · [Расстановка предметов](arena.js)

Файлы открываются без сервера. Ключи фигур совпадают с `CHARACTERS`, имена площадок и афиш — с `GameInfo.key`. Порядок голосования в демо начинается с первой тройки. Он не задаёт индексы игр в Rust.

| Каталог | Размер | Состав |
| --- | --- | --- |
| [cast/](art/cast/) | 12 листов 1280 × 960 | Один чушпан на лист. 4 × 3 прозрачные ячейки по 320 px. Центр опоры (160, 307). |
| [maps/](art/maps/) | 19 фонов 1672 × 941 | 17 новых площадок и два независимых слоя «Лужи» — [вода](art/maps/flood.webp) и [суша](art/maps/island.webp). |
| [posters/](art/posters/) | 18 афиш 576 × 864 | 17 испытаний и [рассвет](art/posters/victory.webp). Рисунки без подписей, с обрезанными краями соседних панелей. |
| [views/](art/views/) | 2 плаката 836 × 558 | Выбор вида в играх в объёме: от третьего лица и от первого. Одна пара на все игры. |
| [props/](art/props/) | 10 листов 1280 × 960 | 120 ячеек по 320 × 320. Точка привязки отдельного предмета в центре ячейки. |
| [goods-extra.webp](art/goods-extra.webp) | 1440 × 1440 | 16 иллюстраций полки по 360 px. В игре идут после четырёх из [goods.webp](art/goods.webp). |
| [badges.svg](art/badges.svg) | 128 × 160 | 20 упрощённых меток ларька по 32 px в том же порядке. |
| [audio/](audio/) | 32 кГц | 16 эффектов WAV и три темы MP3 из [синтезатора игры](../../src/synth.rs). В UI-ките можно прослушать каждую отдельно. |

Первые три афиши лежат в [posters.webp](art/posters.webp) в порядке «Лужа», «Вышибалы», «Петарда». Их фоны — [water](art/water.webp), [yard](art/yard.webp) и [square](art/square.webp) с [зимним вариантом](art/plaza.webp). В матче «Лужи» маска демо накладывает сушу поверх воды. Для игры контур даёт симуляция.

### Кадры чушпана

Ряды и столбцы нумеруются с нуля. Индекс кадра равен `4 × ряд + столбец`. Вокруг силуэтов оставлены прозрачные поля. При переносе в движок не обрезать их повторно без пересчёта привязок.

| Ряд | 0 | 1 | 2 | 3 |
| --- | --- | --- | --- | --- |
| 0 | Idle | Carry, лапы без груза | Fail, потеря равновесия | Fail, приземление |
| 1 | Run 1 | Run 2 | Run 3 | Run 4 |
| 2 | Run 5 | Run 6 | Win | Sleep |

В [costumes.js](costumes.js) поле `head` хранит по одной тройке на кадр. Первые две координаты даны в процентах ячейки от верхнего левого угла. Третья — наклон в градусах по часовой стрелке, по умолчанию 0. `hands` задаёт опоры Carry. У Висяка край шапки в Sleep развёрнут на 180°. Состояние Hidden скрывает всю фигуру. След поражения накладывается отдельно.

### Реквизит

| Лист | Верхний ряд | Средний ряд | Нижний ряд |
| --- | --- | --- | --- |
| [wardrobe](art/props/wardrobe.webp) | Ушанка, восьмиклинка, кепка, ведро | Корона, помпон, кулёк, крышечка | Кожура, ведро со знаком, банка, кража |
| [street](art/props/street.webp) | Мусоровоз, бак, скамья, блок | Гараж, диван, форточка, колбаса | Мангал, будка, куст, ящик |
| [actors2](art/props/actors2.webp) | Палыч спиной, поворот, лицом, совок | Сторожевой пёс в трёх позах, сосиска | Два взмаха голубя, кошка, ёж |
| [field](art/props/field.webp) | Магнитола, табуретка, петарда, мяч | Песок, лужа, канат, скакалка | Домофон, ягода, гроздь, жук |
| [garden](art/props/garden.webp) | Нора, холмик, крот, золотой крот | Молоток, мел, бордюр, ларёк | Водяной пистолет, банка, тёмное и светлое окно |
| [teams](art/props/teams.webp) | Четыре командные миски | Повреждённые бак, скамья, блок, гараж | Арматура, флажок, платформа, шина |
| [rigging](art/props/rigging.webp) | Четыре коврика к мискам | Крюк, кольцо, карабин, метла | Две позы в форточке, прощальный взмах, лапа ловца |
| [signals](art/props/signals.webp) | Обломки четырёх укрытий | Взгляд, закрытый глаз, ворчание, тревога | Стрелка, свисток, звонок, опасность |
| [traces](art/props/traces.webp) | Фантики, перья, корка, чёрные перья | Тина, кожура, кетчуп, паутина | Шерсть, репей, пыль, разбитые очки |
| [fx](art/props/fx.webp) | Искра, всплеск, пыль, клякса | Взрыв, шлейф, песок, трещина | Рябь, звёздочки, дым, грязь |

## Первая серия

Набор собран встроенным ImageGen. Ниже приведены исходные запросы для этой версии. Сами запросы задают художественную задачу, при следующей генерации внешний вид меняется. Для новых листов прикладывать одобренный портрет и игровой силуэт как образцы. Сверять форму ушей, цвет хвоста, направление полосок на костюме и постановку лап. Макеты фонов требуют разделения на слои перед интеграцией.

### Как читать файлы

Веб-версии сохранены локально. Листы с альфа-каналом разложены по равным ячейкам. Нумерация слева направо, сверху вниз. Для экспорта с линейной фильтрацией дублировать крайние пиксели из каждой ячейки в отдельное поле.

| Файл | Размер и сетка | Содержимое |
| --- | --- | --- |
| cover, cellar, water, yard, square, plaza, roof | 1672 × 941 | Широкая иллюстрация без интерфейса |
| cast, more | 1536 × 1024, 3 × 2 | Ячейка 512 × 512. Порядок `CHARACTERS` из art_data.rs |
| actors | 1600 × 1200, 4 × 3 | Ячейка 400 × 400. Общая линия ног около y = 390. По одному рисунку на чушпана |
| poses | 1680 × 896, 3 × 2 | Ячейка 560 × 448. Idle, Run, Carry, Fail, Win, Sleep. Это отдельные ключевые позы |
| goods | 1440 × 1440, 2 × 2 | Ячейка 720 × 720. Кожура, ведро, «Бодрячок», «Стырить» |
| posters | 1774 × 887 | Три плаката в один ряд. Границы по X примерно 0, 591, 1183 и 1774. При нарезке оставить запас в 2 px внутрь |
| wordmark.svg, noise.svg | Вектор и повторяемая фактура | Рисованный логотип и зерно. Кисть — встроенная SVG-маска в style.css. Пиктограммы находятся в DESIGN.html |

Для новой карты сначала сделать чёрно-белый эскиз. Сверить его с игровой геометрией и поставить на поле десять фигур. После этого добавлять цвет и детали. Сезонный рисунок должен сохранять расположение активных зон.

### Лицензии гарнитур

В комплекте [Russo One](fonts/RussoOne.ttf) и [Golos Text](fonts/GolosText.ttf) из коллекции Google Fonts. Рядом с файлами сохранены оригинальные условия [Russo One OFL](fonts/RussoOne-OFL.txt) и [Golos Text OFL](fonts/GolosText-OFL.txt).

## Запросы для иллюстраций

### [Меню](art/cover.webp)

Original landscape 16:9 full-bleed illustrated key art for a mischievous Eastern European multiplayer
courtyard party game. An absolutely spectacular graphic title-screen BACKGROUND painting with NO lettering or
UI. On the RIGHT side only: a single enormous, instantly iconic cartoon streetwise RACCOON, in three-quarter
profile facing left, with a flat tweed newsboy cap tilted over his eyes, cream-gray fur with a black eye mask,
golden squinting eyes, very expressive arched eyebrows, a wry impish toothy grin, dark petrol teal vintage
running tracksuit jacket with two ivory stripes down shoulder and sleeves, a rusty vermilion red bandana. He
is cockily flipping a small, bright gold-yellow serrated beer bottle cap in the air above his upturned black
paw at chest level, printed black star on cap, two sharp comic glints and curved flick marks. Dynamic, chunky
silhouette. Waist-up crop by lower edge, his face centered at x=74%, y=39%, raised paw at x=59%, bottle cap at
x=56%, y=47%. A huge perfectly graphic saturated burnt tangerine orange circular moon behind his head,
occupying the upper right. Scene behind: a moody nocturnal post-Soviet panel-block courtyard, silhouetted
crooked TV antennas, a few sagging wires with perched pigeons, ramshackle garages, distant slabs of concrete
apartments and scattered golden lit windows at odd angles, pools of cold teal light, black foreground shadows.
Left 46% is deliberately quiet dark near-black petrol ink with atmospheric silhouettes of buildings and very
few faint window lights, ample low contrast empty space for future menu, no character intrudes. Art direction:
gorgeous crafted 1950s European poster and modern indie 2D game key art. Bold angular shapes, lively sharp
hand-inked comic outlines with carved tufts of fur, subtly imperfect off-register print, dry brush,
crosshatched halftone screen-print shadows on old paper. Restrained palette of midnight petrol blue-black,
faded blue teal, parchment cream, sunset orange and amber. Cinematic chiaroscuro, confident stylized graphic
shapes, not realistic, not a 3d render, not anime, not cute chibi. NOT a photo. Right-weighted composition.
Full artwork straight to the edges. No words, no lettering, no logos, no UI or borders, no other main
figures.

### [Подвал](art/cellar.webp)

Full bleed wide 16:9 2D illustrated playable game environment. A mischievous secret clubhouse in the basement
of a post-Soviet apartment block at night. Side-on cutaway view like an arcade beat-'em-up game from a raised
camera. The top half is the back wall, the bottom half is entirely empty worn blue-green concrete floor to
play on. On the back wall from left to right: a huge rusty heating pipe with red valves, a battered red sofa
with football on floor, cracked retro wall mirror, Soviet mint-green refrigerator covered with magnets, a
homemade blackboard with chalk tic-tac-toe and scribbles, and an open heavy metal door on the far right with
steps leading up, casting long inviting golden light onto the blue floor. Low concrete beams and pipes
overhead. One amber caged light bulb hangs above the sofa. A string with mismatched laundry and a small high
window. Flaking paint, old brick. Warm pools of amber light, cool corners. Low value contrast in center
foreground, just some faint chalk doodles on ground. Atmospheric anticipation. No people, no animals, keep
foreground free for game sprites. Art direction: beautiful graphic contemporary indie 2D game art meets
Eastern European mid-century printed posters. Sharp, bold angular silhouettes, confident dark carved flat ink
shadows, expressive shapes, creamy parchment highlights, distressed ink and coarse halftones, painterly
silkscreen details. Limited palette of blackened midnight petrol, warm amber, burnt tangerine, desaturated
teal and cream. No writing, no numerals, no labels, no watermarks, no UI.

### [За гаражами](art/yard.webp)

Create a 16:9 wide full-bleed hand-painted 2D game environment background for a side-on slightly top-down
multiplayer action brawler stage in a nocturnal post-Soviet concrete apartment courtyard. No characters or
animals, no HUD, no typography, no logos. Compose as playable stage art, NOT a perspective street scene. An
uninterrupted broad FLAT open teal-blue dark asphalt playground takes up all of the BOTTOM 65% of the image,
beginning at y=35%. Flat matte faded blue green asphalt empty and quiet, scattered muted worn chalk traces of
hopscotch and scuffed chalk soccer pitch lines, fine cracks and light printed stipple, restrained oblique
patches of street light, open in the entire center and lower 65%, unobstructed for many characters. Along the
TOP 35% of the frame: straight horizontal row of colorful dark corrugated rusty red and dark teal Soviet
garages with padlocks and peeling posters at ground level, a dumpster and a couple of tires on the far edges,
golden yellow streetlamp left and one on right. Just behind them the facades of post-Soviet brutalist concrete
apartment buildings with balconies, scattered lit up amber yellow windows, TV antennas, faint silhouette of
trees, drooping overhead cables, a narrow strip of deep petrol blue night sky. Short, graphic silhouettes,
little detail in the darker apartment blocks. View down at the playground from above, as in a beat-em-up video
game, orthographic, no vanishing point, no road. Dramatic screenprinted noir lighting. High-end original indie
game background art inspired by 1950s Eastern European silkscreen advertising, large bold angular hand-inked
shapes, dark carved shadows, faded halftone, gritty dry-brushed details. Midnight blue-black at edges and
buildings, deep petrol blue asphalt, desaturated teal, burnt orange and cream glints of light. Restrained
contrast so sprites will stand out against it. Muted, atmospheric. No people or creatures, no cars, no
equipment in play area, no vehicles, no fence in front, no text. Artwork extends to edges.

### [Лужа](art/water.webp)

Original beautiful 16:9 wide two-dimensional top-down video game arena illustrated plate. Bird's-eye view
straight DOWN at the cracked old courtyard asphalt of a Soviet apartment block right after a rainstorm at
night. Nearly the entire scene is flooded with a big dark petrol blue and indigo puddle except for ONE very
large irregular oval dry patch of ochre warm gray asphalt in the middle, like an island. The dry oval is
centered at x50% y54% and occupies 64% width and 70% height, clear and open, flat and understated, a few faint
chalk hopscotch squares and scuffs on it. The wobbly edge joining dirty blue rainwater and dry asphalt is
graphic and high-contrast with a sharp cream and teal line of reflected light. In the rainwater around all
edges, echoing rings of rain and shimmering reflected golden street lamps and upside-down dark shapes of block
apartment buildings with golden windows. Floating autumn leaves, one or two discarded beer caps. Composition
is a large neutral middle oval play space and dark blue periphery with warm amber window reflections, NO
actual buildings above ground, no sky, no grass, no ocean, no landscape, no people, no animals, no writing, no
UI. Graphic contemporary indie game art inspired by 1950s Eastern European silkscreen advertising posters,
bold inked shapes, dry brush edges and subtle off-register grain, vintage halftone texture. Limited warm amber
and cold deep teal, blue black ink palette. No border.

### [У качелей](art/square.webp)

Landscape 16:9 full bleed 2D top-down party videogame stage art. Camera looks DOWN at the large mid-blue
tarmac of a small post-Soviet courtyard on a warm summer night. Dark teal asphalt slightly lighter in the
center, with well-defined curb stones, clumps of dark grass, a couple of tiny weeds and birch leaves near the
edges. A couple of spent firecracker tubes, tiny dissipating sparks and discarded firework papers close to
outer edges ONLY. Some faded chalk doodles of stars and a sun. A crooked string of tiny glowing amber festoon
bulbs and colorful triangular pennants across just the upper edge. Far corners show a few stylized leafy
trees, an old wooden bench and just a single empty swing seat on the edge only. The middle 85 percent is open
and completely flat with little detail or contrast. Very clearly a big open dark blue space of faded blue
slate asphalt, no large object in the center. Cold petrol and ultramarine ambient light, small pools of amber
light in corners. Bird's eye composition, no horizon, no buildings, no people or animals. Art direction:
beautiful graphic contemporary indie 2D game art meets Eastern European mid-century printed posters. Sharp,
bold angular silhouettes, confident dark carved flat ink shadows, expressive shapes, creamy parchment
highlights, distressed ink and coarse halftones, painterly silkscreen details. Limited palette of blackened
midnight petrol, warm amber, burnt tangerine, desaturated teal and cream. No writing, no numerals, no labels,
no watermarks, no UI.

### [У качелей зимой](art/plaza.webp)

Landscape 16:9 full bleed 2D top-down party videogame stage art. Camera looks DOWN at the large mid-blue
tarmac of a small post-Soviet courtyard at midnight in winter. Snow shoveled in low piles along the far edges
of the dark slate asphalt. A couple of spent firecracker tubes, tiny dissipating sparks and discarded firework
papers close to outer edges ONLY. Some faint chalk graffiti stars and rubbed-out chalk marks near corners. A
festive string of tiny colored bulbs across just the upper edge. Far corners show a few stylized evergreen
branches laden with snow, a bench and just a single rusty swing seat at the edge only. The middle 85 percent
is open and completely flat with little detail or contrast. Very clearly a big open dark blue space of
shoveled bare asphalt, no large object in the center. Cold petrol and ultramarine ambient light, small pools
of amber light in corners. Bird's eye composition, no horizon, no buildings, no people or animals. Art
direction: beautiful graphic contemporary indie 2D game art meets Eastern European mid-century printed
posters. Sharp, bold angular silhouettes, confident dark carved flat ink shadows, expressive shapes, creamy
parchment highlights, distressed ink and coarse halftones, painterly silkscreen details. Limited palette of
blackened midnight petrol, warm amber, burnt tangerine, desaturated teal and cream. No writing, no numerals,
no labels, no watermarks, no UI.

### [Рассвет](art/roof.webp)

Original 16:9 wide full-bleed illustrated environment background for a 2D multiplayer party game, without
characters. Rooftop of a long slab of Soviet garages with tarred roofing in a big Soviet apartment courtyard
at dawn. The bottom 60% of the image is empty flat dark muted maroon textured rooftop floor, a few strips of
peeling pitch, seams, elongated dramatic amber sunlight patches, and some scattered beer bottle caps, open and
quiet composition for future sprites. A low horizontal thin brick roof edge runs across at y=40%. The top 40%
is a stunning panoramic skyline of angular dark silhouettes of Soviet concrete panel apartment blocks with
balconies, spindly TV antennas, trailing telephone wires, scattered windows, faint silhouette of pigeons, a
giant graphic tangerine rising sun at upper center on a blazing yellow-orange dawn sky and a wisp of peach
cloud. Garages viewed from slightly above. Just a couple of discarded wooden crates and an empty bottle at the
far edge of frame only, no clutter in the center. Mood: triumphant and mischievous end of a sleepless night.
Bold dark inky shadows, gorgeous painterly mid-century Eastern European graphic propaganda screenprint meets
expressive contemporary indie game key art, sharp angular shapes, rich imperfect screenprint grain and
halftone. Very restrained palette of blue black, faded aubergine, rusty vermilion, warm orange, yolk gold and
cream. No lettering, labels, typography, UI or borders. No people, no animals in foreground.

### [Портреты 01–06](art/cast.webp)

Landscape 3:2 perfectly regular 3-column by 2-row CONTACT SHEET of six illustrated character selection
portraits for a high-quality humorous street-animal party game set in a former Soviet apartment block
courtyard. Fill the canvas exactly with six EQUAL square cells. Each cell is full-bleed square art, no
gutters, no frames, no lettering, no numerals, no labels and no UI. Each character's head is centered,
including all ears and hat, big and readable at thumbnail size, in a heroic shoulders-up 3/4 pose. All SIX
distinct, mischievous cartoon animal hooligans in matching illustration style. Top row left to right: 1) sharp
sly GRAY RACCOON, black eye mask, cream cheek tufts, brown flat newsboy cap, wry toothy smile, red bandana,
petrol vintage tracksuit, on burnt orange background. 2) a stocky slate blue urban PIGEON, orange eyes,
iridescent teal neck, puzzled and proud, on a dusty mustard yellow background. 3) a gray-brown pointy RAT with
round pink ears and buckteeth, thin mustache-like whiskers, scheming, on faded turquoise background. Bottom
row left to right: 4) a sleek jet black CROW, long black beak and devious raised eyebrow holding a shiny
stolen key in her beak, on faded brick vermilion background. 5) a grumpy stocky olive-green TOAD with bulbous
yellow eyes and thick chin looking unimpressed on straw yellow background. 6) A silly scrawny white-faced
OPOSSUM with round black ears, pink nose and tongue hanging out, on a desaturated turquoise background. No
humans. Art direction: gritty yet playful classic midcentury propaganda screenprint meets expressive
contemporary indie game character art. Bold angular silhouettes, exaggerated distinct shapes, highlights and
deep midnight petrol black inky carved shadows, creamy parchment rim light, lively sharp hand-inked comic
outlines, visible screenprint grain, subtle halftones and dry brush edges, flat limited palette. Pure graphic
poses with depth, not realistic, no anime, no 3D, no rounded vector emoji. Keep all cells exactly equal sized,
edge-to-edge, no margins, no text.

### [Портреты 07–12](art/more.webp)

Landscape 3:2 perfectly regular 3-column by 2-row CONTACT SHEET of six illustrated character selection
portraits for a high-quality humorous street-animal party game set in a former Soviet apartment block
courtyard. Fill the canvas exactly with six EQUAL square cells. Each cell is full-bleed square art, no
gutters, no frames, no lettering, no numerals, no labels and no UI. Each character's head is centered,
including all ears and hat, big and readable at thumbnail size, in a heroic shoulders-up 3/4 pose. All SIX
distinct, mischievous cartoon animal hooligans in matching illustration style. Top row left to right: 1) loud
white and pale gray SEAGULL with a huge orange beak wide open shouting, on faded orange vermilion background.
2) a small upside-down furry dark chocolate BAT with giant triangular pink ears folded up into its cape, on
faded turquoise background. 3) a sly RED FOX with cream cheeks, sharp ears and a knowing smile in a blue denim
jacket, on dusty yellow background. Bottom row left to right: 4) a stocky tan and white floppy-eared scruffy
street DOG with one eye patch of brown fur and red spiked collar, cheerful, on faded turquoise background. 5)
a pale fuzzy off-white MOTH with plump ruff, slim feathery antennae and big dark black eyes on a rusty
vermilion-red background. 6) A bewildered black furry MOLE, with a huge pink snout and round thick spectacles,
on a desaturated mustard yellow background. No humans. Art direction: gritty yet playful classic midcentury
propaganda screenprint meets expressive contemporary indie game character art. Bold angular silhouettes,
exaggerated distinct shapes, highlights and deep midnight petrol black inky carved shadows, creamy parchment
rim light, lively sharp hand-inked comic outlines, visible screenprint grain, subtle halftones and dry brush
edges, flat limited palette. Pure graphic poses with depth, not realistic, no anime, no 3D, no rounded vector
emoji. Keep all cells exactly equal sized, edge-to-edge, no margins, no text.

### [Фигуры для поля](art/actors.webp)

Прозрачный фон.

Transparent PNG game sprite sheet in a square canvas, THREE rows of FOUR evenly spaced isolated separate
cartoon animal characters, 12 total, equal invisible square cells, regular grid. NO background, only
transparent alpha. Consistent small full-body squat playable character designs for a street brawl party video
game. Same style as hand-inked 1950s Eastern European cartoon screenprinted posters: strong near-black
contours, bold angular blocks of shade, flat colors, chunky heads about 60 percent of the body, short stubby
legs, expressive faces, mischievous and cocky urban street animals, no humans. All characters are standing in
a springy confident ready-for-mischief pose facing 3/4 to the right, feet on one ground line per row. Keep
their legs visible. Each entire silhouette including tails and ears MUST be inside its cell with space
between, no cropping, no overlap, no shadows, no border, no text. Sequence important! TOP ROW left to right: 1
gray RACCOON with a striped tail, sly black eye mask, tan flat tweed newsboy cap, red bandana and dark teal
tracksuit with cream stripes; 2 proud slate blue PIGEON with iridescent teal neck, orange feet; 3 scrawny gray
RAT with buck teeth and large round ears and pink tail in a yellow singlet; 4 black CROW with dagger-like beak
and a small shiny gold key. MIDDLE ROW left to right: 5 squat grumpy olive green TOAD with cream belly and
bulging eyes; 6 off-white gray OPOSSUM, pink nose black ears and tongue out; 7 loud white SEAGULL with open
orange beak; 8 dark brown BAT with big pointed ears and purple wings. BOTTOM ROW left to right: 9 red FOX in a
blue jacket with huge white-tipped brush; 10 stocky scruffy tan and white floppy-eared stray DOG in a red
collar; 11 ivory fuzzy MOTH with feathery antennae and black eyes; 12 charcoal black round MOLE with pink
snout and round glasses. Strictly four characters per row, twelve isolated fully visible individual full-body
characters on transparent background. Clear readable design at 70px size. No numbers, no words or
UI.

### [Ключевые позы Шныря](art/poses.webp)

Прозрачный фон.

A single square transparent game art asset, a CHARACTER POSE SHEET of SIX full body separate drawn poses of
the EXACT SAME original cheeky gray raccoon, same clothes and anatomy each time. Two columns by three rows,
SIX figures total. Even grid with clear space between poses, all contained in their own invisible cell and
NEVER touching, no labels, no gutters, no panels, no decoration, alpha transparent. A squat streetwise
expressive cartoon raccoon with big angular furry head, cream tufts, black eye mask, cream eyebrow, a cocky
smile, tan newsboy flat cap, a red kerchief tied at the neck, a dark petrol teal tracksuit with exactly two
cream stripes on sleeves and trousers, black little paws and an expressive thick black and gray striped tail
sticking out behind him. Strong silhouette, head makes up 45 percent of total height, short legs. Hand inked
Eastern European vintage 1950s cartoon screenprint meets bold expressive indie game art. Thick charcoal
contour, sharp angular shapes, few colors, carved dark shadows, subtle halftone, warm cream highlights. Each
row has exactly TWO distinct poses of this same fully visible clothed raccoon. Top left: standing with hands
on hips, looking right, a crooked grin. Top right: dynamic side view running toward the right with one leg
kicked up behind him. Middle left: effortful squat CARRYING A SMALL WOODEN BOX over his head in both raised
hands. Middle right: just tripped, falling on his butt in surprised shock, feet up, tiny cartoon stars above
his head. Bottom left: jumping jubilantly in victory with both fists in the air and huge smile. Bottom right:
curled up sleeping on the ground using his striped tail as a pillow. Generous space between the characters. No
background, NO text or UI, no drop shadows, no ground, do not crop off the arms, tails or
hats.

### [Афиши испытаний](art/posters.webp)

Wide 2:1 contact sheet composed of precisely THREE EQUAL-WIDTH edge-to-edge separate portrait posters next to
one another. STRICT TRIPTYCH, three vertical columns equal width in one row, no borders, no gutters. Each
panel is a bold playfully dramatic action illustration for the corresponding mini-game, designed to read as a
very small thumbnail. All important action in center of each panel. LEFT THIRD: in a teal blue burst of rain
water a terrified gray-faced OPOSSUM with big black round ears, pointed pink nose, big eyes, red knitted
beanie and a vintage striped tracksuit, falling backwards into a huge splash, feet up, shocked and funny,
expressive face. MIDDLE THIRD: on a golden ochre background, a wily black crow in bright red floral bandana, a
comically huge orange rubber dodgeball whooshing straight at her, very kinetic diagonal cream speed strokes.
RIGHT THIRD: a heavily sizzling red cylindrical FIRECRACKER with black and yellow stripes and a curled fuse
about to pop, large central object flying up diagonally against a blood orange burst with cream star sparks
and scratchy smoke and dark silhouettes of apartment buildings at the bottom. No signage, NO printed words.
Three distinct images with vertical clean division lines separating them. Art direction: beautiful graphic
contemporary indie 2D game art meets Eastern European mid-century printed posters. Sharp, bold angular
silhouettes, confident dark carved flat ink shadows, expressive shapes, creamy parchment highlights,
distressed ink and coarse halftones, painterly silkscreen details. Limited palette of blackened midnight
petrol, warm amber, burnt tangerine, desaturated teal and cream. No writing, no numerals, no labels, no
watermarks, no UI.

### [Ассортимент ларька](art/goods.webp)

Прозрачный фон.

Create an inventory icon set, a regular 2x2 grid, square canvas, true transparent alpha background. Four
SEPARATE standalone objects with comfortable transparent margins around each item, each isolated in a quadrant
and centered, no touching, no panels and no frames. Premium 2D game pickup items with thick dark outlines and
thin warm cream rim highlights. Upper left quadrant: a bright golden yellow SLIPPERY EMPTY BANANA PEEL with
four flopped open arms, comic motion strokes. Upper right quadrant: an old dented inverted galvanized sky blue
metal BUCKET, wire handle and faded red five-pointed star painted on side. Lower left quadrant: a tilted
red-orange ENERGY DRINK CAN with a big pale yellow lightning bolt graphic and silver pull tab, lively small
lightning strokes. Lower right quadrant: a sneaky black gloved paw with a vintage teal running jacket cuff
with two cream stripes, stealing one huge shiny crimped gold BEER BOTTLE CAP marked with a black five-point
star, tiny motion strokes. Strong readable chunky action silhouettes. Each object is fully visible. No ground
shadow, no common background, no people, no lettering, no labels. Exactly four individual separate objects on
transparent. Art direction: beautiful graphic contemporary indie 2D game art meets Eastern European
mid-century printed posters. Sharp, bold angular silhouettes, confident dark carved flat ink shadows,
expressive shapes, creamy parchment highlights, distressed ink and coarse halftones, painterly silkscreen
details. Limited palette of blackened midnight petrol, warm amber, burnt tangerine, desaturated teal and
cream. No writing, no numerals, no labels, no watermarks, no UI.
