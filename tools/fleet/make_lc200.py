import bpy, math, struct, zlib, json, os, sys
from mathutils import Vector
from pathlib import Path
from math import sin,cos,pi,sqrt
bpy.ops.wm.read_factory_settings(use_empty=True)
OUT=Path(__file__).parent/'prototype'; OUT.mkdir(exist_ok=True)
body=[]; wheel=[]
C={'paint':(93,105,120,4),'dark':(24,28,35,0),'black':(18,20,23,0),'glass':(17,29,40,5),'chrome':(165,175,183,6),'head':(231,244,250,8),'red':(177,18,26,14),'led':(242,31,35,7),'rubber':(28,31,34,11),'rim':(130,142,155,6),'silver':(180,187,193,6),'plate':(229,230,228,0),'amber':(233,143,35,7),'fog':(181,199,209,8)}
materials={}
for name, color in C.items():
 m=bpy.data.materials.new(name);m.diffuse_color=tuple(v/255 for v in color[:3])+(1,);m.use_nodes=True;p=m.node_tree.nodes.get('Principled BSDF');p.inputs['Base Color'].default_value=tuple((v/255)**2.2 for v in color[:3])+(1,);p.inputs['Metallic'].default_value=.83 if name in ('paint','chrome','rim','silver') else .05;p.inputs['Roughness'].default_value=.23 if name in ('paint','chrome','glass','rim') else .48
 if name=='paint':p.inputs['Coat Weight'].default_value=.65
 if name in ('glass','head','red','fog'):p.inputs['Coat Weight'].default_value=.85;p.inputs['Roughness'].default_value=.13
 if name=='glass':p.inputs['Coat Weight'].default_value=0.;p.inputs['Metallic'].default_value=0.;p.inputs['Roughness'].default_value=.52;p.inputs['Specular IOR Level'].default_value=.035;p.inputs['Base Color'].default_value=(.007,.019,.032,1)
 if name=='chrome':p.inputs['Roughness'].default_value=.31
 if name=='led':p.inputs['Emission Color'].default_value=(.75,.01,.015,1);p.inputs['Emission Strength'].default_value=.4
 materials[name]=m

def co(p):return (p[0],-p[2],p[1])
def mesh(name,verts,faces,mat,grp=body,smooth=False,bevel=0):
 if grp is body and len(faces)==1:
  f=faces[0];pts=[Vector(verts[i]) for i in f];center=sum(pts,Vector())/len(pts);normal=(pts[1]-pts[0]).cross(pts[2]-pts[0]);
  if normal.dot(center-Vector((0,.96,-.06)))<0:faces=[f[::-1]]
 if grp is body:
  verts=[(x,y,(-1.425+(z+1.425)*.925 if z< -1.425 else 1.425+(z-1.425)*.925 if z>1.425 else z)) for x,y,z in verts]
 me=bpy.data.meshes.new(name);me.from_pydata([co(v) for v in verts],[],faces);me.update();o=bpy.data.objects.new(name,me);bpy.context.collection.objects.link(o);o.data.materials.append(materials[mat]);grp.append((o,mat));
 if smooth:
  for p in me.polygons:p.use_smooth=True
 if bevel:
  mod=o.modifiers.new('Rounded edges','BEVEL');mod.width=bevel;mod.segments=3;mod.limit_method='ANGLE';o.modifiers.new('Face weighted normals','WEIGHTED_NORMAL')
 return o

def quad(name,p,mat,grp=body):return mesh(name,p,[(0,1,2,3)],mat,grp)
def panel(name,p,mat,grp=body):return mesh(name,p,[tuple(range(len(p)))],mat,grp)
def box(name,p,d,mat,grp=body,b=.015):
 x,y,z=p;u,v,w=[q/2 for q in d];V=[(x+i*u,y+j*v,z+k*w) for i,j,k in [(-1,-1,-1),(1,-1,-1),(1,1,-1),(-1,1,-1),(-1,-1,1),(1,-1,1),(1,1,1),(-1,1,1)]];return mesh(name,V,[(0,3,2,1),(4,5,6,7),(0,1,5,4),(3,7,6,2),(0,4,7,3),(1,2,6,5)],mat,grp,False,b)
