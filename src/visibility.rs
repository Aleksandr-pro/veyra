//! Conservative CPU visibility for the native world renderer. Frusta come
//! from the exact matrix uploaded to GLES, including mirrored/rolled cameras.
//! Never use the player's camera to reject light-space shadow casters.
use glam::{Mat4, Vec3, Vec4};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Bounds {
    pub(crate) lo: Vec3,
    pub(crate) hi: Vec3,
}
impl Bounds {
    pub(crate) fn empty() -> Self { Self { lo: Vec3::splat(f32::INFINITY), hi: Vec3::splat(f32::NEG_INFINITY) } }
    pub(crate) fn add(&mut self, p:Vec3) {self.lo=self.lo.min(p);self.hi=self.hi.max(p);}
    pub(crate) fn union(&mut self, other: Self) {self.add(other.lo);self.add(other.hi);}
    pub(crate) fn padded(self, distance:f32)->Self {let d=Vec3::splat(distance);Self{lo:self.lo-d,hi:self.hi+d}}
    pub(crate) fn center(self)->Vec3 {(self.lo+self.hi)*0.5}
    pub(crate) fn extent(self)->Vec3 {(self.hi-self.lo)*0.5}
    pub(crate) fn distance_squared(self,p:Vec3)->f32{let clamped=p.clamp(self.lo,self.hi);p.distance_squared(clamped)}
    pub(crate) fn transformed(self,m:Mat4)->Self{
        // Affine box transform: use absolute basis vectors to include mirrored
        // wheels, suspension lean, steering and camera-relative rotation.
        let center=m.transform_point3(self.center());let e=self.extent();
        let extent=m.x_axis.truncate().abs()*e.x+m.y_axis.truncate().abs()*e.y+m.z_axis.truncate().abs()*e.z;
        Self{lo:center-extent,hi:center+extent}
    }
    // Maximum/minimum signed distance of the box against a homogeneous plane.
    pub(crate) fn projection(self,p:Vec4)->(f32,f32){
        let n=p.truncate();let d=n.dot(self.center())+p.w;
        let r=n.abs().dot(self.extent());(d-r,d+r)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Visibility {Outside,Intersect,Inside}
#[derive(Clone, Copy)]
pub(crate) struct Frustum {planes:[Vec4;6]}
impl Frustum {
    pub(crate) fn from_matrix(vp:Mat4)->Self{
        // OpenGL clip space: -w <= x,y,z <= w. Using rows, not columns.
        let r=vp.transpose();let w=r.w_axis;
        let mut planes=[w+r.x_axis,w-r.x_axis,w+r.y_axis,w-r.y_axis,w+r.z_axis,w-r.z_axis];
        for p in &mut planes {let len=p.truncate().length();if len.is_finite()&&len>1e-8{*p/=len;}}
        Self{planes}
    }
    pub(crate) fn classify(self,b:Bounds)->Visibility{
        // Fail open for malformed input; a rounding error may never hide a pixel.
        if !b.lo.is_finite()||!b.hi.is_finite()||b.lo.cmpgt(b.hi).any(){return Visibility::Intersect;}
        let mut partial=false;
        for p in self.planes {
            let (min,max)=b.projection(p);
            if max.is_finite()&&max< -0.002{return Visibility::Outside;}
            if !min.is_finite()||min<0.002{partial=true;}
        }
        if partial{Visibility::Intersect}else{Visibility::Inside}
    }
    pub(crate) fn sphere(self,center:Vec3,radius:f32)->bool{
        self.planes.iter().all(|p| {
            let v=p.truncate().dot(center)+p.w;
            !v.is_finite()||v>= -radius-0.002
        })
    }
}

#[cfg(test)]
mod tests {
 use super::*;
 use glam::vec3;
 fn bb(center:Vec3,r:f32)->Bounds{Bounds{lo:center-r,hi:center+r}}
 #[test]
 fn six_plane_cull_and_camera_roll(){
  let vp=Mat4::perspective_rh_gl(60f32.to_radians(),2.,0.1,100.)*Mat4::look_at_rh(Vec3::ZERO,Vec3::NEG_Z,vec3(0.10,1.,0.));
  let f=Frustum::from_matrix(vp);
  assert_eq!(f.classify(bb(vec3(0.,0.,-10.),0.2)),Visibility::Inside);
  for p in [vec3(0.,0.,10.),vec3(0.,9.,-10.),vec3(0.,-9.,-10.),vec3(18.,0.,-10.),vec3(-18.,0.,-10.),vec3(0.,0.,-110.)]{
   assert_eq!(f.classify(bb(p,0.2)),Visibility::Outside,"{p}");
  }
  assert_ne!(f.classify(bb(vec3(0.,0.,-0.12),0.09)),Visibility::Outside);
 }
 #[test]
 fn mirrored_and_orthographic_frusta_do_not_reject_visible_points(){
  let camera=Mat4::perspective_rh_gl(70f32.to_radians(),1.4,0.1,2400.)*Mat4::look_at_rh(vec3(1450.,14.,230.),vec3(1483.,11.,205.),Vec3::Y);
  let reflected=camera*Mat4::from_scale(vec3(1.,-1.,1.));
  let light=Mat4::orthographic_rh_gl(-63.,63.,-63.,63.,0.5,282.)*Mat4::look_at_rh(vec3(1490.,120.,150.),vec3(1450.,12.,210.),Vec3::Y);
  let mut visible=0;
  for mat in [camera,reflected,light]{
   let f=Frustum::from_matrix(mat);
   for z in (100..340).step_by(3){for x in (1340..1560).step_by(3){for y in [-5.,0.,12.,25.,40.]{
    let p=vec3(x as f32,y,z as f32);let clip=mat*p.extend(1.);
    if clip.w>0.&&clip.truncate().abs().cmple(Vec3::splat(clip.w)).all(){
      visible+=1;assert_ne!(f.classify(bb(p,0.01)),Visibility::Outside);assert!(f.sphere(p,0.01));
    }
   }}}
  }
  assert!(visible>1000);
 }
}

// Balanced CPU bounding-volume hierarchy over parent tiles. A larger map
// increases only the number of branches intersecting the view, instead of
// making every render pass linearly scan the full world. Leaves preserve IDs;
// the renderer sorts visible IDs back into the original raster order.
#[derive(Clone,Copy)]
struct Node {bounds:Bounds,start:usize,end:usize,children:Option<(usize,usize)>}
#[derive(Default)]
pub(crate) struct Bvh {nodes:Vec<Node>,ids:Vec<usize>}
impl Bvh {
    pub(crate) fn new(bounds:&[Bounds])->Self{
        let mut tree=Self{nodes:vec![],ids:(0..bounds.len()).collect()};
        if !bounds.is_empty(){tree.build(bounds,0,bounds.len());}
        tree
    }
    fn build(&mut self,bounds:&[Bounds],start:usize,end:usize)->usize{
        let mut b=Bounds::empty();let mut centers=Bounds::empty();
        for &id in &self.ids[start..end]{b.union(bounds[id]);centers.add(bounds[id].center());}
        let node=self.nodes.len();self.nodes.push(Node{bounds:b,start,end,children:None});
        if end-start>8{
            let d=centers.hi-centers.lo;let axis=if d.x>=d.y&&d.x>=d.z{0}else if d.y>=d.z{1}else{2};
            self.ids[start..end].sort_unstable_by(|&a,&b|bounds[a].center()[axis].total_cmp(&bounds[b].center()[axis]).then(a.cmp(&b)));
            let mid=(start+end)/2;let left=self.build(bounds,start,mid);let right=self.build(bounds,mid,end);
            self.nodes[node].children=Some((left,right));
        }
        node
    }
    pub(crate) fn query(&self,frustum:Frustum,out:&mut Vec<usize>)->(usize,usize){
        out.clear();let mut visited=0;let mut rejected=0;
        if !self.nodes.is_empty(){self.search(0,frustum,out,&mut visited,&mut rejected);}
        out.sort_unstable();(visited,rejected)
    }
    fn search(&self,i:usize,f:Frustum,out:&mut Vec<usize>,visited:&mut usize,rejected:&mut usize){
        *visited+=1;let n=self.nodes[i];
        match f.classify(n.bounds){
            Visibility::Outside=>*rejected+=n.end-n.start,
            Visibility::Inside=>out.extend_from_slice(&self.ids[n.start..n.end]),
            Visibility::Intersect=>if let Some((l,r))=n.children{
                self.search(l,f,out,visited,rejected);self.search(r,f,out,visited,rejected);
            }else{out.extend_from_slice(&self.ids[n.start..n.end]);}
        }
    }
}
#[cfg(test)]
#[test]
fn spatial_tree_never_drops_a_visible_tile(){
    let mut a=vec![];
    for z in -40..40{for x in -45..45{let p=Vec3::new(x as f32*16.,4.,z as f32*16.);a.push(Bounds{lo:p-6.,hi:p+6.});}}
    let tree=Bvh::new(&a);let mut hits=vec![];
    for yaw in [0f32,0.73,1.54,3.19,5.9]{
        let m=Mat4::perspective_rh_gl(62f32.to_radians(),2.,0.1,220.)*Mat4::look_at_rh(Vec3::new(0.,7.,0.),Vec3::new(yaw.cos(),6.9,yaw.sin()),Vec3::Y);
        let f=Frustum::from_matrix(m);let (visited,rejected)=tree.query(f,&mut hits);
        assert!(visited<a.len()/3&&rejected>a.len()/2);
        for (i,b) in a.iter().enumerate(){if f.classify(*b)!=Visibility::Outside{assert!(hits.binary_search(&i).is_ok());}}
    }
}
#[cfg(test)]
#[test]
fn affine_bounds_contain_all_mirrored_vehicle_vertices(){
    let b=Bounds{lo:Vec3::new(-0.25,-0.47,-0.34),hi:Vec3::new(0.42,0.49,0.29)};
    let m=Mat4::from_translation(Vec3::new(1526.,15.,243.))*Mat4::from_rotation_y(1.37)*Mat4::from_rotation_x(0.83)*Mat4::from_scale(Vec3::new(-1.,1.,1.));
    let transformed=b.transformed(m);
    for x in [b.lo.x,b.hi.x]{for y in [b.lo.y,b.hi.y]{for z in [b.lo.z,b.hi.z]{
      let p=m.transform_point3(Vec3::new(x,y,z));assert!(p.cmpge(transformed.lo-Vec3::splat(0.001)).all()&&p.cmple(transformed.hi+Vec3::splat(0.001)).all());
    }}}
}
