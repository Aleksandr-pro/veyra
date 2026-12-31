use super::*;

// This field also drives the terrain tint beyond the grass draw distance.
pub(super) fn moisture(p: Vec2) -> f32 {
    let broad = (p.x * 0.078 + (p.y * 0.12).sin()).sin() + (p.y * 0.102 - p.x * 0.036).cos();
    let small = (p.x * 0.42 + p.y * 0.18).sin() * (p.y * 0.53 - p.x * 0.16).cos();
    (0.53 + 0.203 * broad + 0.177 * small).clamp(0., 1.)
}
fn promenade(p: Vec2) -> bool {
    p.x > 219. && p.x < 234. && (47.0..156.).contains(&p.y)
}
fn limb(m: &mut Mesh, a: Vec3, b: Vec3, lower: f32, upper: f32, sides: usize) {
    // Open ends are buried in the ground, a fork or a spray of leaves.
    let axis = (b - a).normalize();
    let x = axis.cross(Z).normalize();
    let z = axis.cross(x);
    let radial = |i: usize| {
        let (s, c) = (TAU * i as f32 / sides as f32).sin_cos();
        x * c + z * s
    };
    for i in 0..sides {
        let (u, v) = (radial(i), radial(i + 1));
        m.smooth(
            [a + u * lower, a + v * lower, b + v * upper, b + u * upper],
            [u, v, v, u],
            (36 << 24) | 0x785942,
        );
    }
}
pub(super) fn spray(m: &mut Mesh, center: Vec3, r: f32, h: f32, theta: f32, color: u32) {
    for angle in [theta, theta + TAU * 0.25] {
        let x = lift(forward(angle) * r, 0.);
        let up = Y * h + lift(right(forward(angle)) * r * 0.28, 0.);
        let lean = x * 0.12;
        m.smooth(
            [
                center - x - up,
                center + x - up,
                center + x + up + lean,
                center - x + up + lean,
            ],
            [-X - Y, X - Y, X + Y, -X + Y],
            color,
        );
    }
}
pub(super) fn tree(b: &mut Builder, w: &mut World, p: Vec2, kind: usize, rng: &mut Rng) { tree_scaled(b,w,p,kind,1.,rng); }
pub(super) fn tree_scaled(b:&mut Builder,w:&mut World,p:Vec2,kind:usize,scale:f32,rng:&mut Rng) {
    let h = [9.2, 12.4, 11., 5.8, 14.][kind] * rng.range(0.75, 1.23)*scale;
    let radius = [0.32, 0.29, 0.16, 0.25, 0.24][kind] * rng.range(0.86, 1.18)*scale.sqrt();
    let angle = rng.range(0., TAU);
    let base = lift(p, w.ground(p) - 0.42);
    let m = b.here(base, false);
    let pigment = [0x597531, 0x415f32, 0x40582f, 0x799058, 0x405b32][kind];
    let paint = tint(pigment, rng.range(0.84, 1.15)) | ([32, 33, 34, 35, 33][kind] << 24);
    let lean = lift(forward(angle), 0.) * [0.1, 0.07, 0.024, 0.17, 0.022][kind] * h;
    let fork = base + Y * h * [0.39, 0.61, 0.86, 0.33, 0.92][kind] + lean;
    limb(m, base, fork, radius, radius * 0.43, 6);
    match kind {
        2 => {
            for j in 0..3 {
                let t = j as f32;
                spray(
                    m,
                    base.lerp(fork, 0.42 + t * 0.30),
                    h * (0.139 - 0.022 * t),
                    h * 0.314,
                    angle + t * 2.3,
                    tint(paint, 0.81 + 0.16 * t),
                );
            }
        }
        4 => {
            // Low boughs break up the outline of the leader.
            for j in 0..4 {
                let t = j as f32;
                let a = angle + 2.395 * t;
                let start = base.lerp(fork, 0.30 + t * 0.104);
                let end = start + lift(forward(a) * h * (0.166 - 0.015 * t), -h * 0.043);
                limb(m, start, end, radius * 0.3, 0.029, 3);
                spray(
                    m,
                    end,
                    h * 0.143,
                    h * 0.088,
                    a + 0.82,
                    tint(paint, 0.84 + t * 0.04),
                );
            }
            for j in 0..6 {
                let t = j as f32;
                let offset = lift(forward(angle + 2.4 * t), 0.);
                spray(
                    m,
                    base.lerp(fork, 0.325 + t * 0.13) + offset * h * 0.024,
                    h * (0.237 - 0.03 * t),
                    h * 0.134,
                    angle + t,
                    tint(paint, 0.72 + 0.088 * t),
                );
            }
        }
        _ => {
            let width = [0.32, 0.34, 0., 0.41][kind];
            let height = [0.253, 0.173, 0., 0.278][kind];
            for j in 0..5 {
                let theta = angle + 2.4 * j as f32;
                let dir = lift(forward(theta), 0.);
                let tip = if j == 4 {
                    fork + Y * h * if kind == 1 { 0.27 } else { 0.42 }
                } else {
                    fork + dir * width * h * rng.range(0.66, 1.07)
                        + Y * h * rng.range(0.065, if kind == 1 { 0.22 } else { 0.32 })
                };
                limb(
                    m,
                    base.lerp(fork, 0.79 + j as f32 * 0.05),
                    tip,
                    radius * 0.46,
                    0.037,
                    3,
                );
                spray(
                    m,
                    tip,
                    width * h * rng.range(0.79, 1.13),
                    height * h * rng.range(0.79, 1.17),
                    theta,
                    tint(paint, if j == 4 { 1.17 } else { rng.range(0.78, 1.04) }),
                );
            }
        }
    }
    w.post(p, radius, Material::Wood);
}

