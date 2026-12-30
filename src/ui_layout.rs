//! Shared geometry for cockpit menus. Painting and input use the exact same
//! rectangles, including at narrow tablet and ultrawide phone aspects.
use glam::{vec2,Vec2};
#[derive(Clone,Copy,Debug)]
pub(crate) struct Box2{ pub center:Vec2,pub size:Vec2 }
impl Box2 {
    pub fn at(x:f32,y:f32,w:f32,h:f32)->Self{Self{center:vec2(x+w/2.,y+h/2.),size:vec2(w,h)}}
    pub fn contains(self,p:Vec2)->bool{(p-self.center).abs().cmple(self.size*0.5).all()}
    pub fn left(self)->f32{self.center.x-self.size.x*0.5}
    pub fn right(self)->f32{self.center.x+self.size.x*0.5}
    pub fn top(self)->f32{self.center.y-self.size.y*0.5}
    #[cfg(test)]
    pub fn bottom(self)->f32{self.center.y+self.size.y*0.5}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum PauseAction{Continue,Drift,Map,Weather,Graphics,Sound,Stats,Vibration,Controls,Updates,Camera}
pub(crate) struct PauseLayout{
    pub scale:f32,pub margin:f32,pub left:[Box2;3],pub weather:Box2,pub tiles:[Box2;4],
    pub controls:Box2,pub updates:Box2,pub camera:Box2,
}
impl PauseLayout{
    pub fn new(v:Vec2)->Self{
        let s=(v.x/1440.).clamp(0.70,1.15);
        let m=56.*s;let gap=23.*s;
        let usable=v.x-2.*m-2.*gap;
        let a=usable*0.32;let b=usable*0.34;let c=usable-a-b;
        let x0=m;let x1=x0+a+gap;let x2=x1+b+gap;
        let y=v.y*0.5-115.;
        let left=std::array::from_fn(|i|Box2::at(x0,y+i as f32*101.,a,82.));
        let weather=Box2::at(x1,y,b,82.);
        let tg=16.*s;let tw=(c-tg)/2.;
        let tiles=std::array::from_fn(|i|Box2::at(x2+(i%2) as f32*(tw+tg),y+(i/2) as f32*147.,tw,129.));
        let top=54.;let camera_w=52.*s;let cw=207.*s;let uw=176.*s;let hp=49.;let right=v.x-m;
        let camera=Box2::at(right-camera_w,top,camera_w,hp);
        let controls=Box2::at(camera.left()-13.*s-cw,top,cw,hp);
        let updates=Box2::at(controls.left()-13.*s-uw,top,uw,hp);
        Self{scale:s,margin:m,left,weather,tiles,controls,updates,camera}
    }
    pub fn hit(&self,p:Vec2)->Option<PauseAction>{
        let all=[(self.controls,PauseAction::Controls),(self.updates,PauseAction::Updates),
            (self.camera,PauseAction::Camera),(self.left[0],PauseAction::Continue),
            (self.left[1],PauseAction::Drift),(self.left[2],PauseAction::Map),
            (self.weather,PauseAction::Weather),(self.tiles[0],PauseAction::Graphics),
            (self.tiles[1],PauseAction::Sound),(self.tiles[2],PauseAction::Stats),(self.tiles[3],PauseAction::Vibration)];
        all.into_iter().find_map(|(r,a)|r.contains(p).then_some(a))
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum ControlAction{Select(usize,usize),Reset,Back}
pub(crate) struct SettingsLayout{
    pub scale:f32,pub margin:f32,pub rows:[Box2;3],pub segments:[Box2;3],
    pub info:Box2,pub reset:Box2,pub back:Box2,
}
impl SettingsLayout{
    pub fn new(v:Vec2)->Self{
        let s=(v.x/1440.).clamp(0.70,1.15);let m=56.*s;let gap=45.*s;
        let usable=v.x-2.*m-gap;let left=usable*0.53;let right=usable-left;
        let y=v.y*0.5-154.;
        let rows=std::array::from_fn(|i|Box2::at(m,y+i as f32*116.,left,102.));
        let segments=rows.map(|r|Box2::at(r.left()+14.*s,r.top()+43.,r.size.x-28.*s,43.));
        let info=Box2::at(m+left+gap,y,right,427.);
        let reset=Box2::at(m,v.y-78.,170.*s,52.);
        let back=Box2::at(v.x-m-155.*s,v.y-78.,155.*s,52.);
        Self{scale:s,margin:m,rows,segments,info,reset,back}
    }
    pub fn hit(&self,p:Vec2)->Option<ControlAction>{
        if self.back.contains(p){return Some(ControlAction::Back)}
        if self.reset.contains(p){return Some(ControlAction::Reset)}
        for (i,r) in self.segments.iter().enumerate(){
            if r.contains(p){
                let n=if i==2{3}else{2};
                let index=(((p.x-r.left())/r.size.x*n as f32).floor() as usize).min(n-1);
                return Some(ControlAction::Select(i,index))
            }
        }None
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn panel_hitboxes_share_geometry_and_never_overlap(){
        for v in [vec2(1040.,720.),vec2(1280.,800.),vec2(1440.,720.),vec2(1720.,720.)]{
            let l=PauseLayout::new(v);
            let all=[l.left[0],l.left[1],l.left[2],l.weather,l.tiles[0],l.tiles[1],l.tiles[2],l.tiles[3],l.controls,l.updates,l.camera];
            for (i,r) in all.iter().enumerate(){
                assert!(r.left()>=0.&&r.right()<=v.x&&r.top()>=0.&&r.bottom()<=v.y);
                assert!(l.hit(r.center).is_some());
                for q in &all[i+1..]{assert!(r.right()<=q.left()||q.right()<=r.left()||r.bottom()<=q.top()||q.bottom()<=r.top());}
            }
            let c=SettingsLayout::new(v);
            for (i,r) in c.segments.iter().enumerate(){let n=if i==2{3}else{2};for j in 0..n{
                let p=vec2(r.left()+(j as f32+0.5)*r.size.x/n as f32,r.center.y);
                assert_eq!(c.hit(p),Some(ControlAction::Select(i,j)));
            }}
            assert_eq!(c.hit(c.reset.center),Some(ControlAction::Reset));assert_eq!(c.hit(c.back.center),Some(ControlAction::Back));
            assert!(c.info.right()<=v.x&&c.info.bottom()<c.back.top());
        }
    }
}