def pipe(name,a,b,r1,r2,mat,grp=body,n=16):
 a,b=Vector(a),Vector(b);axis=(b-a).normalized();u=axis.cross(Vector((0,1,0)) if abs(axis.y)<.9 else Vector((0,0,1))).normalized();v=axis.cross(u);verts=[tuple(p+r*(u*cos(t*2*pi/n)+v*sin(t*2*pi/n))) for p,r in [(a,r1),(b,r2)] for t in range(n)];faces=[(i,(i+1)%n,(i+1)%n+n,i+n) for i in range(n)]+[tuple(reversed(range(n))),tuple(range(n,2*n))];return mesh(name,verts,faces,mat,grp,True)
def interp(z,table):
 for (a,*p),(b,*q) in zip(table,table[1:]):
  if z<=b:
   t=max(0,min(1,(z-a)/(b-a)));return [x+t*(y-x) for x,y in zip(p,q)]
 return list(table[-1][1:])
# Original cross-section geometry in metric game space; no downloaded model input.
# lower y edge follows actual wheel arch, upper side is sculpted shoulder.
profile=[(-2.57,.74,1.05,.48),(-2.50,.86,1.17,.42),(-2.35,.925,1.265,.37),(-1.95,.962,1.298,.35),(-1.55,.984,1.30,.31),(-1.1,.965,1.29,.31),(-.67,.946,1.28,.29),(0,.955,1.27,.29),(.65,.965,1.25,.29),(1.10,.981,1.24,.31),(1.55,.985,1.23,.31),(1.95,.967,1.21,.35),(2.30,.925,1.15,.36),(2.42,.84,1.08,.44)]
wheelcent=[-1.425,1.425]; arch=.465
zs=sorted(set([round(-2.57+i*(4.99/150),5) for i in range(151)]+[round(z+arch*cos(i*pi/36),5) for z in wheelcent for i in range(37)]+[t[0] for t in profile]))
def low(z):
 base=interp(z,profile)[2]
 for c in wheelcent:
  if abs(z-c)<arch:return max(base,.40+sqrt(max(0,arch*arch-(z-c)**2)))
 return base
