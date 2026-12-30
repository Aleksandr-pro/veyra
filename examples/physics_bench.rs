// Cost of one four-wheel update including surface and obstacle queries. No rendering.
use std::{hint::black_box, time::Instant};
use veyra::{
    physics::{Car, Input},
    road::World,
    scenery,
};
fn main() {
    let mut w = World::new();
    let map = scenery::build(&mut w);
    println!(
        "{} static vertices, {} nonempty batches",
        map.count,
        map.tiles.len()
    );
    let (p, y) = w.start();
    let mut batches = vec![];
    for _ in 0..101 {
        let start = Instant::now();
        for _ in 0..8 {
            let mut car = Car::new(p, y);
            for i in 0..640 {
                car.step(
                    black_box(&w),
                    Input {
                        gas: 1.,
                        steer: if (400..530).contains(&i) { -0.84 } else { 0. },
                        hand: (438..473).contains(&i),
                        drift: true,
                        ..Input::default()
                    },
                );
            }
            black_box(car);
        }
        batches.push(start.elapsed().as_nanos() as f64 / 5120.);
    }
    batches.sort_by(|a, b| a.total_cmp(b));
    println!(
        "101 batches × 5120 steps. Median {:.1} ns/step, p95 {:.1} ns/step (batch averages)",
        batches[50], batches[95]
    );
}
