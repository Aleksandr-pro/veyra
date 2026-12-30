"""Original hand-parameterized W223-inspired exterior. No third-party meshes/textures.
Blender: blender -b --factory-startup -t 4 --python make_w223.py
Coordinates are game x right, y up, z aft. Export open VYMX + zlib.
All artistic sections are original; factory dimensions establish scale.
"""
import bpy, math, os, struct, json, zlib, hashlib
from mathutils import Vector
from pathlib import Path
from math import pi, sin, cos, sqrt
OUT=Path(__file__).resolve().parent
bpy.ops.wm.read_factory_settings(use_empty=True)
groups={'body':[], 'front_wheel':[], 'rear_wheel':[], 'front_caliper':[], 'rear_caliper':[]}
matdata={}
def srgb(v):return v/12.92 if v<=.04045 else ((v+.055)/1.055)**2.4
def mat(name,rgb,mid,metal=0,rough=.4,emit=0):
    m=bpy.data.materials.new(name); m.diffuse_color=tuple(srgb(v/255) for v in rgb)+(1,)
    m.use_nodes=True; bs=m.node_tree.nodes.get('Principled BSDF'); bs.inputs['Base Color'].default_value=m.diffuse_color;bs.inputs['Metallic'].default_value=metal;bs.inputs['Roughness'].default_value=rough
    if mid==4:bs.inputs['Coat Weight'].default_value=.65;bs.inputs['Coat Roughness'].default_value=.16
    if emit:bs.inputs['Emission Color'].default_value=m.diffuse_color; bs.inputs['Emission Strength'].default_value=emit
    matdata[name]=(*rgb,mid);return m
paint=mat('Obsidian metallic graphite',(61,69,80),4,.68,.25)
chrome=mat('Polished chrome',(181,190,198),6,.9,.22)
darkchrome=mat('Satin chrome',(99,110,119),6,.8,.3)
rubber=mat('Rubber',(30,31,33),11,0,.72)
black=mat('Black recessed trim',(18,22,27),0,0,.47)
glass=mat('Smoked blue glazing',(18,29,39),5,.31,.15)
lens=mat('Headlamp smoked housing',(25,33,43),5,.3,.2)
white=mat('Crystal LEDs',(224,239,251),8,.05,.18,1.8)
redlens=mat('Ruby red optical lens',(131,13,23),14,.14,.2)
red=mat('Tail light signature',(245,24,35),7,.1,.22,1.2)
reflect=mat('Reflector red',(146,13,19),14,.05,.24)
rim=mat('Diamond turned silver',(146,156,166),6,.82,.24)
rimdark=mat('Graphite spoke sides',(53,61,69),6,.75,.34)
disc=mat('Brake disc',(113,117,121),6,.7,.39)
cal=mat('Brake caliper',(62,66,72),6,.58,.42)
plate=mat('Plate backing',(182,189,191),0,.0,.42)
def B(p):return (p[0],-p[2],p[1])
def mesh(name,pts,faces,material,group='body',smooth=True):
    me=bpy.data.meshes.new(name);me.from_pydata([B(p) for p in pts],[],faces);me.update()
    ob=bpy.data.objects.new(name,me);bpy.context.collection.objects.link(ob);ob.data.materials.append(material)
    for p in ob.data.polygons:p.use_smooth=smooth
    groups[group].append(ob);return ob
def skin(name,rows,material,group='body',flip=False,caps=False,smooth=True):
    n=len(rows[0]); pts=sum(rows,[]); faces=[]
    for i in range(len(rows)-1):
        for j in range(n-1):
            a=i*n+j;f=(a,a+1,a+n+1,a+n);faces.append(f[::-1] if flip else f)
    if caps:
        faces += [tuple(range(n-1,-1,-1)),tuple(range((len(rows)-1)*n,len(rows)*n))]
    return mesh(name,pts,faces,material,group,smooth)
def fan(name,pts,material,group='body',flip=False):
    cen=tuple(sum(p[i] for p in pts)/len(pts) for i in range(3))
    fs=[(len(pts),i,(i+1)%len(pts)) for i in range(len(pts))]
    if flip:fs=[f[::-1] for f in fs]
    return mesh(name,pts+[cen],fs,material,group,False)