# Smooth continuous lower panels tapered at front/rear.
for s in [-1,1]:
 verts=[]
 for z in zs:
  x,top,_=interp(z,profile);lo=low(z)
  for t in [0,.12,.25,.42,.65,.84,1]:
   y=lo+(top-lo)*t; flare=sum(.023*math.exp(-((z-c)/.57)**2) for c in wheelcent); xx=x-(.06*(1-t)**2+.04*t**5)+.018*sin(pi*t)+flare*sin(pi*t)**2+.010*math.exp(-((t-.79)/.08)**2)
   verts.append((s*xx,y,z))
 n=7; faces=[]
 for i in range(len(zs)-1):
  for j in range(n-1):
   f=(i*n+j,(i+1)*n+j,(i+1)*n+j+1,i*n+j+1);faces.append(f[::-1] if s==1 else f)
 mesh('Sculpted side '+str(s),verts,faces,'paint',smooth=True)
 # arch lips follow arc, dark well liners inner to panel.
 for c in wheelcent:
  V=[];F=[]
  for i in range(49):
   t=pi*i/48;z=c+arch*cos(t);y=.40+arch*sin(t);x=interp(z,profile)[0]-.02
   V.extend([(s*(x-.025),y-.018,z),(s*(x+.013),y+.014,z+.012*cos(t)),(s*(x-.015),y+.036,z+.031*cos(t))])
  for i in range(48):
   for j in (0,1):F.append((i*3+j,(i+1)*3+j,(i+1)*3+j+1,i*3+j+1))
  mesh('Arch lip',V,F,'paint',smooth=True)
  V=[];F=[]
  for i in range(49):
   t=pi*i/48;z=c+(arch-.01)*cos(t);y=.4+(arch-.01)*sin(t)
   V.extend([(s*.75,y,z),(s*.965,y,z)])
  for i in range(48):F.append((i*2,i*2+1,i*2+3,i*2+2))
  mesh('Wheel well liner',V,F,'black',smooth=True)
 # lower side step, door seams, handles and body crease
 box('Running board',(s*.912,.335,0),(.16,.09,1.93),'dark',b=.025)
 box('Running board chrome',(s*.993,.358,0),(.018,.02,1.86),'chrome',b=.005)
 for z in [-.92,.30,1.09]:
  top=interp(z,profile)[1];lo=low(z);y0=max(lo+.115,.46);steps=14;prev=None
  for k in range(steps+1):
   y=y0+(top-.026-y0)*k/steps;t=(y-lo)/(top-lo);x=interp(z,profile)[0]-(.06*(1-t)**2+.04*t**5)+.018*sin(pi*t)+sum(.023*math.exp(-((z-c)/.57)**2) for c in wheelcent)*sin(pi*t)**2+.010*math.exp(-((t-.79)/.08)**2)+.001
   now=(s*x,y,z)
   if prev:pipe('Door gap',prev,now,.0025,.0025,'dark',n=5)
   prev=now
 for z0,z1 in [(-.89,.28),(.33,1.06)]:
  pts=[]
  for k in range(22):
   z=z0+(z1-z0)*k/21;lo=low(z);top=interp(z,profile)[1];y=max(.455,lo+.106);t=(y-lo)/(top-lo);x=interp(z,profile)[0]-(.06*(1-t)**2+.04*t**5)+.018*sin(pi*t)+sum(.023*math.exp(-((z-c)/.57)**2) for c in wheelcent)*sin(pi*t)**2+.001
   pts.append((s*x,y,z))
  for a,b in zip(pts,pts[1:]):pipe('Door sill gap',a,b,.0025,.0025,'dark',n=5)
 for z in [-.05,.83]:
  x=interp(z,profile)[0]-.009
  box('Handle surround',(s*(x+.008),1.115,z),(.031,.045,.18),'dark',b=.018)
  box('Handle',(s*(x+.027),1.116,z),(.035,.029,.135),'chrome',b=.012)
 for z in [-.31,.69]:
  box('Lower door chrome molding',(s*.955,.565,z),(.024,.043,.87),'chrome',b=.012)
 # chrome belt strip
 for (za,zb) in zip([-.74,-.15,.45,1.05,1.60],[ -.15,.45,1.05,1.60,1.95]):
  xa,ya,_=interp(za,profile);xb,yb,_=interp(zb,profile)
  pipe('Belt chrome',(s*(xa-.016),ya-.016,za),(s*(xb-.016),yb-.016,zb),.009,.009,'chrome',n=8)
# hood/deck side-to-side smooth top, original hood channels
hoodZ=[-2.57,-2.5,-2.35,-2.15,-1.95,-1.65,-1.35,-1.05,-.95]
verts=[];faces=[]
for z in hoodZ:
 x,y,_=interp(z,profile)
 for t in [-1,-.85,-.65,-.38,0,.38,.65,.85,1]:
  yy=y+.045*(1-t*t)+.035*math.exp(-((abs(t)-.52)/.15)**2)
  verts.append((t*(x-.028),yy,z+.055*abs(t)**3*max(0,(-z-1.9)/.67)))
for i in range(len(hoodZ)-1):
 for j in range(8):faces.append((i*9+j,i*9+j+1,(i+1)*9+j+1,(i+1)*9+j))
