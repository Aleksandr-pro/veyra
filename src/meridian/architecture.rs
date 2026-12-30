// Meridian. The same parcel subdivision drives the skyline, street LOD and
// foundation barriers. All facade heights are measured from the pavement.
use super::*;

const OFFICE: u32 = 110 << 24;
const FLATS: u32 = 111 << 24;
const STONE: u32 = 112 << 24;
const METAL: u32 = 113 << 24;
const SHOP: u32 = 114 << 24;
const LIT: u32 = 115 << 24;
const BRICK_WALL: u32 = 116 << 24;
const SHEET: u32 = 117 << 24;
const ROOF: u32 = (118 << 24) | 0x444a53;
const FRAME: u32 = METAL | 0x353c47;
const ALU: u32 = METAL | 0xa3aaab;
const BASE: f32 = 6.18;
const GLASS: [u32; 7] = [
    0x648ca2, 0x55898b, 0x7a8299, 0x55728a, 0x94857e, 0x8da8b2, 0x445f72,
];
const PLASTER: [u32; 6] = [0xd9c6af, 0xb4b4af, 0xc39978, 0xb47561, 0xded9cc, 0x919da4];
const NEON: [u32; 6] = [0x78f1ff, 0xff814c, 0xffcb86, 0xeee9df, 0xff5579, 0x68ffbb];

#[derive(Clone, Copy)]
struct Lot {
    p: Vec3,
    x: Vec3,
    z: Vec3,
    w: f32,
    d: f32,
    seed: u32,
    beacon: bool,
}

fn parcels(site: &Site, mut add: impl FnMut(Lot)) {
    let mut rng = Rng(site.seed | 1);
    let (rows, columns) = match site.district {
        District::Core => (2, 1),
        District::Retail => (2, 2 + (site.seed % 2) as i32),
        District::Residential => (2, if site.seed % 3 == 0 { 1 } else { 2 }),
        District::Port => (2, 1),
        _ => return,
    };
    let (axis, wide, deep) = if site.seed & 2 == 0 {
        (Z, 49., 41.)
    } else {
        (X, 41., 49.)
    };
    let split = rng.range(-0.17, 0.17) * deep;
    for row in 0..rows {
        let face = if row == 0 { -axis } else { axis };
        let lateral = Y.cross(face);
        let inner = if row == 0 { -split } else { split } + 2.;
        let mut start = -wide;
        for col in 0..columns {
            let end = if col + 1 == columns {
                wide
            } else {
                -wide + 2. * wide * (col + 1) as f32 / columns as f32 + rng.range(-4., 4.)
            };
            let back = inner + rng.range(0., 4.);
            let front = deep - rng.range(0., 1.6);
            let p = lift(site.center, BASE)
                + face * ((front + back) * 0.5)
                + lateral * ((start + end) * 0.5);
            add(Lot {
                p,
                x: lateral,
                z: face,
                w: (end - start) * 0.5 - 1.,
                d: (front - back) * 0.5,
                seed: rng.0.wrapping_mul(0xa511_e9b3),
                beacon: site.i == 0 && site.j == 1 && row == 1 && col == 0,
            });
            start = end;
        }
    }
}
pub(super) fn solids(site: &Site, w: &mut World) {
    parcels(site, |l| {
        w.walls(l.p.xz(), (l.x * l.w).xz(), (l.z * l.d).xz())
    });
}