pub(super) fn populate(b: &mut Builder, w: &mut World, houses: &[Vec2]) {
    let mut rng = Rng(47286);
    for i in 0..3550 {
        let p = if i < 18 {
            vec2(224. - (i as f32 - 6.).max(0.) * 3.3, 168. - i as f32 * 13.)
        } else {
            vec2(rng.range(-395., 250.), rng.range(-340., 335.))
        };
        let d = w.road_distance(p);
        let y = w.ground(p);
        if d < 10.6
            || y < 2.
            || promenade(p)
            || (i >= 18 && p.x > 213. && p.y > -100. && p.x > w.nearest(p).pos.x)
            || houses.iter().any(|q| p.distance_squared(*q) < 121.)
            || w.nearby(p)
                .iter()
                .any(|o| p.distance(o.center) < o.radius + 3.94)
        {
            continue;
        }
        let wet = moisture(p);
        if i >= 18 && rng.next_f() > (0.24 + 0.87 * wet) * if d > 42. { 0.62 } else { 1.42 } {
            continue;
        }
        let slope = gradient(w, p).length();
        if slope > 1.05 {
            continue;
        }
        let roll = rng.next_f();
        let kind = if i < 18 {
            if i % 3 == 0 {
                1
            } else {
                2
            }
        } else if roll < 0.13 {
            2
        } else if y > 32. && roll < 0.77 {
            4
        } else if wet < 0.43 && roll < 0.78 {
            3
        } else if roll > 0.62 {
            1
        } else {
            0
        };
        tree(b, w, p, kind, &mut rng);
    }
    // Groups of shrubs on the rock/grass boundary, with independent roots.
    let mut brush = Rng(81129);
    for _ in 0..1650 {
        let patch = vec2(brush.range(-371., 250.), brush.range(-330., 340.));
        if w.road_distance(patch) > 38. || moisture(patch) < 0.32 {
            continue;
        }
        let paint = if brush.next_f() > 0.45 {
            (32 << 24) | 0x6f7937
        } else {
            (35 << 24) | 0x647544
        };
        for j in 0..4 {
            let theta = brush.range(0., TAU);
            let p = patch + forward(theta) * j as f32 * 0.57;
            if w.ground(p) < 1.9
                || w.road_distance(p) < 9.65
                || promenade(p)
                || houses.iter().any(|q| p.distance_squared(*q) < 94.)
                || w.nearby(p)
                    .iter()
                    .any(|o| p.distance(o.center) < o.radius + 0.6)
            {
                continue;
            }
            let root = lift(p, w.ground(p));
            let size = brush.range(0.68, 1.55) * (1. - j as f32 * 0.135);
            spray(
                b.here(root, true),
                root + Y * size * 0.36,
                size * 1.03,
                size * 0.71,
                theta,
                tint(paint, brush.range(0.73, 1.07)),
            );
        }
    }
    // A few solid blades in the rocky fringe keep detail below the cutouts.
    for _ in 0..3300 {
        let p = vec2(rng.range(-332., 264.), rng.range(-320., 330.));
        if !(9.3..38.).contains(&w.road_distance(p))
            || w.ground(p) < 1.3
            || houses.iter().any(|q| p.distance(*q) < 9.)
            || promenade(p)
        {
            continue;
        }
        let base = lift(p, w.ground(p) - 0.21);
        let m = b.here(base, true);
        let size = rng.range(0.32, 1.04);
        if rng.next_f() > 0.66 {
            m.oval(base, vec3(1.53, 0.84, 1.24) * size, ROCK | 0x837768, 5);
            if size > 0.58 {
                w.barrier(p, p, size * 1.15, Material::Rock);
            }
        } else {
            for _ in 0..8 {
                let axis = forward(rng.range(0., TAU));
                let at = p + axis * size * 0.5;
                let root = |p| lift(p, w.ground(p) - 0.042);
                let blade = right(axis) * 0.022;
                m.tri(
                    root(at - blade),
                    root(at + blade),
                    root(at) + Y * rng.range(0.23, 0.58) * size + lift(axis * 0.12, 0.),
                    tint(0x989649, rng.range(0.73, 1.1)) | LEAF,
                );
            }
        }
    }
}