def tube(name,points,r,material,group='body',sides=8,closed=False):
    vs=[]; fs=[]
    P=[Vector(p) for p in points]
    for i,p in enumerate(P):
        t=(P[(i+1)%len(P)]-P[i-1 if i>0 or closed else i]) if closed or i<len(P)-1 else P[i]-P[i-1]
        t.normalize();a=t.cross(Vector((1,0,0)) if abs(t.x)<.9 else Vector((0,1,0))).normalized(); b=t.cross(a).normalized()
        for j in range(sides):vs.append(tuple(p+r*(a*cos(j*2*pi/sides)+b*sin(j*2*pi/sides))))
    for i in range(len(P) if closed else len(P)-1):
        for j in range(sides):fs.append((i*sides+j,i*sides+(j+1)%sides,((i+1)%len(P))*sides+(j+1)%sides,((i+1)%len(P))*sides+j))
    return mesh(name,vs,fs,material,group)
def ellipsoid(name,center,scale,material,group='body',long=24,lat=12):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=long,ring_count=lat,location=B(center))
    ob=bpy.context.object;ob.name=name;ob.scale=(scale[0],scale[2],scale[1]);bpy.ops.object.transform_apply(location=False,rotation=False,scale=True)
    ob.data.materials.append(material)
    for p in ob.data.polygons:p.use_smooth=True
    groups[group].append(ob);return ob
def box(name,c,s,material,group='body',bevel=.005):
    bpy.ops.mesh.primitive_cube_add(size=1,location=B(c));ob=bpy.context.object;ob.name=name;ob.dimensions=(s[0],s[2],s[1]);bpy.ops.object.transform_apply(location=False,rotation=False,scale=True)
    if bevel:
        mod=ob.modifiers.new('Rounded real edges','BEVEL');mod.width=bevel;mod.segments=3
        ob.modifiers.new('Weighted normals','WEIGHTED_NORMAL')
        bpy.ops.object.modifier_apply(modifier=mod.name)
    for p in ob.data.polygons:p.use_smooth=False
    ob.data.materials.append(material);groups[group].append(ob);return ob
def herm(table,z):
    # Shape-preserving cubic Hermite, no overshoot of control dimensions.
    a=0
    while a+1<len(table)-1 and z>table[a+1][0]: a+=1
    x0,x1=table[a][0],table[a+1][0]; h=x1-x0;t=max(0,min(1,(z-x0)/h))
    res=[]
    for j in range(1,len(table[0])):
        d=(table[a+1][j]-table[a][j])/h
        def tangent(i):
            if i==0 or i==len(table)-1:return d
            p=(table[i][j]-table[i-1][j])/(table[i][0]-table[i-1][0]);q=(table[i+1][j]-table[i][j])/(table[i+1][0]-table[i][0])
            return 2*p*q/(p+q) if p*q>0 else 0
        p,q=tangent(a),tangent(a+1)
        res.append((2*t**3-3*t*t+1)*table[a][j]+(t**3-2*t*t+t)*h*p+(-2*t**3+3*t*t)*table[a+1][j]+(t**3-t*t)*h*q)
    return res
# axle midpoint origin; front=-1.553, rear=+1.553; nose -2.430, tail +2.749
# z, maximum half-width, belt height, crown height, rocker baseline.
PROF=[(-2.430,.73,.78,.85,.30),(-2.39,.84,.85,.89,.22),(-2.26,.925,.875,.93,.17),(-2.04,.955,.865,.95,.16),(-1.82,.969,.862,.955,.158),(-1.553,.977,.867,.96,.16),(-1.24,.963,.888,.976,.16),(-.94,.951,.915,.987,.156),(-.55,.951,.916,.978,.153),(-.10,.952,.91,.965,.155),(.42,.955,.893,.96,.155),(.87,.961,.875,.95,.157),(1.25,.973,.862,.947,.16),(1.553,.977,.855,.948,.16),(1.85,.966,.858,.949,.16),(2.15,.951,.867,.946,.162),(2.40,.915,.865,.935,.175),(2.61,.868,.835,.900,.205),(2.70,.78,.792,.855,.27),(2.749,.66,.73,.79,.34)]
def arch(z,b):
    for c in [-1.553,1.553]:
        q=(z-c)/.432
        if abs(q)<1:b=max(b,.16+.61*sqrt(1-q*q))
    return b