mesh('Sculpted bonnet',verts,[f[::-1] for f in faces],'paint',smooth=True)
# Solid closed cabin: windshield and side glazing, roof, pillars & rear glass.
# Side polygon sections in longitudinal z, base/top/coordinated x taper.
cabin=[(-.95,1.28,.89,1.28,.89),(-.42,1.28,.90,1.79,.77),(.00,1.27,.91,1.855,.78),(.6,1.25,.92,1.865,.79),(1.32,1.24,.93,1.85,.79),(1.86,1.22,.91,1.79,.77),(2.20,1.18,.88,1.66,.75),(2.36,1.14,.86,1.58,.73)]
for i in range(len(cabin)-1):
 a,ba,xa,ta,ua=cabin[i];b,bb,xb,tb,ub=cabin[i+1]
 for s in [-1,1]:
  quad('Cabin base panel',[(s*xa,ba,a),(s*xb,bb,b),(s*(xb-.025),bb+.045,b),(s*(xa-.025),ba+.045,a)],'paint')
  if i>=1 and i<=5:
   quad('Deep black side window',[(s*(xa-.025),ba+.047,a),(s*(xb-.025),bb+.047,b),(s*(ub+.035),tb-.052,b),(s*(ua+.035),ta-.052,a)],'glass')
  elif i==0:panel('A pillar triangle',[(s*xa,ba,a),(s*xb,bb,b),(s*ub,tb,b)],'glass')
  elif i==6:quad('D pillar',[(s*xa,ba,a),(s*xb,bb,b),(s*ub,tb,b),(s*ua,ta,a)],'paint')
  quad('Roof edge',[(s*(ua+.035),ta-.055,a),(s*(ub+.035),tb-.055,b),(s*ub,tb,b),(s*ua,ta,a)],'paint')
# pillar width along z by interpolating cabin
for s in [-1,1]:
 for z,w in [(-.42,.10),(.57,.105),(1.30,.095),(1.95,.115)]:
  p=interp(z-w/2,cabin);q=interp(z+w/2,cabin)
  b,x,t,u=p;bb,xx,tt,uu=q
  quad('Cabin pillar',[(s*(x-.019),b+.044,z-w/2),(s*(xx-.019),bb+.044,z+w/2),(s*(uu+.042),tt-.05,z+w/2),(s*(u+.042),t-.05,z-w/2)],'dark')
 # window trim
 for i in range(1,len(cabin)-1):
  a,ba,xa,ta,ua=cabin[i];b,bb,xb,tb,ub=cabin[i+1]
  pipe('Upper chrome window edge',(s*(ua+.04),ta-.057,a),(s*(ub+.04),tb-.057,b),.008,.008,'chrome',n=8)
 # mirror support and housing, with reflective insert
 pipe('Mirror stalk',(s*.90,1.39,-.73),(s*1.075,1.40,-.70),.035,.045,'dark')
 box('Mirror shell',(s*1.085,1.447,-.675),(.23,.17,.23),'paint',b=.065)
 box('Mirror insert',(s*1.092,1.447,-.559),(.177,.118,.009),'chrome',b=.029)
 box('Mirror indicator',(s*1.093,1.425,-.788),(.168,.022,.009),'head',b=.007)
# windshield forward, rear glass/hatch proper slanted geometry
# Curved windscreen with physically plausible subtle crown. Dark ID5 glazing.
V=[];F=[]
for j in range(9):
 t=j/8
 for i in range(21):
  q=-1+2*i/20;w=.885-.13*t;V.append((q*w,1.32+.466*t+.011*(1-q*q),-.943+.515*t-.025*(1-q*q)*sin(pi*t)))
for j in range(8):
 for i in range(20):F.append((j*21+i,(j+1)*21+i,(j+1)*21+i+1,j*21+i+1))
mesh('Curved windshield',V,F,'glass',smooth=True)
for s in [-1,1]:pipe('Windscreen surround',(s*.89,1.31,-.945),(s*.77,1.80,-.42),.022,.023,'dark')
pipe('Wiper driver',(-.57,1.329,-.948),(.13,1.376,-.903),.013,.012,'dark',n=10)
pipe('Wiper passenger',(.19,1.335,-.945),(.64,1.359,-.918),.009,.012,'dark',n=10)

