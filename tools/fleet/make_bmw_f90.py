#!/usr/bin/env python3
"""Original vehicle exterior for VEYRA. No imported meshes, textures, game assets.
Pre-facelift F90 M5 Competition-inspired design, based on public dimensions.
Produces native VYMX and a JSON render interchange for visual QA.
Coordinates +X right, +Y up, +Z rear, wheelbase midpoint at z=0.
"""
import math, struct, zlib, json, hashlib
from pathlib import Path
import numpy as np
from scipy.interpolate import PchipInterpolator
ROOT=Path(__file__).parent
OUT=ROOT/'out'; OUT.mkdir(exist_ok=True)
TAU=2*math.pi
# material code + RGB; matched to VEYRA's existing world shader.
PAINT=(4,0x18,0x35,0x50) # deep Marina blue metallic
PAINT_D=(4,0x12,0x29,0x40)
PAINT_L=(4,0x24,0x40,0x58)
GLASS=(5,0x09,0x14,0x1d); GLASS_LIGHT=(5,0x16,0x27,0x32)
BLACK=(0,0x11,0x13,0x17); TRIM=(0,0x22,0x25,0x29)
CF=(4,0x1c,0x1e,0x22); DARK=(0,0x09,0x0b,0x0e)
METAL=(6,0x68,0x6e,0x73); MACH=(6,0xa0,0xa9,0xad); GUN=(6,0x35,0x39,0x40)
LED=(7,0xea,0x22,0x1b); RED=(4,0x91,0x13,0x18)
WHITE=(8,0xe8,0xf4,0xff); LENS=(14,0xa7,0xbb,0xc8)
TIRE=(11,0x25,0x26,0x29); TIRE_SHADE=(11,0x18,0x19,0x1c)
CAL=(4,0x2a,0x4c,0x86); ROTOR=(6,0x8b,0x8e,0x92)
BADGE_W=(0,0xe9,0xed,0xec); BADGE_B=(0,0x16,0x77,0xaf)
FRONT_Z=-2.362; REAR_Z=2.604; WF=-1.491; WR=1.491
RF=.35025; RR=.35375
class Mesh:
 def __init__(self): self.verts=[];self.faces=[];self.colors=[];self.norm=[]
 def patch(self,pts,faces,color,normal_hint=None,smooth=True):
  p=np.asarray(pts,float);f=np.asarray(faces,int)
  if len(f)==0:return
  n=np.cross(p[f[:,1]]-p[f[:,0]],p[f[:,2]]-p[f[:,0]])
  if normal_hint is not None:
   ref=np.asarray(normal_hint,float)
   if (n@ref).sum()<0:f=f[:,[0,2,1]];n=-n
  valid=np.linalg.norm(n,axis=1)>1e-10;f=f[valid];n=n[valid]
  if not len(f):return
  off=len(self.verts)
  if smooth:
   normals=np.zeros_like(p)
   for k in range(3):np.add.at(normals,f[:,k],n)
   lens=np.linalg.norm(normals,axis=1)
   normals[lens>1e-12]/=lens[lens>1e-12,None]
   normals[lens<=1e-12]=[0,1,0]
   self.verts.extend(p.tolist());self.norm.extend(normals.tolist());self.faces.extend((f+off).tolist());self.colors.extend([color]*len(f))
  else:
   n/=np.linalg.norm(n,axis=1)[:,None]
   self.verts.extend(p[f].reshape(-1,3).tolist());self.norm.extend(np.repeat(n,3,axis=0).tolist())
   self.faces.extend((np.arange(len(f)*3).reshape(-1,3)+off).tolist());self.colors.extend([color]*len(f))
 def grid(self,rows,color,normal_hint=None,smooth=True,flip=False):
  n=len(rows);m=len(rows[0]);fs=[]
  for i in range(n-1):
   for j in range(m-1):
    a=i*m+j;b=(i+1)*m+j
    fs.extend(((a,b,b+1),(a,b+1,a+1)))
  self.patch(np.asarray(rows).reshape(-1,3),[(a,c,b) for a,b,c in fs] if flip else fs,color,normal_hint,smooth)
 def polygon(self,pts,color,hint):
  self.patch(pts,[(0,i,i+1)for i in range(1,len(pts)-1)],color,hint,False)
 def tube(self,pts,r,color,steps=8,cap=False):
  ps=np.array(pts,float);rings=[]
  for i,p in enumerate(ps):
   t=ps[min(i+1,len(ps)-1)]-ps[max(0,i-1)]
   t/=max(np.linalg.norm(t),1e-8)
   q=np.array([0.,1.,0.]) if abs(t[1])<.9 else np.array([1.,0.,0.])
   a=np.cross(t,q);a/=np.linalg.norm(a);b=np.cross(t,a)
   rings.append([p+r*(math.cos(j*TAU/steps)*a+math.sin(j*TAU/steps)*b) for j in range(steps+1)])
  # direct indexing smooth; determine orientation by tube radial at first ring.
  self.grid(rings,color,flip=True)
  if cap:
   self.polygon(rings[0][:-1],color,ps[0]-ps[1]);self.polygon(rings[-1][:-1],color,ps[-1]-ps[-2])
 def oval(self,center,dim,color,rows=12,cols=24):
  rows_=[]
  for i in range(rows+1):
   a=-math.pi/2+math.pi*i/rows
   rows_.append([np.array(center)+np.array(dim)*np.array([math.cos(a)*math.cos(j*TAU/cols),math.sin(a),math.cos(a)*math.sin(j*TAU/cols)]) for j in range(cols+1)])
  self.grid(rows_,color)
 def box(self,center,size,color,rotation=None):
  p=np.array(center);d=np.array(size)/2
  vs=[p+(rotation@v if rotation is not None else v) for v in [np.array([sx,sy,sz])*d for sx in [-1,1] for sy in [-1,1] for sz in [-1,1]]]
  for inds,axis in [([0,1,3,2],[-1,0,0]),([4,6,7,5],[1,0,0]),([0,4,5,1],[0,-1,0]),([2,3,7,6],[0,1,0]),([0,2,6,4],[0,0,-1]),([1,5,7,3],[0,0,1])]:
   self.polygon([vs[i] for i in inds],color,rotation@axis if rotation is not None else axis)
 def export(self,name):
  table={};verts=bytearray();idx=[]
  quant=np.rint(np.asarray(self.verts)*1000).astype(np.int32)
  fv=np.asarray(self.faces,dtype=int);p=quant[fv].astype(np.float64)
  valid=np.linalg.norm(np.cross(p[:,1]-p[:,0],p[:,2]-p[:,0]),axis=1)>0
  self.faces=fv[valid].tolist();self.colors=[c for c,k in zip(self.colors,valid) if k]
  for tri,c in zip(self.faces,self.colors):
   for i in tri:
    p=np.rint(np.asarray(self.verts[i])*1000).astype(int)
    n=np.rint(np.asarray(self.norm[i])*127).clip(-127,127).astype(int)
    if not n.any():n=np.array([0,127,0])
    record=struct.pack('<3h3b4B',*p,*n,c[1],c[2],c[3],c[0])
    j=table.get(record)
    if j is None:j=len(table);table[record]=j;verts.extend(record)
    idx.append(j)
  raw=b'VYMX'+struct.pack('<II',len(table),len(idx))+verts+np.asarray(idx,dtype='<u2' if len(table)<=65535 else '<u4').tobytes()
  z=zlib.compress(raw,9);(OUT/(name+'.vymx.zlib')).write_bytes(z)
  print(name,len(self.faces),'triangles',len(table),'vertices',len(z),'bytes', 'bbox',np.min(self.verts,axis=0),np.max(self.verts,axis=0),flush=True)
  (OUT/(name+'.json')).write_text(json.dumps(dict(vertices=self.verts,faces=self.faces,colors=self.colors),separators=(',',':')))
  return dict(name=name,triangles=len(self.faces),vertices=len(table),compressed_bytes=len(z),raw_sha256=hashlib.sha256(raw).hexdigest())