zs=sorted(set([p[0] for p in PROF]+[-2.430+i*(5.179/132) for i in range(133)]+[c+d*.432/25 for c in [-1.553,1.553] for d in range(-25,26)]))
# Sculpted side and hood/trunk skins. Side surface follows tire cut-outs.
# Side cross sections from wheel arch/rocker to top centre, no solid tire volumes.
for s in [-1,1]:
    rows=[];inners=[]
    for z in zs:
        w,h,t,b=herm(PROF,z); ya=arch(z,b)
        # sculpted rounded rocker and shoulder, distinct gentle tumblehome
        # y-height compression only around wheel openings
        upper=max(h-.025,ya+.032)
        row=[]
        # side up from sill to shoulder: width peak at fender belt
        for j in range(10):
            f=j/9; y=ya+(upper-ya)*f
            x=w*(.933+.058*sin(pi*f*.79)+.009*f)
            # gentle feature line at shoulder
            x-=.010*sin(pi*f)**2
            row.append((s*x,y,z))
        for j in range(1,11):
            f=j/10; x=w*(.994*(1-f)); y=upper+(t-upper)*sqrt(max(0,1-(1-f)**2))
            row.append((s*x,y,z))
        rows.append(row)
        # Wheel recess upper inner liner, dark material
        inners.append([(s*w*.933,ya,z),(s*(w*.933-.034),ya-.012,z),(s*.645,ya-.015,z)])
    skin('Smooth main body '+str(s),rows,paint,flip=(s<0))
    skin('Wheel well return '+str(s),inners,black,flip=(s>0))
    # Arch lip: follow real hole exactly, subtle metallic rolled edge
    for k,c in enumerate([-1.553,1.553]):
        pts=[]
        for j in range(61):
            z=c-.432+.864*j/60;w,h,t,b=herm(PROF,z);ya=arch(z,b)
            pts.append((s*(w*.934+.001),ya+.006,z))
        tube('Rolled fender '+str(s)+str(k),pts,.006,paint,sides=8)
    # subtle rocker chrome detailing between wheel arches: side crease follows actual surface.
    for z0,z1 in [(-1.10,1.10)]:
        pts=[]
        for j in range(48):
            z=z0+(z1-z0)*j/47;w,h,t,b=herm(PROF,z);pts.append((s*(w*.972),.235,z))
        tube('Rocker brightwork '+str(s),pts,.010,darkchrome,sides=6)
# Caps front and rear, mesh sections consistent with the body skins
for i,z in enumerate([-2.430,2.749]):
    w,h,t,b=herm(PROF,z)
    def caprow(s):
        up=h-.025
        side=[(s*w*(.933+.058*sin(pi*f*.79)+.009*f-.010/w*sin(pi*f)**2),b+(up-b)*f,z) for f in [j/9 for j in range(10)]]
        top=[(s*w*.994*(1-f),up+(t-up)*sqrt(1-(1-f)**2),z) for f in [j/10 for j in range(1,11)]]
        return side+top
    pts=caprow(-1)+caprow(1)[-2::-1]
    fan('Bumper end cap'+str(i),pts,paint,flip=(i==0))
# undertray below passenger cell, dark and hidden
box('Underbody', (0,.17,.16),(1.28,.08,4.81),black,bevel=.025)
# upper cabin: z, belt y, sill halfwidth, roof y, roof halfwidth
CAB=[(-.99,.981,.86,1.001,.695),(-.80,.969,.863,1.18,.658),(-.57,.961,.865,1.374,.64),(-.30,.952,.866,1.470,.657),(.02,.947,.868,1.501,.672),(.43,.943,.869,1.503,.681),(.81,.936,.865,1.49,.681),(1.10,.930,.856,1.445,.658),(1.34,.924,.82,1.354,.61),(1.59,.918,.776,1.210,.53),(1.81,.925,.72,1.084,.43),(1.98,.938,.66,.962,.32)]
def cabside(z,u,s,offset=.0):
    b,w,h,r=herm(CAB,z)
    y=b+(h-b)*u
    x=w+(r-w)*u+ .018*sin(pi*u)
    return (s*(x+offset),y+offset*.25,z)
def cabroof(z,u):
    b,w,h,r=herm(CAB,z)
    return (u*r,h-.025*u*u,z)
# Smooth roof/windscreen/rear glass. Side panes continuous with A/B/C pillars laid on top.
sections=[(-.99,-.30,glass,'Windscreen'),(-.30,1.10,paint,'Solid roof'),(1.10,1.98,glass,'Rear glass')]
for z0,z1,material,n in sections:
    zlist=[z0+(z1-z0)*j/52 for j in range(53)]
    skin(n,[[cabroof(z,-1+2*i/26) for i in range(27)] for z in zlist],material,flip=True)
