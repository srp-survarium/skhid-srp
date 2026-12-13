// Route Zero. After midnight the tram collects the people left behind on punched tickets.
import {path as P,line as L,oval as O,dot as D,pos as at,box as B,repeat as rep,star as S,ring as R,svg,label as text} from './ink.mjs'
const k='#14172c',b='#262950',ind='#354876',sea='#237d83',jade='#57c6b1',mist='#a5e5ce',w='#fff2c3',o='#ffb541',r='#de5826',s='#ad3841',ice='#d7fff2'
function ghost(ink,cap=false){
 let a=P('M-25 35Q-18 25 -22 3Q-24 -27 1 -27Q25 -27 24 2Q24 20 32 27Q17 28 11 22Q14 31 16 34Q0 33 -5 26Q-11 38 -25 35',ink)+
 P('M-23 27Q-9 22 -12 -3Q-12 -24 6 -26Q-23 -29 -22 -2Q-19 14 -23 27',ink===k?b:mist)+O(-7,-3,3.8,7.3,k)+O(8,-4,3.8,7,k)+O(1,8,2.2,3.1,k)
 if(cap)a+=at(-2,-24,1,P('M-26 -10Q0 -17 28 -12L19 0H-19Z',k)+P('M-20 1Q7 9 23 0L17 -4H-19Z',ind)+L('M-21 -3L19 -3',o,2)+D(0,-8,4,o)+D(0,-8,2,k),-8)
 return a
}
function moon(x,y,size){
 return D(x,y,size,o)+D(x+size*.24,y-size*.19,size*.84,b)+S(x+size*.08,y-size*.33,size*.23,w)
}
function ticket(){
 return B(-92,-32,184,64,k,6)+B(-89,-29,178,58,w,3)+B(-86,-26,172,52,sea,1)+B(-84,-24,168,48,'#ecce8d')+
 rep(25,i=>L('M'+(-84+i*7)+' -22l-5 5M'+(-84+i*7)+' 22l5 -5',sea,1.3))+
 rep(2,i=>at(i?68:-68,0,1,rep(10,j=>D(i?-15:15,-26+j*6,1.55,k))+R(0,0,11,sea,2)+D(0,0,7,k)+S(0,0,5,o)))+
 rep(6,i=>at(-42+i*16.8,0,1,[1,4].includes(i)?O(0,0,7,12,k)+O(0,0,3.3,8.5,w):D(0,-6,6.6,k)+D(0,5,7.2,k)+D(0,-6,3,w)+D(0,5,3.4,w)))+
 L('M-49 -16H48M-49 16H48',r,1.6)+rep(2,i=>D(i?89:-89,0,4,k))
}
function city(start,y,count,scale=1){
 return at(start,y,scale,rep(count,i=>{
    const H=[26,43,33,64,43,47,37,29,53][i%9],x=26*i
    return B(x,-H,28,H+12,i%3===0?b:k)+B(x+6,-H-6,9,7,k)+
      (i%5===1?L('M'+(x+10)+' '+(-H)+'v-18m-5 2h12',k,2):'')+
      rep(3,j=>rep(Math.floor((H-2)/11),l=>B(x+5+j*7,-H+6+l*10,3.5,5,(i+j+l)%4===1?o:(i+2*j+l)%3?ind:sea)))
 }))
}
function car(far){
 let a=B(43,83,1300,337,b)
 // A printed ticket sits inside the rear panel. The zero route runs through its punched holes.
 a+=B(65,219,218,191,sea)+B(74,218,12,212,k)+B(82,217,4,212,jade)
 a+=at(176,262,.959,ticket(),-1)
 a+=P('M84 395H278L278 453H84Z',k)+rep(2,i=>L('M84 '+(404+i*6)+'H267',i?o:jade,2))
 // silvery roof, gilded window frames. Shape of the two openings is the window glass.
 a+=P('M267 216H1350V293H267Z',sea)+B(268,225,1078,13,jade)+B(268,233,1070,3,w)+B(268,280,1090,4,o)
 a+=B(469,110,885,25,sea)+B(471,121,833,4,jade)+B(464,138,895,4,o)
 a+=L('M473 239L556 110H1222L1317 242',jade,6)
 a+=L('M490 238L565 118M1313 239L1236 119M811 141Q837 155 820 218',o,3)
 a+=rep(3,i=>L('M'+(953+i*47)+' 215L'+(989+i*47)+' 162',w,2))
 a+=R(524,205,20,k,8)+R(524,205,22,o,3)+R(524,205,26,jade,1.7)
 a+=L('M464 219H490M460 225H502M456 231H510M548 224H568',o,2.7)
 a+=rep(9,i=>S(488+((i*97)%802),i%2===0?261:151,6.4,w))
 a+=moon(1279,202,25)+S(1286,204,7,w)+S(1262,181,4.2,mist)
 a+=B(784,238,70,42,k,5)+B(789,241,60,35,o,4)+B(791,243,56,31,k,2)+O(819,258,10,14,w)+O(819,258,5.5,10,k)+L('M797 257H803M836 257H842',o,2.7)
 // Side lettering only on the two unique strips. A tiny passenger appears on the way home.
 a+=B(454,290,430,89,k)+B(454,297,430,6,o)
 // The destination blind reads correctly from each side.
 let windows=rep(5,i=>at(48*i,0,1,B(2,0,43,43,i%2?o:'#e48128',5)+B(4,3,39,28,i===3?w:'#ffcb63',2)+P('M6 4H21L6 19Z',w)+L('M2 11H45',k,2)+B(32,2,2,41,r)+
      (i===2 && far?at(21,27,.56,ghost(ice)):i%3===1?D(23,23,6,k)+O(23,40,9,14,k):B(12,33,22,11,b,4))))
 windows+=B(245,2,131,41,o,5)+B(248,5,125,35,k,3)+text(311,29,19,far?'ДОДОМУ':'ПІВНІЧ',w,1)
 a+=at(far?856:476,309,far?-1:1,windows,0,1)
 a+=B(450,355,432,8,sea)+B(450,363,430,3,jade)
 // conductor rising moon, punched stars and reflected city
 a+=B(272,260,192,232,b)+B(280,260,4,223,sea)+B(450,260,4,227,sea)
 a+=rep(27,i=>S(290+(73*i)%160,274+(i*29)%139,i%5?2.3:5,i%3?jade:w))
 a+=D(367,337,67,k)+R(367,337,70,jade,3)+R(367,337,60,o,2)+D(367,336,55,o)
 a+=rep(24,i=>at(367,337,1,D(0,-65,i%3?1.1:2.4,w),15*i))
 a+=P('M316 356Q366 336 418 353L408 375L368 393L326 374Z',r)
 a+=at(368,333,1.31,ghost(ice),-6)
 a+=L('M359 353Q352 326 329 342Q325 354 332 368M379 351Q392 324 411 342Q422 359 405 366',k,4)
 a+=L('M358 352Q348 332 332 345M383 352Q391 334 406 344',jade,6)
 a+=O(341,357,9,7,w)+O(397,357,10,7,w)+B(350,365,37,19,k,3)+L('M352 368H385',o,2.2)
 a+=city(273,419,10,.745)+B(272,416,196,65,k)+B(272,412,194,4,jade)
 a+=rep(26,i=>L('M'+(279+7*i)+' 422v'+(8+(37*i)%47),i%3===0?sea:i%4?ind:o,2.6))
 // Blue city with lit windows. Air line sweeps through the buildings, little moon out in front.
 a+=B(865,290,495,108,ind)+moon(1192,322,35)+S(1142,312,6,w)+S(1109,304,4,mist)
 a+=P('M868 325L952 306L1040 332L1112 322L1248 345L1340 317V405H868Z',sea)
 a+=city(860,380,21,.94)
 a+=L('M866 298Q973 326 1050 299Q1198 343 1325 275M869 290Q963 320 1050 295Q1191 333 1329 268',k,2)
 a+=L('M1050 285V386M1058 290H1034M1304 285V398',k,4)
 a+=rep(39,i=>L('M'+(866+12*i)+' 381v'+(6+(17*i)%22),i%5===0?o:sea,4))
 a+=B(1320,229,4,172,o)+B(1329,232,6,169,jade)
 a+=P('M458 373L643 399L855 381V428L458 428Z',sea)+B(461,394,395,4,jade)
 a+=P('M637 422L690 420L574 576H546Z',sea)+L('M662 414L551 581',o,4)
 a+=B(592,541,78,6,k)+L('M565 551L645 551',sea,4)
 return a
}
for(const [i,name] of ['left','right'].entries())svg(name,1600,680,car(i))
let roof=B(0,0,1600,300,sea)+rep(2,i=>B(0,108+i*81,600,4,jade))+B(189,126,287,48,k,10)
roof+=L('M225 150H473',o,3)+rep(5,i=>D(233+i*55,150,6,k)+R(233+i*55,150,6,o,2.2))
roof+=at(148,150,.88,ghost(w,true),90)+at(545,150,.64,ghost(w),90)
svg('deck',1600,300,roof)
svg('reflection',1600,680,B(260,240,240,280,k)+rep(34,i=>L('M'+(277+5.5*i)+' 258v235',i%3===0?sea:i%4?ind:o,2.1))+rep(10,i=>S(287+i*16,300+((17*i)%146),4,w)))
