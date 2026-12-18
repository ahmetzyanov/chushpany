// В порядке CHARACTERS и HATS. Координаты в % ячейки 320×320, от левого верхнего угла.
// Для каждого кадра [x, y, поворот в градусах] у края шапки. Руки — две опоры Carry.
const costumes = [
  {key:'enot', width:44, hands:[[30,17],[78,17]], head:[[52,23],[54,24],[41,26,-17],[20,51,-62],[61,32,6],[63,31,7],[62,31,6],[60,31,6],[62,31,6],[62,31,6],[42,23,-14],[67,61,22]]},
  {key:'golub',width:36, hands:[[22,13],[77,13]], head:[[59,15],[47,21],[38,19,-25],[20,46,-46],[66,33],[64,34],[66,31],[66,34],[62,33],[64,33],[41,19,-14],[68,45,23]]},
  {key:'krysa',width:34, hands:[[30,14],[76,14]], head:[[55,25],[54,28],[43,26,-27],[25,54,-65],[61,35],[61,35],[62,35],[62,35],[62,34],[62,35],[44,24,-23],[68,62,16]]},
  {key:'vorona',width:38, hands:[[30,15],[75,18]], head:[[42,18],[46,21],[29,24,-12],[18,50,-50],[52,31],[51,30],[53,31],[51,30],[51,31],[51,32],[36,23,-16],[56,51,15]]},
  {key:'zhaba',width:35, hands:[[28,22],[75,22]], head:[[60,26],[54,38],[40,36,-29],[21,56,-52],[66,37],[66,43],[65,40],[62,37],[65,39],[66,39],[45,33,-23],[59,55,14]]},
  {key:'opossum',width:36, hands:[[30,16],[78,17]], head:[[60,24],[54,27],[39,32,-29],[18,65,-69],[63,31,6],[63,30,6],[63,31,5],[64,31,6],[62,31,5],[64,31,6],[43,23,-25],[67,55,26]]},
  {key:'chayka',width:33, hands:[[30,14],[69,14]], head:[[48,26],[47,33],[36,30,-19],[19,60,-49],[54,35],[54,34],[53,34],[54,35],[54,36],[54,36],[33,23,-13],[59,55,16]]},
  {key:'mysh',width:29, hands:[[35,32],[68,31]], head:[[58,40],[54,39],[41,38,-24],[26,59,-55],[66,49,8],[66,44,8],[66,44,8],[65,47,8],[67,47,8],[65,47,8],[48,34,-20],[50,71,180]]},
  {key:'lisa',width:37, hands:[[37,33],[77,32]], head:[[54,24],[54,26],[40,26,-23],[35,50,-57],[66,41,8],[66,42,10],[65,42,8],[66,41,9],[66,40,8],[66,40,8],[47,30,-18],[68,52,30]]},
  {key:'blokha',width:39, hands:[[24,17],[75,17]], head:[[56,21],[57,24],[45,21,-22],[19,57,-71],[58,28,7],[58,31,7],[59,28,7],[59,29,7],[60,28,7],[58,30,7],[43,22,-19],[65,56,22]]},
  {key:'mol',width:31, hands:[[27,38],[76,36]], head:[[59,29],[58,31],[45,36,-28],[22,61,-54],[63,40,12],[64,39,12],[64,41,12],[64,42,12],[64,38,10],[64,40,12],[52,31,-14],[63,55,24]]},
  {key:'krot',width:36, hands:[[23,27],[73,27]], head:[[50,27],[49,30],[33,33,-33],[18,57,-62],[53,36],[54,35],[53,35],[54,36],[53,35],[54,35],[40,31,-24],[53,46,20]]}
];
const hats=['Без шапки','Ушанка','Восьмиклинка','Кепка','Ведро','Корона из банки','Шапка с помпоном','Кулёк из газеты'];
const worn=costumes.map((_,i)=>i===0?2:0);
const poses=['Стоит','Тащит','Падает','Беда','Бег · 1','Бег · 2','Бег · 3','Бег · 4','Бег · 5','Бег · 6','Победил','Спит'];

function actor(i,frame=0,dirty=false,crate=false) {
  const {key,width,head,hands}=costumes[i], [x,y,a=0]=head[frame], hat=worn[i];
  const brim=[0,76,78,82,89,83,91,81][hat];
  const inset=[0,4,2,0,5,1,4,2,1,1,1,2][i];
  const top=hat?sprite('wardrobe',hat-1,`width:${width}%;left:${x}%;top:${y-inset}%;translate:-50% -${brim}%;transform-origin:50% ${brim}%;rotate:${a}deg`):'';
  const gripX=(hands[0][0]+hands[1][0])/2, gripY=Math.min(hands[0][1],hands[1][1]);
  return `<span class="actor" role="img" aria-label="${cast[i][0]} · ${poses[frame]}" style="--sheet:url(art/cast/${key}.webp);${atlasCell(frame)}">
    ${top}${dirty?sprite('traces',i,'width:28%;left:45%;top:64%'):''}
    ${crate&&frame===1?sprite('street',11,`width:60%;left:${gripX}%;top:${gripY}%;translate:-50% -89%`):''}</span>`;
}
function wardrobe(i) {
  return `<div class="wardrobe" role="group" aria-label="Головной убор">${hats.map((name,n)=>
    `<button title="${name}" aria-label="${name}" aria-pressed="${worn[i]===n}" data-do="hat:${n}">${n?sprite('wardrobe',n-1):icon('close')}</button>`).join('')}</div>`;
}
function poseBook(){
  const i=state.hero;
  return `<section class="lookbook"><h2>Позы и гардероб</h2>
    <div class="kit-row">${cast.map(([name],j)=>`<button class="link" data-do="model:${j}" aria-pressed="${i===j}">${name}</button>`).join('')}</div>
    ${wardrobe(i)}
    <div class="poses">${poses.map((label,n)=>`<div>${actor(i,n,n===3,true)}${label}</div>`).join('')}</div>
    <a class="link" href="design/art/cast/${costumes[i].key}.webp">${cast[i][0]} · Атлас ${icon('next')}</a></section>`;
}