# Main body surface lines: independent width, top shoulder, hood/trunk crown.
stations=np.array([
 [-2.362,.835,.735,.812,.120],[-2.28,.886,.770,.840,.118],[-2.12,.924,.835,.882,.130],
 [-1.92,.946,.901,.916,.142],[-1.70,.951,.953,.973,.155],[-1.49,.951,.982,.993,.160],
 [-1.20,.944,.994,1.026,.157],[-.90,.929,1.012,1.047,.151],[-.55,.920,1.024,1.048,.148],
 [0.,.915,1.031,1.054,.145],[.45,.920,1.045,1.059,.145],[.92,.935,1.061,1.076,.150],
 [1.31,.951,1.074,1.084,.158],[1.49,.951,1.069,1.080,.158],[1.75,.948,1.057,1.077,.151],
 [2.04,.930,1.032,1.060,.144],[2.30,.901,1.01,1.040,.133],[2.48,.863,.976,1.010,.150],
 [2.604,.808,.902,.955,.188]])
interp=PchipInterpolator(stations[:,0],stations[:,1:],axis=0)
def vals(z):return interp(np.clip(z,FRONT_Z,REAR_Z))
def wrapz(z,x,y=None):
 w=abs(x)/.9515
 f=max(0,1-(z-FRONT_Z)/.30)**2; r=max(0,1-(REAR_Z-z)/.34)**2
 base=z+.104*w**2.4*f-.108*w**2.6*r
 if y is not None:
  base+=f*(.025*math.exp(-((y-.61)/.17)**2)+.030*math.exp(-((y-.16)/.065)**2))
  base-=r*(.067*math.exp(-((y-.24)/.15)**2)+.021*math.exp(-((y-.72)/.16)**2))
 return base