pub(super) fn buildings(site: &Site, lod: u8, m: &mut Mesh) {
    parcels(site, |lot| {
        let k = lot.seed as usize;
        let glass = OFFICE | GLASS[k % GLASS.len()];
        let accent = LIT | NEON[(k >> 9) % NEON.len()];
        let cladding = PLASTER[(k >> 13) % PLASTER.len()];
        let podium = match site.district {
            District::Core => 3.6 * (3. + ((k >> 11) % 4) as f32),
            District::Retail => 3.6 * (4. + ((k >> 11) % 7) as f32),
            District::Residential => 3.2 * (6. + ((k >> 11) % 13) as f32),
            District::Port => {
                freight(m, lot, lod);
                return;
            }
            _ => return,
        };
        let housing = matches!(site.district, District::Residential);
        let retail = matches!(site.district, District::Retail);
        let base_material = if housing || retail && k % 3 != 0 {
            FLATS | cladding
        } else {
            glass
        };
        let lobby = if housing { 3.2 } else { 3.6 };
        let p = lot.p;
        let x = lot.x * lot.w;
        let z = lot.z * lot.d;
        let roof = p + Y * podium;
        let walls = if k & 8 == 0 {
            BRICK_WALL | 0x965c47
        } else {
            STONE | cladding
        };
        // Frontage modules face the street even when the block is rotated.
        for (f, right, toward_street) in
            [(z, x, true), (-z, -x, false), (x, -z, true), (-x, z, true)]
        {
            let o = p + f;
            let n = f.normalize();
            let u = right.normalize();
            let width = right.length();
            let face = if toward_street || housing {
                base_material
            } else {
                walls
            };
            if lod == 0 {
                panel(m, o + Y * (podium * 0.5), right, Y * (podium * 0.5), face);
                continue;
            }
            panel(
                m,
                o + Y * ((podium + lobby) * 0.5),
                right,
                Y * ((podium - lobby) * 0.5),
                face,
            );
            let shop = if toward_street && (!housing || k % 2 == 0) {
                SHOP | 0x9ababa
            } else {
                walls
            };
            panel(m, o + Y * (lobby * 0.5), right, Y * (lobby * 0.5), shop);
            // Contrast belts and pilasters make corners legible at speed.
            panel(m, o + Y * lobby + n * 0.06, right, Y * 0.23, FRAME);
            panel(
                m,
                o + Y * (podium - 0.26) + n * 0.06,
                right,
                Y * 0.26,
                if housing { STONE | 0xe3d6c4 } else { ALU },
            );
            if lod < 2 || !toward_street {
                continue;
            }
            let front = f == z;
            let long_side = width > 25.;
            for sign in [-1., 1.] {
                m.obb(
                    o + right * sign + Y * podium * 0.5,
                    u * 0.56,
                    Y * podium,
                    n * 0.48,
                    if housing { walls } else { ALU },
                );
            }
            if front || long_side || !housing && width > 9. {
                let label = (k >> 6) + usize::from(!front);
                entrance(m, o, u, n, width, lobby, accent, label);
            } else {
                m.obb(
                    o + n * 0.27 + Y * lobby,
                    right * 1.94,
                    Y * 0.22,
                    n * 0.94,
                    FRAME,
                );
            }
            if !housing && width > 14. {
                let h = lobby + 2.6;
                let blade = o + u * (width - 1.24) + Y * h + n * 0.98;
                m.obb(blade, n * 2.10, Y * 5.4, u * 0.28, FRAME);
                for side in [-1., 1.] {
                    let p = blade + u * side * 0.16;
                    panel(m, p, n * 0.88, Y * 2.51, accent);
                    for (top, len) in [(1.1, 0.4), (0.4, 0.58), (-0.3, 0.23), (-1., 0.52)] {
                        panel(m, p + u * side * 0.015 + Y * top, n * len, Y * 0.185, FRAME);
                    }
                }
            }
            if housing && front {
                balconies(m, o, u, n, width, podium);
            } else if front || long_side {
                let bays = (width / 3.4).floor() as i32;
                for i in -bays..=bays {
                    let off = i as f32 * width / (bays + 1) as f32;
                    if off.abs() < 2. {
                        continue;
                    }
                    let a = o + u * off + n * 0.092;
                    m.obb(a + Y * lobby * 0.5, u * 0.24, Y * lobby, n * 0.32, FRAME);
                    if k & 1 != 0 {
                        m.obb(
                            a + Y * ((lobby + podium) * 0.5),
                            u * 0.32,
                            Y * (podium - lobby),
                            n * 0.47,
                            walls,
                        );
                    }
                }
            }
        }
        panel(m, roof, x, -z, ROOF);
        if matches!(site.district, District::Core) {
            tower(m, lot, lod, podium, glass, accent);
        } else if lod > 0 {
            let stair = roof + z * 0.46 - x * 0.34;
            m.obb(
                stair + Y * 1.45,
                lot.x * 5.,
                Y * 2.9,
                lot.z * 4.,
                SHEET | 0x929798,
            );
            if lod == 2 {
                vents(m, roof + x * 0.48, lot.x, lot.z);
                for side in [-1., 1.] {
                    m.obb(
                        roof + z * side + Y * 0.22,
                        x * 2.,
                        Y * 0.44,
                        lot.z * 0.26,
                        STONE | cladding,
                    );
                }
            }
        }
    });
}
fn panel(m: &mut Mesh, o: Vec3, u: Vec3, v: Vec3, col: u32) {
    m.quad(o - u - v, o + u - v, o + u + v, o - u + v, col);
}

fn vents(m: &mut Mesh, p: Vec3, x: Vec3, z: Vec3) {
    for i in [-1., 1.] {
        let fan = p + x * i * 1.55;
        m.obb(fan + Y * 0.8, x * 2.52, Y * 1.6, z * 4.1, SHEET | 0x99a3a4);
        for j in [-1., 1.] {
            let a = fan + z * j + Y * 1.61;
            m.pipe(a, a + Y * 0.14, 0.82, 0.73, FRAME, 7);
        }
    }
}

