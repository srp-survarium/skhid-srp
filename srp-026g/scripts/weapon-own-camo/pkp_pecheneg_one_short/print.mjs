// One Short. Original vector separations in the model's three orthographic views.
// No fonts or bitmaps. Positions in these plates correspond directly to make_maps.py.
import { writeFileSync } from 'node:fs'
const K='#101923', B='#193741', T='#226168', L='#559893', F='#9ebca8',
      S='#dfcf9e', W='#f5e1b5', R='#c54528', C='#e56234', D='#852e23', Y='#f4bb48'
const path=(d,c=K,more='')=>'<path d="'+d+'" fill="'+c+'" '+more+'/>'
const line=(d,c,w,a=1)=>path(d,'none','stroke="'+c+'" stroke-width="'+w+'" opacity="'+a+'"')
const dot=(x,y,r,c)=>'<circle cx="'+x+'" cy="'+y+'" r="'+r+'" fill="'+c+'"/>'
const oval=(x,y,r,s,c)=>'<ellipse cx="'+x+'" cy="'+y+'" rx="'+r+'" ry="'+s+'" fill="'+c+'"/>'
const box=(x,y,w,h,c,r=0)=>'<rect x="'+x+'" y="'+y+'" width="'+w+'" height="'+h+'" rx="'+r+'" fill="'+c+'"/>'
const tr=(a,b)=>'<g transform="'+a+'">'+b+'</g>'
const pos=(x,y,scale,body,ang=0,h=scale)=>tr('translate('+x+' '+y+') rotate('+ang+') scale('+scale+' '+h+')',body)
const repeat=(n,f)=>Array.from({length:n},(_,i)=>f(i)).join('')
const star=(x,y,s,c=W)=>pos(x,y,s,path('M0 -1Q.1 -.13 .8 0Q.1 .13 0 1Q-.1 .13 -.8 0Q-.1 -.13 0 -1',c))
const svg=(name,w,h,body)=>writeFileSync(name+'.svg','<svg xmlns="http://www.w3.org/2000/svg" width="'+w+'" height="'+h+'" viewBox="0 0 '+w+' '+h+'" stroke-linecap="round" stroke-linejoin="round">\n'+body.replaceAll('/>','/>\n')+'</svg>\n')
const fishShape='M-89 -12 Q-78 -10 -67 -2 Q-34 -8 -9 -11 C22 -15 64 -12 87 -2 L82 0 L88 1 C68 10 34 15 -7 11 Q-43 7 -67 2 Q-84 13 -90 12 L-82 0Z'
function sprat({gold=false,empty=false,bone=false}={}){
 let a=gold?Y:W, b=gold?C:F, c=gold?D:T
 if(empty)return path(fishShape,D)+path(fishShape,'none','stroke="'+Y+'" stroke-width="1" stroke-dasharray="3.5 4"')+
       line('M-65 0Q-7 -12 54 -6M-5 8Q28 11 66 6',R,1.3)+star(40,1,3,Y)
 let head=path('M52 -11 Q71 -10 88 -2L82 0L89 1Q72 10 52 11 Q60 0 52 -11',a)+
    path('M60 7 Q62 4 65 4 L72 6Z',b)+line('M52 -10 Q62 0 52 11 M49 -7 Q54 -1 50 5',K,1.4)+
    dot(70,-2,5.1,K)+dot(70,-2,3.8,gold?W:Y)+dot(71,-2,2.7,K)+dot(72,-3,1,W)
 if(bone)return path('M-86 -12L-66 0 -86 12 -82 1Z',S)+
       line('M-70 0 Q-17 -3 56 0',W,2.8)+repeat(13,i=>pos(i*8.6-49,-1,1,line('M-5 -9L1 0 -5 9',S,2),0,.55+.44*Math.sin(i/6)))+head
 return path('M-12 -7L2 -18 13 -18 7 -9 M-42 5L-28 12 -23 6M28 10L32 16 17 10',c)+
    path(fishShape,b,'stroke="'+K+'" stroke-width="1.6"')+
    path('M-69 0 Q-7 -19 53 -10 L57 -2Q-8 -7 -69 0Z',c)+
    line('M-60 0 Q-1 -11 42 -8',L,1.3)+
    path('M-63 1 Q8 -5 56 1 L52 11 Q7 16 -63 1',a)+
    repeat(14,i=>pos(i*6.2-47,0,1,path('M0 -1 Q5 -3 3 -6 Q8 -2 0 -1',K)+path('M0 4 Q3 2 3 .5 Q6 3.5 0 4',b)+dot(0,-2.5,.9,a),0,.62+.42*Math.sin(i/6)))+
    path('M43 1L20 9 37 2Z',c)+line('M-85 -8L-71 -1 M-85 9L-71 1',c,1.4)+head
}
function paw(c){
 return path('M-6 7 Q-11 5 -6 0 Q-1 -6 3 -3 Q12 4 7 7 Q5 9 0 7 Q-2 6 -6 7',c)+
       pos(-9,-4,1,oval(0,0,2.4,3.7,c),-29)+pos(-3.4,-8,1,oval(0,0,2.4,3.7,c),-10)+
       pos(3,-8,1,oval(0,0,2.5,3.8,c),13)+pos(8.7,-4,1,oval(0,0,2.1,3.4,c),26)
}
// Graphic of the inspector. A nick out of her ear, forked brows, long mismatched whiskers.
function face(full=false){
 const ear='M-77 -56 Q-75 -62 -65 -56L-35 -39 Q-9 -46 31 -41L54 -52 55 -44 62 -55 74 -60Q78 -61 77 -53L71 -6 81 0 72 3 82 10 69 11Q46 42 1 43Q-53 44 -70 15L-85 12 -75 6 -82 0 -72 -5Z'
 let out=path(ear,K,'stroke="'+S+'" stroke-width="2.6"')+
   path('M-72 -51 L-44 -36 Q-59 -29 -68 -19Z M70 -50L66 -20 45 -37 53 -42 56 -37 62 -46Z',R)+
   path('M-69 -45L-55 -35 -64 -34M66 -43L62 -31 56 -36',C)+
   path('M-30 -35L-16 -23 -19 -36 -6 -20 -10 -38 Q-19 -38 -30 -35 M13 -37L7 -17 25 -37 20 -24 34 -35',B)+
   path('M-76 0 L-57 3 -67 5 -51 11 -73 11 -64 8 M75 0 L56 3 67 5 54 11 72 11 66 8',T)
 for(let s of [-1,1]){
    let eye=full?
      path('M-21 -1 Q-1 -25 22 2Q-1 -11 -21 3',Y)+path('M-20 1Q-1 -8 19 2Q-4 -1 -20 1',S):
      path('M-24 -6Q-8 -23 15 -12L24 -8 C14 12 -9 15 -24 -6Z',Y)+
      path('M-22 -6Q-8 -20 18 -10 Q-7 -15 -22 -3Z',W)+
      pos(-5,0,1,oval(0,-3,6.6,11.8,K)+dot(-2,-8,2.75,W),-8)+
      path('M-17 4Q2 12 20 -1Q3 16 -17 4',C)
    out+=pos(s*33,full?-1:-3.6,s,eye,-s*4,1.04)+pos(s*33,-1,s,
      path('M-18 -14 Q-12 -23 8 -20Q-11 -18 -18 -14',L)+
      line('M-8 12 Q31 4 73 13M-10 15 Q39 14 67 24M-9 18 Q29 21 55 35',W,1.68)+
      dot(-12,10,1.2,F)+dot(-16,14,1.6,F)+dot(-11,18,1,F),0,1)
 }
 out+=pos(0,full?0:4,1,path('M-8 5 Q0 2 8 5 L1 12 -1 12Z',C)+line('M0 10Q-1 19 -12 17 M0 10Q3 20 12 16',S,1.7),0,1)
 if(full)out+=path('M-2 16 Q4 27 16 31 Q30 30 24 20 L12 16 Q2 19 -2 16',C)+line('M2 18L15 25',D,1.7)
 return out
}
function curl(x,y,s,r){
 return pos(x,y,s,path('M-22 8 Q-21 -14 0 -15 Q19 -14 22 8 Q12 16 0 13 Q-15 17 -22 8',K,'stroke="'+S+'" stroke-width="2.25"')+
        line('M-9 13Q-10 3 -7 2M7 13Q5 5 9 2',S,1.6)+path('M-16 -4 Q-1 -18 13 -6L-1 -9Z',T),r)
}
function breakers(){
 return path('M-20 92Q98 46 184 79 C304 144 342 52 458 52 L550 127 591 88 C694 6 723 144 875 71Q920 52 999 68 L1000 260H-20Z',T)+
 path('M-1 112Q69 61 167 82 C316 131 340 78 383 77Q326 143 192 127Q44 95 -1 147 M591 97Q637 55 736 89Q815 116 886 76Q843 120 762 109Q629 82 591 97',L)+
 path('M0 144 Q56 107 155 126 C255 145 303 125 379 93Q283 171 202 171Q81 128 0 181 M595 124 C658 82 745 178 888 81Q788 188 635 155Z',B)+
 path('M-5 119 Q72 68 171 90 Q65 72 -5 128 M173 142Q235 153 319 125 Q251 161 173 142 M652 75C723 53 780 143 894 69 Q830 122 758 101Q686 75 652 75',F)+
 line('M22 135Q77 102 145 117 M617 96Q650 77 702 92M719 95Q789 123 842 102',S,1.6)+
 path('M220 159 C273 154 310 114 339 122Q270 147 220 159 M272 102 Q323 102 351 82 Q318 110 272 102 M770 85Q809 94 860 78 Q812 101 770 85',K)
}
// Tail tucked around the hole in the silhouette, pale tip goes over the ridge.
function tail(){
 let d='M459 117 C329 64 299 184 122 148 C29 132 18 42 176 85Q212 95 241 88'
 return line(d,K,23)+line('M458 123C315 68 285 190 120 154',B,5)+
 line('M152 79Q213 98 241 88',S,23)+

 path('M159 73L170 82 165 94 177 97 181 75 M199 78L204 91 199 102 218 102 209 87 213 78 M96 132L96 142 89 148 99 153 110 134 M129 139L131 153 124 159 146 164 144 142 M168 141L168 164 184 163 180 141 M53 110L74 96 70 87 52 96 M69 74L82 87 94 84 84 68',T)+
 line('M205 86Q222 89 240 84',W,2.1)
}
function wheel(cx,cy,r){
 let q=dot(0,0,104,S)+dot(0,0,100,R)
 q+=repeat(30,i=>tr('rotate('+(i*12)+')',path('M0 -32L-4 -98 6 -98Z',C)))
 q+=dot(0,0,70,R)+line('M-86 -37A94 94 0 0 1 -53 -77 M80 -49A94 94 0 0 1 94 0',Y,1.6)
 return pos(cx,cy,r/100,q)
}
function shoal(far){
 let out=''
 for(let [x,y,size,angle] of [[209,143,.31,-8],[257,102,.405,-14],[312,79,.24,-15],[365,64,.28,-2],[304,119,.19,-15],[215,111,.107,15],[148,143,.19,2],[718,84,.16,2],[779,92,.385,4],[834,81,.18,-9],[813,115,.32,-7],[735,122,.135,3],[879,94,.185,-18]]){
    let u=x<400?-1:1
    if(far&&x===718)continue
    if(far)u=-u
    out+=pos(x,y,u*size,sprat({gold:x===257||x===840}),angle,size*1.35)
 }
 out+=repeat(23,i=>{let x=160+(i*137)%260, y=69+(i*37)%86;return dot(x,y,.8+i%4*.45,i%2?F:L)})
 out+=star(334,96,7)+star(228,122,5,Y)+star(818,85,5)+star(751,119,4,Y)+star(724,77,5,S)
 return out
}
function side(far){
 let x=far?414:535, y=far?87:84
 let out=box(0,0,1200,300,B)+breakers()+tail()+shoal(far)
 // Two arcs of the sun bridge body and shoulder. The moonlit fish cuts across both.
 out+=wheel(x,y,117)
 out+=star(x-92,y-18,8)+star(x+98,y+12,6,Y)+star(x+76,y+45,5)
 out+=pos(x,y,.97,face(far),far?-4:1,.82)
 if(!far){
   out+=pos(534,114,1.24,sprat(),-1,1.06)+path('M517 100L524 110 526 100 M540 99L542 109 549 98',W)
   out+=curl(514,129,.69,-8)+curl(580,128,.66,12)
 }else{
   out+=pos(634,99,.92,sprat({bone:true}),-4,1.15)+curl(344,129,.69,4)+curl(482,128,.7,-9)
 }
 return out
}
svg('catch',1200,300,side(false))
svg('after',1200,300,side(true))
// Nearest top, the inspector peers around the edge. Positive model X is left from behind.
function peek(){
 let q=path('M-71 22L-77 -58 -31 -39Q0 -45 31 -39L54 -52 55 -44 63 -55 77 -58 71 22Z',K,'stroke="'+S+'" stroke-width="2.8"')
 q+=path('M-71 -49L-45 -34 -64 -24 M70 -50L63 -20 45 -37 53 -42 56 -37 62 -46Z',C)+path('M-28 -38L-10 -25 -15 -40 0 -29 13 -40 10 -24 27 -38',T)
 for(let s of [-1,1]){
    q+=pos(s*27,-1,1,oval(0,0,21,19,Y)+oval(5,0,11,18,K)+dot(8,-8,4.2,W))
 }
 return q+path('M-8 12H8L0 19Z',C)+path('M-95 20H95V40H-95Z',T)+line('M-90 21H90',W,3)
}
let deck=box(0,0,1200,200,B)+path('M26 88Q142 126 222 98 C367 39 500 142 666 84 Q894 135 970 83 L988 140H26Z',T)+
 path('M82 116Q176 93 227 91Q134 95 123 119 M363 103Q498 140 723 80Q511 123 363 103 M638 95Q789 114 889 83 Q816 123 638 95',L)+
 path('M120 89Q206 75 254 110 Q198 84 120 96 M395 85Q516 105 577 82 Q496 111 395 85',S)+
 pos(238,99,.48,sprat(),4,.65)+wheel(327,100,29)+
 pos(323,100,-.205,peek(),90,.404)+
 pos(312,113,.179,curl(0,0,1,7),95,.33)+pos(312,87,.179,curl(0,0,1,-7),95,.33)+
 pos(522,100,.56,sprat({bone:true}),0,.86)+
 pos(622,103,.42,sprat({gold:true}),0,.62)+
 pos(752,97,.36,sprat(),-4,.44)+pos(817,105,.24,sprat(),-4,.36)+
 star(735,108,3)+star(554,87,4,W)+star(492,111,3)+star(223,87,3,Y)