def yarch(z):
 b=vals(z)[3];ys=b
 for c,r in [(WF,.397),(WR,.401)]:
  dz=abs(z-c)
  if dz<r:
   edge=math.sqrt(max(0,r*r-dz*dz))
   # flare ends reach the rocker; abrupt edge is sampled to within 2mm.
   ys=max(ys,.350+edge)
 return ys
def sx(z,y):
 w,h,t,b=vals(z)
 u=np.clip((y-b)/(h-b),0,1)
 # sculpted sills, door recess, and sharp upper shoulder.
 profile=PchipInterpolator([0,.07,.24,.43,.65,.79,.87,.94,1],[.838,.904,.951,.951,.978,.994,1,.994,.955])
 shape=float(profile(u))
 # broad subtle lower door dish and flare over the wheels.
 recess=.025*math.exp(-((z+.0)/1.15)**4)*math.exp(-((u-.39)/.25)**2)
 return w*shape-recess
def side_pt(z,y,sign,off=0):
 x=sign*(sx(z,y)+off);return np.array([x,y,wrapz(z,x,y)])
def top_pt(z,t,sign):
 w,h,c,b=vals(z);x=sign*w*.955*t
 # crown and distinctive shoulder fold.
 hoodshape=.018*math.exp(-((t-.52)/.11)**2)*max(0.,math.sin(math.pi*np.clip((z+2.20)/1.35,0,1)))
 y=h+(c-h)*max(0,1-t*t)**.65+.010*math.sin(math.pi*t)**2+hoodshape
 return [x,y,wrapz(z,x,y)]
zs=sorted(set(np.linspace(FRONT_Z,REAR_Z,132).tolist()+stations[:,0].tolist()+[c+sg*r+d for c,r in [(WF,.397),(WR,.401)] for sg in [-1,1] for d in [-.004,-.001,0,.001,.004]]))
zs=[z for z in zs if FRONT_Z<=z<=REAR_Z]
body=Mesh()
for sign in [-1,1]:
 body.grid([[side_pt(z,yarch(z)+(vals(z)[1]-yarch(z))*t,sign) for t in np.linspace(0,1,13)] for z in zs],PAINT,[sign,0,0])
 body.grid([[top_pt(z,t,sign) for t in np.linspace(0,1,16)] for z in zs],PAINT,[0,1,0])
 # underside lip and wheelhouse inner panels. Body remains open above wheels.
 for c,r in [(WF,.397),(WR,.401)]:
  arcs=[]
  for a in np.linspace(0,math.pi,60):
   z=c+r*math.cos(a); y=.350+r*math.sin(a)
   outer=side_pt(z,y,sign,.003)
   inner=outer.copy();inner[0]=sign*.60
   arcs.append([outer,inner])
  body.grid(arcs,BLACK,[0,-1,0])
  body.tube([side_pt(c+r*math.cos(a),.350+r*math.sin(a),sign,.002) for a in np.linspace(.02,math.pi-.02,70)],.008,PAINT_D,6)
 # bottom panel set inside axle track, not across the visible tire width
 for a,b in [(FRONT_Z,WF-.40),(WF+.40,WR-.41),(WR+.41,REAR_Z)]:
  body.grid([[side_pt(z,vals(z)[3],sign),[sign*.54,vals(z)[3],z]] for z in np.linspace(a,b,32)],BLACK,[0,-1,0])
# lower floor, hidden behind separate wheels
body.box([0,.18,.1],[1.16,.10,4.48],BLACK)
# nose and tail apertures: curved closed front/end wall sampled to match body shell.
def face_z(z,x,y,offset=0):
 return wrapz(z,x,y)+offset