for s in [-1,1]:
    zlist=[-.99+2.97*i/90 for i in range(91)]
    skin('Side dark glazing '+str(s),[[cabside(z,j/12,s) for j in range(13)] for z in zlist],glass,flip=(s<0))
    # side window bottom/high edge bright surround, painted A/C pillar and black B pillar.
    for u in [0.035,.986]:
        pts=[cabside(z,u,s,.007) for z in zlist]
        tube('Window polished surround '+str(s)+str(u),pts,.010,chrome,sides=8)
    for za,zb,typ in [(-.985,-.90,paint),(-.35,-.285,paint),(.385,.465,black),(1.095,1.19,paint),(1.65,1.975,paint)]:
        skin('A B C pillar '+str(s)+str(za),[[cabside(za+(zb-za)*i/8,j/14,s,.005) for j in range(15)] for i in range(9)],typ,flip=(s<0))
    # top seam between roof and side glass
    for z in [-.29,1.10]:
        pts=[cabroof(z,-1+2*j/32) for j in range(33)]
        tube('Glazing edge seal '+str(z),[(x,y+.002,zz) for x,y,zz in pts],.005,black,sides=6)
    # Body flush handles and door gaps. Draw surface-aligned trim dark line
    for z in [-.83,.43,1.22]:
        w,h,t,b=herm(PROF,z)
        pts=[]
        for j in range(24):
            f=.07+.91*j/23;y=b+(h-.025-b)*f
            x=w*(.933+.058*sin(pi*f*.79)+.009*f)-.010*sin(pi*f)**2+.003
            pts.append((s*x,y,z+.027*sin(pi*f)))
        tube('Panel seam '+str(s)+str(z),pts,.0022,black,sides=5)
    for z in [-.36,.77]:
        w,h,t,b=herm(PROF,z)
        ellipsoid('Flush door handle dark inset',(s*(w*.986),h-.07,z),(.015,.024,.111),black,long=22,lat=10)
        ellipsoid('Satin flush handle',(s*(w*.992),h-.068,z),(.014,.014,.09),chrome,long=26,lat=12)
    # mirrored distinct aero housings
    ellipsoid('Mirror mount',(s*.873,1.005,-.745),(.051,.048,.080),black)
    ellipsoid('Mirror housing',(s*1.005,1.042,-.763),(.100,.065,.138),paint)
    # rearward reflective face
    ellipsoid('Mirror glass',(s*1.015,1.045,-.655),(.085,.045,.022),darkchrome)
    tube('Mirror indicator',[(s*(.955+.14*j/14),1.034,-.797+.06*j/14) for j in range(15)],.006,white,sides=6)
# Grille and optical units use individually sculpted shapes, not image textures.
# Project fascia modules along the actual closed body envelope. This prevents a lamp
# from sinking into the curved hood corners; projection computed in game coordinates.
# Samples cache the transverse skin section, including the front/rear cap.
def outline(z):
    w,h,t,b=herm(PROF,z); ya=arch(z,b); up=max(h-.025,ya+.032)
    ss=[]
    for j in range(10):
        f=j/9;ss.append((w*(.933+.058*sin(pi*f*.79)+.009*f)-.010*sin(pi*f)**2,ya+(up-ya)*f))
    for j in range(1,11):
        f=j/10;ss.append((w*.994*(1-f),up+(t-up)*sqrt(max(0,1-(1-f)**2))))
    return [(0,ya)]+ss+[(0,ya)]
def point_in(poly,x,y):
    inside=False
    for (x0,y0),(x1,y1) in zip(poly,poly[1:]+poly[:1]):
        if (y0>y)!=(y1>y) and x < (x1-x0)*(y-y0)/(y1-y0)+x0:inside=not inside
    return inside
front_shell=[(z,outline(z)) for z in [-2.430+j*.004 for j in range(220)]]
rear_shell=[(z,outline(z)) for z in [2.749-j*.004 for j in range(250)]]
def surf(x,y,shell,fallback):
    for z,poly in shell:
        if point_in(poly,abs(x),y):return z
    return fallback
def frontz(x,y):return surf(x,y,front_shell,-2.42+.65*max(0,abs(x)-.67))
def rearz(x,y):return surf(x,y,rear_shell,2.745-.60*max(0,abs(x)-.65))
def face_profile(name,xy,material,func,offset=0,flip=False):
    # Radially tessellated polygon conforms to 3D surface; additional offset avoids z-fighting.
    cx=sum(p[0] for p in xy)/len(xy);cy=sum(p[1] for p in xy)/len(xy)
    edges=[]
    for i,(x0,y0) in enumerate(xy):
        x1,y1=xy[(i+1)%len(xy)]
        for j in range(8):edges.append((x0+(x1-x0)*j/8,y0+(y1-y0)*j/8))
    rows=[[(cx+(x-cx)*u,cy+(y-cy)*u,func(cx+(x-cx)*u,cy+(y-cy)*u)+offset) for x,y in edges] for u in [.01,.25,.5,.75,1]]
    n=len(edges);pts=sum(rows,[]);fs=[]
    for i in range(len(rows)-1):
        for j in range(n):
            k=(j+1)%n;f=(i*n+j,i*n+k,(i+1)*n+k,(i+1)*n+j);fs.append(f[::-1] if flip else f)
    fs.append(tuple(range(n-1,-1,-1)) if flip else tuple(range(n)))
    mesh(name,pts,fs,material,smooth=True)
    return rows[-1]