for(let [x,y,a] of [[359,86,62],[384,114,71],[409,86,85],[471,89,82],[557,113,91],[594,95,72]])deck+=pos(x,y,.76,paw(C),a)
svg('watch',1200,200,deck)
// Wide face: the actual creases on the box set the leading of the three rows.
let oil=box(0,0,238,140,D)+box(9,8,220,125,R,10)
for(let i=0;i<3;i++){
 let y=32+i*38.3
 oil+=box(25,y-15,188,30,D,8)+box(28,y-13,182,26,i===1?R:B,6)+
   pos(119,y,i===2?-.96:.96,sprat({empty:i===1}),0,.88)
}
oil+=line('M16 21V117M222 21V117',Y,1.3)+line('M23 125H215',C,1)
svg('tin',238,140,oil)
// Lettering drawn as six cut blocks, mirrored into the UV, never into the label.
const word=path('M0 0H4V7L9 0H14L8 8L14 18H9L4 10V18H0Z M16 0 H20V18H16Z M23 18V14Q26 14 26 9V0H38V18H34V4H30V10Q30 19 23 18 M41 0H45V6H49Q54 6 54 12Q54 18 49 18H41Z M45 10V14H48Q50 14 50 12Q50 10 48 10Z M56 0H60V7L65 0H70L64 8L70 18H65L60 10V18H56Z M71 18L76 0H82L87 18H82L81 14H77L76 18Z M77.5 10H80.5L79 4Z',W,'fill-rule="evenodd"')
const letters={
 'В':'M0 0V10H4C9 10 8 5 4 5H0H4C8 5 8 0 4 0Z',
 'Т':'M0 0H8M4 0V10',
 'О':'M0 3Q0 0 4 0Q8 0 8 3V7Q8 10 4 10Q0 10 0 7Z',
 'М':'M0 10V0L4 6 8 0V10',
 'А':'M0 10L4 0 8 10M2 7H6',
 'І':'M3 0H5 M4 0V10M3 10H5',
 'Д':'M0 11V9H9V11M1 9L3 0H7V9',
 'Е':'M8 0H0V10H8 M0 5H6',
 'С':'M8 2Q7 0 4 0Q0 0 0 4V7Q0 10 4 10Q7 10 8 8',
 ' ':''
}
const type=(str,c)=>[...str].map((k,i)=>pos(12*i,0,1,line(letters[k],c,1.9))).join('')
let end=box(0,0,90,135,T)+box(8,5,74,122,R,7)+
   line('M10 15V119H80V15M13 16V116H77V16',Y,1)+
   pos(30,26,.54,type('ОДЕСА',W))+
   pos(17,41,.63,word,-4,.79)+pos(19,61,.55,type('В ТОМАТІ',W))+
   path('M7 85Q30 69 47 79 Q71 91 84 76V118H7Z',B)+
   path('M7 94Q33 74 61 95Q40 86 7 103 M83 84Q70 96 53 89Q76 105 83 92',L)+
   pos(44,91,.357,sprat({gold:true}),-6,.66)+line('M20 107H69',S,1.3)+star(45,107,4,W)+
   line('M8 118H82 M7 122H83',Y,1.4)
svg('label',90,135,end)
let inspector=box(0,0,90,135,T)+box(9,2,72,124,R,6)+line('M13 10V117H77V10',Y,1.4)+
    dot(45,58,27,S)+dot(45,58,24,D)+pos(45,59,1.68,paw(W),-16)+
    pos(18,94,.62,word,-4,.65)+pos(19,108,.55,type('В ТОМАТІ',W))+
    line('M7 122H83',Y,1.4)
svg('seal',90,135,inspector)
svg('floor',232,82,box(0,0,232,82,B)+line('M7 10H224V72H7Z',T,2)+pos(42,41,.32,sprat({bone:true}),-81,.81)+
   line('M63 14H146V66H63Z M64 29H144',L,1.1)+
   path('M70 18H79V25H70Z M133 18H140V25H133Z',Y)+
   pos(161,49,1.24,paw(R),72)+pos(186,27,1.24,paw(C),90)+pos(205,54,.88,paw(D),75))
