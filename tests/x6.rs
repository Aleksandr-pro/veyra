use glam::vec2;
use veyra::{Game,garage,physics::{Car,Vehicle,Input,DT},road::World};
fn speed(c:&Car)->f32{c.speed()*3.6}
#[test]
fn competition_reference_acceleration_braking_and_gearbox(){
    let w=World::flat_test_track(false);
    let mut c=Car::on_surface_model(&w,vec2(0.,0.),0.,Vehicle::X6);
    let mut t100=0.;let mut t200=0.;let mut vmax=0f32;
    for i in 0..(85.*120.)as usize{
        c.step(&w,Input{gas:1.,..Default::default()});let k=speed(&c);
        if t100==0.&&k>=100.{t100=(i+1)as f32*DT}
        if t200==0.&&k>=200.{t200=(i+1)as f32*DT}
        vmax=vmax.max(k);
        assert!(c.pos.is_finite()&&c.vel.is_finite()&&c.rpm<=7200.1&&c.gear<=7);
    }
    println!("X6 M simulation 0-100 {t100:.3}s 0-200 {t200:.3}s peak {vmax:.2} km/h, gear {}",c.gear+1);
    assert!((3.45..4.2).contains(&t100)&&(12.4..14.2).contains(&t200));
    assert!((275.0..291.0).contains(&vmax));
    let mut c=Car::on_surface_model(&w,vec2(0.,0.),0.,Vehicle::X6);
    c.vel=vec2(0.,-100./3.6);for i in 0..4{c.wheels[i].omega=c.speed()/c.model.rolling_radius(i);}
    for _ in 0..2000{c.step(&w,Input{brake:1.,..Default::default()});if c.speed()<0.2{break;}}
    println!("X6 dry 100–0 {:.2} m",c.pos.length());assert!((31.0..42.0).contains(&c.pos.length()));
}
#[test]
fn suv_has_independent_dimensions_and_normal_sport_grip(){
    let w=World::flat_test_track(false);
    let mut x=Car::on_surface_model(&w,vec2(0.,0.),0.,Vehicle::X6);
    x.vel=vec2(0.,-60./3.6);for i in 0..4{x.wheels[i].omega=x.speed()/x.model.rolling_radius(i);}
    for _ in 0..160{x.step(&w,Input{steer:0.72,gas:0.15,..Default::default()});}
    println!("X6 corner slip {:.2}°, roll {:.2}°, speed {:.1}",x.rear_slip_angle().to_degrees(),x.ride.roll.atan().to_degrees(),speed(&x));
    assert!(x.rear_slip_angle().abs()<0.19&&x.ride.roll.abs()<0.20&&x.ride.loads.iter().all(|n|*n>=0.&&n.is_finite()));
    assert_eq!(x.model.axles()[0].0,-0.8495);assert!((x.model.wheelbase()-2.972).abs()<0.0001);
    let panther=Car::new(vec2(0.,0.),0.);assert_eq!(panther.model,Vehicle::Panther);assert_eq!(panther.model.redline(),8500.);
}
fn tap(g:&mut Game,id:i32,x:f32,y:f32){g.touch(id,x,y,true);g.touch(id,x,y,false);}
#[test]
fn garage_picker_switches_owned_vehicle_and_drives_out_through_gate(){
    let mut g=Game::new();
    // Cannot teleport a car into the garage from elsewhere.
    assert!(!g.select_garage_vehicle(Vehicle::X6));
    // Map -> My Garage (the real shipped map selection).
    g.key(12,true);g.key(12,false);tap(&mut g,93,165.,360.+63.);
    // Exact parking approach; use car placement only in test to position
    // at the entry, then exercise the same touch controls as Android.
    assert!(g.car.pos.distance(garage::SPAWN)<0.1&&!g.paused);
    assert!(g.car.speed()<0.1);
    tap(&mut g,91,720.,45.);tap(&mut g,92,938.,360.);
    assert_eq!(g.car.model,Vehicle::X6);
    assert!(g.car.pos.distance(garage::vehicle_slot(Vehicle::X6))<0.01);
    assert!(!g.paused);
    // Leave bay 03 by the actual gate. Another owned vehicle remains in bay 02.
    g.touch(1,1350.,570.,true);
    let mut impact=0f32;
    for _ in 0..240{g.advance(DT);impact=impact.max(g.car.impact);}
    g.touch(1,1350.,570.,false);
    println!("garage departure {:?}, impact {impact}",g.car.pos);
    assert!(g.car.pos.x>garage::FRONT+1.&&impact<0.15);
    // Map/reset retains the selected car and its physical parameters.
    g.key(7,true);g.key(7,false);assert_eq!(g.car.model,Vehicle::X6);
    g.car=Car::on_surface_model(&g.world,garage::SPAWN,0.,Vehicle::X6);
    assert!(g.select_garage_vehicle(Vehicle::Panther));assert_eq!(g.car.model,Vehicle::Panther);
}

#[test]
fn x6_tires_respond_to_water_snow_and_ice_at_each_contact(){
    use veyra::terrain::{Surface,Relief};
    let stop=|w:&World|{
        let mut c=Car::on_surface_model(w,vec2(0.,0.),0.,Vehicle::X6);c.vel=vec2(0.,-40./3.6);
        for i in 0..4{c.wheels[i].omega=c.speed()/c.model.rolling_radius(i);}
        for _ in 0..3000{c.step(w,Input{brake:1.,..Default::default()});assert!(c.pos.is_finite());if c.speed()<0.15{break;}}c.pos.length()
    };
    let dry=stop(&World::flat_test_track(false));let wet=stop(&World::flat_test_track(true));
    let soil=stop(&World::flat_test_surface(false,Surface::soil(1.,0.,Relief{loose:0.55,..Default::default()},false)));
    let snow=stop(&World::flat_test_surface(false,Surface::winter(0.,1.,0.,1.,false)));
    let ice=stop(&World::flat_test_surface(false,Surface::winter(0.,0.,1.,1.,false)));
    eprintln!("X6 40–0 dry {dry:.2} wet {wet:.2} gravel {soil:.2} snow {snow:.2} ice {ice:.2} m");
    assert!(dry<wet&&wet<soil&&soil<snow&&snow<ice);
    let w=World::flat_test_track(false);let mut c=Car::on_surface_model(&w,vec2(0.,0.),0.,Vehicle::X6);
    for _ in 0..180{c.step(&w,Input{brake:1.,..Default::default()});}
    assert!(c.reverse&&c.pos.y>0.5);
}
#[test]
fn inactive_owned_car_is_a_physical_obstacle(){
    let mut g=Game::new();g.world.garage_open=1.;
    let park=garage::vehicle_slot(Vehicle::X6);
    g.car=Car::on_surface(&g.world,park+vec2(9.,0.),-std::f32::consts::FRAC_PI_2);
    // Actual analog pedal path and game ticks activate garage ownership.
    g.touch(88,1350.,570.,true);g.touch_move(88,1350.,640.);
    let mut hit=0f32;
    for _ in 0..360{g.advance(DT);hit=hit.max(g.car.impact);}
    eprintln!("Parked SUV contact gap {:.2}m peak impact {hit:.3}",g.car.pos.distance(park));
    assert!(hit>0.04&&g.car.pos.x>park.x+3.6&&g.car.pos.is_finite());
}
