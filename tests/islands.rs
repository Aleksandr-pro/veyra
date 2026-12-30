use glam::{vec2,Vec2,Vec3Swizzles};
use veyra::{Game,physics::{Car,Input,DT},road::*,scenery};
#[test]
fn ocean_channel_deck_and_road_graph_are_connected() {
    let w=World::new();
    for x in (300..480).step_by(3) {
        let p=vec2(x as f32,175.);
        assert!(w.ground(p)< -2.,"sea floor at {p}: {}",w.ground(p));
        assert!(w.terrain(p)>8.,"deck at {p}");
        assert!(w.ground(p+Vec2::Y*20.)< -1.);
    }
    for p in [vec2(236.,152.),vec2(560.,175.),vec2(748.,175.)] {
        assert!(w.paths.iter().filter(|route|route.iter().any(|q|q.xz().distance(p)<0.01)).count()>=2);
    }
    assert!(w.paths[5][0].distance(*w.paths[5].last().unwrap())<0.01);
    assert!(w.ground(ISLAND_CENTER)>6.);
    assert!(w.ground(vec2(865.,175.))<0.);
    let len:f32=w.paths.iter().flat_map(|p|p.windows(2)).map(|s|s[0].distance(s[1])).sum();
    eprintln!("total road length {len:.1}m; added {:.1}m",len-3545.5);
    assert!(len>4500.);
}
#[test]
fn cross_bridge_into_village_and_return_under_actual_power() {
    for wet in [false,true] {
        let mut w=World::new();
        let _=scenery::build(&mut w);
        w.wet=wet;
        for dir in [-1.,1.] {
            let start=if dir>0.{290.}else{640.};
            let mut car=Car::on_surface(&w,vec2(start,175.+2.25*dir),heading(Vec2::X*dir));
            let mut max_impact=0.0f32;
            let mut elapsed=0.;
            let end=if dir>0.{638.}else{292.};
            let target_speed=if wet{16.5}else{23.};
            for _ in 0..(50*120) {
                let f=forward(car.yaw);
                let look=8.+car.speed()*0.37;
                let target=vec2(car.pos.x+dir*look,175.+2.25*dir);
                let steer=(f.perp_dot((target-car.pos).normalize())*2.-car.spin*0.14).clamp(-1.,1.);
                let error=target_speed-car.speed();
                car.step(&w,Input{gas:(0.10+error*0.19).clamp(0.,0.72),brake:(-error*0.10).clamp(0.,0.4),steer,..Default::default()});
                max_impact=max_impact.max(car.impact);elapsed+=DT;
                assert!(car.pos.is_finite() && car.ride.height.is_finite());
                assert!((car.pos.y-175.).abs()<5.7,"departed deck: {:?}",car.pos);
                assert!(car.ride.height>7. && w.terrain(car.pos)>6.);
                if (car.pos.x-end)*dir>=0. { break; }
            }
            eprintln!("cross wet={wet}, direction {dir}, end {:?}, time {elapsed:.1}s, impact {max_impact:.4}",car.pos);
            assert!((car.pos.x-end)*dir>=0.);
            assert!(max_impact<0.001);
        }
    }
}
#[test]
fn bridge_railing_blocks_car_and_cannot_launch_it_underwater() {
    let mut w=World::new();let _=scenery::build(&mut w);
    for zdir in [-1.,1.] {
        let p=vec2(390.,175.+zdir*1.5);
        let mut c=Car::on_surface(&w,p,heading(Vec2::Y*zdir));
        c.vel=Vec2::Y*zdir*32.;
        let mut peak=0.0f32;
        for _ in 0..100 {
            c.step(&w,Input::default());
            peak=peak.max(c.impact);
            assert!(c.pos.is_finite()&&c.ride.height.is_finite());
            assert!((c.pos.y-175.).abs()<6.6,"escaped rail: {:?}",c.pos);
            assert!(c.ride.height<16. && c.ride.height>7.,"bad chassis height {}",c.ride.height);
        }
        assert!(peak>0.01,"railing was not hit");
    }
}
#[test]
fn original_spawn_remains_and_village_fast_travel_works() {
    let mut game=Game::new();
    let (p,_)=game.world.start();
    assert!(p.distance(START)<10.);
    game.key(12,true);
    // New map list at 1440x720: fourth row.
    game.touch(4,190.,366.,true);game.touch(4,190.,366.,false);
    assert!(!game.paused && game.car.pos.distance(VILLAGE_PIN)<5.);
    for _ in 0..240 {game.advance(DT);}
    assert!(game.car.pos.distance(VILLAGE_PIN)<6.);
}
#[test]
fn dirt_network_is_continuous_and_changes_contact() {
    let w=World::new();
    let mut dirt_len=0.;
    for route in &w.paths[6..10] {
        for p in route {
            assert!(w.terrain(p.xz())>3.);
            assert!(w.road_distance(p.xz())<0.01);
        }
        dirt_len+=route.windows(2).map(|s|s[0].distance(s[1])).sum::<f32>();
        for p in [route.first().unwrap(),route.last().unwrap()] {
            assert!(w.paths.iter().filter(|r|r.iter().any(|q|q.distance(*p)<0.015)).count()>=2,
                "unconnected route endpoint {p}");
        }
    }
    let paved=w.nearest(VILLAGE_PIN);
    let dirt=w.nearest(vec2(665.,337.));
    assert!(dirt_route(dirt.route)&&!dirt_route(paved.route));
    assert!(w.gravel_at(dirt.pos)>0.98&&w.gravel_at(paved.pos)<0.01);
    assert!(w.roughness_at(dirt.pos,0.)>0.60&&w.roughness_at(paved.pos,0.)<0.01);
    // The procedural displacement may cancel at any single coordinate.
    // Measure the full spatial distribution rather than a cherry-picked point.
    let mut mean_dirt=0.;let mut mean_asphalt=0.;let mut rms_dirt=0.;let mut rms_asphalt=0.;
    for i in -12..=12 {
        let d=dirt.pos+dirt.dir*i as f32*0.45+right(dirt.dir)*0.92;
        let p=paved.pos+paved.dir*i as f32*0.45+right(paved.dir)*0.92;
        let a=w.terrain(p)-road_y(p)+w.micro_surface(p,0.92);let b=w.terrain(d)-road_y(d)+w.micro_surface(d,0.92);
        mean_dirt+=b/25.;mean_asphalt+=a/25.;rms_dirt+=b*b/25.;rms_asphalt+=a*a/25.;
    }
    eprintln!("rut mean {mean_dirt:.4} vs {mean_asphalt:.4}, RMS {:.4} vs {:.4}",rms_dirt.sqrt(),rms_asphalt.sqrt());
    let center=w.road_relief(dirt.pos).height;
    let rut=w.road_relief(dirt.pos+right(dirt.dir)*0.92).height;
    assert!(rut<center-0.019&&rms_dirt>rms_asphalt*2.);
    // Same starting speed on the new surfaces, same brakes and tire model.
    let stop=|p:Vec2,f:Vec2| {
        let mut car=Car::on_surface(&w,p,heading(f));car.vel=f*14.;
        for (i,wheel) in car.wheels.iter_mut().enumerate() {wheel.omega=14./veyra::physics::wheel_radius(i);}
        let mut distance=0.;
        for _ in 0..600 {
            car.step(&w,Input{brake:1.,..Default::default()});
            distance+=car.speed()*DT;
            assert!(car.pos.is_finite()&&car.ride.height.is_finite());
            if car.speed()<0.5 {break;}
        }
        (distance,car.roughness,car.road_noise)
    };
    let asphalt=stop(paved.pos,paved.dir);
    let gravel=stop(dirt.pos,dirt.dir);
    eprintln!("unpaved network {dirt_len:.1}m; braking tarmac {:?}; dirt {:?}",asphalt,gravel);
    assert!(dirt_len>1250. && gravel.0>asphalt.0*1.1 && gravel.1>0.45);
}
#[test]
fn costa_luce_junction_can_be_driven_onto_bridge() {
    let mut w=World::new();let _=scenery::build(&mut w);
    let mut course=vec![vec2(235.6,123.),vec2(235.8,135.),vec2(237.0,145.),vec2(241.,152.)];
    course.extend(w.paths[4].iter().skip(2).map(|p|p.xz()));
    let mut car=Car::on_surface(&w,course[0],heading(Vec2::Y));
    let mut seg=0usize;let mut peak=0f32;
    for _ in 0..(28*120) {
        // Select the closest next segment, then look a few metres ahead
        // through the actual connected intersection.
        let mut best=f32::MAX;
        for j in seg..(seg+8).min(course.len()-1) {
            let s=course[j+1]-course[j];let t=((car.pos-course[j]).dot(s)/s.length_squared()).clamp(0.,1.);
            let d=car.pos.distance_squared(course[j]+s*t);
            if d<best {best=d;seg=j;}
        }
        let v=course[seg+1]-course[seg];
        let frac=((car.pos-course[seg]).dot(v)/v.length_squared()).clamp(0.,1.);
        let mut aim=course[seg]+v*frac;let mut look=5.0+car.speed()*0.28;let mut j=seg+1;
        while j<course.len() {
            let d=course[j]-aim;
            if d.length()>look {aim+=d.normalize()*look;break;}
            look-=d.length();aim=course[j];j+=1;
        }
        let f=forward(car.yaw);let steer=(f.perp_dot((aim-car.pos).normalize_or_zero())*2.7-car.spin*0.15).clamp(-1.,1.);
        let target=if car.pos.x<278.{7.5}else{16.};
        let err=target-car.speed();
        car.step(&w,Input{gas:(0.08+0.22*err).clamp(0.,0.66),
            brake:(-err*0.14).clamp(0.,0.8),steer,..Default::default()});
        peak=peak.max(car.impact);
        assert!(w.terrain(car.pos)>2.&&car.pos.is_finite(),"lost road at {:?}",car.pos);
        if car.pos.x>380. {break;}
    }
    eprintln!("actual old junction -> bridge: {:?}, impact {peak:.4}",car.pos);
    assert!(car.pos.x>380.&&peak<0.005);
}
