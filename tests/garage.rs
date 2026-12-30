use glam::{vec2,Vec2};
use veyra::{garage as g,physics::{Car,Input,DT},road::{World,heading},scenery,Game};
fn tick(w:&mut World,c:&mut Car,cmd:Input){
    w.garage_open=g::step_gate(w.garage_open,c.pos,DT);
    c.step(w,cmd);
    assert!(c.pos.is_finite()&&c.ride.height.is_finite());
}
#[test]
fn four_real_drive_through_bays_dry_and_wet(){
    let mut w=World::new();let _=scenery::build(&mut w);
    for wet in [false,true]{
        w.wet=wet;
        for (i,z) in g::BAY_Z.into_iter().enumerate(){
            w.garage_open=0.;
            let mut c=Car::on_surface(&w,vec2(555.1,z),heading(Vec2::NEG_X));
            let mut peak=0f32;
            for _ in 0..120*16{
                let error=2.7-c.speed(); let gas=(0.12+error*0.16).clamp(0.,0.5);
                tick(&mut w,&mut c,Input{gas,brake:(-error*0.22).clamp(0.,0.65),..Default::default()});
                peak=peak.max(c.impact);
                if c.pos.x<538.6{break;}
            }
            // Real braking down to rest, not teleport or clamp.
            for _ in 0..90{
                if c.speed()<0.32{break;}
                tick(&mut w,&mut c,Input{brake:0.32,..Default::default()});
                peak=peak.max(c.impact);
            }
            assert_eq!(g::bay(c.pos),Some(i),"bay {i} wet {wet} car {:?} impact {peak}",c.pos);
            assert!(c.speed()<0.35&&peak<0.02);
            assert!(w.garage_open>0.99);
            assert!(c.wheels.iter().all(|w|w.surface.roughness<0.01&&w.surface.water==0.));
            for _ in 0..120*18{
                let error=2.4-c.speed();
                let brake=if c.reverse{(0.12+error*0.16).clamp(0.,0.48)}else{0.35};
                let gas=if c.reverse{(-error*0.24).clamp(0.,0.55)}else{0.};
                tick(&mut w,&mut c,Input{brake,gas,..Default::default()});
                peak=peak.max(c.impact);
                if c.pos.x>550.8{break;}
            }
            eprintln!("bay {} wet {} exit {:?}, peak impact {:.5}",i+1,wet,c.pos,peak);
            assert!(c.pos.x>550.8&&peak<0.02&&c.reverse);
        }
    }
}
#[test]
fn closed_shutters_and_columns_stop_chassis(){
    let mut w=World::new();let _=scenery::build(&mut w);
    for (open,z) in [(0.,g::BAY_Z[0]),(0.35,g::BAY_Z[3]),(1.,205.)] {
        w.garage_open=open;
        let mut car=Car::on_surface(&w,vec2(552.,z),heading(Vec2::NEG_X));
        let mut peak=0f32;
        for _ in 0..120*7{
            car.step(&w,Input{gas:0.22,..Default::default()});peak=peak.max(car.impact);
            if peak>0.02{break;}
        }
        eprintln!("barrier open {open} z {z} pos {:?} peak {peak}",car.pos);
        assert!(peak>0.02&&car.pos.x>545.2);
    }
}
#[test]
fn floor_and_entry_share_physical_grade(){
    let w=World::new();
    for z in [195.7,198.4,202.8,207.2,211.6,214.3]{eprintln!("approach z {z}: {:?}", (551..=563).map(|x|(x,w.road_distance(vec2(x as f32,z)))).collect::<Vec<_>>());}
    for z in g::BAY_Z{
        for k in 0..141{
            let p=vec2(g::BACK+0.25+k as f32*0.165,z);
            let h=w.terrain(p);
            let s=w.surface_at(p,w.road_distance(p));
            assert!(h.is_finite()&&s.roughness<0.01);
            assert!((h-g::apron_height(p)).abs()<0.0001);
            assert!(w.ground(p)<h+0.035,"terrain intersects slab at {p:?}: {} vs {h}",w.ground(p));
        }
    }
    let mut f=0.;
    for _ in 0..240 {f=g::step_gate(f,g::SPAWN,DT);}
    assert_eq!(f,1.);
    for _ in 0..400 {f=g::step_gate(f,g::CENTER,DT);}
    assert_eq!(f,1.);
    for _ in 0..400 {f=g::step_gate(f,vec2(580.,175.),DT);}
    assert_eq!(f,0.);
}
#[test]
fn garage_pin_spawns_outside_open_on_real_map(){
    let mut game=Game::new();
    game.key(12,true);
    game.touch(1,190.,537.,true);game.touch(1,190.,537.,false);
    assert!(!game.paused&&game.car.pos.distance(g::SPAWN)<0.02);
    assert!(game.world.garage_open>0.99&&!g::inside(game.car.pos));
    assert_eq!(game.world.paths.len(),10);
}
