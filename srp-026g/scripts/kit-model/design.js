'use strict';
// Writes the design of docs/notes/three-level-play.md (armour, isolation, falloff by class, the level 1
// SMG, AKS-74U and sniper numbers) into a copy of the content tables, for scripts/kit-model/model.js.
//   node scripts/kit-model/design.js <srp-026g folder> <folder holding a copy of content-edit/*.tsv>
// A starting point for the real tables, not their source: pockets, containers, set bonuses, recoil and
// ammo are in the note only.
const fs=require('fs');const W=process.argv[2],OUT=process.argv[3];
const M=require(W+'/scripts/kit-model/model.js');
// set: [chest, back, arms, legs, iso per piece]
const D={animal_skin:[.20,.20,.20,.20,.05],biker:[.20,.20,.20,.20,.05],private:[.25,.25,.25,.25,.05],quilted:[.20,.20,.20,.20,.05],bandit:[.28,.28,.28,.28,.05],chemical:[.20,.20,.20,.20,.15],hunter_jacket:[.25,.50,.30,.28,.05],ozk_uv:[.28,.28,.28,.28,.10],survivor:[.28,.28,.28,.28,.05],thug:[.30,.30,.30,.30,.05],light_vest:[.30,.30,.30,.30,.05],marodeur:[.38,.38,.38,.38,.05],novice:[.34,.34,.34,.34,.05],corsair:[.50,.30,.15,.40,.05],reinforced:[.45,.45,.45,.45,.05],saboteur:[.30,.30,.30,.30,.05],army:[.50,.50,.01,.42,.05],bomber:[.33,.33,.33,.33,.05],hunter:[.40,.40,.40,.40,.05],loner:[.42,.42,.42,.40,.05],paratrooper:[.38,.38,.38,.38,.05],
 explorer:[.45,.45,.45,.45,.45],scout:[.75,.55,.35,.58,.20],viper:[.55,.55,.55,.55,.10],pathfinder:[.55,.80,.60,.60,.20],shturm:[.72,.72,.72,.72,.10],stalker:[.50,.50,.50,.50,.20],warrior:[.65,.65,.65,.65,.20],watchman:[.58,.58,.58,.58,.20],
 sniper:[.62,.62,.62,.62,.20],combat:[.78,.78,.78,.78,.20],leshy:[.65,.92,.70,.70,.25],molot_um2:[.82,.82,.82,.82,.20],omicron:[.72,.72,.72,.72,.55],veles:[.78,.78,.78,.78,.25],firefighter:[.80,.80,.80,.80,.60],keeper:[.81,.81,.81,.81,.30],mercenary:[.70,.70,.70,.70,.20],ozk_18kb:[.70,.70,.70,.70,.75],duty:[.89,.89,.89,.89,.30],freedom:[.86,.86,.86,.86,.30],heavy_armour:[.88,.88,.88,.88,.20],nomad:[.90,.72,.50,.78,.30],pilgrim:[.82,.82,.82,.82,.65],zubr_um4:[.92,.92,.92,.92,.30]};
const N={};const cap={1:.05,2:.20,3:.30};
for(const [s,d] of Object.entries(D)){const set=M.sets[s];if(!set)throw new Error(s);const vest=set.pieces.map(k=>M.pieces[k]).find(p=>p.slot==='torso');const delta=vest?d[3]-(vest.armor+ (set.pieces.map(k=>M.pieces[k]).find(p=>p.slot==='legs')||{armor:vest.armor}).armor-vest.armor):0;
 const legsNow=(set.pieces.map(k=>M.pieces[k]).find(p=>p.slot==='legs')||vest||{armor:d[3]}).armor;
 for(const k of set.pieces){const p=M.pieces[k];const n={};
  if(p.slot==='torso'){n.armor=d[0];n.back=d[1];n.arms=d[2];}
  else if(['legs','gloves','boots'].includes(p.slot))n.armor=Math.max(0,+(p.armor+(d[3]-legsNow)).toFixed(2));
  if(p.slot!=='back')n.iso=(p.slot==='mask'&&d[4]<cap[p.level]+0.01)?Math.min(p.iso,2*d[4]):d[4];
  N[k]=n;}}
// pieces outside sets: level 1 body pieces follow the level's shift; isolation to the ordinary cap
for(const p of Object.values(M.pieces)){if(N[p.key]||p.grade===0)continue;const base=p.key.replace(/_(premium|special|v2)$/,'');const src=N[base];
 if(src){N[p.key]={...src};continue;}
 const n={};if(p.level===1&&['legs','gloves','boots','torso'].includes(p.slot)&&p.armor>0){n.armor=+(p.armor-0.18).toFixed(2);if(p.slot==='torso'){n.back=n.armor;n.arms=n.armor;}}
 if(p.slot!=='back'&&p.iso>cap[p.level])n.iso=p.slot==='mask'?Math.min(p.iso,2*cap[p.level]):cap[p.level];N[p.key]=n;}
function edit(file,fn){const L=fs.readFileSync(W+'/scripts/content-edit/'+file,'utf8').split('\n');let h=null;fs.writeFileSync(OUT+'/'+file,L.map(l=>{if(!l||l.startsWith('#'))return l;const c=l.split('\t');if(!h){h=c;return l;}fn(c,h);return c.join('\t');}).join('\n'));}
edit('armor.tsv',(c,h)=>{const n=N[c[0]];if(!n)return;if(n.armor!==undefined)c[1]=n.armor;if(n.back!==undefined)c[h.indexOf('back')]=n.back;if(n.arms!==undefined)c[h.indexOf('arms')]=n.arms;if(n.iso!==undefined)c[h.indexOf('ano')]=n.iso;});
const cls={};for(const g of M.guns)cls[g.key]=[g.cls,g.level];
edit('weapon-stats.tsv',(c,h)=>{const g=n=>h.indexOf(n);const base=c[0].replace(/_(premium|special|silencer|silencer_special)$/,'');const k=cls[c[0]]||cls[base];if(!k)return;const [cl,L]=k;
 const near=+c[g('near_m')],far=+c[g('far_m')];
 if(cl==='SMG'&&L===1&&+c[g('pierce')]<0.25)c[g('pierce')]=0.25;

 if(cl==='Shotgun'&&L<3&&!/ks_23/.test(c[0])){c[g('far_m')]=25;c[g('far_damage')]=0.4;}
 if(/wpn_ak_74u/.test(c[0]))c[g('damage')]=0.48;
 if(/wpn_(toz_122|rem_700)/.test(c[0])){c[g('damage')]=1.15;c[g('pierce')]=0.30;}});
// Isolation rolls: 5, 8 and 10 points instead of 15, 20 and 25 (the note, section 12).
edit('modifications.tsv',(c)=>{const v={1022:0.05,1023:0.08,1024:0.1,1182:0.05,1183:0.08,1184:0.1}[c[0]];if(v!==undefined)c[2]=v;});
console.log('pieces changed',Object.values(N).filter(n=>Object.keys(n).length).length);
