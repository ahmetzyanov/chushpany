// Статическая витрина. Все данные одной демонстрационной ночи живут в этой вкладке.
const $ = (selector, root = document) => root.querySelector(selector);
const $$ = (selector, root = document) => [...root.querySelectorAll(selector)];
const view = $('#view'), dialog = $('dialog');
const pages = { menu:'Меню', lobby:'Подвал', cast:'Чушпаны', maps:'Карты', shop:'Ларёк', match:'Матч', results:'Итоги', kit:'UI-кит' };
const cast = [
  ['Шнырь', 'Енот с теплотрассы', 'Это не воровство, это переезд', 'Бегает с добычей в зубах, даже когда её нет.'],
  ['Батон', 'Голубь с крыши', 'Я просто посмотреть', 'Вместо бега подлетает короткими рывками.'],
  ['Сёма', 'Крыса из подвала', 'Ничего личного, просто зубы чешутся', 'Потирает лапки перед каждой подлянкой.'],
  ['Карга', 'Ворона с антенны', 'Карр. В смысле, это моё', 'Тащит любую блестяшку, даже чужую крышечку.'],
  ['Зина', 'Жаба из подвальной лужи', 'Ква. Без комментариев', 'Прыгает и приземляется со шлепком.'],
  ['Дохлик', 'Опоссум из мусорного бака', 'Меня нет. Я умер. Идите мимо', 'При любом испуге падает и притворяется мёртвым.'],
  ['Базар', 'Чайка с рынка', 'Моё! Моё! Это тоже моё!', 'Орёт на всех без всякой причины.'],
  ['Висяк', 'Летучая мышь с чердака', 'Я не сплю, я думаю', 'При любой паузе повисает вниз головой.'],
  ['Фифа', 'Лиса с пустыря', 'Я не хитрая, я находчивая', 'Крадётся на цыпочках даже по пустому двору.'],
  ['Блоха', 'Дворняга от гаражей', 'Гав. В смысле, привет', 'Чешется в самый неподходящий момент.'],
  ['Пушок', 'Моль из шкафа на балконе', 'Я только кусочек свитера', 'Летит на любой свет, даже на экран телефона.'],
  ['Очкарик', 'Крот из газона', 'Где я? А, это вы', 'Передвигается нырками, то и дело уходит под землю.']
];
const games = [
  {k:'luzha',name:'Лужа',art:'water',venue:'Двор после ливня',sign:'duel',rule:'Толкай соседей в воду. Последний сухой побеждает.',keys:[['WASD','бегать'],['Пробел','толкнуть']],fail:'Ходит мокрым и грязным до конца матча.',limit:35},
  {k:'vyshibaly',name:'Вышибалы',art:'yard',venue:'За гаражами',sign:'teams',rule:'Попади мячом во врага. Поймал — выбыл кидавший.',keys:[['WASD','бегать, целиться'],['Пробел','бросить'],['Shift','поймать']],fail:'Сторожит мяч у гаражей до утра.',limit:35},
  {k:'petarda',name:'Петарда',art:'square',venue:'У качелей',sign:'duel',rule:'Коснись соседа — петарда у него. Не держи, когда шарахнет.',keys:[['WASD','бегать, передать — коснуться'],['Пробел','рывок']],fail:'Ходит в саже до утра.',limit:35},
  {k:'musorovoz',name:'Мусоровоз',art:'maps/musorovoz',venue:'У баков',sign:'duel',rule:'Полоса мигает — прячься в тень за укрытием.',keys:[['WASD','бегать']],fail:'Уезжает в кузове и машет лапкой.',limit:35},
  {k:'divan',name:'Тащим диван',art:'maps/divan',venue:'На лестнице',sign:'heart',rule:'Жми в такт. Бросишь угол — команда вниз, бонус тебе.',keys:[['Пробел','жать в такт'],['Shift','держать: бросить угол']],fail:'Едет вниз на диване по ступенькам.',limit:35},
  {k:'palych',name:'Палыч проснулся',art:'maps/palych',venue:'У подъезда',sign:'duel',rule:'Беги к подъезду. Заворчал — замри.',keys:[['WASD','бегать, заворчал — замри']],fail:'Его заметают в совок.',limit:35},
  {k:'fortochka',name:'Форточка',art:'maps/fortochka',venue:'Кухонное окно',sign:'heart',rule:'Стройте пирамиду до колбасы. Верхний решает, делиться ли.',keys:[['WASD','бегать'],['Пробел','залезть / поделиться'],['Shift','спрыгнуть / зажать']],fail:'Застревает в форточке задом наружу.',limit:35},
  {k:'shashlyk',name:'Шашлык соседа',art:'maps/shashlyk',venue:'У мангала',sign:'teams',rule:'Один дразнит собаку, второй тащит сосиски в миску.',keys:[['WASD','бегать'],['Пробел','взять / бросить / стащить'],['Shift','дразнить собаку']],fail:'Собака утаскивает его за хвост.',limit:35},
  {k:'pochta',name:'Голубиная почта',art:'maps/pochta',venue:'У голубятни',sign:'duel',rule:'Уходи из-под теней, толкай туда соседей.',keys:[['WASD','бегать'],['Пробел','толкнуть']],fail:'Весь в белых пятнах.',limit:30},
  {k:'tarzanka',name:'Тарзанка',art:'maps/tarzanka',venue:'Ночная стройка',sign:'heart',rule:'Отпускай на зелёном. Ловец может не поймать: +2 ему.',keys:[['Пробел','прыгнуть / поймать'],['Shift','не ловить (+2 тебе)']],fail:'Висит на арматуре до следующей игры.',limit:35},
  {k:'taburetki',name:'Табуретки',art:'maps/taburetki',venue:'Дискотека у гаражей',sign:'duel',rule:'Музыка стихла — садись. Кому не хватило — выбыл.',keys:[['WASD','бегать, сесть — подбежать'],['Пробел','рывок, толкнуть']],fail:'Несёт табуретки обратно бабе Зине на пятый этаж.',limit:35},
  {k:'kucha',name:'Куча песка',art:'maps/kucha',venue:'Детская площадка',sign:'duel',rule:'Стой на макушке, сталкивай остальных.',keys:[['WASD','бегать'],['Пробел','рывок, столкнуть']],fail:'Закапывают в песок по уши.',limit:30},
  {k:'kanat',name:'Канат',art:'maps/kanat',venue:'У теплотрассы',sign:'teams',rule:'Жми чаще всех — тяни соперников в лужу.',keys:[['Пробел','тянуть: жми часто']],fail:'Его вылавливают из лужи сачком.',limit:30},
  {k:'skakalka',name:'Скакалка',art:'maps/skakalka',venue:'Школьный двор',sign:'duel',rule:'Прыгай, когда верёвка у ног.',keys:[['Пробел','прыгнуть']],fail:'Крутит скакалку до утра.',limit:35},
  {k:'domofon',name:'Домофон',art:'maps/domofon',venue:'Под козырьком',sign:'duel',rule:'Запомни стрелки и набери так же.',keys:[['WASD','набрать стрелку']],fail:'Ночует под дверью: код так и не вспомнил.',limit:35},
  {k:'shelkovitsa',name:'Шелковица',art:'maps/shelkovitsa',venue:'Под шелковицей',sign:'duel',rule:'Лови ягоды головой, жуков обходи.',keys:[['WASD','бегать']],fail:'Отстирывает фиолетовые пятна.',limit:30},
  {k:'melki',name:'Мелки',art:'maps/melki',venue:'У бордюра',sign:'duel',rule:'Не врезайся в линии, отрезай дорогу соседям.',keys:[['WASD','повернуть']],fail:'Отмывает асфальт от мела.',limit:35},
  {k:'kroty',name:'Кроты',art:'maps/kroty',venue:'Бабины грядки',sign:'duel',rule:'Стукай кротов, ёжика не трогай.',keys:[['WASD','бегать'],['Пробел','стукнуть']],fail:'Вскапывает бабе Зине грядки.',limit:30},
  {k:'stometrovka',name:'Стометровка',art:'maps/stometrovka',venue:'За школой',sign:'duel',rule:'Жми две кнопки по очереди, у бордюра прыгай.',keys:[['Пробел','левой'],['Shift','правой'],['WASD','вверх: прыжок']],fail:'Бежит за хлебом для всех.',limit:35},
  {k:'duel',name:'Дуэль',art:'maps/duel',venue:'У забора',sign:'duel',rule:'Окно зажглось — стреляй. Кошка в окне — обман.',keys:[['Пробел','стрелять']],fail:'Мокрый с головы до хвоста.',limit:35}
];
const goods = [
  ['Кожура', 2, 'Соперник поскользнётся в каждом раунде.'],
  ['Ведро', 2, 'У соперника 5 секунд всё задом наперёд.'],
  ['Бодрячок', 2, 'Бегаешь на четверть быстрее всё испытание.'],
  ['Стырить', 3, 'Забери у соперника до трёх крышечек сразу.']
];
const colors = ['#ffcf53','#9fd3e6','#ff795f','#a7d889','#f5b3a6','#d6abff','#ffffff','#ffa740','#8fa9ff','#ff83d1'];
const state = {hero:0, game:0, count:6, rounds:2, tests:6, item:null, target:null, sound:false, volume:45,
  motion:!matchMedia('(prefers-reduced-motion: reduce)').matches, caps:8, nickname:'', code:''};
