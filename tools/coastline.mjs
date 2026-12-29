// Offline conversion of Natural Earth vector polygons to horizontal land intervals.
// node tools/coastline.mjs path/to/ne_50m_land.geojson
import { readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
const input = readFileSync(process.argv[2]);
if(createHash('sha256').update(input).digest('hex')!=='e874b27a51d146452be360cafb3cc50c86001074a67d534113e6534682f9826b')
    throw Error('Unexpected Natural Earth revision');
const W=4096, H=2048;
const rows=Array.from({length:H},()=>[]);
const features=JSON.parse(input).features;
for(const {geometry:g} of features){
  const polygons=g.type==='Polygon'?[g.coordinates]:g.coordinates;
  for(const polygon of polygons) for(const ring of polygon) {
    for(let i=1;i<ring.length;i++){
      const [x0,y0]=ring[i-1], [x1,y1]=ring[i];
      const a=(90-y0)/180*H-0.5, b=(90-y1)/180*H-0.5;
      for(let y=Math.ceil(Math.min(a,b));y<Math.max(a,b);y++){
        const lon=x0+(x1-x0)*(y-a)/(b-a);
        rows[y].push(Math.round((lon+180)/360*W));
      }
    }
  }
}
const data=[];
for(const row of rows){
  if(row.length%2)throw Error('Odd intersection count');
  row.sort((a,b)=>a-b);
  data.push(row.length,...row);
}
const out=Buffer.alloc(2*data.length);
data.forEach((v,i)=>out.writeUInt16LE(v,2*i));
writeFileSync(new URL('../assets/map/land.bin',import.meta.url),out);