# Large, subtle octagonal grille with horizontal floating blades.
grille=[(-.49,.743),(-.45,.799),(-.29,.821),(.29,.821),(.45,.799),(.49,.743),(.43,.52),(.32,.476),(-.32,.476),(-.43,.52)]
g=face_profile('Grille recessed black',grille,black,frontz,-.018,True)
tube('Grille chrome bezel',g,.016,chrome,closed=True,sides=10)
for row,y in enumerate([.538,.601,.665,.728,.786]):
    w=.426 if row==0 else .455 if row<4 else .396
    pts=[(-w+2*w*j/30,y,frontz(-w+2*w*j/30,y)-.034) for j in range(31)]
    tube('Horizontal grille lamella '+str(row),pts,.010,chrome,sides=8)
for x in [-.285,-.142,0,.142,.285]:
    tube('Grille vertical backing',[(x,.51,frontz(x,.51)-.024),(x,.79,frontz(x,.79)-.024)],.0065,darkchrome,sides=6)
# Star hood ornament small actual sculpted emblem, unofficial fan depiction.
emx=0;emy=.925;emz=-2.218
tube('Hood ornament ring',[(.034*cos(t*2*pi/44),emy+.036*sin(t*2*pi/44),emz) for t in range(44)],.0038,chrome,closed=True,sides=7)
for a in [pi/2,pi/2+2*pi/3,pi/2+4*pi/3]:
    tube('Hood ornament ray',[(0,emy,emz),(.030*cos(a),emy+.030*sin(a),emz)],.0038,chrome,sides=7)
tube('Hood ornament mount',[(0,.891,emz),(0,.916,emz)],.005,chrome,sides=7)
# Headlights: swept lamps across the bumper and around fender.
for s in [-1,1]:
    xy=[(.48,.782),(.54,.846),(.76,.865),(.91,.821),(.947,.750),(.865,.728),(.69,.748),(.49,.765)]
    poly=face_profile('Digital light outer smoked lens '+str(s),[(s*x,y) for x,y in xy],lens,frontz,-.017,flip=(s>0))
    # outer lamp extends on side hood corner
    tube('Headlight edge '+str(s),poly,.004,darkchrome,closed=True,sides=6)
    ds=[(.50,.782),(.55,.823),(.70,.844),(.83,.831),(.91,.788)]
    tube('LED daytime eyebrow '+str(s),[(s*x,y,frontz(s*x,y)-.031) for x,y in ds],.0095,white,sides=8)
    for x in [.638,.749,.851]:
        ellipsoid('Digital projector '+str(s)+str(x),(s*x,.79,frontz(s*x,.79)-.024),(.032,.023,.013),white,long=18,lat=10)
    # lower bumper corner air intake
    xy=[(.48,.424),(.85,.475),(.916,.394),(.842,.269),(.535,.260),(.488,.331)]
    p=face_profile('Lower outer intake '+str(s),[(s*x,y) for x,y in xy],black,frontz,-.011,flip=(s>0))
    tube('Intake silver contour '+str(s),p,.007,darkchrome,closed=True,sides=7)
    # rear triangular red light
    xy=[(.31,.780),(.47,.834),(.79,.848),(.914,.805),(.934,.743),(.81,.684),(.52,.704),(.31,.742)]
    p=face_profile('Rear wraparound ruby lens '+str(s),[(s*x,y) for x,y in xy],redlens,rearz,.010,flip=(s<0))
    tube('Rear lamp perimeter '+str(s),p,.004,darkchrome,closed=True,sides=6)
    sig=[(.33,.762),(.52,.794),(.76,.816),(.90,.79),(.928,.75),(.80,.716),(.61,.728)]
    tube('Red rear light guide '+str(s),[(s*x,y,rearz(s*x,y)+.022) for x,y in sig],.009,red,sides=8)
    for j in range(3):
        x=.56+j*.105
        tube('Red rear LED cells',[(s*x,.756,rearz(s*x,.756)+.022),(s*(x+.070),.774,rearz(s*(x+.070),.774)+.022)],.008,red,sides=6)
    # rear decorative exhaust outlet slots, proper dark center and silver border
    xy=[(.57,.316),(.79,.316),(.86,.268),(.795,.214),(.58,.216),(.53,.270)]
    p=face_profile('Exhaust black outlet '+str(s),[(s*x,y) for x,y in xy],black,rearz,.006,flip=(s<0));tube('Exhaust satin trim '+str(s),p,.010,chrome,closed=True,sides=8)
    tube('Rear reflector '+str(s),[(s*.60,.401,rearz(s*.60,.401)+.01),(s*.86,.41,rearz(s*.86,.41)+.01)],.009,reflect,sides=6)