// Small single-line type cut from luminous strips. Each bit selects a
// segment rather than allocating an extra atlas or text draw per sign.
fn sign(m: &mut Mesh, word: &str, center: Vec3, x: Vec3, color: u32) {
    let h = Y * 0.78;
    for (i, ch) in word.chars().enumerate() {
        let at = center + x * (i as f32 - (word.len() - 1) as f32 * 0.5) * 1.58;
        let left = at - x * 0.53;
        let right = at + x * 0.53;
        let lines = match ch {
            'A' => 0b1110111,
            'B' => 0b1111100,
            'C' => 0b0111001,
            'D' => 0b1011110,
            'E' => 0b1111001,
            'F' => 0b1110001,
            'G' => 0b0111101,
            'H' => 0b1110110,
            'I' => 0b0000110,
            'L' => 0b0111000,
            'O' => 0b0111111,
            'P' => 0b1110011,
            'S' => 0b1101101,
            'U' => 0b0111110,
            '2' => 0b1011011,
            '7' => 0b0000111,
            _ => 0,
        };
        for (bit, (a, b)) in [
            (left + h, right + h),
            (right + h, right),
            (right, right - h),
            (right - h, left - h),
            (left - h, left),
            (left, left + h),
            (left, right),
        ]
        .into_iter()
        .enumerate()
        {
            if lines & (1 << bit) == 0 {
                continue;
            }
            let side = if (a - b).y == 0. { Y } else { x };
            panel(m, (a + b) * 0.5, (b - a) * 0.48, side * 0.077, color);
        }
        if matches!(ch, 'N' | 'X' | 'V' | 'M') {
            let middle = if ch == 'N' {
                right - h
            } else if ch == 'X' {
                right - h
            } else if ch == 'V' {
                at - h
            } else {
                at
            };
            panel(
                m,
                (left + h + middle) * 0.5,
                (middle - left - h) * 0.5,
                x * 0.085,
                color,
            );
            if ch != 'N' {
                let end = if ch == 'X' { left - h } else { middle };
                panel(
                    m,
                    (right + h + end) * 0.5,
                    (end - right - h) * 0.5,
                    x * 0.085,
                    color,
                );
            }
            if ch == 'N' || ch == 'M' {
                for a in [left, right] {
                    panel(m, a, h, x * 0.075, color);
                }
            }
        }
    }
}
fn entrance(m: &mut Mesh, o: Vec3, u: Vec3, n: Vec3, w: f32, h: f32, accent: u32, label: usize) {
    let store = [
        "NOVA", "CAFE", "LUX", "OIL", "VELO", "SOLA", "HUB", "FOOD", "PIXA", "OCEAN", "MUSE", "BOX",
    ];
    let word = store[label % store.len()];
    // Portal, double doors and inset panels.
    m.obb(
        o + n * 0.105 + Y * 1.46,
        u * 3.56,
        Y * 2.92,
        n * 0.27,
        FRAME,
    );
    for s in [-1., 1.] {
        let door = o + u * s * 0.825 + n * 0.27;
        panel(m, door + Y * 1.4, u * 0.77, Y * 1.37, SHOP | 0x324551);
        m.obb(
            door - u * s * 0.59 + Y * 1.22 + n * 0.12,
            u * 0.069,
            Y * 0.97,
            n * 0.08,
            ALU,
        );
        m.obb(
            door + u * s * 1.16 + Y * 1.55,
            u * 0.15,
            Y * 3.1,
            n * 0.51,
            STONE | 0xd5ccb6,
        );
    }
    let canopy = o + Y * h + n * 0.85;
    let span = w.min(8. + (label % 6) as f32);
    m.obb(canopy, u * (span * 1.9), Y * 0.39, n * 1.93, FRAME);
    panel(m, canopy + n * 0.986, u * span * 0.935, Y * 0.048, accent);
    let board = o + Y * (h + 1.37) + n * 0.23;
    m.obb(
        board,
        u * (word.len() as f32 * 1.58 + 1.62),
        Y * 2.25,
        n * 0.51,
        METAL | 0x161e2a,
    );
    sign(m, word, board + n * 0.301, u, accent);
}
fn balconies(m: &mut Mesh, o: Vec3, u: Vec3, n: Vec3, width: f32, height: f32) {
    let span = (width * 0.32).min(5.4);
    for s in [-1., 1.] {
        let root = o + s * u * width * 0.62;
        // Recessed stack, with a parapet, underside and cap on each deck.
        let side = u * span * 2.;
        let levels = (height / 3.2).round() as i32;
        m.obb(
            root + s * u * span + Y * (height + 3.2) * 0.5 + n * 0.76,
            u * 0.24,
            Y * (height - 3.2),
            n * 1.63,
            STONE | 0xcec4b8,
        );
        for floor in 1..levels {
            let a = root + Y * (3.2 * floor as f32);
            m.obb(a + n * 0.76, side, Y * 0.21, n * 1.62, STONE | 0xddd7c9);
            panel(
                m,
                a + n * 1.51 + Y * 0.58,
                side * 0.5,
                Y * 0.47,
                METAL | 0x597579,
            );
            panel(m, a + n * 1.54 + Y * 1.07, side * 0.5, Y * 0.047, FRAME);
        }
    }
}
// Feature towers use tapered, elliptical, split or terraced crowns. Tiers
// and offsets are identical across LODs. Only tessellation and trims change.
fn tower(m: &mut Mesh, l: Lot, lod: u8, base: f32, glass: u32, accent: u32) {
    let mut rng = Rng(l.seed | 1);
    let style = if l.beacon { 4 } else { (l.seed >> 5) % 6 };
    let height = if l.beacon {
        317.
    } else {
        rng.range(102., 245.)
    };
    let cap = if l.beacon { LIT | 0xffbc72 } else { accent };
    let spine = if style == 4 || style == 3 {
        METAL | 0xc89a63
    } else {
        ALU
    };
    let origin = l.p + l.x * rng.range(-7., 7.);
    let w = l.w * rng.range(0.53, 0.79);
    let d = l.d * 0.89;
    let round = style == 1 || style == 4;
    let count = if round {
        if lod == 0 {
            8
        } else {
            16
        }
    } else {
        4
    };
    let tiers = match style {
        2 => 3,
        3 => 2,
        4 => 3,
        _ => 1,
    };
    let mut top = origin;
    for tier in 0..tiers {
        let t = tier as f32 / tiers as f32;
        let t1 = (tier + 1) as f32 / tiers as f32;
        let low = base + (height - base) * t;
        let high = base + (height - base) * t1;
        let shape = |i: i32, upper: bool| {
            let j = i % count;
            let angle = TAU * j as f32 / count as f32;
            let (x, z) = if round {
                (angle.sin(), angle.cos())
            } else {
                [(-1., 1.), (1., 1.), (1., -1.), (-1., -1.)][j as usize]
            };
            let scale = match style {
                1 if upper => 0.83,
                2 => 1. - t * 0.55,
                3 => 1. - t * 0.87,
                4 => 1. - (if upper { t1 } else { t }) * 0.59,
                5 if upper => 0.73,
                _ => 1.,
            };
            let offset = if style == 3 { w * (1. - scale) } else { 0. };
            let roof = if upper {
                high + if style == 5 { z * 12. } else { 0. }
            } else {
                low
            };
            origin + l.x * (x * w * scale + offset) + l.z * (z * d * scale) + Y * roof
        };
        top = if style == 3 {
            origin + l.x * w * t * 0.87 + Y * high
        } else {
            origin + Y * high
        };
        for i in 0..count {
            let a = shape(i, false);
            let b = shape(i + 1, false);
            let c = shape(i + 1, true);
            let d = shape(i, true);
            m.quad(a, b, c, d, glass);
            if round {
                m.tri(top, d, c, ROOF);
            }
            let normal = (b - a).cross(d - a).normalize();
            if lod == 0 {
                continue;
            }
            let u = (b - a).normalize();
            if !round || i % 2 == 0 {
                let outward = normal * 0.30;
                let axis = (d - a).normalize();
                m.obb(
                    (d + a) * 0.5 + outward,
                    u * 0.81,
                    axis * a.distance(d),
                    normal * 0.95,
                    spine,
                );
                if lod == 2 {
                    panel(
                        m,
                        (d + a) * 0.5 + normal * 0.801,
                        u * 0.095,
                        (d - a) * 0.5,
                        cap,
                    );
                }
            }
            let divisions = if lod == 2 {
                ((high - low) / 26.).ceil() as usize
            } else {
                1
            };
            for j in 1..=divisions {
                let h = j as f32 / divisions as f32;
                let l = a.lerp(d, h) + normal * 0.21;
                let r = b.lerp(c, h) + normal * 0.21;
                let p = (l + r) * 0.5;
                panel(m, p - Y * 0.75, (r - l) * 0.5, Y * 0.75, FRAME);
                panel(
                    m,
                    p - Y * 0.29 + normal * 0.045,
                    (r - l) * 0.5,
                    Y * 0.19,
                    if j == divisions { cap } else { spine },
                );
            }
            if lod == 2 && !round && i % 2 == 0 && (style == 0 || style == 5) {
                for j in 0..4 {
                    let t = j as f32 / 4.;
                    let axes = (
                        a.lerp(d, t),
                        b.lerp(c, t),
                        a.lerp(d, t + 0.25),
                        b.lerp(c, t + 0.25),
                    );
                    for (from, to, k) in [(axes.0, axes.3, 0.42), (axes.1, axes.2, 0.68)] {
                        let dir = to - from;
                        m.obb(
                            (to + from) * 0.5 + normal * k,
                            dir,
                            normal.cross(dir).normalize() * 0.85,
                            normal * 0.32,
                            spine,
                        );
                    }
                }
            }
        }
        if !round {
            m.quad(
                shape(0, true),
                shape(1, true),
                shape(2, true),
                shape(3, true),
                ROOF,
            );
        }
    }
    if l.beacon || style == 2 || style == 4 {
        let antenna = top + Y * if l.beacon { 49. } else { 23. };
        m.pipe(
            top,
            antenna,
            if l.beacon { 3.2 } else { 1.16 },
            0.24,
            spine,
            if lod == 0 { 4 } else { 9 },
        );
        if lod > 0 {
            m.block(antenna, Vec3::splat(1.72), LIT | 0xff362b);
            m.obb(top + Y * 3., l.x * 9., Y * 6., l.z * 6., FRAME);
        }
    } else if lod > 0 && style != 5 {
        m.obb(top + Y * 3.5, l.x * 15., Y * 7., l.z * 8., SHEET | 0x60717a);
        if lod == 2 {
            vents(m, top + l.x * 13., l.x, l.z);
        }
    }
}