# roof cross strips crown
Rv=[];Rf=[]
for z,ba,xa,t,u in cabin[1:]:
 for q in [-1,-.8,-.45,0,.45,.8,1]:Rv.append((u*q,t+.026*(1-q*q),z))
for i in range(len(cabin)-2):
 for j in range(6):Rf.append((i*7+j,i*7+j+1,(i+1)*7+j+1,(i+1)*7+j))
mesh('Roof crown',Rv,[f[::-1] for f in Rf],'paint',smooth=True)
quad('Rear glass',[(-.727,1.63,2.37),(.727,1.63,2.37),(.76,1.20,2.385),(-.76,1.20,2.385)],'glass')
box('Rear roof spoiler',(0,1.68,2.29),(1.53,.075,.27),'paint',b=.035)
box('High stop light',(0,1.647,2.46),(.85,.025,.012),'led',b=.007)
# roof rails and legs
for s in [-1,1]:
 for z in [-.03,1.67]:box('Rail foot',(s*.62,1.879,z),(.12,.075,.20),'dark',b=.02)
 pipe('Rail arch',(s*.62,1.915,-.16),(s*.62,1.94,1.52),.027,.027,'chrome',n=16)
 pipe('Rear rail elbow',(s*.62,1.94,1.52),(s*.62,1.91,1.77),.027,.019,'dark',n=12)
# front and rear foundation sculpted wedge faces
# front face rounded shoulder shape with visual grille and lamps
# Continuous bowed bumper skin blends front corner to body side.
V=[];F=[]
rows=[(.40,.74,-2.53),(.46,.85,-2.585),(.56,.92,-2.59),(.72,.925,-2.61),(.84,.92,-2.61),(.99,.89,-2.595),(1.10,.88,-2.58),(1.18,.84,-2.535),(1.22,.80,-2.48)]
for y,w,z in rows:
 for i in range(25):
  t=-1+2*i/24;V.append((w*t,y+.012*t*t,z+.205*abs(t)**3))
for j in range(len(rows)-1):
 for i in range(24):F.append((j*25+i,(j+1)*25+i,(j+1)*25+i+1,j*25+i+1))
mesh('Contoured front fascia',V,F,'paint',smooth=True)
box('Front bumper lip',(0,.402,-2.51),(1.58,.085,.12),'dark',b=.036)
# trapezoidal radiator grille dark mesh and chrome slats
panel('Main grille surround',[(-.58,.84,-2.625),(.58,.84,-2.625),(.68,1.165,-2.584),(-.68,1.165,-2.584)],'chrome')
panel('Main grille inset',[(-.53,.868,-2.637),(.53,.868,-2.637),(.625,1.137,-2.596),(-.625,1.137,-2.596)],'black')
for k in range(3):
 y=.91+.096*k; z=-2.65+.034*k/2
 box('Louver '+str(k),(0,y,z),(1.11+.04*k,.047,.035),'chrome',b=.010)
for x in [-.43,-.28,-.14,.14,.28,.43]:box('Radiator fin',(x,.987,-2.595),(.022,.33,.017),'dark',b=.004)
# center emblem stylized ellipses custom geometry; geometric not image
for ax,ay in [(.071,.044),(.021,.045),(.071,.018)]:
 pts=[(.0+ax*cos(t*2*pi/40),1.025+ay*sin(t*2*pi/40),-2.645) for t in range(40)]
 for i in range(40):pipe('Emblem stroke',pts[i],pts[(i+1)%40],.005,.005,'chrome',n=6)
