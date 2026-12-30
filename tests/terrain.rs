use glam::{vec2,Vec2,Vec3,Vec3Swizzles};
use veyra::{physics::{Car,Input,DT,wheel_radius},road::*,scenery,terrain::{Surface,Relief}};
#[test]
fn measured_geometry_matches_contact_and_is_bounded(){
    let mut w=World::new();let map=scenery::build(&mut w);
    let mut total=0;let(mut min,mut max)=(0f32,0f32);
    for v in map.blocks.iter().flat_map(|m|m.0.iter()).filter(|v|v.c[3]==40){
        let p=Vec3::from(v.p);let pos=p.xz();let h=w.terrain(pos);
        assert!((p.y-h-0.018).abs()<0.0015,"terrain mismatch {pos} mesh {} physics {}",p.y,h);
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
    for path in &w.paths[6..] {for p in path.iter().step_by(2){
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