fn freight(m: &mut Mesh, l: Lot, lod: u8) {
    let p = l.p;
    let x = l.x * l.w;
    let z = l.z * l.d;
    let col = if l.seed % 3 == 0 {
        BRICK_WALL | 0x95513c
    } else {
        SHEET | 0x789099
    };
    let lift = Y * (8. + (l.seed % 7) as f32);
    let ridge = lift + Y * 4.;
    for sign in [-1., 1.] {
        let a = p + x * sign;
        panel(m, a + lift * 0.5, z * sign, lift * 0.5, col);
        m.tri(a + lift - z, a + lift + z, a + ridge, col);
        let front = p + z * sign;
        panel(m, front + lift * 0.5, x * sign, lift * 0.5, col);
        m.quad(
            front + lift - x,
            front + lift + x,
            p + ridge + x,
            p + ridge - x,
            ROOF,
        );
        if lod == 0 {
            continue;
        }
        let n = l.z * sign;
        panel(
            m,
            front + lift - Y * 0.57 + n * 0.08,
            x,
            Y * 0.48,
            METAL | 0xd56734,
        );
        let bays = (l.w / 5.).floor() as i32;
        for i in 0..bays {
            let door = front + x * ((i as f32 + 0.5) * 2. / bays as f32 - 1.);
            panel(
                m,
                door + n * 0.095 + Y * 2.7,
                l.x * 3.4,
                Y * 2.7,
                SHEET | 0x2e414d,
            );
            if lod == 2 {
                m.obb(
                    door + Y * 5.55 + n * 0.92,
                    l.x * 7.46,
                    Y * 0.25,
                    n * 2.12,
                    FRAME,
                );
                panel(
                    m,
                    door + Y * 5.55 + n * 2.015,
                    l.x * 1.65,
                    Y * 0.082,
                    LIT | 0xffc279,
                );
                for s in [-1., 1.] {
                    m.obb(
                        door + l.x * (s * 3.49) + Y * 2.66 + n * 0.13,
                        l.x * 0.25,
                        Y * 5.32,
                        n * 0.42,
                        METAL | 0xf2a840,
                    );
                }
            }
        }
    }
    if l.seed % 3 != 0 {
        for k in 0..2 {
            let a = p + x * 0.69 + l.x * (k as f32 * 4. - 2.) + lift;
            let b = a + Y * (17. + (l.seed % 23) as f32);
            m.pipe(a, b, 1.72, 1.11, FRAME, if lod == 0 { 5 } else { 10 });
            if lod > 0 {
                for j in 0..3 {
                    let o = b - Y * (1. + j as f32 * 3.2);
                    m.pipe(o, o - Y * 1.47, 1.34, 1.43, METAL | 0xf4ad7f, 9);
                }
                m.block(b, Vec3::splat(0.62), LIT | 0xff4131);
            }
        }
    }
}