let page, menuIndex=0, ticker, toastTimer, seconds=35;
const icon = id => `<svg class="icon" aria-hidden="true"><use href="#${id}"/></svg>`;
const key = label => `<kbd>${label}</kbd>`;
const action = (label,cmd,sign='next',extra='') => `<button data-do="${cmd}" class="btn ${extra}">${label}${icon(sign)}</button>`;
const back = (dest='menu') => `<button class="back" data-do="${dest}">${icon('back')} Назад</button>`;
const plate = (i, cls='') => `<span role="img" aria-label="${cast[i][0]}" class="portrait ${cls}" style="--sheet:url(art/${i<6?'cast':'more'}.webp);--x:${i%3*50}%;--y:${Math.floor(i%6/3)*100}%"></span>`;
const good = i => `<span class="good g${i}" role="img" aria-label="${goods[i][0]}"></span>`;
const money = n => `<span class="money">${icon('cap')} ${n}</span>`;
const roster = () => [state.hero,...[1,5,4,8,3,2,9,7,11,10,6,0].filter(i=>i!==state.hero)].slice(0,state.count);
const controls = () => games[state.game].keys.map(([k,v])=>`<span>${key(k)} ${v}</span>`).join('');
const poster = i => `<span class="poster" style="${i<3?'--x:'+i*50+'%':'--x:50%;background-image:url(design/art/posters/'+games[i].k+'.webp);background-size:cover'}"></span>`;
const mode = g => ({duel:'Все против всех',teams:'Командами',heart:'Кооп с подлянкой'})[g.sign];
const stamp = label => `<span class="stamp">${label}</span>`;
const menu = [['play','Одиночная игра','solo'],['people','Игра по сети','net'],['book','Как играть','help'],['gear','Настройки','settings']];