# bumper center black intake
xy=[(-.40,.39),(.40,.39),(.38,.275),(-.38,.275)]
p=face_profile('Main lower intake',xy,black,frontz,-.008,True)
tube('Lower bright strip',[(-.39+ .78*j/30,.291,frontz(-.39+.78*j/30,.291)-.014) for j in range(31)],.008,chrome,sides=8)
# decklid chrome bar + plate inset, unobtrusive realistic proportions
tube('Decklid chrome strip',[(-.35+.70*j/30,.792,rearz(-.35+.70*j/30,.792)+.016) for j in range(31)],.007,chrome,sides=8)
box('Rear legal plate area',(0,.537,2.756),(.47,.111,.015),black,bevel=.014)
box('Simple unnumbered rear plate',(0,.537,2.766),(.410,.075,.009),plate,bevel=.007)
# Rear bumper lower black band
face_profile('Rear bumper dark underside',[(-.53,.31),(.53,.31),(.47,.20),(-.47,.20)],black,rearz,.007)
# Subtle roof shark-fin antenna
ellipsoid('Roof antenna',(0,1.515,.80),(.028,.037,.098),paint,long=20,lat=10)
# Wheels: local +X outward, real 255/45 R19. Radial profile and machined 10-twin-spoke alloys.
def revolve(name,profile,material,group,segs=96):
    pts=[(x,r*cos(2*pi*j/segs),r*sin(2*pi*j/segs)) for x,r in profile for j in range(segs)]
    faces=[]
    for i in range(len(profile)-1):
        for j in range(segs):
            k=(j+1)%segs;faces.append((i*segs+j,i*segs+k,(i+1)*segs+k,(i+1)*segs+j))
    return mesh(name,pts,faces,material,group)
def spoke(group,a):
    # tapered split spokes, beveled rounded edges in actual solid volumes
    for side in [-1,1]:
        def p(r,phi,x):
            theta=a+phi;return (x,r*cos(theta),r*sin(theta))
        # local polygon from hub to rim, forked outward in opposite angular directions
        poly=[p(.064,side*.055,.096),p(.112,side*.085,.114),p(.199,side*.111,.122),p(.225,side*.090,.118),p(.226,side*.030,.118),p(.201,side*.028,.120),p(.107,side*.007,.109),p(.064,0,.095)]
        back=[(x-.023,y,z) for x,y,z in poly];n=len(poly);fs=[tuple(range(n)),tuple(range(2*n-1,n-1,-1))]
        fs += [(i,(i+1)%n,(i+1)%n+n,i+n) for i in range(n)]
        ob=mesh('Machined spoke',poly+back,fs,rim,group,False)
        bevel=ob.modifiers.new('Milled spoke rounding','BEVEL');bevel.width=.0025;bevel.segments=2
        ob.modifiers.new('Spoke normals','WEIGHTED_NORMAL')