# angular wrap headlamps with projector elements and LEDs; fog housings
for s in [-1,1]:
 poly=[(s*.58,.847,-2.627),(s*.855,.882,-2.548),(s*.951,.96,-2.36),(s*.944,1.115,-2.285),(s*.85,1.17,-2.47),(s*.66,1.157,-2.58)]
 panel('Swept headlamp chrome surround',poly,'chrome')
 panel('Smoked headlamp housing',[(s*.607,.886,-2.64),(s*.841,.911,-2.56),(s*.931,.98,-2.36),(s*.926,1.091,-2.31),(s*.834,1.138,-2.485),(s*.677,1.124,-2.586)],'dark')
 # elongated LED DRL strips follow headlamp contour from grille into fender.
 for a,b in zip([(s*.609,.894,-2.652),(s*.843,.919,-2.575),(s*.934,.984,-2.383)],[(s*.843,.919,-2.575),(s*.934,.984,-2.383),(s*.944,1.061,-2.347)]):pipe('L-shaped daytime running lamp',a,b,.011,.010,'head',n=12)
 for x,z in [(.728,-2.625),(.842,-2.551)]:
  pipe('Projector dark ring',(s*x,1.029,z+.006),(s*x,1.029,z-.028),.048,.044,'chrome',n=24)
  pipe('Projector lens',(s*x,1.029,z-.026),(s*x,1.029,z-.04),.035,.032,'head',n=28)
 for j in range(4):box('Turn signal facets',(s*(.884+.013*j),1.086,-2.47+.023*j),(.015,.036,.025),'amber',b=.004)
 box('Fog bezel',(s*.735,.60,-2.562),(.235,.17,.035),'dark',b=.035)
 pipe('Fog lamp',(s*.735,.60,-2.566),(s*.735,.60,-2.59),.062,.055,'fog',n=28)
 box('Vertical trim',(s*.87,.605,-2.57),(.026,.23,.028),'chrome',b=.009)
box('Lower intake',(0,.58,-2.60),(1.03,.19,.032),'black',b=.032)
for y in [.54,.60,.66]:box('Lower louver',(0,y,-2.625),(.96,.014,.025),'dark',b=.004)
box('Front number plate',(0,.695,-2.63),(.47,.105,.015),'plate',b=.012)
# closed rear hatch and bumper
box('Rear bumper',(0,.47,2.39),(1.765,.24,.16),'paint',b=.06)
box('Rear diffuser',(0,.36,2.42),(1.47,.10,.095),'dark',b=.025)
quad('Rear gate',[(-.84,.59,2.448),(.84,.59,2.448),(.866,1.19,2.40),(-.866,1.19,2.40)],'paint')
box('Rear chrome handle',(0,1.065,2.45),(1.46,.055,.022),'chrome',b=.014)
box('Rear plate recess',(0,.855,2.46),(.58,.18,.02),'dark',b=.02)
box('Rear number plate',(0,.85,2.48),(.46,.105,.014),'plate',b=.009)
for s in [-1,1]:
 panel('Rear lamp lens',[(s*.51,.99,2.445),(s*.862,.97,2.408),(s*.942,1.08,2.287),(s*.90,1.2,2.321),(s*.51,1.2,2.429)],'red')
 for y in [1.035,1.16]:pipe('Tail LED bar',(s*.535,y,2.46),(s*.847,y,2.425),.016,.014,'led')
 box('Reverse light',(s*.67,1.093,2.46),(.19,.025,.014),'head',b=.008)
 box('Rear bumper reflector',(s*.748,.50,2.477),(.20,.039,.014),'red',b=.014)
# Rear hatch vertical shutline and recessed plate, rear wiper and Toyota emblem.
for s in [-1,1]:pipe('Hatch gap',(s*.84,.62,2.451),(s*.855,1.18,2.404),.003,.003,'dark',n=6)
pipe('Rear wiper arm',(0,1.275,2.402),(.33,1.32,2.404),.011,.011,'dark',n=9)
pipe('Rear wiper blade',(.14,1.31,2.405),(.51,1.36,2.406),.015,.012,'dark',n=10)
for ax,ay in [(.065,.041),(.022,.04),(.065,.018)]:
 pts=[(ax*cos(t*pi/20),1.115+ay*sin(t*pi/20),2.465) for t in range(40)]
 for i in range(40):pipe('Rear badge stroke',pts[i],pts[(i+1)%40],.004,.004,'chrome',n=6)