for z,hint in [(FRONT_Z,[0,0,-1]),(REAR_Z,[0,0,1])]:
 w,h,top,b=vals(z)
 rows=[]
 for t in np.linspace(-1,1,27):
  x=w*.955*t
  ytop=top_pt(z,abs(t),1 if t>=0 else -1)[1]
  rows.append([[x,b+(ytop-b)*u,face_z(z,x,b+(ytop-b)*u)] for u in np.linspace(0,1,20)])
 body.grid(rows,PAINT,hint)
 # flat bumper sides filled to connect outside side profile
 for sign in [-1,1]:
  body.grid([[side_pt(z,b+(h-b)*u,sign),[sign*w*.955,b+(h-b)*u,face_z(z,sign*w*.955,b+(h-b)*u)]] for u in np.linspace(0,1,20)],PAINT,hint)
# four-door roof and greenhouse, trapezoidal windshield, gently descending rear screen.
can=np.array([[-.99,.805,1.035,1.075,.68],[-.82,.799,1.045,1.200,.655],[-.54,.800,1.052,1.380,.613],[-.32,.803,1.055,1.448,.610],[-.05,.811,1.060,1.465,.618],[.40,.819,1.069,1.469,.624],[.73,.823,1.076,1.452,.613],[.98,.817,1.080,1.385,.593],[1.19,.803,1.080,1.271,.581],[1.43,.766,1.073,1.127,.554],[1.55,.741,1.069,1.092,.526]])
ci=PchipInterpolator(can[:,0],can[:,1:],axis=0)
def canopy(z,t,sign):
 w,b,h,tw=ci(np.clip(z,-.99,1.55)); x=(w+(tw-w)*t + .012*math.sin(math.pi*t))*sign
 y=b+(h-b)*t
 return np.array([x,y,z])
def roofpoint(z,t,sign):
 w,b,h,tw=ci(z);return [sign*tw*t,h-.028*t*t,z]
# windshield/roof/rear window separate coherent materials.
for a,b,col in [(-.99,-.93,PAINT),(-.93,-.325,GLASS),(-.325,.77,CF),(.77,1.48,GLASS),(1.48,1.55,PAINT)]:
 for sign in [-1,1]:
  body.grid([[roofpoint(z,t,sign) for t in np.linspace(0,1,15)] for z in np.linspace(a,b,36)],col,[0,1,0])
for z in [-.99,1.55]:
 w,b,h,tw=ci(z)
 for sign in [-1,1]:
  body.grid([[roofpoint(z,t,sign),[sign*tw*t,top_pt(z,tw*t/(vals(z)[0]*.955),sign)[1],z]] for t in np.linspace(0,1,22)],PAINT,[0,0,-1 if z<0 else 1])
