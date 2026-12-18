// Координаты стоп-кадра в процентах от поля 16:9. Физику задают мини-игры в Rust.
const atlasCell = n => `--x:${n%4*100/3}%;--y:${Math.floor(n/4)*50}%`;
const sprite = (sheet,n,style='') => `<span aria-hidden="true" class="sprite" style="--atlas:url(art/props/${sheet}.webp);${atlasCell(n)};${style}"></span>`;

function arena(key,count,phase=0) {
  const contact=phase===1, after=phase===2;
  const pieces=[];
  const put=(sheet,n,x,y,w,extra='')=>pieces.push(sprite(sheet,n,`left:${x}%;top:${y}%;width:${w}%;${extra}`));
  const range=n=>Array.from({length:n},(_,i)=>i);
  const path=(d,stroke,width=1,extra='')=>pieces.push(`<svg class="paint" viewBox="0 0 320 180" aria-hidden="true"><path d="${d}" fill="none" stroke="${stroke}" stroke-width="${width}" ${extra}/></svg>`);
  const line=(x,y,w,h,color,extra='')=>pieces.push(`<i class="zone" style="left:${x}%;top:${y}%;width:${w}%;height:${h}%;background:${color};${extra}"></i>`);
  const shadow=(x,y,w)=>line(x-w/2,y-w*.42,w,w*.84,'#07151de0','border-radius:50%');
  const row=(left,right,y)=>range(count).map(i=>[left+(right-left)*(i+.5)/count,y]);
  const soil=[[32,78],[70,78],[10,87],[90,87],[18,67],[63,64],[39,65],[85,65],[46,89],[57,89]];
  const court=[[36,61],[61,37],[49,81],[23,41],[76,54],[41,35],[65,80],[25,78],[51,57],[62,59]];
  let spots=court, bounds=[6,94,32,90];
  switch(key){
    case 'luzha':
      pieces.push('<div class="island"></div><div class="warning"></div>');
      spots=[[24,66],[61,37],[49,81],[28,43],[76,54],[41,35],[64,77],[37,74],[51,57],[62,59]];
      if(phase) put('fx',after?8:1,21,71,12);
      bounds=[10,90,34,89];
      break;
    case 'vyshibaly':
      pieces.push('<div class="team-line"></div><div class="ball">'+sprite('field',3)+'</div>');
      spots=soil; bounds=[6,45,60,91];
      if(phase) put('fx',after?9:5,37,70,10);
      break;
    case 'petarda':
      spots=soil; bounds=[5,95,60,94];
      if(phase) put('fx',after?10:4,38,68,13);
      break;
    case 'musorovoz':
      line(0,47,100,23,'repeating-linear-gradient(-55deg,#ffb84240 0 1.5cqw,#341c1030 1.5cqw 3cqw)','border-block:.25cqw dashed #ffbf42');
      if(!after) line(53,47,10,23,'#06121abf');
      put('street',0,[12,35,68][phase],58,24);
      put('street',1,27,33,10); put(['street','teams','signals'][phase],[3,6,2][phase],50,58,11);
      put('street',2,81,78,14); put('street',4,87,32,15);
      if(phase) put(after?'rigging':'fx',after?10:0,after?77:46,46,8);
      spots=[[58,63],[70,40],[42,79],[33,49],[84,55],[42,36],[16,82],[26,74],[54,88],[72,73]];
      break;
    case 'divan':
      for(const dx of [0,160]){
        for(let j=0;j<3;j++){
          let d=`M${dx+18} ${j===1?44:164-j*60}`;
          for(let n=0;n<10;n++) d+=`h12 v${j%2?6:-6}`;
          path(d,'#10161b',5);
          path(d,'#ccad82',1.4);
        }
        put('street',5,25+dx/3.2,dx?48:[48,51,66][phase],count>6?32:24,`rotate:${dx?-24:[-24,-6,13][phase]}deg`);
      }
      spots=range(count).map(i=>{const dx=(Math.floor(i/2)-(Math.ceil((count-i%2)/2)-1)/2)*7;return [25+50*(i%2)+dx,71-dx*.89,1]});
      bounds=[5,45,43,88];
      break;
    case 'palych':
      path('M9 68H311','#ffd58b',.8,'stroke-dasharray="5 3"');
      put('actors2',phase,61,28,16); put('actors2',3,71,34,7);
      put('signals',[5,6,4][phase],70,21,6);
      if(after)line(0,37,100,63,'#ffbf4229','clip-path:polygon(60% 0,100% 100%,0 100%)');
      spots=[[35,66],[68,62],[14,80],[84,86],[23,53],[43,45],[57,86],[78,65],[50,65],[89,46]];
      bounds=[5,95,39,94];
      break;
    case 'fortochka': {
      const height=Math.min(4,count-1);
      const sill=82-height*11;
      put('street',6,50,sill-12,16);
      put(phase?'rigging':'street',phase?7+phase:7,50,sill-7,phase?10:6);
      const floor=[65,35,76,24,87,13];
      spots=range(count).map(i=>i<height?[50,84-(height-1-i)*11,1]:[floor[i-height],85]);
      bounds=[6,94,46,85];
      break;
    }
    case 'shashlyk': {
      const bowls=count<4?count:Math.min(4,Math.floor(count/2));
      const places=[[],[],[[8,59],[92,59]],[[13,54],[87,54],[50,84]],[[8,36],[92,36],[8,83],[92,83]]][bowls];
      places.forEach(([x,y],i)=>{put('rigging',i,x,y+2,10);put('teams',i,x,y-1,8)});
      put('street',9,32,29,13); put('street',8,50,bowls===3?38:54,13);
      put('actors2',4+phase,[37,46,44][phase],49,13);
      put('actors2',7,[60,52,42][phase],[52,58,55][phase],5);
      put('street',10,27,80,12); put('street',10,72,80,12);
      spots=[[60,68,1],[23,69],[86,73],[42,81],[16,51],[66,39],[35,89],[43,38],[75,59],[54,84]];
      break;
    }
    case 'pochta':
      [[12,65],[36,61],[86,78]].forEach(([x,y],i)=>{shadow(x,y,6+i+phase);put('actors2',8+(i+phase)%2,x,y-31,10)});
      if(phase) put('fx',3,36,contact?52:59,contact?7:11,'z-index:1');
      break;
    case 'tarzanka':
      put('teams',10,5,65,16);put('teams',10,95,65,16,'scale:-1 1');
      for(const x of [65,126,187,248]){
        path(`M${x} 43l10 39`,'#ffdb9a',1.8);
        path(`M${x-17} 79q17 10 34 0`,'#f5d3a6',.7,'stroke-dasharray="2 2"');
        path(`M${x+8} 82l8 -3`,'#a9deb7',2.5);
        put('rigging',5,(x+10)/3.2,46,4);
      }
      put('rigging',4,90,31,7);
      spots=[[[12,55,1],[31,59,1],[16,84,2]][phase],[80.6,60,1],[61.6,60,1],[42.5,60,1],[23.5,60,1],[92,55],[6,76],[94,77],[31,84],[70,85]];
      break;
    case 'taburetki':
      put('field',0,49,43,14);
      [[21,79],[51,75],[81,83],[35,85],[65,87],[8,72],[92,72],[29,64],[73,65]].slice(0,count-1).forEach(([x,y],i)=>{
        shadow(x,y,8);put('field',1,x,y-(after?5:contact?11:20+i%3*6),8);
      });
      spots=soil;bounds=[5,95,60,94];
      break;
    case 'kucha':
      put('field',4,50,77.8,32);
      line(45.94,73.6,8.12,8.33,'#ffbf4233','border-radius:50%;border:.25cqw dashed #ffeac0');
      put('fx',6,61,83,7+phase*3);
      spots=[[50,78],[62,72],[43,88],[89,86],[15,66],[48,62],[32,73],[77,64],[20,88],[71,89]];
      bounds=[5,95,60,94];
      break;
    case 'kanat':
      put('field',5,50,85,18);
      path('M160 116V166','#ffeac0',.7,'stroke-dasharray="3 2"');
      path('M20 139H300','#1a1517',4); path('M20 139H300','#e1b279',2.4);
      path('M20 139H300','#986444',2,'stroke-dasharray="1 2"');put('teams',9,50+4*phase,77,10);
      spots=range(count).map(i=>[50+(i%2?1:-1)*(12+Math.floor(i/2)*8.2)+(i%2?0:4*phase),84]);
      break;
    case 'skakalka':
      const rope=`M10 134 Q160 ${[176,150,34][phase]} 310 134`;
      path(rope,'#11171b',4);
      path(rope,'#ff9b52',after?1.25:2.5);
      path('M19 151H301','#ffeac0',.75);
      spots=row(4,96,83);
      break;
    case 'domofon':
      put('field',8,50,42,27);
      pieces.push(`<div class="arrows">${['↑ → ↓ ← →','↑ → · · ·','↑ → ✕ · ·'][phase]}</div>`);
      spots=row(3,97,85);
      break;
    case 'shelkovitsa':
      [[19,46],[42,36],[66,56],[85,35]].forEach(([x,y],i)=>{shadow(x,88,5);put('field',[9,10,11,9][i],x,[y,73,86][phase],7)});
      spots=row(4,96,88);
      break;
    case 'melki':
      line(2.5,17.78,95,80,'linear-gradient(90deg,#aae2e018 1px,transparent 1px),linear-gradient(#aae2e018 1px,transparent 1px)','background-size:calc(100% / 76) calc(100% / 36);border:1px solid #f3ebba80');
      spots=[[41,58],[70,47],[23,78],[17,39],[82,65],[57,85],[54,34],[34,33],[91,87],[49,71]];
      spots.slice(0,count).forEach(([x,y],i)=>{
        const d=`M${x*3.2} ${y*1.8}h${x<50?-28:24}v${y<50?16:-24}h${x<50?16:-24}`;
        path(d,'#091416',5);path(d,colors[i],2.8);put('garden',5,x+(x<50?-4:4),y,3.5);
      });
      if(phase)put('fx',after?2:0,36,58,8);
      break;
    case 'kroty':
      for(let n=0;n<15;n++){
        const x=(48+56*(n%5)+(Math.floor(n/5)===1?14:0))/3.2, y=(166-22*Math.floor(n/5))/1.8;
        put('garden',0,x,y,8);
        if(n===7)put('actors2',11,x,y-5,7);
        if([2,5,9,13].includes(n))put('garden',n===13?3:n===9?1:2,x,y-4,8);
        if(n===5&&phase)put(contact?'garden':'fx',contact?4:0,x,y-8,9);
      }
      spots=[[33,78],[64,74],[8,85],[92,85],[20,65],[59,63],[44,63],[80,65],[43,93],[75,92]];
      bounds=[5,95,61,94];
      break;
    case 'stometrovka':
      put('garden',7,94,44,13);
      path('M20 92v82M280 92v82','#ffeac0',1.2);
      spots=range(count).map(i=>{
        const y=172-Math.min(14,72/count)*(count-1-i);
        path(`M14 ${y+1}h276`,'#16151b88',.8);
        for(const x of [72,124,176,228])put('garden',6,x/3.2,(y-3)/1.8,4.2);
        return [[32+phase*4,52,68,13,46,30,73,55,26,66][i],y/1.8,4+i%6];
      });
      break;
    case 'duel':
      put('garden',after?10:11,50,37,20);
      if(!phase)put('actors2',10,50,39,11);
      spots=row(4,96,88);
      spots.forEach(([x],i)=>{put('garden',9,x,55,4);put('garden',8,x+(x>50?-3:3),81,4.5,x>50?'scale:-1 1':'');if(after&&!i)put('fx',1,x,55,10)});
      break;
  }
  if(phase&&['luzha','vyshibaly','petarda','musorovoz','divan','shashlyk','pochta','kucha','kanat','melki','stometrovka','duel'].includes(key)){
    spots[0]=[spots[0][0],spots[0][1],contact?2:3];
  }
  return {pieces:pieces.join(''),spots,bounds};
}
