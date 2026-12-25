import {GLTFLoader} from 'three/addons/loaders/GLTFLoader.js';import * as T from 'three'; import fs from 'node:fs';
async function read(file){
const buf=fs.readFileSync('test-artifacts/'+file+'.glb');
const n=buf.readUInt32LE(12),json=JSON.parse(buf.subarray(20,20+n));
json.materials=json.materials.map(()=>({}));const s=JSON.stringify(json);buf.fill(32,20,20+n);buf.write(s,20);
const {scene}=await new GLTFLoader().parseAsync(new Uint8Array(buf).buffer,'');
scene.updateMatrixWorld(true);return scene;
}
// Convert the public CC0 KinemIQ mesh once. Discard textures, facial meshes,
// lower body and hands. Clip the triangles to leave smooth open boundaries.
const mesh=(await read('model')).getObjectByName('SuperHero_Male');
const g=mesh.geometry;
const vertices=Array.from({length:g.attributes.position.count},(_,i)=>{
  const v=mesh.localToWorld(mesh.getVertexPosition(i,new T.Vector3()));
  const origin=v.y-1.41;
  return new T.Vector3(v.x*.89,origin,(v.z-.033-origin*.05)*.91);
});
const output=[],faces=[],seen=new Map();
function vertex(v){
  const key=v.toArray().map(x=>Math.round(x*1e5)).join(',');
  if(!seen.has(key)){seen.set(key,output.length);output.push(v)}
  return seen.get(key);
}
function clip(poly,dist){
 const res=[];
 for(let i=0;i<poly.length;i++){
   const a=poly[i],b=poly[(i+1)%poly.length],sa=dist(a),sb=dist(b);
   if(sa>=0)res.push(a);
   if((sa>=0)!==(sb>=0))res.push(a.clone().lerp(b,sa/(sa-sb)));
 }
 return res;
}
for(let i=0;i<g.index.count;i+=3){
 let tri=[0,1,2].map(n=>vertices[g.index.getX(i+n)]);
 tri=clip(tri,v=>.093-v.y);
 tri=clip(tri,v=>v.y+.5);
 tri=clip(tri,v=>v.y+.285+Math.max(0,.202-Math.abs(v.x))*6);
 for(let j=1;j<tri.length-1;j++){
    const f=[tri[0],tri[j],tri[j+1]].map(vertex);
    if(new Set(f).size===3)faces.push(f);
 }
}
// Smooth and subdivide once to soften anatomical detail.
const neighbours=new Map(),edges=new Map(),midpoints=new Map();
const key=(a,b)=>a<b?a+':'+b:b+':'+a;
for(const f of faces)for(let i=0;i<3;i++){
 const a=f[i],b=f[(i+1)%3],k=key(a,b);
 edges.set(k,(edges.get(k)||0)+1);
 for(const x of [a,b]){if(!neighbours.has(x))neighbours.set(x,new Set());neighbours.get(x).add(a===x?b:a)}
}
const indices=[];
function midpoint(a,b){
 const k=key(a,b);
 if(!midpoints.has(k)){midpoints.set(k,output.length);output.push(output[a].clone().lerp(output[b],.5))}
 return midpoints.get(k);
}
for(const [a,b,c] of faces){
 const i=midpoint(a,b),j=midpoint(b,c),k=midpoint(a,c);
 indices.push(a,i,k,b,j,i,c,k,j,i,j,k);
}
for(const [v,n] of neighbours){
 if([...n].some(x=>edges.get(key(x,v))===1))continue;
 const sum=new T.Vector3();
 for(const x of n)sum.add(output[midpoint(v,x)]);
 output[v].lerp(sum.divideScalar(n.size),.75);
}
const coords=Int16Array.from(output.flatMap(v=>v.toArray().map(x=>Math.round(x*50000))));
const data={positions:Buffer.from(coords.buffer).toString('base64'),indices:Buffer.from(Uint16Array.from(indices).buffer).toString('base64')};
fs.writeFileSync('test-artifacts/crop.json',JSON.stringify(data));
console.log(output.length,indices.length/3);

