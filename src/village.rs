// Street-oriented Mediterranean houses. Keep the silhouette and glazing in
// the long range mesh, the joinery and furniture in the nearby tile.
use super::*;
const GLASS: u32 = 18 << 24;
const TILE: u32 = 19 << 24;
const STUCCO: u32 = 21 << 24;
const DOOR: u32 = 22 << 24;
const LOUVRE: u32 = 23 << 24;
pub(super) const STONE: u32 = 24 << 24;
const IRON: u32 = 25 << 24;
const CLOTH: u32 = 26 << 24;
const TRIM: u32 = 0xe0d1b7;
const METAL: u32 = 0x303636;
const FLOOR: f32 = 3.18;

// Vertical panels encode local coordinates in the two unused normal channels.
fn panel(m: &mut Mesh, c: Vec3, x: Vec3, h: f32, col: u32) {
    let n = x.cross(Y).normalize();
    for (u, v) in [
        (-1., -1.),
        (1., -1.),
        (1., 1.),
        (-1., -1.),
        (1., 1.),
        (-1., 1.),
    ] {
        let mut a = Vertex::new(c + x * u + Y * h * v, n, col);
        a.n[1] = (127. * v) as i8;
        a.n[3] = (127. * u) as i8;
        m.0.push(a);
    }
}
fn flower_box(m: &mut Mesh, o: Vec3, x: Vec3, d: Vec3) {
    m.obb(o, x * 1.04, Y * 0.21, d * 0.32, 0x9b513b);
    m.obb(o + Y * 0.09, x * 1.09, Y * 0.06, d * 0.35, 0xc47f52);
    for i in -2..=2 {
        let p = o + x * (i as f32 * 0.192) + Y * 0.12;
        let a = d * (0.10 * (i as f32 * 2.).sin());
        m.tri(p - x * 0.23, p + x * 0.24, p + a + Y * 0.43, 0x384d28);
        m.tri(
            p - x * 0.18 + d * 0.09,
            p + x * 0.19 + d * 0.09,
            p - a + Y * 0.29,
            0x617238,
        );
        let q = p + d * 0.125 + Y * (0.16 + a.dot(d));
        m.quad(
            q - x * 0.067,
            q - Y * 0.089,
            q + x * 0.081,
            q + Y * 0.095,
            0xd52c46,
        );
    }
}
fn balcony(m: &mut Mesh, o: Vec3, x: Vec3, d: Vec3, width: f32) {
    let edge = o + d * 1.13;
    m.obb(
        o + d * 0.57 - Y * 0.09,
        x * (width + 0.16),
        Y * 0.18,
        d * 1.22,
        TRIM,
    );
    m.obb(
        edge - Y * 0.16,
        x * (width + 0.18),
        Y * 0.06,
        d * 0.16,
        0x927e69,
    );
    panel(m, edge + Y * 0.5, x * width * 0.5, 0.48, IRON | METAL);
    m.beam(
        edge - x * (width * 0.5),
        edge + x * (width * 0.5),
        0.06,
        0.07,
        METAL,
    );
    m.obb(edge + Y, x * width, Y * 0.063, d * 0.066, METAL);
    for s in [-1., 1.] {
        let end = edge + x * (s * width * 0.5);
        m.obb(end + Y * 0.5, x * 0.07, Y * 1.04, d * 0.07, METAL);
        m.obb(end + Y - d * 0.57, x * 0.07, Y * 0.06, d * 1.16, METAL);
        panel(m, end + Y * 0.5 - d * 0.56, d * 0.56, 0.49, IRON | METAL);
        let bracket = o + x * (s * (width * 0.5 - 0.23));
        m.tri(
            bracket - Y * 0.73,
            bracket + d - Y * 0.14,
            bracket - Y * 0.14,
            0xb8a992,
        );
    }
    flower_box(m, edge + Y * 0.83 + d * 0.14, x, d);
}
fn canopy(m: &mut Mesh, o: Vec3, x: Vec3, d: Vec3, cloth: u32) {
    let l = x * 1.12;
    let end = o + d * 1.35 - Y * 0.37;
    m.quad(o - l, o + l, end + l, end - l, CLOTH | cloth);
    m.quad(
        end - l,
        end + l,
        end + l - Y * 0.18,
        end - l - Y * 0.18,
        CLOTH | cloth,
    );
    for s in [-1., 1.] {
        m.beam(o + l * s - Y * 0.91, end + l * s, 0.036, 0.04, METAL);
    }
}
pub(super) fn build(b: &mut Builder, w: &mut World, p: Vec2, id: usize, coastal: bool) -> bool {
    let to = w.nearest(p).pos - p;
    let front = if coastal || to.x.abs() > to.y.abs() {
        X * to.x.signum()
    } else {
        Z * to.y.signum()
    };
    let side = Y.cross(front);
    let mut rng = Rng(78217 + id as u32 * 679);
    let width = if id % 4 == 1 { 4.72 } else { 5.92 };
    let depth = if id % 3 == 1 { 3.95 } else { 4.46 };
    let mut low = f32::MAX;
    let mut high = f32::MIN;
    for i in -4..=4 {
        for j in -3..=3 {
            let ground = w.ground(
                p + (side * (i as f32 * width / 4.) + front * (j as f32 * depth / 3.)).xz(),
            );
            high = high.max(ground);
            low = low.min(ground);
        }
    }
    if low < 1.25 || high - low > 5.8 {
        return false;
    }
    let base = lift(p, high + 0.19);
    let floors = if id % 3 == 0 { 3 } else { 2 };
    let height = floors as f32 * FLOOR;
    let top = base + Y * height;
    let (paint, wood) = [
        (0xe7d5ae, 0x36534a),
        (0xc57754, 0x303e40),
        (0xe3ab68, 0x4e5342),
        (0xe3d7c4, 0x486577),
        (0xd38a71, 0x304940),
        (0xd5bf93, 0x4e372a),
    ][id % 6];
    let mut m = Mesh::default();
    let mut fine = Mesh::default();
    let foundation = base.y - low + 1.4;
    let stone = STONE | 0x988979;
    m.obb(
        base - Y * foundation * 0.5,
        side * (2. * width + 0.29),
        Y * foundation,
        front * (2. * depth + 0.29),
        stone,
    );
    m.obb(
        base,
        side * (2. * width + 0.43),
        Y * 0.19,
        front * (2. * depth + 0.43),
        TRIM,
    );
    // Panel coordinates follow each wall so the dirt line and eaves stay
    // registered when a floor is added or the house faces another road.
    for (face, dir) in [front, -front, side, -side].into_iter().enumerate() {
        let (span, offset) = if face < 2 {
            (width, depth)
        } else {
            (depth, width)
        };
        let mat = if face == 0 { 27 + (floors - 2) } else { 29 };
        panel(
            &mut m,
            base + dir * offset + Y * height * 0.5,
            Y.cross(dir) * span,
            height * 0.5,
            (mat << 24) | paint,
        );
    }
    for f in 1..=floors {
        m.obb(
            base + Y * (f as f32 * FLOOR - 0.13),
            side * (2. * width + 0.14),
            Y * 0.13,
            front * (2. * depth + 0.14),
            tint(TRIM, 0.88),
        );
    }
    // Eaves, capped ridge and chimneys. The third type has a roof terrace.
    m.obb(
        top,
        side * (2. * width + 0.61),
        Y * 0.20,
        front * (2. * depth + 0.61),
        TRIM,
    );
    if id % 5 == 2 {
        for s in [-1., 1.] {
            m.obb(
                top + Y * 0.49 + side * (width * s),
                side * 0.27,
                Y * 0.92,
                front * (2. * depth),
                STUCCO | paint,
            );
            m.obb(
                top + Y * 0.49 + front * (depth * s),
                side * (2. * width + 0.26),
                Y * 0.92,
                front * 0.26,
                STUCCO | paint,
            );
            m.obb(
                top + Y + front * depth * s,
                side * (2. * width + 0.35),
                Y * 0.12,
                front * 0.37,
                TRIM,
            );
        }
        m.obb(
            top + Y * 1.34 - front * 1.47,
            side * 4.15,
            Y * 2.63,
            front * 3.62,
            STUCCO | paint,
        );
        m.obb(
            top + Y * 2.68 - front * 1.47,
            side * 4.54,
            Y * 0.18,
            front * 4.09,
            TRIM,
        );
        panel(
            &mut m,
            top + Y * 1.23 + front * 0.38,
            side * 0.54,
            1.12,
            DOOR | wood,
        );
    } else {
        let clay = TILE | tint(0xb05832, rng.range(0.84, 1.1));
        let gable = id % 4 == 1;
        let crest = top + Y * (if gable { 2.56 } else { 1.95 });
        let ridge = side * (width + 0.48 - if gable { 0. } else { depth * 0.79 });
        let edge = side * (width + 0.48);
        let eave = front * (depth + 0.48);
        for s in [-1., 1.] {
            let a = top + eave * s + Y * 0.09;
            m.quad(crest - ridge, crest + ridge, a + edge, a - edge, clay);
            m.beam(a - edge, a + edge, 0.11, 0.19, 0x5c4537);
            if gable {
                let at = top + side * width * s;
                m.tri(
                    at + front * depth,
                    at - front * depth,
                    at + Y * 2.53,
                    STUCCO | paint,
                );
                for q in [-1., 1.] {
                    m.beam(
                        crest + ridge * s,
                        top + eave * q + edge * s + Y * 0.09,
                        0.13,
                        0.14,
                        0x644536,
                    );
                }
            } else {
                let e = top + edge * s + Y * 0.09;
                m.tri(e - eave, e + eave, crest + ridge * s, clay);
                for q in [-1., 1.] {
                    m.beam(
                        crest + ridge * s,
                        e + eave * q,
                        0.12,
                        0.13,
                        tint(clay, 0.85),
                    );
                }
            }
        }
        m.beam(crest - ridge, crest + ridge, 0.21, 0.17, clay);
        let flue = top - side * (width * 0.59) - front * 1.84;
        m.block(flue + Y * 1.27, vec3(0.72, 2.58, 0.78), STUCCO | paint);
        m.block(flue + Y * 2.61, vec3(0.87, 0.13, 0.93), TRIM);
        m.block(flue + Y * 2.81, vec3(0.52, 0.28, 0.55), 0x44372b);
        m.block(flue + Y * 2.99, vec3(0.86, 0.12, 0.91), 0x914932);
    }
    for (face, dir) in [front, side, -side, -front].into_iter().enumerate() {
        let x = Y.cross(dir);
        let (span, offset) = if face == 0 || face == 3 {
            (width, depth)
        } else {
            (depth, width)
        };
        let wall = base + dir * offset;
        let count = if span > 5. { 5 } else { 3 };
        for s in [-1., 1.] {
            let edge = wall + x * s * (span - 0.17);
            fine.obb(
                edge + Y * height * 0.5 + dir * 0.023,
                x * 0.27,
                Y * height,
                dir * 0.052,
                TRIM,
            );
            if face == 0 {
                let pipe = edge + dir * 0.16;
                fine.pipe(
                    pipe - Y * (foundation - 0.4),
                    pipe + Y * height,
                    0.057,
                    0.057,
                    0x635448,
                    5,
                );
            }
        }
        for f in 0..floors {
            for i in -(count / 2)..=count / 2 {
                let center = wall
                    + x * (i as f32 * (span * 2. - 0.52) / count as f32)
                    + Y * (f as f32 * FLOOR);
                let door = face == 0 && f == 0 && i == 0;
                let walkout = face == 0
                    && f > 0
                    && (i == 0 || (id % 3 == 1 && i != 0 && count == 5 && i32::abs(i) == 1));
                let h = if door || walkout { 1.17 } else { 0.817 };
                let w0 = if door { 0.68 } else { 0.54 };
                let o = center + Y * (2.52 - h);
                let lit = if rng.next_f() > 0.45 { 0xff } else { 0x30 };
                let glass = GLASS | (lit << 16) | ((rng.next_f() * 255.) as u32) << 8 | 0x52;
                panel(
                    &mut m,
                    o + dir * 0.045,
                    x * w0,
                    h,
                    if door { DOOR | wood } else { glass },
                );
                if face == 3 {
                    continue;
                }
                // Outside reveals and sills project real shadows; mullions are shaded in the pane.
                fine.obb(
                    o + Y * (h + 0.073) + dir * 0.071,
                    x * (w0 * 2. + 0.4),
                    Y * 0.146,
                    dir * 0.215,
                    TRIM,
                );
                fine.obb(
                    o - Y * (h + 0.044) + dir * 0.11,
                    x * (w0 * 2. + 0.27),
                    Y * 0.12,
                    dir * 0.28,
                    TRIM,
                );
                for s in [-1., 1.] {
                    let jamb = o + x * (w0 + 0.049) * s + dir * 0.061;
                    panel(&mut fine, jamb, x * 0.054, h, TRIM);
                    if !door && (id % 4 != 3 || face == 0) {
                        let shut = jamb + x * s * 0.268 + dir * 0.054;
                        panel(&mut fine, shut, x * 0.207, h * 0.99, LOUVRE | wood);
                    }
                }
                if door {
                    for sign in [-1., 1.] {
                        let lamp = center + x * sign * 0.93 + Y * 1.89 + dir * 0.154;
                        fine.obb(lamp - dir * 0.104, x * 0.132, Y * 0.34, dir * 0.126, METAL);
                        fine.obb(lamp, x * 0.15, Y * 0.242, dir * 0.14, (30 << 24) | 0xffdb91);
                        for dy in [-0.144, 0.144] {
                            fine.obb(lamp + Y * dy, x * 0.183, Y * 0.05, dir * 0.197, METAL);
                        }
                    }
                    canopy(
                        &mut fine,
                        center + Y * 2.87,
                        x,
                        dir,
                        if id % 2 == 0 { 0x994334 } else { 0x3d695f },
                    );
                }
                if walkout && i == 0 {
                    balcony(
                        &mut fine,
                        center + Y * 0.135,
                        x,
                        dir,
                        if id % 3 == 1 && count == 5 {
                            6.92
                        } else {
                            2.38
                        },
                    );
                }
                if !door && !walkout && f > 0 && face < 3 && rng.next_f() > 0.62 {
                    flower_box(&mut fine, o - Y * h + dir * 0.28 + Y * 0.10, x, dir);
                }
            }
        }
    }
    let entry = base + front * depth;
    let on_walk = front == X && p.x > 205. && (50.0..160.).contains(&p.y);
    let (run, rise) = flight(w, entry, front, on_walk);
    let count = (rise / 0.175).ceil().max(1.) as usize;
    let delta = rise / count as f32;
    let landing = 0.93_f32.min(run * 0.39);
    let tread = (run - landing) / count as f32;
    let start = entry + Y * 0.15;
    let x = side * 1.06;
    // Omit hidden faces and the interpenetrating bottoms of adjacent steps.
    for j in 0..=count {
        let a = if j == 0 {
            0.
        } else {
            landing + (j - 1) as f32 * tread
        };
        let b = landing + j as f32 * tread;
        let v = start + front * a - Y * (delta * j as f32);
        let u = start + front * b - Y * (delta * j as f32);
        let step = (31 << 24) | TRIM;
        let begin = fine.0.len();
        fine.quad(v - x, v + x, u + x, u - x, step);
        let lip = u - Y * 0.034;
        fine.quad(u - x, u + x, lip + x, lip - x, step);
        for vert in &mut fine.0[begin..] {
            vert.n[3] = ((1. - a * 0.25).clamp(0., 1.) * 127.) as i8;
        }
        fine.quad(
            lip - x,
            lip + x,
            u + x - Y * (delta + 0.025),
            u - x - Y * (delta + 0.025),
            STONE | 0x937e68,
        );
        for sign in [-1., 1.] {
            let l = v + x * sign;
            let r = u + x * sign;
            fine.quad(
                l,
                r,
                lift(r.xz(), w.ground(r.xz()) - 0.39),
                lift(l.xz(), w.ground(l.xz()) - 0.39),
                stone,
            );
        }
    }
    if rise > 0.52 {
        let posts = (run / 1.38).ceil() as usize;
        for sign in [-1., 1.] {
            let offset = side * 0.98 * sign;
            let a = start + front * landing + offset;
            let d = front * (run - landing) - Y * rise;
            fine.beam(a + Y * 0.87, a + d + Y * 0.87, 0.068, 0.077, METAL);
            fine.beam(a + Y * 0.43, a + d + Y * 0.43, 0.035, 0.043, METAL);
            for i in 0..=posts {
                let at = a + d * (i as f32 / posts as f32);
                fine.block(at + Y * 0.385, vec3(0.067, 0.99, 0.067), METAL);
            }
        }
    }
    if on_walk {
        // Terraced planters on each side of the entrance.
        for sign in [-1., 1.] {
            let l = side * sign;
            let tree = entry + l * (width + 0.84) + front * (run * 0.37);
            let root = lift(tree.xz(), w.ground(tree.xz()) - 0.21);
            let tall = rng.range(2.8, 5.5);
            fine.pipe(root, root + Y * (tall * 0.49), 0.112, 0.052, 0x634130, 5);
            for ax in [side, front, (side + front) * 0.707, (side - front) * 0.707] {
                let middle = root + Y * tall * 0.58;
                let a = ax * 0.717;
                let h = Y * tall * 0.54;
                fine.smooth(
                    [
                        middle - a - h,
                        middle + a - h,
                        middle + a + h,
                        middle - a + h,
                    ],
                    [-X - Y, X - Y, X + Y, -X + Y],
                    (34 << 24) | 0x3b5835,
                );
            }
            w.post(tree.xz(), 0.14, Material::Wood);
            let length = width - 1.48;
            let center = entry + l * (1.34 + length * 0.5) + front * (run * 0.76);
            let y = w.ground(center.xz()) + 0.61;
            let planter = lift(center.xz(), y);
            w.walls(center.xz(), side.xz() * length * 0.5, front.xz() * 0.56);
            fine.obb(
                planter - Y * 1.15,
                side * length,
                Y * 2.3,
                front * 1.12,
                stone,
            );
            fine.obb(
                planter,
                side * (length + 0.09),
                Y * 0.13,
                front * 1.23,
                TRIM,
            );
            for i in 0..11 {
                let c = planter
                    + side * (length * (i as f32 / 10. - 0.5) * 0.89)
                    + Y * rng.range(0.21, 0.48);
                let flowers = rng.next_f() > 0.57;
                for d in [side, (side + front) * 0.68, front] {
                    let x = d * rng.range(0.41, 0.63);
                    let u = Y * rng.range(0.59, 0.81);
                    fine.smooth(
                        [c - x - u, c + x - u, c + x + u, c - x + u],
                        [-X - Y, X - Y, X + Y, -X + Y],
                        (17 << 24) | if flowers { 0x65463a } else { 0x425529 },
                    );
                }
                if flowers {
                    for _ in 0..29 {
                        let q = c
                            + front * 0.36
                            + side * rng.range(-0.39, 0.39)
                            + Y * rng.range(-0.045, 0.44);
                        fine.quad(
                            q - side * 0.051,
                            q + Y * 0.049,
                            q + side * 0.043,
                            q - Y * 0.058,
                            tint(
                                if id % 2 == 0 { 0xbd2846 } else { 0xb66c9e },
                                rng.range(0.63, 1.34),
                            ),
                        );
                    }
                }
            }
        }
    }
    w.walls(p, side.xz() * (width + 0.11), front.xz() * (depth + 0.11));
    w.walls(
        entry.xz() + front.xz() * run * 0.5,
        side.xz() * 1.04,
        front.xz() * run * 0.5,
    );
    for i in 0..(run / 1.45).ceil() as i32 {
        let q = (entry + front * (0.4 + 1.45 * i as f32)).xz();
        if w.road_distance(q) > 9. {
            w.reserve(q, 0.97);
        }
    }
    for xx in [-0.65, 0., 0.65] {
        for zz in [-0.5, 0.5] {
            w.reserve(p + (side * width * xx + front * depth * zz).xz(), 2.42);
        }
    }
    b.here(base, false).0.extend(m.0);
    b.trim.push(fine);
    true
}

// Fit a flight to the actual verge or first walkable contact on the hillside.
fn flight(w: &World, entry: Vec3, front: Vec3, walk: bool) -> (f32, f32) {
    let mut run = 0.95;
    loop {
        let p = (entry + front * run).xz();
        let d = w.road_distance(p);
        let path = walk && d <= 8.52;
        let ground = if path { road_y(p) + 0.14 } else { w.ground(p) };
        let rise = (entry.y + 0.15 - ground).max(0.);
        if path || d <= 8.24 || run >= 13.0 || (!walk && rise <= (run - 0.75) * 0.57) {
            return (run, rise);
        }
        run += 0.068;
    }
}
