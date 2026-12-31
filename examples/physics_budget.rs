// Host-only timing separates simulation cost from GPU submissions. No
// graphics context, no assumptions about real Android device speed.
use veyra::{Game,physics::{Car,DT},road::heading};
use glam::vec2;
use std::time::Instant;
fn main(){
    let mut game=Game::new();
    for (name,p) in [("spawn",game.world.start().0),("quarry",vec2(1479.,201.)),("city",veyra::meridian::PIN)]{
        let p=game.world.nearest(p);
        game.car=Car::on_surface(&game.world,p.pos,heading(p.dir));
        let mut times=Vec::with_capacity(300);
        for n in 0..300{
            if n==60{game.key(0,true);}
            if n==200{game.key(0,false);}
            let now=Instant::now();
            game.advance(DT*4.);
            times.push(now.elapsed().as_secs_f64()*1000.);
        }
        times.sort_by(f64::total_cmp);
        println!("{name}: 4 physics steps p50 {:.4}ms p95 {:.4}ms p99 {:.4}ms",times[150],times[284],times[296]);
    }
}