function mainMenu(){
  return `<div class="home">
    <div class="menu-block">
      <h1><img src="design/art/wordmark.svg" alt="Чушпаны"></h1>
      <div class="tagline">${icon('star')} Ночные игрища ${icon('star')}</div>
      <div class="main-actions">${menu.map(([sign,name,to],i)=>`<button data-do="${to}" class="menu-row ${i===menuIndex?'chosen':''}">${icon(sign)}${name}${icon('next')}</button>`).join('')}</div>
    </div>
    <div class="hints">${key('↑')}${key('↓')} <span>Выбор</span> ${key('Enter')} <span>Подтвердить</span></div>
    <button class="signature" data-do="cast">${icon('cap')} <span>${cast[state.hero][0]}</span> ${icon('next')}</button>
  </div>`;
}
function characters(){
  const i=state.hero, [name,kind,phrase,manner]=cast[i];
  return `<div class="wrap cast-view">
    <div class="feature">
      <div class="print">${plate(i)}<span class="serial">№ ${String(i+1).padStart(2,'0')}</span></div>
      <div class="identity"><h1>${name}</h1><strong>${kind}</strong><p>«${phrase}»</p></div>
    </div>
    <div class="roster"><h2>Выбери чушпана</h2>
      <div class="faces">${cast.map(([n],j)=>`<button aria-label="${n}" aria-pressed="${i===j}" data-do="hero:${j}">${plate(j)}${i===j?icon('check'):''}</button>`).join('')}</div>
      <div class="sample">${actor(i)}<p>${manner}</p></div>
      ${wardrobe(i)}
      ${action('В подвал','lobby')}
    </div>
  </div>`;
}
function pawn(i,slot,x,y,frame=0){
  const signed = page==='match' && state.target===i && state.item!==3;
  return `<div class="pawn ${slot===0?'mine':''}" data-frame="${frame}" style="left:${x}%;top:${y}%;--player:${colors[slot]};--delay:-${slot*.37}s;--face:${x>50?-1:1}">
    <span class="mark">${signed?`<span class="badge" style="--item:${state.item*100/3}%"></span>`:''}${slot===0?'Ты':slot+1}</span>
    ${actor(i,frame)}${signed?`<span class="sr-only">${goods[state.item][0]}</span>`:''}
  </div>`;
}
function lobby(){
  const spots=[[36,85],[52,72],[69,86],[18,72],[81,77],[8,90],[60,92],[28,67],[92,91],[45,94]];
  return `<div class="scene cellar"><div class="scene-head">
    <div><h1>Подвал</h1><strong>${state.code?'Код '+state.code:'Двор № 14'}</strong></div>
    <button class="chip" data-do="board">${icon('people')} ${state.count} · ${state.tests} испытаний ${icon('gear')}</button></div>
    <button class="hot mirror" data-do="cast">Зеркало</button><button class="hot board" data-do="board">Доска</button>
    <button class="hot door" data-do="maps">Во двор ${icon('next')}</button>
    ${roster().map((i,n)=>pawn(i,n,...spots[n])).join('')}
  </div><div class="under">${back()}${action('Выбрать игру','maps')}</div>
    <div class="mobile-extra">${plate(state.hero)}<div><h2>${cast[state.hero][0]}</h2><p>${cast[state.hero][1]}</p>
      <button class="link" data-do="cast">К зеркалу ${icon('next')}</button><button class="link" data-do="board">Настроить ночь ${icon('gear')}</button></div></div>`;
}
let firstCard=0;
function cards(all=false){
  const ids=all?games.map((_,i)=>i):[0,1,2].map(i=>(i+firstCard)%games.length);
  return `<div class="cards">${ids.map(i=>`<button class="vote" data-do="intro:${i}">${poster(i)}
      <span class="ticket"><b>${games[i].name}</b><small>${icon(games[i].sign)}${mode(games[i])}</small></span></button>`).join('')}</div>
      ${all?'':`<div class="row deal"><button class="link" data-do="deal:-3">${icon('back')} Назад</button>
        <span>${ids.map(i=>i+1).join(' · ')} / ${games.length}</span>
        <button class="link" data-do="deal:3">Ещё три ${icon('next')}</button></div>`}`;
}
function maps(){
  return `<div class="wrap maps-view"><div class="heading"><div><div class="eyebrow">Двор № 14</div><h1>Во что играем?</h1></div>${back('lobby')}</div>
  ${cards()}<div class="voters">${roster().map((i,n)=>`<span style="--player:${colors[n]}">${actor(i)}</span>`).join('')}</div></div>`;
}
function shop(){
  return `<div class="wrap shop-view"><div class="heading"><h1>Ларёк</h1>${money(state.caps)}</div>
   <div class="shelf">${goods.map(([n,cost],i)=>`<button class="product" data-do="buy:${i}" ${state.item!==null||cost>state.caps?'disabled':''}>
    ${good(i)}<span>${n} ${money(cost)}</span>${i===state.item?stamp('Взято'):''}</button>`).join('')}</div>
   <div class="receipt">${state.item===null?'Одна подлянка на выбор':good(state.item)+goods[state.item][0]+' → '+cast[state.target][0]}<button class="link" data-do="reset-shop">Новый визит</button></div>
   <h2>Следующая игра</h2>${cards()}</div>`;
}
function intro(){
  const g=games[state.game];
  return `<div class="intro" style="--art:url(art/${g.art}.webp)"><div class="paper">
    <div class="eyebrow">${icon(g.sign)} ${mode(g)}</div><h1>${g.name}</h1>
    <p>${g.rule}</p><div class="keys">${controls()}</div>
    <div class="failure">${icon('skull')} ${g.fail}</div>
    <div class="row">${back('maps')}${action('Готов!','match','check')}</div></div></div>`;
}
let bounds, phase=0;
function match(){
  const i=state.game, game=games[i];
  const layout=arena(game.k,state.count,phase);
  bounds=layout.bounds;
  const art=i===0?'maps/flood':i===2&&state.winter?'plaza':game.art;
  return `<div class="scene arena ${game.k} frame-${phase}" style="--art:url(art/${art}.webp)">
    <div class="scene-head"><div><h2>${game.name}</h2><small>Раунд 1 / ${state.rounds} · Игра 1 / ${state.tests}</small></div>
      <div class="clock"><b>0:${game.limit}</b><div class="bar"><span></span></div></div>
      <button class="chip" data-do="pause" aria-label="Пауза">${icon('pause')}</button></div>
    ${layout.pieces}
    ${roster().map((id,n)=>pawn(id,n,...layout.spots[n])).join('')}
    <div class="keys">${controls()}</div>
  </div>
  <div class="under"><button class="back" data-do="cycle" title="Сменить карту">${icon('next')} ${i===2&&state.winter?'Зимняя площадка':game.venue}</button>
   ${i===2?`<button class="season" data-do="season">${state.winter?'Лето':'Зима'}</button>`:''}
   <div class="density phases" role="group" aria-label="Кадр испытания">${['До','Контакт','После'].map((name,n)=>`<button aria-pressed="${phase===n}" data-do="phase:${n}">${name}</button>`).join('')}</div>
   <div class="density">${icon('people')}${[2,6,10].map(n=>`<button aria-pressed="${state.count===n}" data-do="count:${n}">${n}</button>`).join('')}</div>
   ${action('Итоги','round-end')}</div>
  <div class="mobile-extra">${poster(i)}<div><h2>${game.name}</h2><p>${game.rule}</p>
    <button class="link" data-do="maps">Все карты ${icon('next')}</button></div></div>`;
}
function scoreRows(){
  return roster().map((id,n)=>`<div class="score">${n+1}. ${plate(id)}${cast[id][0]} ${money(n<3?24-n*4:16-(n-2)*2)}</div>`).join('');
}
function roundEnd(){
  const loser=roster().at(-1);
  modal('Итоги испытания',`<div class="summary">${actor(state.hero,10)}<div><h2>${cast[state.hero][0]}</h2>${money('+'+(state.count-1))}</div></div>
    <div class="summary">${actor(loser,3,true)}<div><b>${icon('skull')} ${cast[loser][0]}</b><p>${games[state.game].fail}</p></div></div>
    <div class="row"><button class="link" data-do="results">На крышу</button>${action('В ларёк','next-shop')}</div>`,'round-end');
}
function results(){
  const ids=roster();
  const winners=[1,0,2].filter(rank=>rank<ids.length);
  return `<div class="scene roof"><div class="victory"><span>${icon('star')} Рассвет · ×2 ${icon('star')}</span><h1>Король двора</h1></div>
    <div class="podium">${winners.map(rank=>`<div class="rank r${rank}"><div class="winner">${actor(ids[rank],rank===0?10:0)}</div>
      <div class="step"><b>${rank+1}</b><span>${cast[ids[rank]][0]}</span>${money(24-rank*4)}</div></div>`).join('')}</div>
    </div><div class="under">${back()}<button class="link" data-do="scores">Все места</button>${action('Ещё ночь','again')}</div>
    <div class="mobile-extra standings">${scoreRows()}</div>`;
}
const swatches = [
 ['ink','Тушь'],['night','Уголь'],['umber','Умбра'],['paper','Бумага'],
 ['orange','Ржавчина'],['gold','Крышка'],['mint','Готов'],['red','Беда'],
 ['chalk','Мел'],['panel-dim','Подпись'],['panel-key','Клавиша'],['panel-line','Линия']
];
function kit(){
  const vars=getComputedStyle(document.documentElement);
  const sheets=[['wardrobe','Шапки и метки'],['street','Укрытия и двор'],['actors2','Палыч и соседи'],['field','Инвентарь'],['garden','Грядки и тир'],['teams','Миски и укрытия'],['traces','Следы беды'],['fx','Эффекты'],['rigging','Крюки и коврики'],['signals','Обломки и сигналы']];
  const locations=[['cover','Меню'],['cellar','Подвал'],...games.map(g=>[g.art,g.venue]),['plaza','Зимний вариант'],['maps/flood','Вода'],['maps/island','Суша'],['roof','Рассвет']];
  const gallery=items=>items.map(([art,name])=>`<a href="design/art/${art}.webp"><img src="design/art/${art}.webp" loading="lazy" alt="${name}">${name}</a>`).join('');
  return `<div class="wrap kit"><div class="heading"><div><div class="eyebrow">Двор № 14</div><h1>UI-кит</h1></div>
    <a href="../DESIGN.md" class="link">DESIGN.md ${icon('next')}</a></div>
    <section><h2>Краски</h2><div class="swatches">${swatches.map(([id,label])=>{
      const color=vars.getPropertyValue('--'+id).trim();
      return `<button data-do="copy:${color}"><i style="background:${color}"></i><b>${label}</b><code>${color}</code></button>`;
    }).join('')}</div></section>
    <section class="type"><div><h2>Леттеринг</h2><img src="design/art/wordmark.svg" alt="Чушпаны"></div>
    <div><h2>Russo One</h2><strong>За гаражами</strong><small>Заголовки, игровые действия и счёт</small></div>
    <div><h2>Golos Text</h2><p>Последний сухой побеждает.</p><small>Правила, реплики и подписи</small></div></section>
    <section><h2>Управление</h2><div class="kit-row">${action('Готов!','ready','check')}
      <button class="chip" data-do="pause">${icon('pause')} Пауза</button>
      <button class="btn" disabled>Не хватает ${icon('cap')}</button>${stamp('Взято')}
      <div class="keys">${key('WASD')} Бегать ${key('Пробел')} Толкнуть</div></div>
      <div class="kit-row"><button class="link" data-do="board">Счётчик игроков</button>
      <button class="link" data-do="net">Ввод кода</button><button class="link" data-do="settings">Настройки</button>
      <button class="link" data-do="scores">Таблица мест</button><button class="link" data-do="help">Правила</button></div>
    </section>
    <section><h2>Пиктограммы</h2><div class="icons">${$$('symbol').map(s=>`<div>${icon(s.id)}<code>${s.id}</code></div>`).join('')}</div></section>
    <section><h2>Метки игроков</h2><div class="markers">${colors.map((c,i)=>`<div style="--player:${c}"><b>${i===0?'Ты':i+1}</b>${actor(i)}</div>`).join('')}</div></section>
    ${poseBook()}
    <section><h2>Предметы и эффекты</h2><div class="gallery sheets">${gallery(sheets.map(([id,title])=>['props/'+id,title]))}</div></section>
    <section><h2>Сигналы</h2><div class="kit-row"><div class="meter">0:23<div class="bar"><span style="width:66%"></span></div></div>
     <div class="meter alarm">0:04<div class="bar"><span style="width:12%"></span></div></div>
     <strong class="ready">${icon('check')} Готов</strong><strong class="alarm">${icon('skull')} Беда</strong>${money(12)}${stamp('×2')}</div></section>
    <section><h2>Подлянки</h2><div class="goods-guide">${goods.map(([title,cost,desc],i)=>`<div>${good(i)}<b><span class="badge" style="--item:${i*100/3}%"></span>${title} ${money(cost)}</b><p>${desc}</p></div>`).join('')}</div></section>
    <section><h2>Звуки двора</h2><div class="kit-row">${Object.entries(samples).map(([id,label])=>`<button class="link" data-do="listen:${id}">${icon('play')}${label}</button>`).join('')}</div>
      <div class="tracks">${[['yard','Двор'],['basement','Подвал'],['rush','Испытание']].map(([id,title])=>`<label>${title}<audio controls preload="none" src="design/audio/${id}.mp3"></audio></label>`).join('')}</div></section>
    <section><h2>Афиши испытаний</h2>${cards(true)}</section>
    <section><h2>Двор за одну ночь</h2><div class="gallery">${gallery(locations)}</div>
      <a class="link" href="design/art/posters/victory.webp">Афиша победителя ${icon('next')}</a></section>
    ${back()}
  </div>`;
}

