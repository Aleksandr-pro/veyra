"""Clean and validate the generated game meshes after 1mm quantization.
Removes zero-area quantized triangles, aligns winding with averaged corner normal.
Recompacts indices, preserves original vertex attributes, updates manifest.
"""
from pathlib import Path
import struct,zlib,json,hashlib,sys
p=Path(__file__).resolve().parent
def clean(fn):
    d=zlib.decompress(fn.read_bytes());magic,n,count=struct.unpack_from('<4sII',d)
    assert magic==b'VYMX' and n>0 and count%3==0
    size=2 if n<=65535 else 4; fmt='H' if size==2 else 'I'; end=12+13*n
    assert len(d)==end+size*count
    vertices=list(struct.iter_unpack('<3h3b4B',d[12:end]))
    indices=struct.unpack_from('<'+str(count)+fmt,d,end)
    assert max(indices)<n
    assert all(125<=sum(a*a for a in v[3:6])**.5<=129 for v in vertices)
    removed=adjusted=0; remap={}; items=[]; out=[]
    for t in range(0,count,3):
        tri=list(indices[t:t+3]);a,b,c=[vertices[q] for q in tri]
        u=[b[j]-a[j] for j in range(3)];w=[c[j]-a[j] for j in range(3)]
        norm=(u[1]*w[2]-u[2]*w[1],u[2]*w[0]-u[0]*w[2],u[0]*w[1]-u[1]*w[0])
        if not any(norm):removed+=1;continue
        ns=[sum(q[j] for q in (a,b,c)) for j in range(3,6)]
        if sum(x*y for x,y in zip(norm,ns))<0:tri[1],tri[2]=tri[2],tri[1];adjusted+=1
        for k in tri:
            new=remap.get(k)
            if new is None:new=len(items);items.append(vertices[k]);remap[k]=new
            out.append(new)
    fmt='H' if len(items)<=65535 else 'I'
    data=struct.pack('<4sII',magic,len(items),len(out))+b''.join(struct.pack('<3h3b4B',*v) for v in items)+struct.pack('<'+str(len(out))+fmt,*out)
    fn.write_bytes(zlib.compress(data,9))
    bounds=[[min(v[j] for v in items)*.001 for j in range(3)],[max(v[j] for v in items)*.001 for j in range(3)]]
    return {'triangles':len(out)//3,'vertices':len(items),'bounds':bounds,'rawBytes':len(data),'compressedBytes':fn.stat().st_size,'sha256':hashlib.sha256(data).hexdigest(),'removedQuantizationDegenerates':removed,'windingAligned':adjusted}
if __name__=='__main__':
    manifest=json.loads((p/'manifest.json').read_text())
    for fn in sorted(p.glob('*.vymx.zlib')):
        key=fn.name.split('.')[0];stat=clean(fn);manifest['groups'][key]=stat;print(key,stat)
    (p/'manifest.json').write_text(json.dumps(manifest,indent=2))