# side glass is separately embedded into colored A/C pillars rather than black whole cabin.
for sign in [-1,1]:
 body.grid([[canopy(z,t,sign) for t in np.linspace(0,1,12)] for z in np.linspace(-.99,1.55,76)],PAINT,[sign,0,0])
 def winpane(a,b,tops,ends):
  rows=[]
  for u in np.linspace(0,1,54):
   z=a+(b-a)*u
   lo=.10 if ends[0]==0 else .10+.55*max(0,1-u*5)
   hi=tops(u)
   if hi<=lo:hi=lo+.008
   rows.append([canopy(z,lo+(hi-lo)*v,sign)+np.array([sign*.006,0,0]) for v in np.linspace(0,1,10)])
  body.grid(rows,GLASS,[sign,0,0])
  body.tube([r[0] for r in rows],.008,BLACK,7)
  body.tube([r[-1] for r in rows],.008,BLACK,7)
  for r in [rows[0],rows[-1]]:body.tube(r,.008,BLACK,7)
 winpane(-.865,.08,lambda u:min(.93,.20+2.85*u),[0,0])
 winpane(.145,1.27,lambda u:min(.92,.23+(1-u)*2.7),[0,0])
 # B pillars in glossy black.
 body.grid([[canopy(z,t,sign)+[sign*.010,0,0] for t in np.linspace(.09,.96,9)] for z in np.linspace(.080,.145,6)],CF,[sign,0,0])
 # Beltline and four-door separation, recessed handles with painted lip.
 for z0 in [-.83,.18,1.23]:
  ytop=float(vals(z0)[1]-.025); p=[]
  for t in np.linspace(0,1,25):
   z=z0+(.045*t if z0<0 else -.045*t)
   y=.24+(ytop-.24)*t
   if y>yarch(z)+.006:p.append(side_pt(z,y,sign,.004))
  if len(p)>1:body.tube(p,.0048,DARK,6)
 body.tube([side_pt(z,.269,sign,.002) for z in np.linspace(-.99,1.05,45)],.006,PAINT_D,6)
 for z0 in [-.05,.91]:
  y=float(vals(z0)[1]-.118); center=side_pt(z0,y,sign,.008)
  body.oval(center,[.014,.031,.122],DARK,10,20)
  body.oval(center+[sign*.012,.006,0],[.027,.018,.099],PAINT_L,8,20)
 # Character shoulder crease, black side skirt; side fender gill.
 body.tube([side_pt(z,float(vals(z)[1]-.145),sign,.002) for z in np.linspace(-1.10,2.16,58)],.0048,PAINT_D,5)
 body.tube([side_pt(z,.192,sign,.004) for z in np.linspace(-1.07,1.07,50)],.020,CF,7)
 z=-1.025; y=.79; a=side_pt(z,y,sign,.012)
 body.oval(a,[.015,.037,.110],BLACK,8,18)
 for dz in [-.058,-.02,.018,.055]:
  body.tube([side_pt(z+dz,.765,sign,.025),side_pt(z+dz+.016,.81,sign,.025)],.004,METAL,5)
 # Mirror with aerodynamic stalk and dark reflective face.
 p=canopy(-.73,.12,sign); q=p+[sign*.085,.025,.035]
 body.tube([p,q],.039,CF,10,True)
 body.oval(q+[sign*.075,.024,.006],[.122,.075,.145],PAINT,14,30)
 body.oval(q+[sign*.078,.026,.115],[.110,.055,.018],GLASS_LIGHT,10,24)
 body.tube([q+[sign*.16,.023,-.04],q+[sign*.16,.023,.07]],.008,WHITE,6)
# Thin trim at windshield boundaries, roof fin, rear M spoiler.
for z in [-.93,-.325,.77,1.48]:
 body.tube([roofpoint(z,abs(t),1 if t>=0 else -1) for t in np.linspace(-1,1,32)],.009,TRIM,7)
body.oval([0,1.461,.69],[.033,.026,.105],CF,10,20)
body.tube([[x,1.055-.015*abs(x),2.21+0.025*abs(x)] for x in np.linspace(-.73,.73,50)],.025,CF,10,True)
# hood shutlines, subtle twin creases which flow into the pillars.
for sign in [-1,1]:
 for frac in [.74]:
  pts=[]
  for z in np.linspace(-2.08,-.99,44):
   p=np.array(top_pt(z,frac,sign));p[1]+=.002;pts.append(p)
  body.tube(pts,.0027,TRIM,6)
# Shapes on front/rear fascia sit 2-10mm above the analytical skin. Rounded
# outlines and tubes create dimensional borders rather than bright flat stickers.
def fpoint(x,y,delta=.008):return [x,y,face_z(FRONT_Z,x,y,-delta)]
def rpoint(x,y,delta=.008):return [x,y,face_z(REAR_Z,x,y,delta)]
def panel(points,color,front=True,delta=.009):
 fn=fpoint if front else rpoint
 center=np.mean(points,axis=0)
 for i in range(len(points)):
  a=np.asarray(points[i]);b=np.asarray(points[(i+1)%len(points)])
  # triangular fan subdivided into curvilinear strips; surface matches actual bumper.
  rows=[]
  for t in np.linspace(.001,1,7):
   rows.append([fn(*(center*(1-t)+(a*(1-u)+b*u)*t),delta) for u in np.linspace(0,1,8)])
  body.grid(rows,color,[0,0,-1 if front else 1])
def outline(points,color,r=.008,front=True,delta=.014):
 fn=fpoint if front else rpoint
 body.tube([fn(x,y,delta) for x,y in points+[points[0]]],r,color,7)
def rounded(cx,cy,w,h,r=.04):
 return [(cx+(w/2-r)*sx+r*math.cos(a),cy+(h/2-r)*sy+r*math.sin(a)) for sx,sy,start in [(1,1,0),(-1,1,math.pi/2),(-1,-1,math.pi),(1,-1,3*math.pi/2)] for a in np.linspace(start,start+math.pi/2,7)]
