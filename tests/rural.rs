use glam::{vec2,Vec2,Vec3};
use veyra::{physics::{Car,Input},road::*,scenery};
#[test]
fn new_rural_architecture_has_distinct_geometry_and_materials(){
    let mut w=World::new();let map=scenery::build(&mut w);
    let mut material=[0usize;64];let mut normal_count=0;
    for v in map.blocks.iter().flat_map(|m|m.0.iter()){
        let p=Vec3::from(v.p);assert!(p.is_finite());
        if p.x<500.{continue;}
        if v.c[3]as usize>=material.len(){continue;}
        material[v.c[3]as usize]+=1;
        if (45..=54).contains(&v.c[3]){normal_count+=usize::from(v.n[..3].iter().any(|x|*x!=0));}
    }
    eprintln!("rural detailed vertices: wood {} planks {} roof {} rust {} brick {} soil {} greenhouse {} glass {} end grain {} clapboard {} / {} normal",material[45],material[46],material[47],material[48],material[49],material[50],material[51],material[52],material[53],material[54],normal_count);
    for m in [45,46,47,48,49,50,51,52,53,54,55]{assert!(material[m]>100,"missing material {m}");}
    assert!(normal_count>80000);
    // Original lots and road topology remain connected.
    assert_eq!(w.paths.len(),10);
    for p in [vec2(592.,149.),vec2(642.,201.),vec2(692.,149.)] {
        assert!(w.nearby(p).iter().any(|o|o.center.distance(p)<0.01&&o.radius>4.8));
    }
}
fn collision(w:&World,start:Vec2,dir:Vec2,point:Vec2) {
    let mut c=Car::on_surface(w,start,heading(dir));let mut impact=0f32;
    for _ in 0..(12*120){
        c.step(w,Input{gas:(0.10+(5.-c.speed())*0.24).clamp(0.,0.55),..Default::default()});
        impact=impact.max(c.impact);
        assert!(c.pos.is_finite()&&c.ride.height.is_finite());
        assert!(c.pos.distance(point)>2.1,"entered building at {:?}",c.pos);
        if impact>0.02{break;}
    }
    eprintln!("building contact {:?}, peak {:.3}",c.pos,impact);
    assert!(impact>0.02);
}
#[test]
fn rural_houses_and_garages_keep_physical_walls(){
    let mut w=World::new();let _=scenery::build(&mut w);
    collision(&w,vec2(642.,183.),Vec2::Y,vec2(642.,201.));
    collision(&w,vec2(622.6,132.),Vec2::Y,vec2(622.6,141.85));
}
