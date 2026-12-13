// The print is specified in model coordinates. x goes from the heel towards
// the far end, y down. Each bank of the river has its own landscape.
const fs=require('node:fs'), {sin,cos,PI,pow,exp,abs}=Math
const n=Number(process.argv[2]), N=require('./notes.js')[n]
const [black,deep,blue,sea,paper,red,gold,lo,hi]=N.palette
let body='', seed, back
function rnd(){seed=(Math.imul(seed,1664525)+1013904223)>>>0;return seed/4294967296}
const num=x=>Math.round(x*100)/100
const emit=t=>body+=t+'\n'
const group=(tf='',extra='')=>emit('<g transform="'+tf+'" '+extra+'>')
const end=()=>emit('</g>')
function path(d,fill='none',stroke='none',width=.35,o=1){emit(`<path d="${d}" fill="${fill}" stroke="${stroke}" stroke-width="${width}" opacity="${o}"/>`)}
const pen=(d,c,w,o)=>path(d,'none',c,w,o)
function circle(x,y,r,fill,c='none',w=.5,o=1){emit(`<circle cx="${x}" cy="${y}" r="${r}" fill="${fill}" stroke="${c}" stroke-width="${w}" opacity="${o}"/>`)}
function curve(count,f){
  let d=''
  for(let i=0;i<=count;i++) d+=(i?'L':'M')+f(i/count).map(num).join(' ')
  return d
}
function gradient(id,colors,radial=false){
  let tag=radial?'radialGradient':'linearGradient'
  emit(`<${tag} id="${id}">`+colors.map(([offset,color,opacity=1])=>`<stop offset="${offset}" stop-color="${color}" stop-opacity="${opacity}"/>`).join('')+`</${tag}>`)
}
function init(w,h){
  body=`<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="${w*6}" height="${h*6}" viewBox="0 0 ${w} ${h}" stroke-linejoin="round" stroke-linecap="round">\n<defs>\n`
  gradient('dawn',[[0,deep],[.1,sea],[.22,blue],[.34,deep],[.49,blue],[.64,sea],[.82,deep],[1,black]])
  gradient('glow',[[0,paper],[.33,gold,.99],[.6,red,.76],[1,red,0]],true)
  gradient('mist',[[0,sea],[.56,sea,.6],[1,sea,0]],true)
  gradient('shoal',[[0,blue],[.23,sea],[.39,gold],[.65,paper],[.78,sea],[1,deep]])
  gradient('foil',[[0,gold],[.4,paper],[.68,gold],[1,red]])
  gradient('fade',[[0,black,0],[.45,black,.7],[1,black,1]])
  emit(`<clipPath id="cut"><path d="${N.cut}"/></clipPath><clipPath id="pair"><path d="${N.shape}" clip-rule="evenodd"/></clipPath>
  <image id="note" xlink:href="notes/Belarus-1992-Bill-${n}-Obverse.jpg" x="0" y="0" width="1100" height="${N.height}" preserveAspectRatio="none"/>
  <filter id="ink" color-interpolation-filters="sRGB" x="0%" y="0%" width="100%" height="100%">
   <feComponentTransfer>
    <feFuncR type="linear" slope="1.51" intercept="${n===3?-.33:-.23}"/>
    <feFuncG type="linear" slope="1.44" intercept="${n===3?-.32:-.22}"/>
    <feFuncB type="linear" slope="1.43" intercept="${n===3?-.33:-.23}"/>
   </feComponentTransfer>
  </filter></defs>`)
}
function save(k){emit('</svg>');fs.writeFileSync(n+'-'+k+'.svg',body)}
function wheel(x,y,r,lobes,c,w=.42,o=.8,a=.21,spin=0){
  // A pair of intersecting engine-turned loops and their moving envelope.
  const k=lobes
  const d=curve(k*26,t=>{
    const f=t*PI*2+spin, s=sin(k*f+spin*2), q=r*(1+a*s)
    return [x+q*cos(f)+r*a*.61*cos(f*(k+1)),y+q*sin(f)+r*a*.61*sin(f*(k+1))]
  })
  pen(d+'Z',c,w,o)
}
function sun(x,y,r){
  circle(x,y,r*2.15,'url(#glow)')
  for(let j=0;j<5;j++) wheel(x,y,r*(1.16+j*.05),48,paper,.31,.52,.25,j*.024)
  circle(x,y,r,red,paper,1.3)
  circle(x,y,r-2.1,n===5?paper:'url(#foil)',black,.45)
  if(n===5){circle(x+6,y-2,r*.81,blue,sea,.6,.93);return}
  for(let i=0;i<38;i++){
    let f=(i+.5)/38*2-1,w=(r-3.1)*Math.sqrt(1-f*f), z=y+(r-3.1)*f
    pen(`M${x-w} ${z}h${2*w}`,red,.25+.75*(1+f)/2,.72)
  }
  for(let j=0;j<3;j++) wheel(x,y,r*(.75+j*.06),29,red,.42,.66,.23,j*.051)
}
function animal(mode,x,y,flip,angle){
  let [u,v,s]=N[mode]
  group(`translate(${x} ${y}) rotate(${angle}) scale(${flip?-s:s} ${s}) translate(${-u} ${-v})`)
  let part=mode==='detail'?'cut':'pair', curve=mode==='detail'?N.cut:N.shape
  path(curve,'none',black,2.23/s)
  path(curve,'none',paper,1.21/s)
  path(curve,'none',lo,.37/s)
  emit('<g clip-path="url(#'+part+')"><use xlink:href="#note" filter="url(#ink)"/></g>')
  end()
}
// A single bent horizon follows the sweep between the two wide faces.
const horizon=x=>55+105/(1+Math.exp((x-206)*.019))+13*Math.exp(-(((x-440)/114)**2))+2*sin(x*.047+n)
function pine(x,y,h,c,light){
  group(`translate(${num(x)} ${num(y)}) scale(${num(h/45)} ${num(h/45)}) rotate(${num(rnd()*8-4)})`)
  path('M-1 0L0 -47 L1 0Z',c)
  for(let i=1;i<=9;i++){
    let z=-45+4*i, q=(i+1.3)*(.56+rnd()*.35)
    for(let side of [-1,1]){
      const a=q*side*(.8+rnd()*.4)
      let d=`M0 ${z-5}q${a*.61} 5 ${a} 5.6l${-a*.37} -0.5l${a*.26} 2.5L0 ${z+2.6}Z`
      path(d,c)
      if(n===5)pen(`M0 ${z-3}l${a*.83} 3.5`,paper,.86,.95)
      else if(light && side>0)pen(`M1 ${z-2}l${a*.82} 2.6`,light,.6,.8)
    }
  }
  end()
}
function reeds(x,y,h,dir=1,c=black){
  group(`translate(${num(x)} ${num(y)}) scale(${num(h/30)*dir} ${num(h/30)})`)
  for(let i=0;i<9;i++){
    let u=(rnd()-.55)*26, v=-6-rnd()*20
    path(`M-1 2 Q${u*.69} ${v} ${u} ${v} Q${u*.6} ${v*.75} 1 1Z`,c)
    if(i>6){
      pen(`M0 0 Q${u/2} -17 ${u} -32`,c,.65)
      pen(`M${u*.8} -26L${u} -32`,c,2.3)
      pen(`M${u*.8+.5} -26L${u+.5} -32`,gold,.4)
    }
  }
  end()
}
function birds(x,y,size){
  group(`translate(${x} ${y}) scale(${size})`)
  for(let [a,b,r] of [[0,0,1.4],[14,-6,.88],[22,-3,.55],[-14,-3,.83],[-24,-8,.5],[-31,-9,.33]]){
    group(`translate(${a} ${b}) scale(${r}) rotate(-9)`)
    path('M-6 -3 Q-2 -3 0 -.5 Q2 -4 7 -3 Q2 -2 0 1.8 Q-1 -1 -6 -3',black)
    end()
  }
  end()
}
function billow(){
  // Bicolour lathe work nods to the changing interlace at the edge of the note.
  for(let j=0;j<45;j++){
    const d=curve(1150,t=>{
      let x=835*t, y=horizon(x)-87+j*1.77
      let a=t*295+sin(t*16)*3+j*.24
      return [x+3.1*cos(a),y+9*sin(x*.022+j*.037)+4*sin(a)]
    })
    pen(d,j%4===0?red:paper,.36,.33)
  }
}
function landscape(){
  path('M0 0H840V205H0Z','url(#dawn)')
  for(let [x,y,a,b] of [[79,108,116,75],[247,85,96,60],[376,72,100,36],[648,44,124,44],[755,49,85,39]]){
    group(`translate(${x} ${y}) scale(${a} ${b})`)
    circle(0,0,1,'url(#mist)')
    end()
  }
  billow()
  sun(back?112:87,n===5?105:back?110:115,n===5?42:back?44:49)
  sun(back?693:697,back?50:53,back?24:21)
  for(let i=0;i<150;i++){
    let x=rnd()*812,y=horizon(x)-rnd()*66
    path(`M${x} ${y}q${rnd()*13+2} -1.5 ${rnd()*23+25} -1.4Z`,paper,'none',0,.38)
  }
  for(let j=0;j<2;j++){
    let ridge=x=>horizon(x)-10+j*7+3*sin(.033*x+j*15)+3*cos(.07*x+j*3)+1.2*sin(x*.237)
    const col=j===0?blue:deep
    path(curve(980,t=>[t*838,ridge(t*838)+rnd()])+'L840 210H0Z',col)
    for(let x=0;x<831;x+=1+rnd()*3){
      let h=(rnd()**2*9+2)*(1+sin(x*.07+j)*.5)
      path(`M${x-2} ${ridge(x)+3} l2 -${h+3}l2 ${h+4}Z`,col)
    }
  }
  let copses=back?[[-7,6,36],[182,17,40],[283,7,24],[464,11,26],[571,10,26],[780,14,30]]:[[0,8,36],[149,18,44],[287,6,22],[395,8,18],[508,8,26],[721,9,27],[793,9,38]]
  for(let [x,k,h] of copses)for(let i=0;i<k;i++){
    let u=x+i*5.7+rnd()*6,q=h*(.25+.78*rnd())*(.6+.5*sin(i/k*PI))
    pine(u,horizon(u)+1,q,black,q>22?sea:null)
  }
  birds(back?373:654,back?59:31,.76)
  birds(back?245:250,back?86:85,.66)
  // Under the surface the same comb oscillates out of phase. Intersections
  // open up into the broad turns of the reflected sky.
  path(curve(540,t=>[t*840,horizon(t*840)])+'L840 210H0Z',black)
  for(let j=0;j<27;j++){
    const d=curve(495,t=>{
      let x=t*840
      let u=sin(t*31+j*.086+n)+.69*sin(t*16-j*.094)
      return [x,horizon(x)+j*(1.16+.48*u)+.18+sin(x*.096+j*.37)*j*.029]
    })
    pen(d,j===0?gold:j<7?'url(#shoal)':j<15?sea:blue,j===0?1.38:j<8?.81:.58,1-j*.017)
  }
  for(let j=0;j<550;j++){
    let x=20+rnd()*794, y=horizon(x)+rnd()**2*20
    path(`M${x} ${y} l${rnd()*11+2} -.6 l${rnd()*4} .8Z`,rnd()<.7?black:paper,'none',0,.71)
  }
}
// Woven eight-point ornament in the square at the top left of each 1992 bill.
function star(x,y,r,ink,hit){
  group(`translate(${x} ${y}) scale(${r/10})`)
  for(let i=0;i<4;i++){
    group('rotate('+i*90+')')
    path('M0 0L-2 -2V-10L0 -8.1L2 -10V-2Z',ink)
    path('M0 0L2 -2V-10L0 -8Z',hit)
    pen('M0 0L-10 -10M-3 -5V-7H-5V-5ZM-5 -3H-7V-5H-5Z',ink,.65)
    end()
  }
  end()
}
function ribbon(x,y,s,c,ink){
  group(`translate(${x} ${y}) scale(${s})`)
  for(let j=0;j<3;j++){
    pen(curve(820,t=>[t*320-160,3.8*sin(t*PI*55+j*.69)]),ink,.43,.83)
    pen(curve(820,t=>[t*320-160,-3.8*sin(t*PI*55+j*.69)]),c,.44,.74)
  }
  pen('M-160 -5H160 M-160 5H160',c,.62)
  end()
}
function bank(){
  // Foreground islands cut through both the pictorial print and its border.
  for(let [x,z,k] of [[13,186,34],[177,132,27],[255,110,15],[504,86,17],[735,70,20],[803,73,30]]){
    const l=x+rnd()*23
    path(`M${l-58} ${z+19}Q${l-29} ${z+2} ${l} ${z-3}q24 -2 48 10l40 15v55h-166Z`,black)
    for(let i=0;i<6;i++)reeds(x+rnd()*35,z+rnd()*6,k*(.35+.66*rnd()),rnd()>.5?1:-1,i===1?blue:black)
  }
  for(let i=0;i<11;i++){
    let y=i*1.62
    pen(`M14 ${200-y} Q133 ${125-y} 178 ${131-y} T298 ${99-y*.8} Q338 ${81-y*.63} 371 ${86-y*.6} T492 ${78-y*.45}`,i===1?gold:i===2?red:i%2?sea:blue,i===2?1.8:.37,.75)
  }
}
function cuff(){
  path('M762 0H838V82H744L752 65Z','url(#fade)')
  fold()
}
function fold(){
  // Register marks at the fold. The dark end is allowed to wear through.
  for(let [x,c,w] of [[765,gold,1],[769,red,4],[773,paper,.53],[800,red,.8],[804,gold,1.1]]){
    pen(`M${x+4} 0 l-17 84`,c,w,.9)
  }
  group('translate(779 41) rotate(11.4)')
  for(let j=-2;j<3;j++)star(0,j*20,7.85,paper,red)
  end()
}
function side(rev){
  back=rev;seed=1930+n*1467+rev*468
  init(840,210)
  landscape()
  bank()
  weather()
  if(!rev){
    animal('pair',n===3?85:87,n===3?113:n===5?114:116,true,n===3?-10:-6)
    // The broken reflection drops straight from the sky into the current.
    for(let i=0;i<9;i++){
      const x=696+5*sin(n+i*4.4), y=horizon(x)+i*1.14, w=15-i
      path(`M${x-w} ${y}l${w*2} -.6l-7 1.4Z`,i%2?paper:gold,'none',0,.78-i*.04)
    }
  }else{
    // One face watches the river. Its companion waits at the other end.
    animal('portrait',n===5?90:85,113,n!==5,n===5?2:-6)
    path('M0 177 Q107 149 143 136 Q170 128 226 119V210H0Z',black)
    for(let i=0;i<8;i++){
      pen(`M0 ${177+1.4*i} Q107 ${149+1.4*i} 143 ${136+1.4*i} Q176 ${124+1.2*i} 200 ${126+.85*i} Q236 ${128+.55*i} ${259+2*i} ${115-i}`,i===0?gold:i%2?blue:sea,.55,.88)
    }
    for(let i=0;i<8;i++)reeds(19+i*4.2,176-i*1.35,7+14*rnd(),-1,i===3?gold:black)

    emit('<clipPath id="bank"><path d="M608 8H756V63 Q704 56 666 64L608 71Z"/></clipPath><g clip-path="url(#bank)">')
    animal('detail',n===3?672:691,n===3?49:n===5?44:46,false,n===5?9:0)
    end()
    for(let i=0;i<5;i++)reeds(729+i*4,63,12+25*rnd(),1,i===4?blue:black)
    for(let i=0;i<4;i++)pen(`M622 ${68+i} Q676 ${56+i} 740 ${63+i}`,i===0?paper:blue,.79)
    village()
  }
  cuff()
  save(rev?'far':'near')
}
function shallows(rev){
  // The river continues below the surface. The silhouettes of the far bank
  // are inverted, then interrupted by light on the water.
  seed=19823+n+rev*618
  init(100,114)
  path('M0 0H100V114H0Z',black)
  group('translate(50 13) scale(52 92)')
  circle(0,0,1,'url(#mist)','none',0,.87)
  end()
  for(let bank=0;bank<2;bank++){
    group('translate(0 '+(bank?8:17)+') scale(1 -1)')
    for(let x=0;x<104;x+=3+rnd()*3){
      const h=(.38+.72*rnd())*(15+42*Math.abs(x-54)/45)
      pine(x,0,h,bank?black:deep,null)
    }
    end()
  }
  for(let j=0;j<52;j++){
    const y=2*j
    pen(curve(100,t=>[t*100,y+1.4*sin(7*t+j*.19)+.77*sin(t*24-j*.45)]),
        j%4===0?sea:j%4===1?black:blue,.45+.37*rnd(),.8-.011*j)
  }
  // Narrow, broken reflection of the sky, diffusing towards the bottom.
  for(let i=0;i<122;i++){
    const t=rnd(), y=6+t*81, x=52+(rev?1:-1)*10*sin(6*t)+(.5-rnd())*(9+51*t)
    const w=2+rnd()*16*(1-.5*t)
    path(`M${x-w/2} ${y}l${w} ${-.9+rnd()}l${-w*.56} ${.7+rnd()*.81}Z`,i%3===0?paper:i%3===1?gold:sea,'none',0,.96-t*.63)
  }
  group(rev?'translate(100 0) scale(-1 1)':'')
  for(let [x,y,w] of [[43,57,15],[68,76,9],[31,33,5]]){
    for(let i=1;i<=3;i++){
      const a=w*i*.63,b=a*.24
      pen(`M${x-a} ${y}a${a} ${b} 0 0 0 ${2*a} 0m-1 -1.5a${a} ${b} 0 0 0 ${-a*1.63} ${-b*.5}`,
          i===1?paper:sea,i===1?.83:.44,.86)
    }
  }
  // Each little pool catches something from its own season.
  if(n===10){
    for(let [x,y,s] of [[42,56,1],[67,75,.48]]){
      group(`translate(${x} ${y}) rotate(-14) scale(${s})`)
      path('M-12 0Q-5 -9 12 -3 Q5 5 -12 0',red,black,.7)
      path('M-11 0 Q-3 -7 12 -3 Q2 -2 -11 0',gold)
      pen('M-17 1Q-8 -1 9 -3',paper,.66)
      end()
    }
  }else if(n===3){
    group('translate(43 57)')
    path('M0 0L13 -3A14 4 0 1 0 13 0Z',blue,sea,.6)
    for(let a=-68;a<=68;a+=23){
      group('rotate('+a+')')
      path('M0 -1Q-5 -4 0 -12Q4 -6 0 -1Z',paper,gold,.5)
      end()
    }
    path('M-6 -3Q0 -7 6 -4L0 -1Z',gold)
    end()
  }else{
    for(let i=0;i<67;i++)circle(12+rnd()*76,10+rnd()*85,.23+rnd()**2*.8,paper,'none',0,.7)
    for(let [x,y,w] of [[39,56,12],[69,75,7],[59,42,5]]){
      path(`M${x-w} ${y}l${w} -3l${w} 2l-4 2h-${w}Z`,sea,paper,.5)
      pen(`M${x-w} ${y}l${w} 1l${w} -2`,paper,.8)
    }
  }
  for(let [x,h,s] of [[9,56,1],[16,52,1],[25,32,1],[78,26,-1],[83,41,-1],[93,60,-1]]){
    reeds(x,103,h,s,deep)
    reeds(x,107,h*.89,s,black)
  }
  path('M0 82Q29 107 72 98T100 88V114H0Z',black)
  end()
  save(rev?'verso':'recto')
}
function crest(){
  back=false;seed=n*30
  init(840,48)
  path('M0 0H840V48H0Z',deep)
  for(let j=0;j<22;j++){
    pen(curve(1100,t=>[840*t,1+j*2.05+sin(t*101+j*.42)*3+sin(t*20+j*.21)*4]),j%4===0?paper:sea,.39,.61)
  }
  for(let x of [70,194,543,738]){
    for(let j=0;j<4;j++)wheel(x,24,15+j*2.2,22,j%2?gold:blue,.39,.94,.18,j*.071)
    circle(x,24,13.8,black,paper,.8)
    star(x,24,8.35,red,gold)
  }
  for(let i=0;i<2;i++){
    group(`translate(0 ${i===0?10:38})`)
    ribbon(361,0,1.14,paper,blue)
    end()
  }
  for(let [x,w,c] of [[757,1.1,gold],[761,3.7,red],[765,.62,paper],[792,.9,red],[796,1.1,gold]]){
    pen(`M${x} 0V48`,c,w)
  }
  trail()
  save('crest')
}
side(false);side(true);shallows(false);shallows(true);crest()

