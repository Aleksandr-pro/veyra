use glam::{vec2,Vec2,Vec3,Vec3Swizzles};
use veyra::{physics::{Car,Input,DT,wheel_radius},road::*,scenery,terrain::{Surface,Relief}};
#[test]
fn measured_geometry_matches_contact_and_is_bounded(){
    let mut w=World::new();let map=scenery::build(&mut w);
    let mut total=0;let(mut min,mut max)=(0f32,0f32);
    for v in map.blocks.iter().flat_map(|m|m.0.iter()).filter(|v|v.c[3]==40){
        let p=Vec3::from(v.p);let pos=p.xz();let h=w.dirt_mesh_height(pos);
        assert!((p.y-h).abs()<0.0015,"terrain mismatch {pos} mesh {} physics {}",p.y,h);
        assert!(v.n[1]>0,"ground normal {:?}",v.n);
        let delta=w.road_relief(pos).height;
        min=min.min(delta);max=max.max(delta);
        total+=1;
    }
    eprintln!("dirt vertices {total}, macro [{min:.3},{max:.3}]m, total mesh verts {}",map.count);
    assert!(min< -0.060&&min>=-0.120&&max>0.021&&max<=0.061&&total>100000);
}
#[test]
fn soils_are_distinct_and_water_is_spatial(){
    let packed=Surface::soil(1.,0.,Relief{loose:0.08,moisture:0.25,..Default::default()},false);
    let gravel=Surface::soil(1.,0.,Relief{loose:0.86,moisture:0.25,..Default::default()},false);
    let muddy=Surface::soil(1.,0.,Relief{loose:0.18,moisture:0.95,pool:0.94,..Default::default()},true);
    let grass=Surface::soil(0.,1.,Relief::default(),false);
    let road=Surface::default();
    assert_eq!(road.rolling,0.013);assert_eq!(road.tcs,0.105);assert_eq!(road.abs,0.11);
    assert!(road.mu_loss<packed.mu_loss&&packed.mu_loss<gravel.mu_loss&&gravel.rolling>packed.rolling);
    assert!(road.longitudinal>packed.longitudinal&&packed.longitudinal>gravel.longitudinal);
    assert!(muddy.water>0.02&&muddy.rain>0.08&&muddy.rolling>gravel.rolling&&muddy.sinkage(4100.)>0.015&&muddy.dust==0.);
    assert!(grass.grass==1.&&grass.mu_loss>packed.mu_loss&&grass.rolling>packed.rolling);
    let mut w=World::new();let mut shallow=(Vec2::ZERO,0.);
    for path in &w.paths[6..19] {for p in path.iter().step_by(2){
        let pos=p.xz();let q=w.nearest(pos);
        for offset in [-1.7,-0.92,0.,0.92,1.7] {
            let p=pos+right(q.dir)*offset;
            let pool=w.road_relief(p).pool;
            if pool>shallow.1 {shallow=(p,pool);}
        }
    }}
    let dry=w.surface_at(shallow.0,w.road_distance(shallow.0));
    w.wet=true;let wet=w.surface_at(shallow.0,w.road_distance(shallow.0));
    eprintln!("puddle {:?}: {:.3}m rain loss {:.3}, softness {:.3}",shallow.0,wet.water,wet.rain,wet.softness);
    assert!(shallow.1>0.8&&wet.water>0.02&&dry.water==0.&&wet.dust==0.&&dry.dust>0.);
}
#[test]
fn wet_gravel_braking_and_per_wheel_grime(){
    let mut w=World::new();let q=w.nearest(vec2(665.,337.));let p=q.pos;
    let stop=|w:&World,p:Vec2,f:Vec2| {
        let mut c=Car::on_surface(w,p,heading(f));c.vel=f*14.;
        for(i,a)in c.wheels.iter_mut().enumerate(){a.omega=14./wheel_radius(i);}
        let(mut distance,mut slip)=(0f32,0f32);
        for _ in 0..600 {
            c.step(w,Input{brake:1.,..Default::default()});distance+=c.speed()*DT;
            if c.speed()>5. {slip=slip.max(c.wheels.iter().filter(|t|t.load>1000.).map(|t|t.slip.abs()).fold(0.,f32::max));}
            assert!(c.pos.is_finite()&&c.ride.height.is_finite());
            if c.speed()<0.5{break;}
        }
        (distance,slip)
    };
    let asph=w.nearest(VILLAGE_PIN);
    let dry_tarmac=stop(&w,asph.pos,asph.dir);
    let dry=stop(&w,p,q.dir);w.wet=true;let wet=stop(&w,p,q.dir);
    eprintln!("14 m/s braking: tarmac {:?}, dry dirt {:?}, wet dirt {:?}",dry_tarmac,dry,wet);
    assert!(dry.0>dry_tarmac.0*1.10&&wet.0>dry.0*1.12&&wet.0<dry.0*2.1);
    assert!(dry.1<0.26&&wet.1<0.30,"loaded/at-speed ABS lock: {:?} {:?}",dry,wet);
    // All four wheels are sampled individually near a material edge.
    let mut c=Car::on_surface(&w,p+right(q.dir)*3.1,heading(q.dir));
    for _ in 0..240 {c.step(&w,Input{gas:0.29,..Default::default()});}
    assert!(c.grime.iter().all(|a|a.is_finite()&&*a>=0.&&*a<=1.));
    assert!(c.grime.iter().any(|a|*a>0.002));
    let (lo,hi)=c.wheels.iter().fold((1f32,0f32),|(lo,hi),t|(lo.min(t.surface.roughness),hi.max(t.surface.roughness)));
    eprintln!("four wheel split rough {:.3}..{:.3}, dirt {:?}",lo,hi,c.grime);
    assert!(hi-lo>0.015||c.grime.iter().copied().fold(0.,f32::max)>0.007);
}
#[test]
fn earth_lod_pairs_cover_same_tiles_with_fewer_vertices(){
    let mut w=World::new();let map=scenery::build(&mut w);
    let mut high=0;let mut low=0;
    for tile in &map.tiles {
        if tile.lod==1 {
            high+=tile.count;
            assert!(map.tiles.iter().any(|other|other.lod==2&&other.lod_center==tile.lod_center));
        }else if tile.lod==2{
            low+=tile.count;
            assert!(map.tiles.iter().any(|other|other.lod==1&&other.lod_center==tile.lod_center));
        }
    }
    eprintln!("earthen LOD triangles high {} low {}",high/3,low/3);
    assert!(high>100000&&low>0&&low<high/4);
}
#[test]
fn canonical_road_skin_does_not_duplicate_or_mix_materials(){
    use std::collections::HashSet;
    let mut w=World::new();let map=scenery::build(&mut w);
    let mut all=[HashSet::new(),HashSet::new()];
    let mut num=[0usize;2];
    for (tile,block) in map.tiles.iter().zip(&map.blocks){
        if ![1,2].contains(&tile.lod) {continue;}
        let index=(tile.lod-1)as usize;
        for tri in block.0.chunks_exact(3){
            assert!(tri.iter().all(|v|v.c[3]==40&&v.n[3]>=0),"road material IDs or unsigned distance vary incorrectly in a triangle");
            let mut key=tri.iter().map(|v|((v.p[0]*4.).round()as i32,(v.p[2]*4.).round()as i32)).collect::<Vec<_>>();
            key.sort_unstable();
            assert_ne!(key[0],key[1]);assert_ne!(key[1],key[2]);
            assert!(all[index].insert([key[0],key[1],key[2]]),"duplicate road triangle {key:?}");
            num[index]+=1;
        }
    }
    eprintln!("canonical road triangles high/low {num:?}");
    assert!(num[0]>100000&&num[1]>0);
}
#[test]
fn quarry_fine_ground_and_material_selector_agree(){
    use std::collections::HashSet;
    let mut w=World::new();let map=scenery::build(&mut w);
    let mut high=HashSet::new();
    for (tile,block) in map.tiles.iter().zip(&map.blocks){
        if ![0,3].contains(&tile.lod){continue;}
        for tri in block.0.chunks_exact(3){
            if ![90,91,2].contains(&tri[0].c[3]){continue}
            assert!(tri.iter().all(|v|v.c[3]==tri[0].c[3]),"mixed material ID on terrain at {:?}",tri[0].p);
            let pos=(Vec3::from(tri[0].p)+Vec3::from(tri[1].p)+Vec3::from(tri[2].p))/3.;
            assert!((w.ground(pos.xz())-pos.y).abs()<0.003,"ground geometry mismatch {pos}");
            if pos.x>1254.&&pos.x<1644.&&pos.z>36.&&pos.z<384.{
                high.insert(((pos.x*2.).round()as i32,(pos.z*2.).round()as i32));
            }
        }
    }
    assert!(high.len()>50000,"fine quarry cells {}",high.len());
}
#[test]
fn actual_gravel_stones_are_bounded_and_on_soil(){
    let mut w=World::new();let map=scenery::build(&mut w);
    let mut n=0;let mut top=0f32;
    for v in map.blocks.iter().flat_map(|m|m.0.iter()).filter(|v|v.c[3]==94){
        let p=Vec3::from(v.p);let base=w.dirt_mesh_height(p.xz());
        assert!(w.gravel_at(p.xz())>0.80 && (p.y-base).abs()<0.21,"loose stone outside gravel bed at {p}");
        top=top.max(p.y-base);n+=1;
    }
    eprintln!("geometry: {} bounded stone triangles, max offset {:.3}m",n/3,top);
    assert!(n>900&&n<450000&&top<0.21);
}
#[test]
fn quarry_lod_pairs_preserve_high_resolution_and_coarse_efficiency(){
    let mut w=World::new();let map=scenery::build(&mut w);
    let(mut hi,mut lo)=(0,0);
    for t in &map.tiles {
        if t.lod==3 {hi+=t.count;assert!(map.tiles.iter().any(|b|b.lod==4&&b.lod_center==t.lod_center));}
        else if t.lod==4 {lo+=t.count;assert!(map.tiles.iter().any(|b|b.lod==3&&b.lod_center==t.lod_center));}
    }
    eprintln!("quarry terrain: high {} triangles, distant {} triangles",hi/3,lo/3);
    assert!(hi>200000&&lo>0&&lo<hi/2);
}

#[test]
fn loose_limestone_real_geometry_is_bounded_visual_detail(){
    let mut w=World::new();
    let map=scenery::build(&mut w);
    let(mut vertices,mut tiles,mut raised,mut max_h)=(0usize,0usize,0usize,0f32);
    for (tile,block) in map.tiles.iter().zip(&map.blocks){
        if (tile.range-22.).abs()>0.001{continue;}
        tiles+=1;
        assert_eq!(tile.lod,0);
        assert!(tile.radius<6.5,"micro detail escaped 8 m tile: {}",tile.radius);
        for v in &block.0{
            assert_eq!(v.c[3],96);
            let p=Vec3::from(v.p);
            let h=p.y-w.dirt_mesh_height(p.xz());
            assert!(w.gravel_at(p.xz())>0.74 && h.abs()<0.17,"fragment outside gravel surface {p}");
            if v.n[3]>0{raised+=1;}
            max_h=max_h.max(h);
            vertices+=1;
        }
    }
    assert!(tiles>20&&tiles<400);
    assert!(vertices>30_000&&vertices<=9_000*30*3);
    assert!(raised>vertices/3&&max_h>0.025&&max_h<0.17);
}