# Twin kidney grille, shaped black surrounds, thin black-chrome edging.
for s in [-1,1]:
 pts=[(.038,.735),(.38,.728),(.456,.682),(.425,.550),(.368,.512),(.073,.516),(.035,.553)]
 pts=[(s*x,y) for x,y in pts]
 panel(pts,TRIM,delta=.011);outline(pts,TRIM,.005,delta=.016)
 inner=[(s*(.24+(x-.24)*.91),.622+(y-.622)*.88)for x,y in [(.038,.735),(.38,.728),(.456,.682),(.425,.550),(.368,.512),(.073,.516),(.035,.553)]]
 panel(inner,DARK,delta=.019)
 for x in np.linspace(.092,.392,10):
  top=.707-.049*max(0,(x-.33)/.08); low=.543+.022*max(0,(x-.35)/.07)
  body.tube([fpoint(s*x,low,.024),fpoint(s*x,top,.024)],.007,TRIM,6)
# Headlamp housings and two authentic-inspired angular white corona segments.
for s in [-1,1]:
 pts=[(.455,.711),(.70,.754),(.803,.712),(.786,.617),(.635,.596),(.456,.625)]
 pts=[(s*x,y) for x,y in pts]
 panel(pts,DARK,delta=.017);outline(pts,TRIM,.005,delta=.020)
 for cx,cy,sz in [(.524,.670,.055),(.675,.680,.061)]:
  rr=[(cx-.050,cy+.024),(cx-.050,cy-.013),(cx-.020,cy-.040),(cx+.024,cy-.038),(cx+.051,cy-.010),(cx+.051,cy+.020)]
  body.tube([fpoint(s*x,y,.032) for x,y in rr],.008,WHITE,8)
  body.oval(fpoint(s*cx,cy,.021),[.029,.026,.010],LENS,9,18)
 body.tube([fpoint(s*.48,.728,.029),fpoint(s*.685,.748,.029),fpoint(s*.782,.719,.030)],.005,WHITE,6)
 # Side lens wraps smoothly into sculpted fender at the front corner.
 pts_side=[(-2.362,.633),(-2.18,.670),(-2.07,.735),(-2.20,.757),(-2.362,.727)]
 body.polygon([side_pt(z,y,s,.008) for z,y in pts_side],DARK,[s,0,0])
 body.tube([side_pt(z,y,s,.014) for z,y in [(-2.34,.713),(-2.20,.744),(-2.09,.735)]],.006,WHITE,6)
 # Corner intake and dark splitter blades.
 intake=[(.536,.430),(.790,.468),(.805,.276),(.625,.226),(.469,.252)]
 intake=[(s*x,y) for x,y in intake];panel(intake,BLACK,delta=.014);outline(intake,TRIM,.008,delta=.021)
 for y in [.29,.35,.408]:
  body.tube([fpoint(s*.56,y,.030),fpoint(s*.764,y+.024,.030)],.008,CF,6)
main=[(-.45,.445),(.45,.445),(.506,.266),(.38,.222),(-.38,.222),(-.506,.266)]
panel(main,DARK,delta=.015);outline(main,TRIM,.009,delta=.020)
for x in np.linspace(-.42,.42,18):
 body.tube([fpoint(x,.263,.027),fpoint(x,.411,.027)],.0046,TRIM,5)
for y in [.295,.344,.394]:
 body.tube([fpoint(-.43,y,.028),fpoint(.43,y,.028)],.0045,TRIM,5)