fn gradient(w: &World, p: Vec2) -> Vec2 {
    let diff = |d| w.ground(p + d) - w.ground(p - d);
    vec2(diff(Vec2::X * 0.5), diff(Vec2::Y * 0.5))
}
#[derive(Clone)]
pub(crate) struct Patch {
    pub center: Vec3,
    pub radius: f32,
    pub seeds: Vec<Vertex>,
}
pub(super) fn meadow(w: &World, houses: &[Vec2]) -> Vec<Patch> {
    let mut rng = Rng(7348);
    let mut patches = vec![];
    for z in -23..23 {
        for x in (-25..17).chain(27..56) {
            let origin = vec2(x as f32, z as f32) * 16.;
            let sites: Vec<_> = houses
                .iter()
                .filter(|&&q| q.distance(origin + 8.) < 24.)
                .collect();
            let mut seeds = Vec::new();
            let mut lo = f32::MAX;
            let mut hi = f32::MIN;
            for cell in 0..400 {
                let p = origin
                    + (vec2((cell % 20) as f32, (cell / 20) as f32)
                        + vec2(rng.next_f(), rng.next_f()))
                        * 0.8;
                let y = w.ground(p);
                if y < 1.32 || promenade(p) || w.is_cleared(p) {
                    continue;
                }
                let d = w.plant_clearance(p,w.road_distance(p));
                if d < 8.68 {
                    continue;
                }
                let g = gradient(w, p);
                let grade = g.length();
                if grade > 1.06 {
                    continue;
                }
                let wet = moisture(p);
                let tuft = (p.x * 1.31 + p.y * 0.68).sin() * (p.y * 1.14 - p.x * 0.75).sin();
                if rng.next_f()
                    > 0.76 + 0.39 * wet + tuft * 0.32 - 0.47 * smooth((grade - 0.55) * 2.2)
                {
                    continue;
                }
                let clearance = w
                    .nearby(p)
                    .iter()
                    .fold(5.0_f32, |a, o| a.min(p.distance(o.center) - o.radius));
                if clearance < 0.35 {
                    continue;
                }
                let yard = sites.iter().any(|&&q| p.distance_squared(q) < 121.);
                let height = rng.range(0.56, 1.01)
                    * (0.92 + 0.25 * tuft - 0.12 * grade)
                    * if yard { 0.43 } else { 1. }
                    * (0.49 + 0.51 * smooth((d - 8.7) / 2.6));
                let style = if tuft > 0.42 && wet > 0.49 && !yard && rng.next_f() < 0.33 {
                    3
                } else if wet < 0.38 {
                    2
                } else if wet > 0.7 || yard {
                    0
                } else {
                    1
                };
                let pigment = vec3(177., 154., 89.).lerp(vec3(104., 141., 56.), wet)
                    * rng.range(0.81, 1.15)
                    * (0.66 + 0.34 * smooth(clearance / 2.55));
                // Instance payload: ground tangent, azimuth, atlas column, tint, height.
                let mut v = Vertex::new(lift(p, y - 0.048), g.extend(rng.range(-1., 1.)), 0);
                v.n[3] = style * 42;
                v.c = [
                    pigment.x as u8,
                    pigment.y as u8,
                    pigment.z as u8,
                    (height * 190.) as u8,
                ];
                seeds.push(v);
                hi = hi.max(y);
                lo = lo.min(y);
            }
            if !seeds.is_empty() {
                let center = lift(origin + 8., (lo + hi) * 0.5);
                patches.push(Patch {
                    center,
                    radius: vec2(11.32, (hi - lo) * 0.5).length() + 2.,
                    seeds,
                });
            }
        }
    }
    // Sparse lower undergrowth through the taiga near the drivable trails.
    // Fixed 16m patch culling; no grass on cliff faces or in the pit.
    let mut forest=Rng(0x723b17);
    for z in -12..36 { for x in 67..118 {
        let origin=vec2(x as f32,z as f32)*16.;
        let center=origin+8.;
        if !crate::taiga::forest_allowed(center)||w.road_distance(center)>44.||w.ground(center)<2. {continue;}
        let mut seeds=Vec::new();let mut lo=f32::MAX;let mut hi=f32::MIN;
        for k in 0..144{
            let p=origin+(vec2((k%12) as f32,(k/12) as f32)+vec2(forest.next_f(),forest.next_f()))*(16./12.);
            let d=w.plant_clearance(p,w.road_distance(p));let y=w.ground(p);
            if d<8.69||y<2.||!crate::taiga::forest_allowed(p)||w.is_cleared(p){continue;}
            let g=gradient(w,p);if g.length()>0.95||w.nearby(p).iter().any(|o|p.distance(o.center)<o.radius+0.38){continue;}
            let moisture=moisture(p);
            if forest.next_f()>0.45+0.30*moisture{continue;}
            let pigment=vec3(151.,133.,74.).lerp(vec3(97.,133.,58.),moisture)*forest.range(0.78,1.08);
            let mut v=Vertex::new(lift(p,y-0.048),g.extend(forest.range(-1.,1.)),0);
            v.n[3]=(if moisture>0.65{0}else if moisture>0.4{1}else{2})*42;
            v.c=[pigment.x as u8,pigment.y as u8,pigment.z as u8,(forest.range(0.40,0.74)*190.)as u8];
            seeds.push(v);lo=lo.min(y);hi=hi.max(y);
        }
        if !seeds.is_empty(){patches.push(Patch{center:lift(center,(lo+hi)*0.5),radius:vec2(11.32,(hi-lo)*0.5).length()+2.,seeds});}
    }}
    patches
}

#[test]
fn rooted_grass_outside_roads_and_buildings() {
    let mut w = World::new();
    let map = super::build(&mut w);
    let mut types = [0usize; 4];
    for patch in &map.meadow {
        for seed in &patch.seeds {
            let root = Vec3::from(seed.p);
            let p = root.xz();
            assert!(root.distance(patch.center) < patch.radius);
            assert!((w.ground(p) - root.y - 0.048).abs() < 0.0001);
            assert!(w.plant_clearance(p,w.road_distance(p)) >= 8.68 && root.y >= 1.27 && !promenade(p));
            assert!(w
                .nearby(p)
                .iter()
                .all(|o| p.distance(o.center) >= o.radius + 0.349));
            assert!(seed.c[3] > 0 && seed.n[3] % 42 == 0);
            types[seed.n[3] as usize / 42] += 1;
        }
    }
    eprintln!(
        "patches {}, grass by type {types:?}, total {}",
        map.meadow.len(),
        types.iter().sum::<usize>()
    );
    assert!(types.iter().all(|&n| n > 1000));
}
