use glam::{vec2,Vec2,Vec3};
use veyra::{garage as g,road::World,scenery,mesh::Vertex};
fn intersect(pr:Vec2,tri:&[Vertex],z:f32)->bool{
    let p=tri.iter().map(|v|Vec3::from(v.p)).collect::<Vec<_>>();
    if p.iter().all(|v|v.z<z-0.19)||p.iter().all(|v|v.z>z+0.19){return false}
    let a=p[0].truncate();let b=p[1].truncate();let c=p[2].truncate();
    let d=(b-a).perp_dot(c-a);
    if d.abs()<1e-7{return false}
    let u=(pr-a).perp_dot(c-a)/d;let v=(b-a).perp_dot(pr-a)/d;
    if u>=-0.0001&&v>=-0.0001&&u+v<=1.0001{
        let depth=p[0].z+u*(p[1].z-p[0].z)+v*(p[2].z-p[0].z);
        return (depth-z).abs()<0.19
    }
    false
}
#[test]
fn every_window_is_a_real_opening_and_masonry_stays_solid(){
    let mut w=World::new();let map=scenery::build(&mut w);
    let mut total=0;
    for z in g::WINDOW_PLANE{
        let opaque=map.blocks.iter().flat_map(|m|m.0.chunks_exact(3))
            .filter(|t|t.iter().any(|v|(v.p[2]-z).abs()<0.23&&v.p[0]>g::BACK-0.4&&v.p[0]<g::FRONT+0.4&&v.p[1]>g::floor()+1.85&&v.p[1]<g::floor()+3.75))
            .collect::<Vec<_>>();
        assert!(!opaque.is_empty());
        for x in g::WINDOW_X {
            for (px,y) in [(x-0.50,g::floor()+2.52),(x+0.50,g::floor()+2.52),(x,g::floor()+3.21)] {
                assert!(!opaque.iter().any(|t|intersect(vec2(px,y),t,z)),"opaque blockage in pane x={px} y={y} z={z}");
                total+=1;
            }
            assert!(opaque.iter().any(|t|intersect(vec2(x,g::floor()+3.63),t,z)),"missing lintel");
        }
        for x in [531.5,536.2,540.2,543.9]{
            assert!(opaque.iter().any(|t|intersect(vec2(x,g::floor()+2.68),t,z)),"no masonry between openings x={x}");
        }
    }
    assert_eq!(total,18);
    assert!(!map.blocks.iter().flat_map(|m|m.0.iter()).any(|v|v.c[3]==59),"glass must be transparent-pass only");
}
