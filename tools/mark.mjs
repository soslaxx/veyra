// Windows and eframe icons, drawn from the V in skin.rs. Node 22+, no packages.
import { deflateSync, crc32 } from 'node:zlib'
import { writeFileSync } from 'node:fs'
const left=[[0,.105],[.271,.105],[.525,.567],[.375,.884]]
const right=[[.375,.884],[.642,.156],[.692,.105],[1,.105],[.563,.85],[.51,.884]]
function inside(points,x,y) {
 let b=false
 for(let i=0;i<points.length;i++){
 const [u,v]=points[i], [w,t]=points[(i+1)%points.length]
 if((v>y)!=(t>y)&&x<u+(w-u)*(y-v)/(t-v))b=!b
 }
 return b
}
function shade(x,y){
 if(Math.hypot(Math.max(Math.abs(x-.5)-.27,0),Math.max(Math.abs(y-.5)-.27,0))>.226)return null
 const u=(x-.125)/.75,v=(y-.147)/.75
 if(inside(right,u,v))return [115-y*38,178-y*66,255]
 if(inside(left,u,v))return [222-y*53,233-y*44,255]
 return [10,13,22]
}
function chunk(type,payload) {
 const b=Buffer.alloc(payload.length+12)
 b.writeUInt32BE(payload.length,0)
 b.write(type,4)
 payload.copy(b,8)
 b.writeUInt32BE(crc32(b.subarray(4,-4)),b.length-4)
 return b
}
function mark(n) {
 const head=Buffer.alloc(13)
 head.writeUInt32BE(n,0);head.writeUInt32BE(n,4);head[8]=8;head[9]=6
 const buf=Buffer.alloc(n*(1+n*4))
 for(let i=0;i<n;i++)for(let j=0;j<n;j++){
 const sum=[0,0,0]
 let coverage=0
 for(let k=0;k<64;k++){
 const c=shade((j+(k%8+.5)/8)/n,(i+((k>>3)+.5)/8)/n)
 if(c){coverage++; for(let m=0;m<3;m++)sum[m]+=c[m]}
 }
 const start=i*(4*n+1)+1+4*j
 if(coverage)for(let m=0;m<3;m++)buf[start+m]=Math.round(sum[m]/coverage)
 buf[start+3]=Math.round(coverage/64*255)
 }
 return Buffer.concat([Buffer.from('89504e470d0a1a0a','hex'),chunk('IHDR',head),chunk('IDAT',deflateSync(buf)),chunk('IEND',Buffer.alloc(0))])
}
const sizes=[16,20,24,32,40,48,64,96,128,256]
const head=Buffer.alloc(6+16*sizes.length)
head.writeUInt16LE(1,2);head.writeUInt16LE(sizes.length,4)
let pos=head.length
const data=sizes.map((n,i)=>{
 const b=mark(n),idx=6+i*16
 head[idx]=head[idx+1]=n%256
 head.writeUInt16LE(1,idx+4);head.writeUInt16LE(32,idx+6)
 head.writeUInt32LE(b.length,idx+8);head.writeUInt32LE(pos,idx+12)
 pos+=b.length
 if(n===256)writeFileSync('assets/veyra.png',b)
 return b
})
writeFileSync('assets/veyra.ico',Buffer.concat([head,...data]))