for group in ['front_wheel','rear_wheel']:
    revolve('Tire sidewall/tread',[(-.127,.241),(-.130,.279),(-.120,.323),(-.108,.346),(-.084,.354),(-.043,.356),(0,.356),(.043,.356),(.084,.354),(.108,.346),(.120,.323),(.130,.279),(.127,.241),(.104,.232),(-.104,.232),(-.127,.241)],rubber,group)
    # shallow tread channels as dark strips, visible at rest
    for x in [-.067,-.022,.022,.067]:revolve('Circumferential tread channel',[(x-.003,.356),(x+.003,.3565)],black,group,80)
    for j in range(42):
        a=2*pi*j/42
        for s in [-1,1]:
            p=[(s*.077,.353*cos(a),.353*sin(a)),(s*.032,.353*cos(a+.038),.353*sin(a+.038))]
            tube('Angled tread sipe',p,.0028,black,group,sides=4)
    revolve('Alloy barrel',[(-.113,.236),(-.10,.227),(.082,.224),(.116,.231),(.131,.237),(.128,.246),(.101,.244),(-.112,.245),(-.113,.236)],rimdark,group,72)
    revolve('Diamond-cut outer lip',[(.119,.225),(.134,.230),(.135,.241),(.124,.246),(.118,.244),(.119,.225)],rim,group,96)
    revolve('Wheel hub',[(.127,0),(.131,.045),(.120,.073),(.094,.076),(.090,.048),(.09,0)],rimdark,group,64)
    for j in range(10):spoke(group,2*pi*j/10)
    revolve('Hub medallion',[(.133,0),(.134,.033),(.138,.039),(.141,.036),(.141,0)],rim,group,48)
    # lug caps near center
    for j in range(5):
        a=2*pi*j/5
        ellipsoid('Wheel bolt',(.132,.051*cos(a),.051*sin(a)),(.006,.008,.008),chrome,group,long=12,lat=8)
    # ventilated disc, stationary caliper excluded from wheel mesh
    r=.184 if group.startswith('front') else .179
    revolve('Brake disc',[(.060,.065),(.065,.065),(.065,r),(.057,r),(.057,.065),(.060,.065)],disc,group,80)
    for j in range(42):
        a=j*2*pi/42
        ellipsoid('Drilled disc mark',(.066,(r-.018)*cos(a),(r-.018)*sin(a)),(.002,.0035,.0035),black,group,long=8,lat=6)
    cg='front_caliper' if group.startswith('front') else 'rear_caliper'
    # caliper sits above center, slightly toward rear
    box('Brake caliper',(.034,r-.018,.065),(.090,.088,.118),cal,cg,bevel=.020)
# ensure polygon normals consistent with intended direction and fix mesh winding.
# For surfaces, set orientation by expected outward location. Blender converts B rotation.
def correct_normals():
    for group,obs in groups.items():
        for ob in obs:
            me=ob.data
            # Closed primitive and tubes generated with expected radial orientation; fix via Blender recalculation,
            # after that explicitly ensure major open surfaces face outside.
            bpy.context.view_layer.objects.active=ob;ob.select_set(True)
            # orient using local normals per open surface annotations, via center normal test below in export.
            ob.select_set(False)