# underfloor and wheel clearance floor core
box('Chassis belly',(0,.325,-.03),(1.34,.14,4.36),'dark',b=.09)
box('Muffler',(0,.36,1.98),(.62,.19,.43),'chrome',b=.08)
pipe('Exhaust tip',(.59,.33,2.31),(.59,.33,2.46),.052,.052,'chrome',n=20)
# centered independent wheel in local space, +X outward. Real tire 285/60R18.
N=80; rp=[(-.142,.226),(-.15,.29),(-.143,.346),(-.129,.386),(-.098,.397),(.098,.397),(.129,.386),(.143,.346),(.15,.29),(.142,.226)]
V=[];F=[]
for x,r in rp:
 for i in range(N):V.append((x,r*cos(2*pi*i/N),r*sin(2*pi*i/N)))
for j in range(len(rp)-1):
 for i in range(N):F.append((j*N+i,j*N+(i+1)%N,(j+1)*N+(i+1)%N,(j+1)*N+i))
mesh('Tire sidewall',V,F,'rubber',wheel,True)
# tread grooves raised segmented lugs, not simple cylinder
for k in range(58):
 t=2*pi*k/58
 for lane in [-.082,0,.082]:
  a=t+(.005 if lane==0 else lane*.12);b=a+.061
  vv=[(lane-.034,.398*cos(a),.398*sin(a)),(lane+.034,.398*cos(a+.012),.398*sin(a+.012)),(lane+.034,.398*cos(b+.012),.398*sin(b+.012)),(lane-.034,.398*cos(b),.398*sin(b))];quad('Tread block',vv,'dark',wheel)
pipe('Rim barrel',(-.129,0,0),(.113,0,0),.227,.227,'dark',wheel,64)
for a,b in zip([(.137,.225),(.145,.216)],[(.145,.216),(.151,.207)]):
 V=[];F=[]
 for x,r in [a,b]:
  for i in range(80):V.append((x,r*cos(2*pi*i/80),r*sin(2*pi*i/80)))
 for i in range(80):F.append((i,(i+1)%80,(i+1)%80+80,i+80))
 mesh('Machined rim lip',V,F,'chrome',wheel,True)
pipe('Brake rotor',(.070,0,0),(.092,0,0),.174,.174,'chrome',wheel,48)
pipe('Hub',(.11,0,0),(.154,0,0),.082,.082,'rim',wheel,40)
for i in range(5):
 t=2*pi*i/5
 for k in [-.14,.14]:
  a=t+k;b=t+k+.065
  pts=[(.155,.062*cos(a-.22),.062*sin(a-.22)),(.155,.062*cos(b+.07),.062*sin(b+.07)),(.149,.213*cos(b),.213*sin(b)),(.149,.213*cos(a),.213*sin(a))];quad('Split spoke',pts,'rim',wheel)
  # beveled spokes depth
  pipe('Spoke reinforcement',(.145,.061*cos(t+k),.061*sin(t+k)),(.145,.211*cos(t+k),.211*sin(t+k)),.017,.013,'silver',wheel,10)
for i in range(6):
 t=2*pi*i/6; y=.051*cos(t);z=.051*sin(t);pipe('Lug nut',(.15,y,z),(.166,y,z),.008,.008,'chrome',wheel,6)