function village(){
  // Windows above the spring flood. Their reflections separate in the current.
  let x=345,y=horizon(x)+3
  group('translate('+x+' '+y+')')
  path('M-54 4Q-16 -5 25 -2L60 2L8 4Z',black)
  for(let [x,z,r] of [[-16,0,1.3],[12,-1,.89],[33,-.3,.58]]){
    group('translate('+x+' '+z+') scale('+r+')')
    path('M-11 0V-8L-4 -15H8L14 -9V0Z',black)
    path('M-13 -7L-4 -16H9L16 -8H1L-4 -14Z',n===5?paper:red)
    pen('M-13 -7L-4 -16H9',paper,.69)
    for(let h of [-2,-4,-6])pen(`M-10 ${h}h23`,blue,.4)
    pen('M8 -14V-19H10V-13',black,1.6)
    pen('M-4 -5H-2M5 -5H7M10 -5H12',gold,2.7)
    pen('M-4 3H-1M5 4H7M7 6H12 M-3 7H-1',gold,.9)
    end()
  }
  end()
}

function weather(){
  if(n===3){
    // Marsh marigolds, clustered in the shallows.
    for(let [x,y] of [[162,121],[193,109],[402,82],[455,78],[625,66],[722,61]]){
      for(let i=0;i<5;i++){
        group(`translate(${x+16*rnd()} ${y-rnd()*10}) rotate(${rnd()*90-45})`)
        pen('M0 0Q-2 5 1 11',black,.72)
        for(let j=0;j<5;j++){
          group('rotate('+j*72+')')
          path('M0 0Q-1.6 -3 0 -3Q1.5 -3 0 0Z',paper)
          end()
        }
        circle(0,0,.92,red)
        end()
      }
    }
  }else if(n===5){
    for(let i=0;i<575;i++){
      let x=17+rnd()*748,y=horizon(x)-rnd()*72
      circle(x,y,.21+rnd()**3*.76,paper,'none',0,.76)
    }
    for(let i=0;i<40;i++){
      let x=127+rnd()*625,y=horizon(x)+rnd()*12,w=rnd()*12
      path(`M${x} ${y}l${w} -1.2l3 .3l-5 1.5Z`,paper)
    }
  }else{
    // At sunset the seed heads darken, and a few leaves catch the last light.
    for(let [x,y,h] of [[202,122,40],[256,106,38],[487,85,32],[637,65,21]]){
      group(`translate(${x} ${y}) rotate(19) scale(${h/40})`)
      pen('M0 0 Q-6 -19 0 -40',black,1.1)
      for(let i=0;i<13;i++){
        let z=10+i*2.35
        group(`translate(${-3*sin(z/40*PI)} ${-z}) scale(${i%2?-1:1} 1)`)
        path('M0 0Q6 -8 12 -7Q7 -1 0 0Z',i%3?black:red)
        pen('M1 -1L8 -5',gold,.42,.71)
        end()
      }
      end()
    }
  }
}

function trail(){
  for(let [x,y] of [[104,19],[121,28],[140,19],[156,26],[233,18],[250,27],[267,19],[282,28],[687,20],[704,26]]){
    group(`translate(${x} ${y}) rotate(${y>23?95:79})`)
    if(n===3){
      path('M0 4 Q-4 3 -2 0L-5 -3L-2 -2L-2 -6L0 -3L2 -6L2 -2L5 -4L3 1Z',gold,black,.7)
    }else{
      path('M0 -1Q2 -1 3 2Q4 5 0 4Q-4 5 -3 2Z',gold,black,.55)
      for(let [i,j] of [[-4,-1.7],[-1.45,-4],[1.45,-4],[4,-1.7]]){
        circle(i,j,1.28,paper,black,.53)
        if(n===5)path(`M${i-.7} ${j-1}l.7 -2l.7 2Z`,paper)
      }
    }
    end()
  }
}
