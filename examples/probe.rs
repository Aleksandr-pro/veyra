use veyra::{physics::*, road::*};
fn main() {
    let w = World::new();
    let (p, y) = w.start();
    println!(
        "total length {:.1}",
        w.paths
            .iter()
            .map(|path| path.windows(2).map(|s| s[1].distance(s[0])).sum::<f32>())
            .sum::<f32>()
    );
    for drift in [false, true] {
        let mut car = Car::new(p, y);
        for k in 0..900 {
            car.step(
                &w,
                Input {
                    gas: if k < 480 || drift { 1. } else { 0. },
                    steer: if (400..530).contains(&k) { -0.84 } else { 0. },
                    brake: if k >= 480 && !drift { 1. } else { 0. },
                    hand: (438..473).contains(&k),
                    drift,
                },
            );
            if k % 60 == 59 {
                println!("{:.1}s {:5.1} km/h {:5.0} rpm g{} beta {:5.1} spin {:5.2} sk {:.2} pos {:.1} {:.1} off {:.1}",(k+1)as f32/120.,car.speed()*3.6,car.rpm,car.gear+1,car.slide.to_degrees(),car.spin,car.skid,car.pos.x,car.pos.y,w.road_distance(car.pos));
            }
        }
    }
}