function modal(title,body,kind=''){
  dialog.className=kind;
  dialog.innerHTML=`<button class="utility x" data-do="close" aria-label="Закрыть">${icon('close')}</button><h2 id="modal-title">${title}</h2>${body}`;
  if(!dialog.open) dialog.showModal();
  if(page==='match') view.classList.add('frozen');
}
function board(){
  const options=(label,id,items)=>`<fieldset><legend>${label}</legend>${items.map(n=>`<button data-do="set:${id}:${n}" aria-pressed="${state[id]===n}">${n}</button>`).join('')}</fieldset>`;
  modal('Доска',options('Игроков с ботами','count',[2,3,4,5,6,7,8,9,10])+options('Испытаний','tests',[4,6,8])+options('Раундов','rounds',[1,2,3,5])+action('Готово','close','check'));
}
function settings(){
  modal('Настройки',`<label class="setting">Звуки меню <input type="checkbox" id="sound" ${state.sound?'checked':''}></label>
   <div class="setting"><label for="volume">Громкость</label>
     <input type="range" min="0" max="100" id="volume" style="--fill:${state.volume}%" value="${state.volume}">
     <output for="volume">${state.volume}%</output></div>
   <label class="setting">Анимация <input type="checkbox" id="motion" ${state.motion?'checked':''}></label>
   ${action('Готово','close','check')}`);
}
function help(){
  modal('Как играть',`<p>Выбери чушпана у зеркала и выходи во двор. У каждой игры своя цель.</p>
    <p>${icon('cap')} Чем выше место, тем больше крышечек. В ларьке их меняют на подлянки.</p>
    <p>${icon('skull')} Последнему достаётся беда. На рассвете все играют за двойные очки.</p>
    <div class="keys">${key('↑↓')} Выбор ${key('Enter')} Дальше ${key('Esc')} Назад</div>
    <small>В этом демо можно пройти экраны ночи. Матч показывает расстановку и эффекты.</small>${action('Понятно','close','check')}`);
}
function net(){
  modal('Игра по сети',`<form><label>Имя<input name="nickname" maxlength="16" placeholder="Шнырь" autocomplete="off"></label>
    <label>Код подвала<input name="code" maxlength="4" placeholder="0000" inputmode="numeric" autocomplete="off"></label>
    <span class="error" role="alert"></span><div class="row"><button class="link" type="button" data-do="create">Создать подвал</button>
    <button class="btn">Войти ${icon('next')}</button></div></form><small>Макет подключения. Можно ввести любые четыре цифры.</small>`);
  $('input[name=nickname]').value=state.nickname;
}
function purchase(i){
  const [name,price,desc]=goods[i];
  modal(name,`${good(i)}<p>${desc}</p>
    ${i===2?action('Взять за '+price,'take:'+i+':'+state.hero,'cap'):
      `<strong>Кому подложить? · ${money(price)}</strong><div class="targets">${roster().slice(1).map(id=>`<button data-do="take:${i}:${id}">${plate(id)}${cast[id][0]}</button>`).join('')}</div>`}`,'purchase');
}
function take(i,id){
  const price=goods[i][1];
  if(state.item!==null || state.caps<price) return;
  state.item=i; state.target=id;
  state.caps-=price;
  if(i===3) state.caps+=3; // У всех целей в этом примере не меньше трёх крышек.
  dialog.close();
  render();
}
function pause(){
  modal('Пауза',`${action('Продолжить','close','play')}<button class="link" data-do="menu">В меню</button>`,'pause');
}
function resetShop(){
  Object.assign(state,{caps:8,item:null,target:null});
}
function toast(text){
  clearTimeout(toastTimer);
  $('#toast').textContent=text;
  toastTimer=setTimeout(()=>$('#toast').textContent='',1900);
}
const samples={Beep:'Сигнал',Go:'Старт',Jump:'Прыжок',Hit:'Удар',Cap:'Крышка',Fail:'Беда',Win:'Победа',Splash:'Всплеск',Whoosh:'Взмах',Bark:'Лай',Honk:'Гудок',Click:'Щелчок',Slip:'Скольжение',Thud:'Падение',Splat:'Клякса',Coin:'Бонус'};
const contactSound={luzha:'Splash',vyshibaly:'Hit',petarda:'Thud',musorovoz:'Honk',divan:'Thud',palych:'Whoosh',fortochka:'Slip',shashlyk:'Bark',pochta:'Splat',tarzanka:'Whoosh',taburetki:'Thud',kucha:'Hit',kanat:'Splash',skakalka:'Jump',domofon:'Beep',shelkovitsa:'Splat',melki:'Fail',kroty:'Hit',stometrovka:'Jump',duel:'Splash'};
const effect=new Audio();
function playSound(cmd=''){
  const [verb,arg]=cmd.split(':');
  if(!state.sound&&verb!=='listen') return;
  const id=verb==='listen'?arg:cmd==='phase:1'?contactSound[games[state.game].k]:
    ({take:'Cap',match:'Go',results:'Win','round-end':'Fail'})[verb]||'Click';
  effect.src=`design/audio/sfx_${id}.wav`;
  effect.volume=state.volume/100;
  effect.play().catch(()=>{});
}
function preferences(){
  document.body.classList.toggle('still',!state.motion);
  const sound=$('[data-do=audio]');
  sound.innerHTML=icon(state.sound?'audio':'mute');
  sound.title=state.sound?'Выключить звук':'Включить звук';
  sound.setAttribute('aria-pressed',state.sound);
}
function tick(){
  if(dialog.open || document.hidden) return;
  seconds=Math.max(0,seconds-1);
  $('.clock b').textContent='0:'+String(seconds).padStart(2,'0');
  $('.clock .bar span').style.width=seconds*100/games[state.game].limit+'%';
  $('.clock').classList.toggle('alarm',seconds<=5);
  if(!seconds) roundEnd();
}
const screens={menu:mainMenu,cast:characters,lobby,maps,intro,match,shop,results,kit};
function render(){
  clearInterval(ticker);
  clearTimeout(toastTimer);
  $('#toast').textContent='';
  page=location.hash.slice(1);
  if(!Object.hasOwn(screens,page)) page='menu';
  view.className=page;
  view.innerHTML=screens[page]();
  for(const a of $$('nav a')) a.setAttribute('aria-current',a.hash==='#'+(page==='intro'?'maps':page)?'page':'false');
  document.title='Чушпаны · '+(pages[page]||'Правила');
  if(page==='match'){
    seconds=games[state.game].limit;
    if(state.game===2&&!phase) $('.mine').insertAdjacentHTML('beforeend','<div class="firecracker">'+sprite('field',2)+'</div>');
    ticker=setInterval(tick,1000);
  }
}
function toggleNav(open){
  $('nav').classList.toggle('open',open);
  $('.mobile-nav').setAttribute('aria-expanded',open);
}
function go(dest){
  dialog.close();
  toggleNav(false);
  if(location.hash==='#'+dest) render();
  else location.hash=dest;
}
function join(code){
  state.nickname=$('input[name=nickname]').value.trim();
  state.code=code;
  go('lobby');
}
function menuSelect(n){
  menuIndex=(n+menu.length)%menu.length;
  $$('.menu-row').forEach((el,i)=>el.classList.toggle('chosen',i===menuIndex));
}
function selectHero(i){
  state.hero=i;
  resetShop();
  render();
  $$('.faces button')[i].focus({preventScroll:true});
}
function perform(command){
  const [cmd,a,b]=command.split(':');
  if(Object.hasOwn(pages,cmd)) return go(cmd);
  switch(cmd){
    case 'intro': state.game=+a; phase=0; go('intro'); break;
    case 'hero': selectHero(+a); break;
    case 'deal':
      firstCard=(firstCard+Number(a)+games.length)%games.length;
      render(); break;
    case 'model':
    case 'hat':
      if(cmd==='model') {state.hero=+a;resetShop()}
      else worn[state.hero]=+a;
      if(page==='kit') $('.lookbook').outerHTML=poseBook();
      else render();
      $('[data-do="'+command+'"]').focus({preventScroll:true});
      break;
    case 'board': board(); break;
    case 'set':
      state[a]=+b;
      if(a==='count'&&!roster().includes(state.target)) resetShop();
      board(); $('[data-do="'+command+'"]').focus(); break;
    case 'count':
      state.count=+a;
      if(!roster().includes(state.target)) resetShop();
      render(); break;
    case 'season': state.winter=!state.winter; render(); break;
    case 'phase': phase=+a; render(); break;
    case 'cycle': phase=0; state.game=(state.game+1)%games.length; render(); break;
    case 'settings': settings(); break;
    case 'close': dialog.close(); break;
    case 'help': help(); break;
    case 'pause': pause(); break;
    case 'net': net(); break;
    case 'create': join('1414'); break;
    case 'buy': purchase(+a); break;
    case 'take': take(+a,+b); break;
    case 'reset-shop': resetShop(); render(); break;
    case 'solo': case 'again': resetShop(); state.code=''; go('lobby'); break;
    case 'round-end': roundEnd(); break;
    case 'next-shop': resetShop(); go('shop'); break;
    case 'ready': toast('Готов!'); break;
    case 'nav': toggleNav(!$('nav').classList.contains('open')); break;
    case 'audio': state.sound=!state.sound; preferences(); break;
    case 'full':
      if(document.fullscreenElement) document.exitFullscreen();
      else if(document.fullscreenEnabled) document.documentElement.requestFullscreen().catch(()=>toast('Полный экран недоступен'));
      else toast('Полный экран недоступен');
      break;
    case 'copy':
      if(navigator.clipboard) navigator.clipboard.writeText(a).then(()=>toast('Скопировано · '+a),()=>toast(a));
      else toast(a);
      break;
    case 'scores':
      modal('Итоги ночи',scoreRows());
      break;
  }
}
$('nav').innerHTML=Object.entries(pages).map(([id,title])=>`<a href="#${id}">${title}</a>`).join('');
document.addEventListener('click',e=>{
  const button=e.target.closest('[data-do]');
  if(!button?.matches('.mobile-nav')) toggleNav(false);
  if(button) perform(button.dataset.do);
  if(button || e.target.closest('a')) playSound(button?.dataset.do);
});
view.addEventListener('pointerover',e=>{
  const row=e.target.closest('.menu-row');
  if(row) menuSelect($$('.menu-row').indexOf(row));
});
view.addEventListener('focusin',e=>{
  if(e.target.matches('.menu-row')) menuSelect($$('.menu-row').indexOf(e.target));
});
dialog.addEventListener('submit',e=>{
  e.preventDefault();
  const code=e.target.elements.code.value;
  if(!/^[0-9]{4}$/.test(code)){
    $('.error').textContent='Нужны четыре цифры';
    e.target.elements.code.focus();
  }else join(code);
});
dialog.addEventListener('input',e=>{
  const el=e.target;
  if(el.id==='volume'){
    state.volume=+el.value;
    el.style.setProperty('--fill',el.value+'%');
    dialog.querySelector('output[for=volume]').value=el.value+'%';
  }
  if(el.id==='sound' || el.id==='motion') state[el.id]=el.checked;
  preferences();
});
dialog.addEventListener('close',()=>{
  view.classList.remove('frozen');
  if(page==='lobby') render();
  if(page==='match'&&!seconds&&location.hash==='#match') render();
});
document.addEventListener('keydown',e=>{
  if(dialog.open||e.metaKey||e.ctrlKey||e.altKey) return;
  if(page==='cast'&&e.key==='Enter'&&e.target.closest('.faces button[aria-pressed=true]')){
    e.preventDefault(); go('lobby'); return;
  }
  if(page==='match' && movePreview(e)) return;
  const k=e.key;
  if(k==='Escape'){
    e.preventDefault();
    if($('nav.open')) toggleNav(false);
    else if(page==='match') pause();
    else go(({intro:'maps',cast:'lobby',maps:'lobby'})[page]||'menu');
  }else if(page==='menu'&&['ArrowUp','ArrowDown'].includes(k)){
    e.preventDefault(); menuSelect(menuIndex+(k==='ArrowUp'?-1:1)); $$('.menu-row')[menuIndex].focus(); playSound();
  }else if(page==='cast' && k.startsWith('Arrow')){
    const cols=getComputedStyle($('.faces')).gridTemplateColumns.split(' ').length;
    e.preventDefault(); selectHero((state.hero+12+({ArrowLeft:-1,ArrowRight:1,ArrowUp:-cols,ArrowDown:cols})[k])%12);
  }else if(k==='Enter'&&!e.target.closest('a,button')){
    const next=({menu:menu[menuIndex][2],cast:'lobby',lobby:'maps',intro:'match',results:'again'})[page];
    if(next){e.preventDefault();perform(next);playSound()}
  }else if(page==='match' && (k==='p'||k==='з')) pause();
  else if(page==='match'&& k===' '&&!e.target.closest('a,button')){
    e.preventDefault();
    if(state.game===1) ballEffect(false);
    $('.mine').classList.remove('dash');
    requestAnimationFrame(()=>requestAnimationFrame(()=>$('.mine')?.classList.add('dash')));
    playSound();
  }
});
// Пример масштаба и обратной связи. Логика столкновений остаётся в Bevy.
function movePreview(e){
  if(state.game===1 && e.key==='Shift' && !e.target.closest('a,button')){ ballEffect(true); return true }
  const dir={ArrowUp:[0,-1],KeyW:[0,-1],ArrowDown:[0,1],KeyS:[0,1],
    ArrowLeft:[-1,0],KeyA:[-1,0],ArrowRight:[1,0],KeyD:[1,0]}[e.code];
  if(!dir) return false;
  e.preventDefault();
  const hero=$('.mine'), step=state.item===2?1.5:1.2;
  const x=parseFloat(hero.style.left)+dir[0]*step, y=parseFloat(hero.style.top)+dir[1]*step*16/9;
  const [xmin,xmax,ymin,ymax]=bounds;
  hero.style.left=Math.max(xmin,Math.min(xmax,x))+'%';
  hero.style.top=Math.max(ymin,Math.min(ymax,y))+'%';
  if(dir[0]) hero.style.setProperty('--face',dir[0]);
  if(state.motion){
    hero.stride=((hero.stride??-1)+1)%6;
    $('.actor',hero).outerHTML=actor(state.hero,4+hero.stride);
    clearTimeout(hero.rest);
    hero.rest=setTimeout(()=>$('.actor',hero).outerHTML=actor(state.hero,+hero.dataset.frame),180);
  }
  return true;
}
function ballEffect(caught){
  const ball=$('.ball'), hero=$('.mine');
  const x=parseFloat(hero.style.left),y=parseFloat(hero.style.top);
  ball.style.left=x+3+'%';
  ball.style.top=y-8+'%';
  ball.className='ball '+(caught?'caught':'thrown');
  if(!caught && state.motion) ball.animate([{translate:'0'},{translate:(85-x)+'cqw 0'}],{duration:575,easing:'ease-out'});
  clearTimeout(ball.reset);
  ball.reset=setTimeout(()=>{ball.className='ball';ball.removeAttribute('style')},600);
}
window.addEventListener('hashchange',()=>{
  dialog.close(); render(); window.scrollTo(0,0); view.focus({preventScroll:true});
});
preferences();
render();
