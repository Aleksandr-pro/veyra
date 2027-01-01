#!/usr/bin/env python3
"""Assert that baked entries are shipped once, and rejected JPEGs survive."""
import argparse,re,struct,zipfile
from pathlib import Path
p=argparse.ArgumentParser()
p.add_argument('--apk',type=Path,required=True)
p.add_argument('--bank',type=Path,required=True)
a=p.parse_args()
bank=a.bank.read_bytes()
assert bank[:8]==b'VEYAST01'
n,=struct.unpack_from('<I',bank,16)
i=20
names=set()
for _ in range(n):
    l=bank[i];i+=1
    name=bank[i:i+l].decode();i+=l
    w,h,layers,channels,flags,size=struct.unpack_from('<6I',bank,i);i+=24+size
    names.add(name)
assert i==len(bank)
with zipfile.ZipFile(a.apk) as z:
    elf=z.read('lib/arm64-v8a/libveyra.so')
    assert bank in elf, 'ASTC bank absent'
    assert 'assets/astc-decode-LICENSE.txt' in z.namelist()
    pattern=r'source_map!\("([^"]+)",\d+,\d+,veyra_astc_\w+,"([^"]+)",\d+\)'
    src=Path('src/materials.rs').read_text()
    gone=kept=0; saved=0
    for file,name in re.findall(pattern,src):
        data=(Path('src')/file).read_bytes()
        if name in names:
            assert data not in elf, f'duplicated {name}: {file}'
            gone+=1; saved+=len(data)
        else:
            assert data in elf, f'missing fallback {name}: {file}'
            kept+=1
    assert gone==90 and kept==2,(gone,kept)
    print(f'PASS: {gone} JPEG duplicate layers absent ({saved} bytes); {kept} original JPEG layers retained')
