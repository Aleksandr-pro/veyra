//! Repeatable VEYRA controls benchmark; in-game physics only, no real-car or
//! Forza validation claims. cargo run --release --example maneuvers.
#[path = "../tests/support/maneuvers.rs"]
mod maneuvers;
fn main() {
    println!("VEYRA {} – flat asphalt, 120 Hz, fixed open-loop steering + actual pedal speed hold where noted",env!("CARGO_PKG_VERSION"));
    for wet in [false, true] {
        for assist in [true, false] {
            println!(
                "=== {} / {} ===",
                if wet { "wet" } else { "dry" },
                if assist { "normal" } else { "sim" }
            );
            for v in [60., 100., 160.] {
                let r = maneuvers::reversal(wet, v, assist);
                println!("reversal {v:.0}km/h {:?}", r);
            }
            for v in [90., 160.] {
                let r = maneuvers::corner(wet, v, assist);
                println!("corner {v:.0}km/h mean_g={:.3} mean_speed={:.2} radius={:.2} mean_yaw={:.2} peak_slip={:.2} max_steer={:.2}",r.mean_lat_g,r.mean_speed_kph,r.radius,r.mean_yaw_deg_s,r.response.peak_slip_deg,r.response.max_steer_deg);
            }
            let r = maneuvers::drift(wet, assist);
            println!("drift {:?}", r);
        }
    }
}
