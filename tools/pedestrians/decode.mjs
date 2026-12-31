import fs from 'node:fs';
import {MeshoptDecoder} from 'meshoptimizer';
await MeshoptDecoder.ready;
for(const f of fs.readdirSync('models').filter(f=>f.endsWith('.glb'))){
 const b=fs.readFileSync('models/'+f);
 const n=b.readUInt32LE(12); const j=JSON.parse(b.subarray(20,20+n)); const buf=b.subarray(28+n); 
 const ab=Buffer.alloc(j.buffers[1].byteLength);
 for (const bv of j.bufferViews) {
  const ext=bv.extensions?.EXT_meshopt_compression;
  if(!ext) continue;
  const out=ab.subarray(bv.byteOffset||0,(bv.byteOffset||0)+bv.byteLength);
  MeshoptDecoder.decodeGltfBuffer(out,ext.count,ext.byteStride,buf.subarray(ext.byteOffset||0,(ext.byteOffset||0)+ext.byteLength),ext.mode,ext.filter||'NONE');
 }
 fs.writeFileSync('models/'+f+'.json',JSON.stringify(j)); fs.writeFileSync('models/'+f+'.bin',ab);
}
