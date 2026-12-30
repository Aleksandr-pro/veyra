"""Repack CC0 Poly Haven maps (downloaded separately) into mobile textures.
Usage: python tools/make_meridian_greenery.py ../assets-temp
"""
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter
from pathlib import Path
import sys, math, random
import numpy as np
src=Path(sys.argv[1]); out=Path(__file__).resolve().parent.parent/'assets/meridian'
def read(asset,key):return Image.open(src/f'{asset}_{key}.jpg').convert('RGB')
def maps(asset,prefix, tint=(1,1,1), ao=True):
    d=np.asarray(read(asset,'Diffuse').resize((640,640),Image.Resampling.LANCZOS),dtype=float)
    if ao:
        a=np.asarray(read(asset,'AO').resize((640,640)),dtype=float)[...,:1]/255
        d*=.82+.18*a
    d*=np.asarray(tint)
    Image.fromarray(np.clip(d,0,255).astype('uint8')).save(out/f'{prefix}_color.jpg',quality=89,subsampling=0)
    n=read(asset,'nor_gl').resize((640,640),Image.Resampling.LANCZOS)
    r=read(asset,'Rough').resize((640,640),Image.Resampling.LANCZOS)
    Image.merge('RGB',(*n.split()[:2],r.getchannel(0))).save(out/f'{prefix}_normal_rough.jpg',quality=91,subsampling=0)
maps('leafy_grass','park_grass',(.91,1.16,.85))
maps('tree_small_02','tree_bark',ao=False)
# The source is a tightly packed leaf UV sheet, not a finished billboard.
# Isolate blade outlines (exclude mesh padding and twig islands), and arrange
# them into four distinct natural branching sprays at mobile resolution.
leaf=read('tree_small_02','leaves_diff')
alpha=Image.open(src/'tree_small_02_leaves_alpha.jpg').convert('L')
ao=read('tree_small_02','leaves_ao').convert('L')
rgb=np.asarray(leaf,dtype=float)*(.73+.27*np.asarray(ao,dtype=float)[...,None]/255)
leaf=Image.fromarray(np.clip(rgb,0,255).astype('uint8')).convert('RGBA')
spec=[
 [(65,80),(91,59),(123,58),(156,74),(182,100),(189,122),(170,141),(140,143),(106,128),(80,109)],
 [(235,78),(253,68),(283,70),(313,80),(342,97),(324,109),(294,113),(263,103)],
 [(250,211),(267,191),(303,184),(337,194),(365,216),(377,234),(344,247),(303,254),(275,241)],
 [(252,304),(275,292),(309,292),(339,312),(351,345),(331,362),(301,356),(271,340),(252,321)],
 [(585,300),(616,295),(652,299),(680,322),(696,348),(693,369),(660,378),(624,367),(594,346)],
 [(582,465),(604,447),(638,443),(672,448),(695,471),(681,495),(646,513),(610,523),(586,502)],
 [(732,223),(749,202),(783,184),(817,176),(840,185),(848,212),(841,245),(823,271),(795,288),(755,296),(728,278)],
 [(737,403),(766,382),(803,365),(840,367),(865,382),(860,412),(831,437),(797,447),(763,438),(735,425)],
]
samples=[]
for poly in spec:
 mask=Image.new('L',leaf.size);ImageDraw.Draw(mask).polygon(poly,fill=255)
 mask=Image.fromarray(np.minimum(np.asarray(mask),np.asarray(alpha)))
 l=leaf.copy();l.putalpha(mask);samples.append(l.crop(mask.getbbox()))
S=512; atlas=Image.new('RGBA',(2*S,2*S))
for variant in range(4):
 rng=random.Random(4753+variant*798); tile=Image.new('RGBA',(S,S));d=ImageDraw.Draw(tile)
 root=(S*.51,S*.84)
 # connected forked twig sprays, gaps between lobes preserve silhouettes.
 leaves=[]
 for branch in range(8):
    angle=math.pi*(1.06+branch*.127)+rng.uniform(-.22,.22)
    length=rng.uniform(126,205)
    dx,dy=math.cos(angle)*length,math.sin(angle)*length
    base=(root[0]+rng.uniform(-25,25),root[1]-rng.uniform(0,65))
    end=(base[0]+dx,base[1]+dy)
    mid=(base[0]+dx*.52+rng.uniform(-13,13),base[1]+dy*.57)
    d.line([root,base,mid,end],fill=(104,84,53,255),width=4)
    for i in range(8):
        t=(i+1)/9
        x=base[0]+dx*t; y=base[1]+dy*t
        sgn=(-1)**i
        a=angle+sgn*rng.uniform(.55,1.05)
        spread=rng.uniform(20,53)
        px=x+math.cos(a)*spread; py=y+math.sin(a)*spread
        d.line([(x,y),(px,py)],fill=(112,99,58,220),width=2)
        for j in range(2):
            size=rng.uniform(32,57)*(1-.26*t)
            leaves.append((px+math.cos(a+sgn*.5)*j*24,py+math.sin(a+sgn*.5)*j*24,size,a))
 for px,py,size,a in leaves:
    l=rng.choice(samples).copy()
    l.thumbnail((int(size),int(size)),Image.Resampling.LANCZOS)
    if rng.random()<.42:l=l.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
    al=l.getchannel('A'); l=ImageEnhance.Brightness(l.convert('RGB')).enhance(rng.uniform(.92,1.45)).convert('RGBA');l.putalpha(al)
    l=l.rotate(-math.degrees(a)+rng.uniform(-26,26),Image.Resampling.BICUBIC,expand=True)
    tile.alpha_composite(l,(round(px-l.width/2),round(py-l.height/2)))
 # normalize bounds with a padding band, important for mip level bleeding.
 crop=tile.crop(tile.getbbox());crop.thumbnail((S-28,S-28),Image.Resampling.LANCZOS)
 dest=Image.new('RGBA',(S,S));dest.alpha_composite(crop,((S-crop.width)//2,(S-crop.height)//2))
 atlas.alpha_composite(dest,((variant%2)*S,(variant//2)*S))
a=atlas.getchannel('A');# fill transparency with representative green to prevent black leaf fringes
bg=Image.new('RGB',atlas.size,(67,92,38));bg.paste(atlas.convert('RGB'),mask=a)
bg.save(out/'canopy_color.jpg',quality=90,subsampling=0)
Image.merge('RGB',(a,a,a)).save(out/'canopy_alpha.jpg',quality=94,subsampling=0)
atlas.thumbnail((512,512));atlas.save(src/'canopy_preview.png')