body.tube([fpoint(x,.192+.025*abs(x),.018) for x in np.linspace(-.78,.78,55)],.022,CF,8)
# Euro number plate on bumper upper grille divide; neutral automotive label.
panel(rounded(0,.478,.46,.086,.015),DARK,delta=.024)
panel(rounded(0,.478,.43,.068,.010),BADGE_W,delta=.032)
# Rear tail-lamps, horizontal L-signature, trunk seam, reflector/undertray.
for s in [-1,1]:
 pts=[(.26,.884),(.60,.929),(.819,.863),(.797,.753),(.49,.735),(.275,.776)]
 pts=[(s*x,y) for x,y in pts]
 panel(pts,DARK,front=False,delta=.015);outline(pts,DARK,.005,False,.017)
 panel([(s*.282,.865),(s*.60,.905),(s*.794,.849),(s*.775,.777),(s*.49,.765),(s*.285,.798)],RED,False,.022)
 body.tube([rpoint(s*.29,.858,.030),rpoint(s*.60,.895,.030),rpoint(s*.78,.848,.030),rpoint(s*.77,.790,.030),rpoint(s*.50,.781,.030)],.009,LED,8)
 body.tube([rpoint(s*.32,.801,.026),rpoint(s*.745,.813,.026)],.006,RED,6)
 side_tail=[(REAR_Z,.768),(2.29,.827),(2.22,.902),(2.43,.909),(REAR_Z,.861)]
 body.polygon([side_pt(z,y,s,.009) for z,y in side_tail],RED,[s,0,0])
 body.tube([side_pt(z,y,s,.018) for z,y in [(REAR_Z-.02,.805),(2.42,.839),(2.24,.882)]],.009,LED,7)
 panel([(s*.59,.478),(s*.76,.502),(s*.78,.467),(s*.59,.447)],LED,False,.015)
 # Quad exhaust tips: annular tubes with genuinely dark inner openings.
 for cx in [s*.56,s*.70]:
  cy=.249; rad=.065
  z1=REAR_Z-.082; z2=REAR_Z+.055-.050*abs(cx)
  rings=[]
  for z,r in [(z1,rad*.98),(z2-.017,rad),(z2,rad*.94),(z2,rad*.73),(z1+.01,rad*.73)]:
   rings.append([[cx+r*math.cos(a),cy+r*math.sin(a),z] for a in np.linspace(0,TAU,41)])
  for i in range(4):body.grid(rings[i:i+2],METAL if i<3 else DARK,[1,0,0])
  body.polygon(rings[-1][:-1],BLACK,[0,0,1])
rear=[(-.795,.372),(.795,.372),(.78,.204),(.36,.175),(-.36,.175),(-.78,.204)]
panel(rear,CF,False,.018)
for x in [-.29,-.14,.14,.29]:
 body.box([x,.220,2.554],[.026,.110,.085],CF)
panel(rounded(0,.68,.48,.112,.022),BLACK,False,.015)
panel(rounded(0,.68,.44,.087,.014),BADGE_W,False,.022)
body.tube([rpoint(x,.946-.02*abs(x),.012) for x in np.linspace(-.70,.70,41)],.004,DARK,6)

# Roundel-inspired non-authentic marks; no copied logo texture.
def emblem(center,normal,rad):
 center=np.asarray(center);normal=np.asarray(normal,float);normal/=np.linalg.norm(normal)
 u=np.array([1.,0.,0.]);v=np.cross(normal,u)
 def ring(r):return [center+r*(u*math.cos(t)+v*math.sin(t)) for t in np.linspace(0,TAU,49)]
 body.polygon(ring(rad)[:-1],TRIM,normal);body.tube(ring(rad),.003,METAL,6)
 for i in range(4):
  pts=[center+normal*.003]+[center+normal*.003+rad*.69*(u*math.cos(a)+v*math.sin(a)) for a in np.linspace(i*TAU/4,(i+1)*TAU/4,14)]
  body.polygon(pts,BADGE_W if i%2 else BADGE_B,normal)
emblem([0,.850,-2.260],[0,1,-.4],.043)
emblem(rpoint(0,.886,.028),[0,0,1],.040)

