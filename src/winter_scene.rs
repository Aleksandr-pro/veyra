// Sparse sector tiles. No extension of the old dense scenic grid across sea.
// Tree snow loads and bridge structural elements are geometry, not screen decals.
use super::{MapMesh,Tile,flora};
use crate::{mesh::*,road::*,winter as ice};
use glam::{vec2,vec3,Vec2,Vec3,Vec3Swizzles};
use std::{collections::BTreeMap,f32::consts::TAU};
const SNOW:u32=100<<24;
const CAP:u32=(101<<24)|0xe2e7eb;
const CONCRETE:u32=(92<<24)|0xa4afb6;
const STEEL:u32=(93<<24)|0x79939f;
const DARK:u32=(93<<24)|0x435965;
const Y:Vec3=Vec3::Y;
type Tiles=BTreeMap<(i32,i32,u8),Mesh>;
fn at(t:&mut Tiles,p:Vec3,kind:u8)->&mut Mesh{
 t.entry(((p.x/64.).floor()as i32,(p.z/64.).floor()as i32,kind)).or_default()
}
fn pack(map:&mut MapMesh,t:Tiles){
 for ((x,z,k),m) in t{
  if m.0.is_empty(){continue}
  let(mut lo,mut hi)=(Vec3::splat(f32::MAX),Vec3::splat(f32::MIN));
  for v in &m.0 {let p=Vec3::from(v.p);lo=lo.min(p);hi=hi.max(p);}
  let n=m.0.len();
  map.tiles.push(Tile{center:(lo+hi)*0.5,radius:lo.distance(hi)*0.5,begin:map.count as i32,count:n as i32,
   range:match k{1=>152.,2|3|4=>920.,_=>520.},lod:0,lod_center:vec2((x as f32+0.5)*64.,(z as f32+0.5)*64.)});
  map.count+=n;map.blocks.push(m);
 }
}
fn snow_vertex(w:&World,p:Vec2,h:f32,n:Vec3)->Vertex{
 let c=ice::cover(w,p,w.road_distance(p));
 let mut v=Vertex::new(lift(p,h),n,SNOW);
 v.c=[(c.powder*255.)as u8,(c.packed*255.)as u8,(c.ice*255.)as u8,100];
 v.n[3]=((c.lateral/12.).clamp(0.,1.)*127.).round()as i8;v
}
fn detail_vertex(w:&World,p:Vec2)->Vertex{
 let a=ice::DETAIL_STEP*0.5;
 let n=vec3(w.ground(p-Vec2::X*a)-w.ground(p+Vec2::X*a),2.*a,
     w.ground(p-Vec2::Y*a)-w.ground(p+Vec2::Y*a)).normalize_or_zero();
 snow_vertex(w,p,w.ground(p),n)
}
fn land(map:&mut MapMesh,w:&World){
 // Exact near terrain and coarse distant terrain share a 3m edge lattice.
 // Both variants use the same winter shader and material coordinates.
 let nx=ice::NX;let nz=ice::NZ;
 let mut vertices=Vec::with_capacity(nx*nz);
 for j in 0..nz{for i in 0..nx{
  let k=i+j*nx;let p=ice::grid(k);let h=w.winter_bed[k];
  let l=w.winter_bed[k-usize::from(i>0)];let r=w.winter_bed[k+usize::from(i+1<nx)];
  let near=w.winter_bed[k-nx*usize::from(j>0)];let far=w.winter_bed[k+nx*usize::from(j+1<nz)];
  let n=vec3(l-r,6.,near-far).normalize_or_zero();
  if w.road_distance(p)<18.&&p.x>2950.{vertices.push(detail_vertex(w,p));}
  else{vertices.push(snow_vertex(w,p,h,n));}
 }}
 let mut append=|m:Mesh,lod:u8,center:Vec2|{
    if m.0.is_empty(){return;}
    let(mut lo,mut hi)=(Vec3::splat(f32::MAX),Vec3::splat(f32::MIN));
    for v in &m.0{let p=Vec3::from(v.p);lo=lo.min(p);hi=hi.max(p);}
    map.tiles.push(Tile{center:(lo+hi)*0.5,radius:lo.distance(hi)*0.5,begin:map.count as i32,
     count:m.0.len()as i32,range:if lod==8||lod==12{1100.}else{520.},lod,lod_center:center});
    map.count+=m.0.len();map.blocks.push(m);
 };
 const N:usize=16;
 for j0 in (0..nz-1).step_by(N){for i0 in (0..nx-1).step_by(N){
    let i1=(i0+N).min(nx-1);let j1=(j0+N).min(nz-1);
    let has_detail=(j0..j1).any(|j|(i0..i1).any(|i|w.winter_detail.cell(i,j).is_some()));
    let mut high=Mesh::default();let mut middle=Mesh::default();let mut low=Mesh::default();
    let v=|i:usize,j:usize|vertices[i+j*nx];
    for j in j0..j1{for i in i0..i1{
       let ids=[i+j*nx,i+(j+1)*nx,i+1+(j+1)*nx,i+1+j*nx];
       if ids.iter().all(|&k|w.winter_bed[k]< -1.){continue;}
       // Medium LOD uses the 3m lattice. Tile perimeter always follows
       // the detailed shared edge; only interior geometry is simplified.
       if has_detail{
       let a=v(i,j);let b=v(i,j+1);let c=v(i+1,j+1);let d=v(i+1,j);
       if i==i0||i+1==i1||j==j0||j+1==j1{
          let mut rim=Vec::with_capacity(16);rim.push(a);
          let ed=|p:Vec2,q:Vec2,rim:&mut Vec<Vertex>|{for k in 1..ice::DETAIL_SUB{rim.push(detail_vertex(w,p.lerp(q,k as f32/ice::DETAIL_SUB as f32)));}};
          if i==i0{ed(ice::grid(i+j*nx),ice::grid(i+(j+1)*nx),&mut rim);}
          rim.push(b);
          if j+1==j1{ed(ice::grid(i+(j+1)*nx),ice::grid(i+1+(j+1)*nx),&mut rim);}
          rim.push(c);
          if i+1==i1{ed(ice::grid(i+1+(j+1)*nx),ice::grid(i+1+j*nx),&mut rim);}
          rim.push(d);
          if j==j0{ed(ice::grid(i+1+j*nx),ice::grid(i+j*nx),&mut rim);}
          let center=detail_vertex(w,ice::grid(i+j*nx)+Vec2::splat(1.5));
          for k in 0..rim.len(){middle.0.extend([center,rim[k],rim[(k+1)%rim.len()]]);}
       }else{middle.0.extend([a,b,c,a,c,d]);}
       }
       if w.winter_detail.cell(i,j).is_some(){
          let origin=ice::grid(i+j*nx);
          let fine:[[Vertex;5];5]=std::array::from_fn(|z|std::array::from_fn(|x|detail_vertex(w,origin+vec2(x as f32,z as f32)*ice::DETAIL_STEP)));
          for zz in 0..ice::DETAIL_SUB{for xx in 0..ice::DETAIL_SUB{
              let a=fine[zz][xx];let b=fine[zz+1][xx];let c=fine[zz+1][xx+1];let d=fine[zz][xx+1];
              high.0.extend([a,b,c,a,c,d]);
          }}
       }else if i==i0||i+1==i1||j==j0||j+1==j1 {
          // All variants use exactly the same perimeter vertices, including
          // coarse-grid cells on tiles adjacent to a fine road tile.
          let a=v(i,j);let b=v(i,j+1);let c=v(i+1,j+1);let d=v(i+1,j);
          let mut rim=Vec::with_capacity(16);rim.push(a);
          let ed=|p:Vec2,q:Vec2,rim:&mut Vec<Vertex>|{for k in 1..ice::DETAIL_SUB{rim.push(detail_vertex(w,p.lerp(q,k as f32/ice::DETAIL_SUB as f32)));}};
          if i==i0{ed(ice::grid(i+j*nx),ice::grid(i+(j+1)*nx),&mut rim);}
          rim.push(b);
          if j+1==j1{ed(ice::grid(i+(j+1)*nx),ice::grid(i+1+(j+1)*nx),&mut rim);}
          rim.push(c);
          if i+1==i1{ed(ice::grid(i+1+(j+1)*nx),ice::grid(i+1+j*nx),&mut rim);}
          rim.push(d);
          if j==j0{ed(ice::grid(i+1+j*nx),ice::grid(i+j*nx),&mut rim);}
          let center=detail_vertex(w,ice::grid(i+j*nx)+Vec2::splat(1.5));
          for k in 0..rim.len(){high.0.extend([center,rim[k],rim[(k+1)%rim.len()]]);}
       }else{high.0.extend([v(i,j),v(i,j+1),v(i+1,j+1),v(i,j),v(i+1,j+1),v(i+1,j)]);}
    }}
    if high.0.is_empty(){continue;}
    for j in (j0..j1).step_by(4){for i in (i0..i1).step_by(4){
      let x=(i+4).min(i1);let z=(j+4).min(j1);
      if (j..=z).all(|q|(i..=x).all(|p|w.winter_bed[p+q*nx]< -1.)){continue;}
      // Fan on tile perimeter retains every high-detail edge point.
      let mut rim=Vec::with_capacity(64);rim.push(v(i,j));
      let edge=|a:Vec2,b:Vec2,rim:&mut Vec<Vertex>|{
          let n=(a.distance(b)/ice::DETAIL_STEP).round()as usize;
          for k in 1..n{rim.push(detail_vertex(w,a.lerp(b,k as f32/n as f32)));}
      };
      if i==i0{edge(ice::grid(i+j*nx),ice::grid(i+z*nx),&mut rim);}
      rim.push(v(i,z));
      if z==j1{edge(ice::grid(i+z*nx),ice::grid(x+z*nx),&mut rim);}
      rim.push(v(x,z));
      if x==i1{edge(ice::grid(x+z*nx),ice::grid(x+j*nx),&mut rim);}
      rim.push(v(x,j));
      if j==j0{edge(ice::grid(x+j*nx),ice::grid(i+j*nx),&mut rim);}
      if rim.len()==4{low.0.extend([rim[0],rim[1],rim[2],rim[0],rim[2],rim[3]]);}
      else{
       let mid=v((i+x)/2,(j+z)/2);
       for k in 0..rim.len(){low.0.extend([mid,rim[k],rim[(k+1)%rim.len()]]);}
      }
    }}
    let center=(ice::grid(i0+j0*nx)+ice::grid(i1+j1*nx))*0.5;
    if has_detail{append(high,7,center);append(middle,9,center);append(low,8,center);}
    else{append(high,11,center);append(low,12,center);}
 }}
}
fn bridge(t:&mut Tiles,w:&mut World){
 let path=w.paths[ice::BRIDGE_ROUTE].clone();
 let side=|i:usize|lift(right((path[(i+1).min(path.len()-1)]-path[i.saturating_sub(1)]).xz().normalize()),0.);
 let yaw=|i:usize|(path[(i+1).min(path.len()-1)]-path[i.saturating_sub(1)]).xz().normalize();
 for i in 0..path.len()-1{
  let p=path[i];let q=path[i+1];if p.x>=2950.{break}
  let a=side(i);let b=side(i+1);
  let wp=ice::half_width(ice::BRIDGE_ROUTE,p.x);let wq=ice::half_width(ice::BRIDGE_ROUTE,q.x);
  let m=at(t,p,if p.x>=2450.{4}else{2});
  // Cross section: sloped shoulders and four wide traffic lanes.
  for k in 0..8{
   let s0=-1.+k as f32*0.25;let s1=s0+0.25;
   let corners=[p+a*wp*s0,p+a*wp*s1,q+b*wq*s1,q+b*wq*s0].map(|v|v+Y*0.035);
   if p.x<2450. {m.quad(corners[0],corners[1],corners[2],corners[3],ROAD|0x55585f);}
   else {
    let n=(corners[1]-corners[0]).cross(corners[2]-corners[0]).normalize_or_zero();
    let n=if n.y<0.{-n}else{n};
    let v=corners.map(|v|snow_vertex(w,v.xz(),v.y,n));
    // consistent top winding
    m.0.extend([v[0],v[1],v[2],v[0],v[2],v[3]]);
   }
  }
  let m=at(t,p,2);
  for s in [-1.,1.]{
   let v=p+a*(wp+0.36)*s;let u=q+b*(wq+0.36)*s;
   let inner=p+a*wp*s;let inner_q=q+b*wq*s;
   m.quad(inner+Y*0.034,inner_q+Y*0.034,u+Y*0.034,v+Y*0.034,CONCRETE);
   m.quad(v,u,u-Y*1.30,v-Y*1.30,CONCRETE);
   m.quad(v-Y*1.30,u-Y*1.30,q-Y*1.30,p-Y*1.30,DARK);
   // Begin gently after the existing taiga forest junction.
   if p.x>1790.{
    m.beam(v+Y*0.42,u+Y*0.42,0.15,0.45,STEEL);
    m.beam(v+Y*0.96,u+Y*0.96,0.11,0.11,DARK);
    if i%2==0{m.obb(v+Y*0.48,a*0.18,Y*1.02,lift(yaw(i),0.)*0.20,DARK);}
    w.barrier(v.xz(),u.xz(),0.16,Material::Rail);
   }
   // Continuous edge markings and dashed lane separators. Snow masks the
   // line in exposed sections naturally via selected tint, not extra skins.
   for(frac,width,dashed)in [(0.92,0.075,false),(0.49,0.07,true)]{
    if dashed&&i%4>=2{continue;}
    let e=frac*s;let col=if p.x>2670.{0xc6cbd0}else{0xf1ead5};
    m.quad(p+a*(wp*e-width)+Y*0.050,q+b*(wq*e-width)+Y*0.050,
     q+b*(wq*e+width)+Y*0.050,p+a*(wp*e+width)+Y*0.050,STRIPE|col);
   }
  }
  for s in [-1.,1.]{
   let e=0.17*s;m.quad(p+a*(e-0.045)+Y*0.051,q+b*(e-0.045)+Y*0.051,
   q+b*(e+0.045)+Y*0.051,p+a*(e+0.045)+Y*0.051,STRIPE|0xe9c77f);
  }
  // Two continuous longitudinal steel box girders support concrete spans.
  for s in [-0.56,0.56]{
   m.beam(p+a*wp*s-Y*1.65,q+b*wq*s-Y*1.65,1.0,1.1,DARK);
  }
  if i%16==0&&p.x>1870.&&p.x<2930.{
   // Twin battered reinforced-concrete piers and full crosshead.
   m.obb(p-Y*2.3,a*(wp*1.65),Y*1.3,lift(yaw(i),0.)*3.4,CONCRETE);
   for s in [-1.,1.]{
    let k=p+a*wp*0.64*s;
    m.pipe(vec3(k.x,-6.,k.z),k-Y*2.4,1.65,1.05,CONCRETE,8);
    m.pipe(vec3(k.x,-1.1,k.z),vec3(k.x,0.6,k.z),1.70,1.64,(92<<24)|0x74838b,8);
   }
  }
  if i%11==0&&p.x>1810.{
   let s=if i/11%2==0{-1.}else{1.};
   let k=p+a*(wp+0.23)*s;let lamp=k+Y*8.4-a*s*1.65;
   let m=at(t,k,1);m.pipe(k,k+Y*8.15,0.11,0.055,DARK,6);
   m.beam(k+Y*8.15,lamp,0.11,0.12,DARK);m.block(lamp,vec3(0.75,0.16,0.32),HEAD|0xe1f4ff);
   w.lamps.push(lamp);
  }
 }
 // Two tower pairs support the sweeping central stretches. Stay cables
 // attach to the outer deck beams: no structures obstruct drive lanes.
 for x in [2130.,2500.] {
  let Some(k)=path.iter().enumerate().min_by(|a,b|(a.1.x-x).abs().total_cmp(&(b.1.x-x).abs())).map(|a|a.0)else{continue};
  let p=path[k];let n=side(k);let width=ice::half_width(ice::BRIDGE_ROUTE,p.x);
  let top=p+Y*54.;
  for s in [-1.,1.]{
   let m=at(t,p,3);
   let foot=p+n*(width+1.6)*s;
   let cap=top+n*(width+0.75)*s;
   m.obb((foot-Y*5.+cap)*0.5,n*2.25,cap-foot+Y*5.,lift(yaw(k),0.)*3.8,CONCRETE);
   m.pipe(foot-Y*(foot.y+6.),foot-Y*1.2,2.5,1.8,CONCRETE,10);
   m.block(cap+Y*0.3,vec3(2.5,0.65,3.3),STEEL);
   for dir in [-1,1] {for j in 1..11{
    let ix=(k as i32+dir*j*4).clamp(0,path.len()as i32-1)as usize;
    let anchor=path[ix]+side(ix)*(ice::half_width(ice::BRIDGE_ROUTE,path[ix].x)+0.30)*s-Y*0.50;
    let high=cap-Y*(j as f32*2.1);
    let m=at(t,(anchor+high)*0.5,2);
    m.pipe(anchor,high,0.070,0.064,STEEL,5);
    m.pipe(anchor,anchor.lerp(high,0.055),0.16,0.095,DARK,6);
   }}
  }
  let m=at(t,p,3);m.beam(top-n*(width+0.75)-Y*5.,top+n*(width+0.75)-Y*5.,1.8,2.2,STEEL);
  m.beam(p-n*(width+1.5)+Y*11.,p+n*(width+1.5)+Y*11.,1.8,1.65,CONCRETE);
 }
}
fn forest(t:&mut Tiles,w:&mut World){
 let mut r=Rng(0x126743);
 // Vary density, altitude and species; reserve real trunk collision only.
 for z in (560..1410).step_by(10){for x in (2990..4000).step_by(10){
  let p=vec2(x as f32+r.range(-4.2,4.2),z as f32+r.range(-4.2,4.2));
  if ice::radius(p)>0.85||ice::lake_radius(p)<1.35||p.distance(ice::PIN)<47.||w.ground(p)<4.{continue;}
  let d=w.road_distance(p);
  if d<11.0||w.nearby(p).iter().any(|o|p.distance(o.center)<o.radius+2.3){continue;}
  let density=0.59+0.27*(p.x*0.022+p.y*0.018).sin()*(p.y*0.015-p.x*0.019).cos();
  if r.next_f()>density {continue;}
  let h=r.range(9.0,19.6);let root=lift(p,w.ground(p)-0.12);
  let rad=r.range(0.14,0.30);let spin=r.range(0.,TAU);let width=r.range(0.18,0.26)*h;
  let m=at(t,root,0);
  m.pipe(root,root+Y*h,rad,0.025,(36<<24)|0x76675d,5);
  // Overlapping radial boughs form a continuous fir silhouette; the
  // snow mask is applied to actual alpha-tested needle/branch silhouettes.
  // Unlike smooth white cones, snow collects in irregular branch-top clumps.
  let spruce=r.next_f()>0.22;let start=if spruce{0.09}else{0.23};
  for j in 0..10{
   let f=j as f32/9.;let y=h*(start+(0.95-start)*f);
   let size=width*(1.-0.90*f)*r.range(0.90,1.12);
   let c=root+Y*y+lift(forward(spin+j as f32*2.39)*size*0.075,0.);
   let col=(106<<24)|tint(0x4a665c,r.range(0.76,1.13));
   flora::spray(m,c,size,h*(0.16-0.085*f),spin+j as f32*1.83,col);
   if j<7{
    let theta=spin+j as f32*2.39;
    let bough=c+lift(forward(theta)*size*0.48,-h*0.027);
    flora::spray(m,bough,size*0.63,h*(0.080-0.030*f),theta+0.7,tint(col,0.92));
   }
  }
  // Extra near-road branch layers are culled as a separate detail tile;
  // do not alter the deterministic placement or collision of any tree.
  if d<30. {
   let mut detail=Rng((p.x.to_bits()^p.y.to_bits()).wrapping_mul(1664525).wrapping_add(1013904223));
   let m=at(t,root,1);
   for j in 0..6{
    let f=j as f32/6.;let y=h*(start+(0.86-start)*f);
    let reach=width*(1.-0.85*f);
    let theta=spin+j as f32*2.399963;
    let dir=lift(forward(theta),0.);
    let a=root+Y*y;let b=a+dir*reach*0.82-Y*h*0.036;
    m.pipe(a,b,(0.085*(1.-f)).max(0.025),0.012,(36<<24)|0x655849,4);
    let pigment=(106<<24)|tint(0x385f4c,detail.range(0.85,1.20));
    flora::spray(m,a.lerp(b,0.65),reach*0.37,h*(0.074-0.037*f),theta+0.36,pigment);
    flora::spray(m,b,reach*0.29,h*(0.054-0.026*f),theta+1.19,pigment);
   }
  }
  w.post(p,rad,Material::Wood);w.winter_tree_count+=1;
 }}
 // Snow-topped boulders and fallen logs near roads: limited to close tiles.
 for _ in 0..1650{
  let p=vec2(r.range(3000.,3960.),r.range(580.,1380.));
  let d=w.road_distance(p);
  if !(11.0..36.).contains(&d)||ice::radius(p)>0.86||ice::lake_radius(p)<1.22||w.ground(p)<4.||p.distance(ice::PIN)<47.{continue;}
  if w.nearby(p).iter().any(|o|p.distance(o.center)<o.radius+1.25){continue;}
  let pos=lift(p,w.ground(p));let size=r.range(0.48,1.30);
  let m=at(t,pos,1);m.oval(pos+Y*size*0.17,vec3(1.1,0.58,0.85)*size,ROCK|0x77848a,5);
  m.oval(pos+Y*size*0.41,vec3(1.03,0.31,0.79)*size,CAP,5);
  if size>0.95{w.post(p,size*0.45,Material::Rock);}
 }
}
fn snow_banks(t:&mut Tiles,w:&World){
 let mut rng=Rng(0x59c27a);
 // Plow-churned clumps on the verge, not balls strewn in the driveline.
 // A limited close-detail mesh follows the fine physical windrow.
 for i in ice::FIRST_ROUTE..w.paths.len(){
  let path=&w.paths[i];
  for (j,p) in path.iter().enumerate().step_by(3){
   if ice::lake_radius(p.xz())<1.26||ice::radius(p.xz())>0.93 {continue;}
   let q=w.nearest(p.xz());if q.route!=i{continue;}
   let f=(path[(j+1).min(path.len()-1)]-path[j.saturating_sub(1)]).xz().normalize_or_zero();
   let side=right(f);let width=ice::half_width(i,p.x);
   for sign in [-1.,1.]{
    for _ in 0..3{
     let pos=p.xz()+side*(width+rng.range(0.10,1.65))*sign+f*rng.range(-3.0,3.0);
     if w.road_distance(pos)<width-0.25||w.road_distance(pos)>width+2.8{continue;}
     let base=lift(pos,w.ground(pos));
     let sx=rng.range(0.12,0.52);let sz=rng.range(0.10,0.40);let sy=rng.range(0.10,0.29);
     let m=at(t,base,1);
     // Irregular flattened snow lobes, buried into the same snow bank.
     let color=tint(CAP,rng.range(0.91,1.07));
     m.oval(base-Y*sy*0.34,vec3(sx,sy,sz),color,6);
    }
   }
  }
 }
}
fn roadside(t:&mut Tiles,w:&mut World){
 // Roadside red snow poles are visible in whiteout; no rails through
 // intersections, so all forest routes and the frozen lake are accessible.
 for index in ice::FIRST_ROUTE..w.paths.len(){
  let path=w.paths[index].clone();
  for i in (0..path.len()-1).step_by(8){
   let p=path[i];if ice::lake_radius(p.xz())<1.15{continue;}
   let dir=(path[i+1]-p).xz().normalize();let side=right(dir);
   for s in [-1.,1.]{
    let pos=p.xz()+side*(ice::half_width(index,p.x)+1.0)*s;
    if w.road_distance(pos)<ice::half_width(index,p.x)-0.3{continue;}
    let root=lift(pos,w.ground(pos));
    let m=at(t,root,1);m.pipe(root,root+Y*1.55,0.043,0.038,0xb34438,5);
    m.pipe(root+Y*1.22,root+Y*1.45,0.051,0.051,0xffe9d1,5);
   }
  }
 }
 // Slalom marker fleet on frozen lake; open and unobstructed drift area.
 for j in 0..16{
  let a=j as f32*TAU/16.;let pos=ice::LAKE+forward(a)*vec2(83.,59.);
  if w.road_distance(pos)<8.{continue;}
  let root=lift(pos,w.ground(pos));
  let m=at(t,root,1);m.pipe(root,root+Y*0.55,0.15,0.045,0xed7e37,7);
  m.pipe(root+Y*0.26,root+Y*0.34,0.09,0.08,0xf7eee4,7);
 }
 // Small wood warming huts at the entrance clearing. Real masonry barriers,
 // pitched snowy roofs, illuminated window frames, and support posts.
 for (p,angle) in [(ice::PIN+vec2(12.,24.),0.22),(ice::PIN+vec2(28.,-31.),-0.20)]{
  if w.road_distance(p)<12.{continue}
  let root=lift(p,w.ground(p));let m=at(t,root,0);
  let f=lift(forward(angle),0.);let r=lift(right(forward(angle)),0.);
  m.obb(root+Y*1.7,r*8.,Y*3.4,f*5.5,(45<<24)|0x876e57);
  let a=root-r*4.45-f*3.10+Y*3.40;let b=root+r*4.45-f*3.10+Y*3.40;
  let c=root-r*4.45+f*3.10+Y*3.40;let d=root+r*4.45+f*3.10+Y*3.40;
  let v=root-r*4.45+Y*5.1;let u=root+r*4.45+Y*5.1;
  m.quad(a,b,u,v,CAP);m.quad(v,u,d,c,CAP);m.tri(a,v,c,(45<<24)|0x785e49);m.tri(b,d,u,(45<<24)|0x785e49);
  for s in [-1.,1.]{
   let frame=root+r*s*2.0-f*2.78+Y*1.85;
   m.obb(frame,r*1.62,Y*1.27,f*0.14,0x5a4f48);
   m.obb(frame-f*0.09,r*1.36,Y*1.00,f*0.06,(30<<24)|0xf7d59c);
   m.obb(frame-f*0.14,r*0.09,Y*1.0,f*0.04,0x6e5240);
  }
  m.obb(root-f*2.81+Y*1.05,r*1.12,Y*2.0,f*0.12,(45<<24)|0x553f35);
  w.walls(p,r.xz()*4.,f.xz()*2.75);
 }
}
pub(super) fn append(map:&mut MapMesh,w:&mut World){
 let mut t=Tiles::new();
 land(map,w);bridge(&mut t,w);forest(&mut t,w);snow_banks(&mut t,w);roadside(&mut t,w);pack(map,t);
}