correct_normals()
# export evaluated mesh directly, ensure face orientation from outward tests for main body surfaces
def G(p):return (float(p.x),float(p.z),-float(p.y))
def export(group):
    vs=[];lookup={};ids=[];lo=[1e9]*3;hi=[-1e9]*3
    dep=bpy.context.evaluated_depsgraph_get()
    for o in groups[group]:
        ev=o.evaluated_get(dep); me=ev.to_mesh(); me.calc_loop_triangles();mw=o.matrix_world;nm=mw.to_3x3().inverted_safe().transposed()
        for tri in me.loop_triangles:
            p=[G(mw@me.vertices[v].co) for v in tri.vertices]
            n=[G((nm@me.corner_normals[l].vector).normalized()) for l in tri.loops]
            # All body and cabin skins must be consistently outward. Geometric orientation inferred from named parts.
            avg=[sum(q[i] for q in p)/3 for i in range(3)]; ns=[sum(q[i] for q in n)/3 for i in range(3)]; name=o.name
            ref=None
            if name.startswith('Smooth main body'):ref=(avg[0],max(.15,abs(avg[1]-.6)),0)
            elif name.startswith(('Windscreen','Solid roof','Rear glass')):ref=(0,1,0)
            elif name.startswith(('Side dark glazing','A B C pillar')):ref=(avg[0],.5,0)
            elif name.startswith('Bumper end cap'):ref=(0,0,avg[2])
            elif name.startswith(('Grille recessed','Digital light outer','Lower outer intake','Main lower intake')):ref=(avg[0]*.3,0,-1)
            elif name.startswith(('Rear wraparound','Exhaust black','Rear bumper dark')):ref=(avg[0]*.3,0,1)
            if ref and sum(a*b for a,b in zip(ref,ns))<0:p[1],p[2]=p[2],p[1];n[1],n[2]=n[2],n[1];n=[tuple(-v for v in q) for q in n]
            color=matdata[me.materials[tri.material_index].name]
            for q,normal in zip(p,n):
                for i,v in enumerate(q):lo[i]=min(lo[i],v);hi[i]=max(hi[i],v)
                rec=struct.pack('<3h3b4B',*[round(v*1000) for v in q],*[max(-127,min(127,round(v*127))) for v in normal],*color)
                idx=lookup.get(rec)
                if idx is None:idx=len(vs);lookup[rec]=idx;vs.append(rec)
                ids.append(idx)
        ev.to_mesh_clear()
    stride='H' if len(vs)<65536 else 'I'
    data=struct.pack('<4sII',b'VYMX',len(vs),len(ids))+b''.join(vs)+struct.pack('<'+str(len(ids))+stride,*ids)
    (OUT/(group+'.vymx.zlib')).write_bytes(zlib.compress(data,9))
    stats=dict(triangles=len(ids)//3,vertices=len(vs),bounds=[lo,hi],rawBytes=len(data),sha256=hashlib.sha256(data).hexdigest())
    print('EXPORT',group,stats,flush=True);return stats
stats={g:export(g) for g in groups}
(OUT/'manifest.json').write_text(json.dumps({'author':'VEYRA original prototype','asset':'2021 Mercedes-Benz S-Class W223 short-wheelbase inspired exterior; no manufacturer endorsement','license':'Original work, no third-party mesh or textures','factoryReference':'https://media.mercedes-benz.com/en/article/92eb97a3-3477-4ca1-acf1-32ee0e07d646','dimensionReference':'https://www.mercedes-benz-mena.com/static/pdfs/s-klasse-w223-epaper-24-1-02-eng.pdf','wheelCenters':[[-.830,.3561,-1.553],[.830,.3561,-1.553],[-.844,.3561,1.553],[.844,.3561,1.553]],'wheelRadius':.3561,'wheelOrigin':'local +X outward','variant':'W223 S500 short-wheelbase approx; exterior only','groups':stats},indent=2))
# Preview: instantiate wheels in game positions. Use two side elevations + studio 3/4.
for axle,z,x in [('front',-1.553,.83),('rear',1.553,.844)]:
    for g in [axle+'_wheel',axle+'_caliper']:
        for o in groups[g]:
            # source preview meshes original center, copy reflected left wheel
            for s in [-1,1]:
                dup=o.copy();dup.data=o.data;bpy.context.collection.objects.link(dup)
                dup.location.x=s*x+o.location.x*s;dup.location.y+=-z;dup.location.z+=.3561
                if s<0:dup.scale.x*=-1
            o.hide_render=True;o.hide_viewport=True
# render with ambient studio lights and matte floor, camera perspective
scene=bpy.context.scene
scene.render.engine='CYCLES';scene.cycles.samples=20;scene.cycles.use_denoising=False
scene.world=bpy.data.worlds.new('Studio');scene.world.use_nodes=True;scene.world.node_tree.nodes['Background'].inputs[0].default_value=(.16,.19,.24,1);scene.world.node_tree.nodes['Background'].inputs[1].default_value=.55
floor=mat('Neutral neutral',(104,109,115),0,0,.58)
bpy.ops.mesh.primitive_plane_add(size=200,location=(0,0,-.007));bpy.context.object.data.materials.append(floor)
def target(o,p):o.rotation_euler=(Vector(B(p))-o.location).to_track_quat('-Z','Y').to_euler()
def area(name,p,power,size,color):
    light=bpy.data.lights.new(name,'AREA');light.energy=power;light.shape='DISK';light.size=size;light.color=color
    o=bpy.data.objects.new(name,light);bpy.context.collection.objects.link(o);o.location=B(p);target(o,(0,.65,0))
area('Key softbox',(-4,6,-4),2200,5,(.9,.95,1));area('Rim strip',(4,4,2),1800,4,(1,.86,.73));area('Front fill',(0,3,-6),1100,4,(.9,.94,1));area('Roof softbox',(0,7,1),1500,5,(1,1,1))
cam=bpy.data.cameras.new('Preview camera');co=bpy.data.objects.new('Preview camera',cam);bpy.context.collection.objects.link(co);scene.camera=co;cam.lens=56
scene.render.resolution_x=1280;scene.render.resolution_y=820;scene.render.resolution_percentage=75
scene.view_settings.view_transform='AgX'
for name,p in [('front',(-6.7,3.05,-7.6)),('rear',(6.7,3.2,7.6)),('side',(-9,2.15,.25))]:
    co.location=B(p);target(co,(0,.72,.12));scene.render.filepath=str(OUT/('preview_'+name+'.png'));bpy.ops.render.render(write_still=True)
bpy.ops.wm.save_as_mainfile(filepath=str(OUT/'original_w223.blend'))
