use crate::{min_menu, road::*, Game};
use glam::{vec2, Vec2, Vec3Swizzles};
use std::f32::consts::TAU;
type Color = u32;
const WHITE: u32 = 0xfff9fafb;
const SOFT: u32 = 0xdde3ebe9;
const INK: u32 = 0x970c141c;
const ORANGE: u32 = 0xffff612d;
const ACCENT: u32 = 0xffffbf70;
const OUTLINE: u32 = 0x87e3ebeb;
const GLYPHS: &str =
    "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ .-/+°%:АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ×";
const WIDTHS: &[u8] = include_bytes!("../assets/widths.bin");
#[repr(C)]
#[derive(Clone, Copy)]
pub struct UiVertex {
    pos: [f32; 2],
    uv: [f32; 2],
    col: [u8; 4],
}
#[derive(Default)]
pub struct Hud(pub Vec<UiVertex>);
fn vertex(p: Vec2, uv: Vec2, c: u32) -> UiVertex {
    UiVertex {
        pos: p.to_array(),
        uv: uv.to_array(),
        col: [(c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8],
    }
}
impl Hud {
    fn tri(&mut self, p: Vec2, q: Vec2, r: Vec2, c: Color) {
        self.0.extend([p, q, r].map(|v| vertex(v, Vec2::NEG_X, c)));
    }
    fn quad(&mut self, p: Vec2, q: Vec2, r: Vec2, s: Vec2, c: Color) {
        self.tri(p, q, r, c);
        self.tri(p, r, s, c);
    }
    fn rect(&mut self, p: Vec2, s: Vec2, c: Color) {
        let x = vec2(s.x * 0.5, 0.);
        let y = vec2(0., s.y * 0.5);
        self.quad(p - x - y, p + x - y, p + x + y, p - x + y, c);
    }
    fn line(&mut self, p: Vec2, q: Vec2, w: f32, c: Color) {
        let u = (q - p).normalize_or_zero() * w * 0.5;
        let n = right(u);
        self.quad(p - n - u, p + n - u, q + n + u, q - n + u, c);
    }
    fn arc(&mut self, p: Vec2, r: f32, t: f32, start: f32, span: f32, col: Color) {
        let count = (r * span.abs() * 0.28).clamp(6., 96.) as i32;
        for i in 0..count {
            let u = forward(start + i as f32 * span / count as f32);
            let v = forward(start + (i + 1) as f32 * span / count as f32);
            self.quad(p + u * r, p + v * r, p + v * (r - t), p + u * (r - t), col);
        }
    }
    fn disk(&mut self, p: Vec2, r: f32, c: u32) {
        self.arc(p, r, r, 0., TAU, c);
    }
    fn pill(&mut self, p: Vec2, w: f32, h: f32, c: u32) {
        let d = (w - h) * 0.5;
        self.rect(p, vec2(2. * d, h), c);
        self.arc(p + Vec2::X * d, h * 0.5, h * 0.5, 0., TAU * 0.5, c);
        self.arc(p - Vec2::X * d, h * 0.5, h * 0.5, TAU * 0.5, TAU * 0.5, c);
    }
    fn text(&mut self, s: &str, p: Vec2, size: f32, c: Color, ital: bool, tracking: f32) {
        let id = |ch| GLYPHS.chars().position(|x| x == ch).unwrap_or(36);
        let k = size / 47.;
        let advance = |i: usize| WIDTHS[i] as f32 * k + tracking;
        let len = s.chars().map(|ch| advance(id(ch))).sum::<f32>() - tracking;
        let mut x = p.x - len * 0.5;
        for ch in s.chars() {
            let i = id(ch);
            if ch != ' ' {
                let glyph = vec2((i % 16) as f32, (i / 16) as f32) * 64.;
                let v = |a: f32, b: f32| {
                    let uv = (glyph + vec2(a, b)) / vec2(1024., 384.);
                    let skew = if ital { (32. - b) * 0.187 } else { 0. };
                    vertex(vec2(x + (a - 6. + skew) * k, p.y + (b - 32.) * k), uv, c)
                };
                self.0.extend([
                    v(1., 1.),
                    v(63., 1.),
                    v(63., 63.),
                    v(1., 1.),
                    v(63., 63.),
                    v(1., 63.),
                ]);
            }
            x += advance(i);
        }
    }
    fn label(&mut self, s: &str, p: Vec2, size: f32, c: u32) {
        self.text(s, p, size, c, false, 1.1)
    }
    fn map(&mut self, g: &Game) {
        let center = vec2(117., 114.);
        self.disk(center, 83., 0xba101b24);
        self.arc(center, 83., 1.8, 0., TAU, 0x98ffffff);
        let f = forward(g.car.yaw);
        let s = right(f);
        let local = |p: Vec2| {
            let d = p - g.car.pos;
            vec2(d.dot(s), -d.dot(f)) * 0.50
        };
        for route in &g.world.paths {
            for pair in route.windows(2).step_by(2).enumerate() {
                let i = pair.0 * 2;
                let a = local(route[i].xz());
                let b = local(route[(i + 2).min(route.len() - 1)].xz());
                if a.length_squared() > 76. * 76. || b.length_squared() > 76. * 76. {
                    continue;
                }
                self.line(center + a, center + b, 5., 0xffd9e1e3);
            }
        }
        let pad = local(PLAZA);
        if pad.length() < 66. {
            self.disk(center + pad, 7.9, ORANGE);
            self.arc(center + pad, 11., 1.4, 0., TAU, ACCENT);
        }
        for i in 0..36 {
            let u = forward(i as f32 * TAU / 36.);
            self.line(
                center + u * 78.,
                center + u * if i % 9 == 0 { 72. } else { 76. },
                1.4,
                OUTLINE,
            );
        }
        let p = center;
        self.tri(
            p - vec2(0., 15.),
            p + vec2(11., 11.),
            p + vec2(-11., 11.),
            ORANGE,
        );
        self.tri(
            p + vec2(0., 5.),
            p + vec2(11., 11.),
            p + vec2(-11., 11.),
            0xff15212d,
        );
        self.line(p - vec2(0., 14.), p + vec2(10., 10.), 1.6, WHITE);
        self.line(p - vec2(0., 14.), p + vec2(-10., 10.), 1.6, WHITE);
    }
    fn button(&mut self, p: Vec2, r: f32, on: bool) {
        self.disk(p, r, if on { 0xe5ff5526 } else { INK });
        self.arc(p, r, 1.8, 0., TAU, if on { WHITE } else { OUTLINE });
    }
    fn route_map(&mut self, g: &Game) {
        let mid = g.layout * 0.5;
        let origin = mid + vec2(172., 1.);
        let project = |p: Vec2| origin + p * 0.928;
        self.rect(mid, g.layout, 0xff123549);
        let left = mid.x - 135.;
        let bank = |z: f32| {
            let mut x = 274.;
            while x > 110. && g.world.terrain(vec2(x, z)) <= 0. {
                x -= 2.;
            }
            project(vec2(x, z))
        };
        let mut a = bank(-368.);
        for i in -45..=46 {
            let b = bank(i as f32 * 8.);
            self.quad(vec2(left, a.y), a, b, vec2(left, b.y), 0xff273f3e);
            for t in [8., 20., 38.] {
                self.line(a + vec2(t, 0.), b + vec2(t, 0.), 1.1, 0x326de0e1);
            }
            self.line(a, b, 2.5, 0xff56aaa4);
            a = b;
        }
        let island = project(vec2(307., -35.));
        self.disk(island, 19., 0xff35615d);
        self.arc(island, 22., 1.2, 0., TAU, 0xaa78e2d2);
        self.disk(island, 4., ACCENT);
        for j in -6..=6 {
            let t = j as f32 * 52.;
            self.line(
                origin + vec2(t, -337.),
                origin + vec2(t, 337.),
                0.85,
                0x12ffffff,
            );
            self.line(
                vec2(left, origin.y + t),
                vec2(g.layout.x, origin.y + t),
                0.85,
                0x12ffffff,
            );
        }
        for (peak, size) in [
            (vec2(-104., -49.), vec2(14.4, 20.)),
            (vec2(57., 88.), vec2(9.3, 14.)),
            (vec2(-107., 217.), vec2(10.3, 7.)),
        ] {
            for r in 1..11 {
                let at = |i: i32| {
                    let a = i as f32 / 64. * TAU;
                    let d = (1. + 0.11 * (a * 3.).sin() + 0.065 * (a * 7.).cos()) * r as f32;
                    project(peak + forward(a) * size * d)
                };
                for j in 0..64 {
                    self.line(at(j), at(j + 1), 0.96, 0x224ec292);
                }
            }
        }
        let north = vec2(g.layout.x - 60., 66.);
        self.label("N", north - vec2(0., 21.), 15., WHITE);
        self.tri(
            north - vec2(0., 5.),
            north + vec2(7., 13.),
            north + vec2(-7., 13.),
            WHITE,
        );
        let scale = vec2(g.layout.x - 99., g.layout.y - 43.);
        self.line(scale - vec2(46.4, 0.), scale + vec2(46.4, 0.), 2., WHITE);
        self.label("100 М", scale - vec2(0., 17.), 13., WHITE);
        self.rect(vec2(left * 0.5, mid.y), vec2(left, g.layout.y), 0xff101d27);
        let pad = project(PLAZA);
        self.disk(pad, 43., 0xff405a5d);
        for (i, route) in g.world.paths.iter().enumerate() {
            let mut a = project(route[0].xz());
            for p in route.iter().skip(1).step_by(2) {
                let b = project(p.xz());
                self.line(
                    a,
                    b,
                    if i == 0 { 5. } else { 3.2 },
                    if i == 0 { 0xffe5e7db } else { 0xff88aeb4 },
                );
                a = b;
            }
        }
        let c = mid - vec2(325., 0.);
        self.text("COSTA LUCE", c - vec2(0., 235.), 38., WHITE, true, -0.7);
        self.label("БЫСТРЫЙ ПЕРЕЕЗД", c - vec2(0., 173.), 15., ACCENT);
        for (i, name) in ["ПОБЕРЕЖЬЕ", "ДРИФТ-ПАРК", "ПЕРЕВАЛ"].iter().enumerate()
        {
            let p = c + vec2(0., -80. + i as f32 * 86.);
            self.pill(p, 303., 65., 0xff263947);
            self.disk(p - vec2(117., 0.), 22., ORANGE);
            let num = (i + 1).to_string();
            self.text(&num, p - vec2(117., 0.), 19., WHITE, true, 0.);
            self.label(name, p + vec2(16., 0.), 18., WHITE);
            let mut pin = project(crate::PINS[i]);
            if pin.distance(project(g.car.pos)) < 33. {
                let q = pin;
                pin.x -= 42.;
                self.line(q, pin, 1.5, ORANGE);
            }
            self.disk(pin, 20., 0xff101a1e);
            self.disk(pin, 16., ORANGE);
            self.text(&num, pin, 18., WHITE, true, 0.);
        }
        let p = project(g.car.pos);
        let d = forward(g.car.yaw);
        let r = right(d);
        self.tri(
            p + d * 20.,
            p - d * 12. + r * 13.,
            p - d * 12. - r * 13.,
            0xff10202b,
        );
        self.tri(
            p + d * 16.,
            p - d * 9. + r * 9.,
            p - d * 9. - r * 9.,
            0xff61e2ed,
        );
        self.pill(c + vec2(0., 235.), 303., 61., WHITE);
        self.label("ЗА РУЛЬ", c + vec2(0., 235.), 18., 0xff192630);
    }
    fn menu(&mut self, g: &Game, res: (i32, i32)) {
        let center = g.layout * 0.5;
        self.rect(center, g.layout, 0xbc080f19);
        let w = min_menu(g.layout.x);
        self.text("V E Y R A", center - vec2(0., 275.), 37., WHITE, true, 2.);
        self.label("HURACAN BLACK PANTHER", center - vec2(0., 222.), 16., ACCENT);
        self.label("МОДЕЛЬ: SDC PERFORMANCE / CC BY 4.0", center - vec2(0., 194.), 13., SOFT);
        let mode = ["ЭКО", "БАЛАНС", "УЛЬТРА"][g.quality as usize];
        let gfx = format!("ГРАФИКА   /   {mode}");
        for (i, s) in [
            "ПРОДОЛЖИТЬ",
            "НА ПЛОЩАДКУ ДЛЯ ДРИФТА",
            if g.world.wet {
                "ВЕЧЕР  /  ПОСЛЕ ДОЖДЯ"
            } else {
                "УТРО  /  СУХАЯ ДОРОГА"
            },
            &gfx,
            if g.muted {
                "ЗВУК   /   ВЫКЛ"
            } else {
                "ЗВУК   /   ВКЛ"
            },
            if g.stats {
                "ПОКАЗАТЕЛИ   /   ВКЛ"
            } else {
                "ПОКАЗАТЕЛИ   /   ВЫКЛ"
            },
            if g.vibration {
                "ВИБРАЦИЯ   /   ВКЛ"
            } else {
                "ВИБРАЦИЯ   /   ВЫКЛ"
            },
        ]
        .iter()
        .enumerate()
        {
            let p = center + vec2(0., -137. + 66. * i as f32);
            self.pill(p, w, 55., if i == 0 { 0xffed4b21 } else { 0xb32d3a46 });
            self.label(s, p, 20., WHITE);
        }
        self.label(
            &format!(
                "ЛУЧШИЙ ЗАНОС   {:.0}     /     {} × {}",
                g.best, res.0, res.1
            ),
            center + vec2(0., 311.),
            16.,
            SOFT,
        );
        self.label(
            "УДЕРЖИВАЙ ТОРМОЗ ДЛЯ ЗАДНЕГО ХОДА",
            center + vec2(0., 338.),
            13.,
            SOFT,
        );
    }
    pub fn draw(&mut self, g: &Game, res: (i32, i32)) {
        self.0.clear();
        if g.map_open {
            self.route_map(g);
            return;
        }
        if g.paused {
            self.menu(g, res);
            return;
        }
        let (w, h) = (g.layout.x, g.layout.y);
        self.map(g);
        let p = vec2(w - 74., 67.);
        self.button(p, 34., false);
        for s in [-1., 1.] {
            self.rect(p + vec2(s * 6., 0.), vec2(5.6, 24.), WHITE);
        }
        let p = vec2(w - 164., 67.);
        self.button(p, 34., false);
        self.rect(p, vec2(30., 21.), WHITE);
        self.rect(p - vec2(0., 11.), vec2(13., 6.), WHITE);
        self.disk(p, 7.3, 0xff172431);
        self.disk(p, 4.55, WHITE);
        let p = vec2(w - 254., 67.);
        self.button(p, 34., false);
        self.arc(p, 15., 3.6, -0.75, 5.08, WHITE);
        self.tri(
            p + vec2(-15., -5.),
            p + vec2(-14., -19.),
            p + vec2(-2., -8.),
            WHITE,
        );
        for s in [-1., 1.] {
            let p = vec2(178. + s * 71., h - 116.);
            self.button(p, 60., g.input.steer * s > 0.);
            for j in [-1., 1.] {
                self.line(p + vec2(s * 9., 0.), p + vec2(-s * 9., j * 19.), 5.7, WHITE);
            }
        }
        let p = vec2(w - 91., h - 143.);
        let gas = g.input.gas > 0.;
        // Tall accelerator and short brake, independent hit zones for two thumbs.
        self.rect(p, vec2(112., 76.), if gas { ORANGE } else { INK });
        for s in [-1., 1.] {
            let o = p + vec2(0., s * 38.);
            self.arc(
                o,
                56.,
                56.,
                s * TAU * 0.25,
                TAU * 0.5,
                if gas { ORANGE } else { INK },
            );
            self.arc(o, 56., 1.8, s * TAU * 0.25, TAU * 0.5, OUTLINE);
            self.line(
                p + vec2(55. * s, -38.),
                p + vec2(55. * s, 38.),
                1.8,
                OUTLINE,
            );
        }
        for i in -2..=2 {
            self.pill(vec2(p.x + i as f32 * 10., p.y), 5., 5., WHITE);
            self.rect(
                p + vec2(i as f32 * 10., 0.),
                vec2(4.7, 62. - (i as f32).abs() * 5.),
                WHITE,
            );
        }
        let p = vec2(w - 231., h - 110.);
        self.button(p, 57., g.input.brake > 0.);
        for j in [-1., 0., 1.] {
            self.pill(p + vec2(0., j * 12.), 51. - j.abs() * 5., 5.4, WHITE);
        }
        let p = vec2(w - 231., h - 263.);
        self.button(p, 45., g.input.hand);
        for s in [-1., 1.] {
            self.arc(p, 24., 3., s * TAU * 0.25 - 0.82, 1.64, WHITE);
        }
        self.arc(p, 17.6, 2.7, 0., TAU, WHITE);
        self.rect(p - vec2(0., 3.), vec2(3.6, 11.), WHITE);
        self.disk(p + vec2(0., 6.9), 2.28, WHITE);
        let main = if g.camera == 2 {
            let x = 0.029 * g.motion.accel.x + 0.54 * g.orbit.clamp(-1.12, 1.12);
            let y = 0.013 * g.motion.accel.y + 0.38 * g.look_up;
            vec2(w * 0.5 - h * x, h * (0.859 + y))
        } else {
            vec2(w * 0.5, h - 121.)
        };
        let speed = format!("{:.0}", g.car.speed() * 3.6);
        let gear = if g.car.reverse {
            "R".to_string()
        } else {
            (g.car.gear + 1).to_string()
        };
        if g.camera == 2 {
            let scale = h / 720.;
            self.text(
                &speed,
                main - vec2(12., 0.) * scale,
                51. * scale,
                WHITE,
                true,
                -1.5,
            );
            let gear_pos = main + vec2(57., -12.) * scale;
            self.disk(gear_pos, 13. * scale, ORANGE);
            self.text(&gear, gear_pos, 17. * scale, WHITE, true, 0.);
            self.text(
                "КМ/Ч",
                main + vec2(57., 14.) * scale,
                12. * scale,
                SOFT,
                true,
                0.,
            );
            self.text(
                &format!("{:.0} RPM", g.car.rpm),
                main + vec2(0., 31.) * scale,
                13. * scale,
                SOFT,
                false,
                0.8,
            );
        } else {
            self.text(&speed, main + vec2(-14., 2.), 74., 0x8006080d, true, -3.);
            self.text(&speed, main - vec2(14., 0.), 74., WHITE, true, -3.);
            let x = main.x + speed.len() as f32 * 21. + 11.;
            self.disk(vec2(x, main.y - 16.), 15., ORANGE);
            self.text(&gear, vec2(x, main.y - 16.), 20., WHITE, true, 0.);
            self.text("КМ/Ч", vec2(x + 2., main.y + 16.), 14., WHITE, true, 0.);
            for i in 0..32 {
                let j = i as f32;
                let t = j / 32.;
                let p = vec2(main.x + (j - 15.5) * 7., h - 76.);
                let col = if t < g.car.rpm / 8200. {
                    if i >= 25 {
                        ORANGE
                    } else {
                        WHITE
                    }
                } else if i >= 28 {
                    0x96f44d2a
                } else {
                    0x65c3cbd1
                };
                self.line(p, p + vec2(1.35, -4.4 - t * 3.), 2.94, col);
            }
        }
        let mode = vec2(w * 0.5, h - 37.);
        self.pill(
            mode,
            153.,
            37.,
            if g.drift { 0xdded4c20 } else { 0xc216202b },
        );
        self.text(
            if g.drift { "DRIFT" } else { "SPORT" },
            mode,
            17.,
            WHITE,
            true,
            2.,
        );
        if g.combo >= 1. {
            let p = vec2(w * 0.5, 79.);
            self.pill(p, 270., 53., 0xba111b24);
            self.text(
                &format!("DRIFT   {:.0}°    +{:.0}", g.angle, g.combo),
                p,
                22.,
                ACCENT,
                true,
                1.,
            );
        }
        if g.stats {
            self.pill(vec2(366., 62.), 283., 44., INK);
            self.label(
                &format!("{:.0} FPS  /  {} × {}", g.fps, res.0, res.1),
                vec2(366., 62.),
                16.,
                WHITE,
            );
        }
    }
}
