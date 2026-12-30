use glam::{vec2,Vec2};
use veyra::{physics::{Car,Input,DT},road::{World,heading},vehicle::VehicleId};
fn accel(id:VehicleId)->(f32,f32,f32,f32){
    let w=World::flat_test_track(false);
    let mut c=Car::on_surface_vehicle(&w,Vec2::ZERO,0.,id);
    let mut t100=0.;let mut t200=0.;let mut top=0f32;let mut last=0.;
    for i in 0..120*100{
        c.step(&w,Input{gas:1.,..Default::default()});
        assert!(c.vel.is_finite()&&c.rpm.is_finite()&&c.ride.height.is_finite());
        let speed=c.speed()*3.6;
        if t100==0.&&speed>=100.{t100=i as f32*DT;}
        if t200==0.&&speed>=200.{t200=i as f32*DT;}
        top=top.max(speed);
        last=speed;
        if i%1200==0{eprintln!("{id:?} t={:.2} speed={:.2} rpm={:.0} gear={}",i as f32*DT,speed,c.rpm,c.gear+1);}
    }
    (t100,t200,top,last)
}
#[test]
fn factory_profile_longitudinal_performance(){
    for id in VehicleId::ALL{
        let (a,b,top,last)=accel(id);eprintln!("{id:?}: 0-100 {a:.3}, 0-200 {b:.3}, top {top:.2}, final {last:.2}");
        assert!(a>1.&&a<16.&&top>150.);
        if id!=VehicleId::BlackPanther{assert!(top<id.spec().limited_speed*3.6+8.);}
    }
}
#[test]
fn garage_gate_clearance_and_distinct_weight(){
    let mut w=World::new();let _=veyra::scenery::build(&mut w);
    w.garage_open=1.;
    for (i,id) in VehicleId::ALL.into_iter().enumerate(){
        let z=veyra::garage::BAY_Z[i];let mut c=Car::on_surface_vehicle(&w,vec2(553.,z),heading(Vec2::NEG_X),id);
        let mut peak=0f32;
        for _ in 0..120*18{
            let e=2.5-c.speed();
            c.step(&w,Input{gas:(0.11+e*0.17).clamp(0.,0.45),brake:(-e*0.2).clamp(0.,0.5),..Default::default()});
            peak=peak.max(c.impact);
            if c.pos.x<538.9{break;}
        }
        eprintln!("garage {id:?} at {:?}, impact {peak:.4}",c.pos);
        assert!(veyra::garage::inside(c.pos)&&peak<0.025);
    }
}
#[test]
fn menu_selection_changes_active_vehicle_only_if_installed(){
    use veyra::{Game,fleet_assets};
    let mut g=Game::new();
    g.key(12,true);g.touch(91,190.,537.,true);g.touch(91,190.,537.,false);
    assert!(!g.paused);
    if fleet_assets::enabled(){
        for id in VehicleId::ALL{
            if !fleet_assets::available(id){continue;}
            assert!(g.open_fleet());
            let width=((1440.-74.)/4_f32).min(278.);
            let x=720.+(id as u8 as f32-1.5)*(width+10.);
            g.touch(92,x,366.,true);g.touch(92,x,366.,false);
            assert!(!g.paused&&g.active_vehicle()==id);
            if id!=VehicleId::BlackPanther{
                assert_eq!(veyra::garage::bay(g.car.pos),Some(id as usize));
            }
        }
    }else{assert!(!g.open_fleet());}
}
#[test]
fn parked_cars_are_not_ghost_objects(){
    use veyra::fleet_assets;
    let mut w=World::new();let _=veyra::scenery::build(&mut w);
    if !fleet_assets::available(VehicleId::M5Competition){return;}
    w.set_parked_vehicles(VehicleId::BlackPanther);
    w.garage_open=1.;
    let mut c=Car::on_surface_vehicle(&w,vec2(547.,veyra::garage::BAY_Z[1]),heading(Vec2::NEG_X),VehicleId::BlackPanther);
    let mut max=0f32;
    for _ in 0..120*5{c.step(&w,Input{gas:0.35,..Default::default()});max=max.max(c.impact);if max>0.02{break;}}
    assert!(max>0.02&&c.pos.x>540.4,"contact {max} at {:?}",c.pos);
    w.set_parked_vehicles(VehicleId::M5Competition);
    let mut c=Car::on_surface_vehicle(&w,vec2(546.,veyra::garage::BAY_Z[1]),heading(Vec2::NEG_X),VehicleId::M5Competition);
    let mut max=0f32;
    for _ in 0..120*12{let e=2.2-c.speed();c.step(&w,Input{gas:(0.1+e*0.18).clamp(0.,0.4),..Default::default()});max=max.max(c.impact);if c.pos.x<539.2{break;}}
    assert!(max<0.02&&c.pos.x<539.2);
}
