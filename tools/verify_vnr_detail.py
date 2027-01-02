"""Quality/delivery gate for the VNR residual atlas; original material bank untouched."""
import argparse,json,hashlib,zlib,zipfile
from pathlib import Path
import numpy as np
def sha(b):return hashlib.sha256(b).hexdigest()
def verify(raw,report,asset,apk=None):
    r=json.loads(report.read_text());encoded=asset.read_bytes();data=zlib.decompress(encoded)
    assert sha(encoded)==r['compressed_sha256'] and sha(data)==r['raw_sha256']
    assert r['format']=='veyra-vnr06-detail-atlas-1' and (r['width'],r['height'],r['layers'],r['channels'])==(128,128,4,3)
    q=np.frombuffer(data,np.uint8).reshape(4,128,128,3)
    assert np.all(q.reshape(4,32,4,32,4,3).astype(np.int32).sum((2,4))==128*16)
    assert np.all(q[:,[0,-1],:]==128) and np.all(q[:,:,[0,-1]]==128) and (q!=128).any()
    p=(raw/'pavement.rgb').read_bytes()
    c=np.memmap(raw/'ruralColor.rgb',np.uint8,mode='r',shape=(19,640,640,3));n=np.memmap(raw/'ruralNrm.rgb',np.uint8,mode='r',shape=(19,640,640,3))
    actual=[sha(p)]+[sha(c[i].tobytes()+n[i].tobytes()) for i in [10,13,14]]
    assert actual==[v['original_source_sha256'] for v in r['layers_report']],"VNR source material changed"
    if r.get('refresh_policy')=='neutral-until-revalidated':
        assert np.all(q[1:]==128), 'refreshed sources must have neutral residual until model re-evaluation'
        assert sha(q[0].tobytes())=='771a8deefee34f4fb56fe57fbc0fe58355189b725844701ff1459d2724812e58'
        assert r['original_asphalt_residual_sha256']==sha(q[0].tobytes())
        assert r['layers_report'][0]['status']=='original-verified-residual'
        assert all(v['status']=='neutral-no-inference' and v['previous_source_sha256']!=v['original_source_sha256'] for v in r['layers_report'][1:])
    if apk:
        with zipfile.ZipFile(apk) as z:
            elf=z.read('lib/arm64-v8a/libveyra.so')
            assert encoded in elf,'VNR residual atlas absent from APK'
    print('VNR atlas verified:',len(encoded),'compressed bytes; every 4x4 block and UV edge exactly neutral.')
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--raw',type=Path,required=True);p.add_argument('--report',type=Path,default=Path('tools/vnr_detail_report.json'));p.add_argument('--asset',type=Path,default=Path('assets/meridian/vnr_detail.rgb.zlib'));p.add_argument('--apk',type=Path);a=p.parse_args();verify(a.raw,a.report,a.asset,a.apk)
