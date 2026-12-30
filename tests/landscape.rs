use glam::{vec2, Vec3, Vec3Swizzles};
use veyra::{mesh::*, road::*, scenery};
#[test]
fn terrain_matches_rendered_triangles() {
    let mut world = World::new();
    let map = scenery::build(&mut world);
    let mut checked = 0;
    for tri in map.blocks.iter().flat_map(|m| m.0.chunks_exact(3)) {
        if tri[0].c[3] != (GRASS >> 24) as u8 {
            continue;
        }
        let p = (Vec3::from(tri[0].p) + Vec3::from(tri[1].p) + Vec3::from(tri[2].p)) / 3.;
        assert!(
            (world.ground(p.xz()) - p.y).abs() < 0.0004,
            "terrain mismatch at {p}"
        );
        checked += 1;
    }
    assert!(checked > 50000);
    eprintln!("terrain faces: {checked}");
}
#[test]
fn road_clearance_and_grass_roots() {
    let mut world = World::new();
    let map = scenery::build(&mut world);
    let (mut roots, mut samples) = (0, 0);
    let mut min_clearance = f32::MAX;let mut low=Vec3::ZERO;
    for t in map.blocks.iter().flat_map(|m| m.0.chunks_exact(3)) {
        let a = Vec3::from(t[0].p);
        let b = Vec3::from(t[1].p);
        let c = Vec3::from(t[2].p);
        if t[0].c[3] == (ROAD >> 24) as u8 {
            for p in [
                a,
                b,
                c,
                (a + b + c) / 3.,
                (a + b) / 2.,
                (b + c) / 2.,
                (c + a) / 2.,
            ] {
                let diff=p.y-world.ground(p.xz());if diff<min_clearance{min_clearance=diff;low=p;}
                samples += 1;
            }
        }
        if t[0].c[3] == (LEAF >> 24) as u8 {
            assert!(world.ground(a.xz()) >= a.y && world.ground(b.xz()) >= b.y);
            roots += 2;
        }
    }
    eprintln!("roots: {roots}, pavement samples: {samples}, min separation: {min_clearance} m at {low}");
    assert!(roots > 1000 && samples > 50000 && min_clearance > 0.);
}
#[test]
fn lighthouse_has_ground_and_open_water() {
    let world = World::new();
    let origin = vec2(307., -35.);
    for i in 0..48 {
        let dir = forward(i as f32 * std::f32::consts::TAU / 48.);
        assert!(world.ground(origin + dir * 4.9) > 3.);
        assert!(world.ground(origin + dir * 36.) < -1.);
    }
}

#[test]
fn each_house_has_a_front_door_and_consistent_panes() {
    let mut world = World::new();
    let map = scenery::build(&mut world);
    let mut walls = 0;
    let mut doors = 0;
    let mut panes = 0;
    for block in &map.blocks {
        for v in &block.0 {
            match v.c[3] {
                27 | 28 => walls += 1,
                22 if v.p[1].is_finite() => doors += 1,
                18 => {
                    panes += 1;
                    assert_eq!(v.n[1].unsigned_abs(), 127);
                    assert_eq!(v.n[3].unsigned_abs(), 127);
                    assert!(v.n[0] != 0 || v.n[2] != 0);
                }
                _ => {}
            }
        }
    }
    let houses = walls / 6;
    assert_eq!(houses, map.tiles.iter().filter(|t| t.range == 84.).count());
    assert!(houses >= 40 && doors >= walls && panes > walls * 12);
    eprintln!("houses: {houses}, panes: {}", panes / 6);
}