# Wheel construction. Rotation axis X. All parts authored at local origin;
# outboard face is +X, so renderer mirrors on opposite vehicle side.
def wheel(radius,width):
 m=Mesh();a=np.linspace(0,TAU,97)
 contour=[(-width*.49,.245),(-width*.53,radius*.82),(-width*.51,radius*.925),(-width*.42,radius*.978),(-width*.28,radius),(.0,radius),(.28*width,radius),(.42*width,radius*.978),(.51*width,radius*.924),(.53*width,radius*.82),(.49*width,.245)]
 rings=[[[x,r*math.cos(t),r*math.sin(t)]for t in a]for x,r in contour]
 # ring directions: grid axis X then angular, outside radial.
 m.grid(rings,TIRE,flip=True)
 # Tire shoulder and decorative molded tread grooves, no copied tire image.
 for x in [-width*.31,width*.31]:
  m.tube([[x,(radius-.001)*math.cos(t),(radius-.001)*math.sin(t)]for t in a],.0022,TIRE_SHADE,5)
 for k in range(40):
  t=k*TAU/40
  for s in [-1,1]:
   pts=[]
   for x,dt in [(s*.08*width,0),(s*.26*width,.045),(s*.41*width,.082)]:
    pts.append([x,(radius-.001)*math.cos(t+dt),(radius-.001)*math.sin(t+dt)])
   m.tube(pts,.0028,TIRE_SHADE,5)
 # 20-inch rim barrel, subtle step (radius .254m).
 rim=[(-width*.47,.244),(-width*.41,.254),(width*.36,.247),(width*.47,.254),(width*.50,.244),(width*.48,.235)]
 for i in range(len(rim)-1):
  x1,r1=rim[i];x2,r2=rim[i+1]
  m.grid([[[x1,r1*math.cos(t),r1*math.sin(t)]for t in a],[[x2,r2*math.cos(t),r2*math.sin(t)]for t in a]],MACH if i in [2,3,4]else GUN,flip=True)
 # Inset barrel inner surface and brake disc visible through spokes.
 face_x=width*.45
 def ringmesh(x,ri,ro,col):
  m.grid([[[x,ri*math.cos(t),ri*math.sin(t)] for t in a],[[x,ro*math.cos(t),ro*math.sin(t)]for t in a]],col,[1,0,0])
 rotor_r=.1975 if radius<.352 else .19
 ringmesh(.035,.065,rotor_r,ROTOR);ringmesh(.026,.065,rotor_r,GUN)
 for k in range(24):
  t=k*TAU/24
  for r,dt in [(rotor_r*.80,0),(rotor_r*.90,.042)]:
   m.oval([.037,r*math.cos(t+dt),r*math.sin(t+dt)],[.003,.0035,.0035],DARK,3,6)
 # Forged style 5 double-Y spokes; dark sides and machined narrow face.
 for k in range(5):
  t=k*TAU/5
  def polar(r,th,x=face_x):return np.array([x,r*math.cos(th),r*math.sin(th)])
  for branch in [-1,1]:
   pts=[polar(.055,t-.18),polar(.125,t+branch*.055-.055),polar(.238,t+branch*.19-.042),
        polar(.244,t+branch*.19+.043),polar(.133,t+branch*.055+.060),polar(.055,t+.18)]
   back=[p-[.032,0,0] for p in pts]
   m.polygon(back,GUN,[-1,0,0]);m.polygon(pts,GUN,[1,0,0])
   for i in range(len(pts)):m.polygon([pts[i],back[i],back[(i+1)%len(pts)],pts[(i+1)%len(pts)]],GUN,[0,1,0])
   slim=[polar(.073,t-.045,face_x+.003),polar(.129,t+branch*.055-.016,face_x+.003),polar(.238,t+branch*.19-.017,face_x+.003),polar(.238,t+branch*.19+.018,face_x+.003),polar(.129,t+branch*.055+.017,face_x+.003),polar(.073,t+.045,face_x+.003)]
   m.polygon(slim,MACH,[1,0,0])
 # hub cap and five lugs
 ringmesh(face_x+.007,0,.064,GUN);ringmesh(face_x+.012,0,.029,TRIM)
 for k in range(5):
  t=k*TAU/5+.20
  m.oval([face_x+.011,.045*math.cos(t),.045*math.sin(t)],[.008,.008,.008],METAL,7,12)
 for k in range(4):
  pts=[[face_x+.016,0,0]]+[[face_x+.016,.022*math.cos(t),.022*math.sin(t)] for t in np.linspace(k*TAU/4,(k+1)*TAU/4,13)]
  m.polygon(pts,BADGE_W if k%2 else BADGE_B,[1,0,0])
 return m
def caliper(radius):
 m=Mesh();r=.184 if radius<.352 else .177
 # Tall sculpted blue fixed-caliper arc following rotor, stationary with carrier.
 rows=[]
 for t in np.linspace(-.29,.53,22):
  rows.append([[x,rad*math.sin(t),rad*math.cos(t)]for x,rad in [(.007,r-.038),(.072,r-.037),(.086,r+.007),(.052,r+.032),(.012,r+.024),(.007,r-.038)]])
 m.grid(rows,CAL,[0,0,1])
 m.oval([.077,.019,r],[.019,.054,.018],CAL,9,18)
 for y in [-.031,.037]:
  m.oval([.092,y,r],[.007,.008,.008],METAL,6,12)
 return m
if __name__=='__main__':
 mf=wheel(RF,.275); mr=wheel(RR,.285);cf=caliper(RF);cr=caliper(RR)
 records=[m.export(n) for m,n in [(body,'body'),(mf,'wheel-front'),(mr,'wheel-rear'),(cf,'caliper-front'),(cr,'caliper-rear')]]
 (OUT/'manifest.json').write_text(json.dumps(dict(source='Original VEYRA prototype; no third-party mesh or texture',license='Project-owned original geometry',coordinate='metres,+Y up,+Z rear, midpoint wheelbase',wheel_centers={'front':[.8125,RF,WF],'rear':[.797,RR,WR]},geometry=records),indent=2))