pipe('Hub cap',(.155,0,0),(.167,0,0),.029,.029,'silver',wheel,32)
# export VYMX using evaluated normals and colors; body and wheel separate.
def export(name,grp):
 verts=[];idx=[];lut={};bounds=[[1e9]*3,[-1e9]*3];dg=bpy.context.evaluated_depsgraph_get()
 for o,mat in grp:
  ev=o.evaluated_get(dg);m=ev.to_mesh();m.calc_loop_triangles();nm=ev.matrix_world.to_3x3().inverted_safe().transposed();cn=m.corner_normals
  for tr in m.loop_triangles:
   for li in tr.loops:
    p=ev.matrix_world@m.vertices[m.loops[li].vertex_index].co;n=nm@cn[li].vector;n.normalize();p=(p.x,p.z,-p.y);n=(n.x,n.z,-n.y)
    for j,v in enumerate(p):bounds[0][j]=min(bounds[0][j],v);bounds[1][j]=max(bounds[1][j],v)
    rec=struct.pack('<3h3b4B',*(round(v*1000) for v in p),*(max(-127,min(127,round(v*127))) for v in n),*C[mat]);v=lut.get(rec)
    if v is None:v=len(verts);verts.append(rec);lut[rec]=v
    idx.append(v)
  ev.to_mesh_clear()
 binary=struct.pack('<4sII',b'VYMX',len(verts),len(idx))+b''.join(verts)+struct.pack('<'+('I' if len(verts)>65535 else 'H')*len(idx),*idx)
 (OUT/(name+'.vymx')).write_bytes(binary);(OUT/(name+'.vymx.zlib')).write_bytes(zlib.compress(binary,9)); print(name,len(verts),len(idx)//3,bounds,flush=True);return {'vertices':len(verts),'triangles':len(idx)//3,'bounds':bounds}
manifest={'author':'VEYRA original procedural prototype','source':'Original authored mesh; Toyota brochure dimensions, CC0 visual references from Throwawayacc222; no third-party mesh geometry','references':['https://commons.wikimedia.org/wiki/File:2018_Toyota_Land_Cruiser_200_Executive_Lounge_white_front.jpg','https://commons.wikimedia.org/wiki/File:2018_Toyota_Land_Cruiser_200_Executive_Lounge_white_side.jpg','https://cdn.onlymanuals.com/toyota/other_model/toyota_land_cruiser_200_brochure_2015_2015'],'vehicle':'Toyota Land Cruiser J200 facelift inspired prototype','wheel_centers':[[s*.825,.4,z] for s in [-1,1] for z in wheelcent],'groups':{'body':export('body',body),'wheel':export('wheel',wheel)}}
(OUT/'manifest.json').write_text(json.dumps(manifest,indent=2))
# preview copies only, local X outward
for o,mat in wheel:o.hide_render=True
for side in [-1,1]:
 for z in wheelcent:
  for o,mat in wheel:
   du=o.copy();du.data=o.data;du.hide_render=False;bpy.context.collection.objects.link(du);du.location=Vector(co((side*.825,.40,z)))
   if side<0:du.rotation_euler[2]=pi
# studio floor and lighting
m=bpy.data.materials.new('Studio');m.diffuse_color=(.12,.14,.17,1);m.use_nodes=True;m.node_tree.nodes.get('Principled BSDF').inputs['Base Color'].default_value=(.12,.14,.17,1)
bpy.ops.mesh.primitive_plane_add(size=200);bpy.context.object.data.materials.append(m)
for loc,power,size in [((1,-4,7),1800,5),((-4,1,6),1450,5),((4,3,4),1100,4)]:
 bpy.ops.object.light_add(type='AREA',location=loc);l=bpy.context.object;l.data.energy=power;l.data.shape='DISK';l.data.size=size;l.rotation_euler=(Vector((0,0,.8))-l.location).to_track_quat('-Z','Y').to_euler()
bpy.ops.object.camera_add();cam=bpy.context.object;cam.data.lens=53;bpy.context.scene.camera=cam
scene=bpy.context.scene;scene.render.engine='CYCLES';scene.cycles.device='CPU';scene.cycles.samples=14;scene.cycles.use_denoising=False;scene.render.resolution_x=800;scene.render.resolution_y=560;scene.render.resolution_percentage=100;scene.world=bpy.data.worlds.new('Studio World');scene.world.color=(.13,.13,.13);scene.view_settings.view_transform='AgX' if bpy.app.version[0]>=4 else 'Filmic'
for name,loc in [('front',(7,8,4)),('rear',(-7,-8,4))]:
 cam.location=loc;cam.rotation_euler=(Vector((0,0,.95))-cam.location).to_track_quat('-Z','Y').to_euler();scene.render.filepath=str(OUT/(name+'.png'));bpy.ops.render.render(write_still=True)
