import { writeFileSync } from 'node:fs'
export const path=(d,c="#13121e",more='')=>'<path d="'+d+'" fill="'+c+'" '+more+'/>'
export const line=(d,c,w,a=1)=>path(d,'none','stroke="'+c+'" stroke-width="'+w+'" opacity="'+a+'"')
export const dot=(x,y,r,c)=>'<circle cx="'+x+'" cy="'+y+'" r="'+r+'" fill="'+c+'"/>'
export const oval=(x,y,r,s,c)=>'<ellipse cx="'+x+'" cy="'+y+'" rx="'+r+'" ry="'+s+'" fill="'+c+'"/>'
export const box=(x,y,w,h,c,r=0)=>'<rect x="'+x+'" y="'+y+'" width="'+w+'" height="'+h+'" rx="'+r+'" fill="'+c+'"/>'
export const tr=(a,b)=>'<g transform="'+a+'">'+b+'</g>'
export const pos=(x,y,scale,body,ang=0,h=scale)=>tr('translate('+x+' '+y+') rotate('+ang+') scale('+scale+' '+h+')',body)
export const repeat=(n,f)=>Array.from({length:n},(_,i)=>f(i)).join('')
export const star=(x,y,s,c="#fff1cd")=>pos(x,y,s,path('M0 -1Q.1 -.13 .8 0Q.1 .13 0 1Q-.1 .13 -.8 0Q-.1 -.13 0 -1',c))
export const svg=(name,w,h,body)=>writeFileSync(name+'.svg','<svg xmlns="http://www.w3.org/2000/svg" width="'+w+'" height="'+h+'" viewBox="0 0 '+w+' '+h+'" stroke-linecap="round" stroke-linejoin="round">\n'+body.replaceAll('/>','/>\n')+'</svg>\n')
export function label(x,y,size,str,ink,space=1,font='DejaVu Sans',weight=700){
 return '<text x="'+x+'" y="'+y+'" text-anchor="middle" fill="'+ink+'" font-family="'+font+'" font-size="'+size+'" letter-spacing="'+space+'" font-weight="'+weight+'">'+str+'</text>'
}
export function ring(x,y,r,c,w){return '<circle cx="'+x+'" cy="'+y+'" r="'+r+'" stroke="'+c+'" stroke-width="'+w+'" fill="none"/>'}
