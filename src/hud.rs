use crate::{controls, min_menu, road::*, Game};
use glam::{vec2, Mat2, Vec2, Vec3Swizzles};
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
        let garage=local(crate::garage::PIN);
        if garage.length()<66. {self.disk(center+garage,8.,ACCENT);self.rect(center+garage,vec2(9.,7.),0xff172431);}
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
    // Wheel stays transparent in the open sectors so the road is still visible.
    // Rotate the actual wheel artwork, not the touch target.
    fn steering_wheel(&mut self, p: Vec2, steer: f32) {
        let angle = steer.clamp(-1., 1.) * controls::WHEEL_THROW;
        let rotate = Mat2::from_angle(angle);
        let at = |x: f32, y: f32| p + rotate * vec2(x, y);
        let rim = 0xc9101a24;
        let metal = 0xb3a6b4bd;
        let grip = 0xd51d2b36;
        self.arc(p, 109., 2.4, 0., TAU, 0x5de1eaed);
        self.arc(p, 105., 25., 0., TAU, rim);
        self.arc(p, 104., 2., 0., TAU, 0xc8c5d0d4);
        self.arc(p, 82., 1.5, 0., TAU, 0x8f7d8c97);
        for side in [-1., 1.] {
            let a = angle + side * TAU * 0.25;
            self.arc(p, 102., 20., a - 0.53, 1.06, grip);
            // Grip stitching follows the wheel as it turns.
            for i in -4..=4 {
                let d = forward(a + i as f32 * 0.105);
                self.line(p + d * 87., p + d * 91., 1.25, 0x909aa8af);
            }
            self.quad(
                at(side * 23., -13.),
                at(side * 86., -16.),
                at(side * 86., 8.),
                at(side * 22., 16.),
                rim,
            );
            self.line(at(side * 37., -7.), at(side * 77., -9.), 2.1, metal);
        }
        self.quad(
            at(-19., 19.),
            at(19., 19.),
            at(11., 86.),
            at(-11., 86.),
            rim,
        );
        self.line(at(-6., 44.), at(-4., 76.), 1.7, metal);
        self.line(at(6., 44.), at(4., 76.), 1.7, metal);
        self.disk(p, 38., 0xe80f1d28);
        self.arc(p, 38., 1.8, 0., TAU, OUTLINE);
        self.arc(p, 32., 1., 0., TAU, 0x6f9eabb3);
        // Small V badge: vector, rather than a text label that rotates out of focus.
        self.line(at(-11., -7.), at(0., 10.), 3.3, WHITE);
        self.line(at(0., 10.), at(11., -7.), 3.3, WHITE);
        // Neutral index (12 o'clock) plus stationary zero-reference marker.
        self.arc(p, 106., 26., angle - 0.050, 0.10, ACCENT);
        self.tri(
            p - vec2(4., 113.),
            p - vec2(-4., 113.),
            p - vec2(0., 108.),
            WHITE,
        );
    }
    // Draw a solid proportion from the bottom up, clipped to a convex pedal
    // silhouette. This avoids rectangular fill leaking outside the rounded rim.
    fn analog_fill(&mut self, outline: &[Vec2], cut: f32, color: Color) {
        let mut clipped = Vec::with_capacity(outline.len() + 2);
        for i in 0..outline.len() {
            let a = outline[i];
            let b = outline[(i + 1) % outline.len()];
            let ai = a.y >= cut;
            let bi = b.y >= cut;
            if ai {
                clipped.push(a);
            }
            if ai != bi {
                clipped.push(a.lerp(b, (cut - a.y) / (b.y - a.y)));
            }
        }
        for i in 1..clipped.len().saturating_sub(1) {
            self.tri(clipped[0], clipped[i], clipped[i + 1], color);
        }
    }
    fn accelerator(&mut self, p: Vec2, gas: f32) {
        let gas = gas.clamp(0., 1.);
        let r = 56.;
        let d = 38.;
        // Vertical capsule; preserve the previous footprint and hit target.
        let mut outline = Vec::with_capacity(66);
        for i in 0..=32 {
            let a = -TAU * 0.25 + i as f32 * TAU / 64.;
            outline.push(p - vec2(0., d) + forward(a) * r);
        }
        for i in 0..=32 {
            let a = TAU * 0.25 + i as f32 * TAU / 64.;
            outline.push(p + vec2(0., d) + forward(a) * r);
        }
        for i in 1..outline.len() - 1 {
            self.tri(outline[0], outline[i], outline[i + 1], INK);
        }
        if gas > 0. {
            self.analog_fill(&outline, p.y + 94. - gas * 188., 0xd7f96c31);
        }
        for i in 0..outline.len() {
            self.line(outline[i], outline[(i + 1) % outline.len()], 1.75, OUTLINE);
        }
        for i in -2..=2 {
            let h = 55. - (i as f32).abs() * 5.;
            self.pill(p + vec2(i as f32 * 10., -12.), 4.6, 4.6, WHITE);
            self.rect(p + vec2(i as f32 * 10., -12.), vec2(4.4, h), WHITE);
        }
        self.label(
            &format!("{:.0}%", gas * 100.),
            p + vec2(0., 53.),
            17.,
            WHITE,
        );
    }
    fn brake_pedal(&mut self, p: Vec2, brake: f32) {
        let brake = brake.clamp(0., 1.);
        self.disk(p, 57., INK);
        if brake > 0. {
            let outline: Vec<_> = (0..64)
                .map(|i| p + forward(i as f32 * TAU / 64.) * 57.)
                .collect();
            self.analog_fill(&outline, p.y + 57. - brake * 114., 0xd7ff512f);
        }
        self.arc(p, 57., 1.8, 0., TAU, OUTLINE);
        for j in [-1., 0., 1.] {
            self.pill(p + vec2(0., j * 10. - 10.), 51. - j.abs() * 5., 5.4, WHITE);
        }
        self.label(
            &format!("{:.0}%", brake * 100.),
            p + vec2(0., 29.),
            17.,
            WHITE,
        );
    }
    fn controls_menu(&mut self, g: &Game) {
        let center = g.layout * 0.5;
        self.rect(center, g.layout, 0xe008111a);
        let w = min_menu(g.layout.x);
        self.label("VEYRA / НАСТРОЙКИ", center - vec2(0., 280.), 14., ACCENT);
        self.text("УПРАВЛЕНИЕ", center - vec2(0., 236.), 35., WHITE, true, 0.5);
        self.label(
            "НАСТРОЙ ПОД СВОЙ СТИЛЬ ВОЖДЕНИЯ",
            center - vec2(0., 192.),
            16.,
            SOFT,
        );
        for (i, (title, choices, active)) in [
            (
                "РУЛЕВОЕ",
                &["РУЛЬ", "СТРЕЛКИ"][..],
                if g.wheel_controls { 0 } else { 1 },
            ),
            (
                "ПОМОЩНИКИ",
                &["ПОМОЩЬ", "СИМУЛЯЦИЯ"][..],
                if g.assisted_steering { 0 } else { 1 },
            ),
            (
                "ЧУВСТВИТЕЛЬНОСТЬ",
                &["МЯГКАЯ", "СРЕДНЯЯ", "ОСТРАЯ"][..],
                g.steering_sensitivity.min(2),
            ),
        ]
        .iter()
        .enumerate()
        {
            let p = center + vec2(0., -125. + 70. * i as f32);
            self.pill(p, w, 55., 0xe12d3945);
            let left = p.x - w * 0.5;
            let divider = left + w * 0.405;
            self.label(title, vec2((left + divider) * 0.5 + 6., p.y), 15., SOFT);
            let area = w * 0.595 - 14.;
            let slot = area / choices.len() as f32;
            for (j, name) in choices.iter().enumerate() {
                let q = vec2(divider + slot * (j as f32 + 0.5), p.y);
                if j == *active {
                    self.pill(q, slot - 5., 43., 0xffe95829);
                }
                self.text(
                    name,
                    q,
                    16.,
                    if j == *active { WHITE } else { 0xaeedf1ef },
                    false,
                    0.35,
                );
            }
        }
        let hint = center + vec2(0., 83.);
        self.label("ВЫБЕРИ ВАРИАНТ ИЛИ КОСНИСЬ НАЗВАНИЯ", hint, 14., ACCENT);
        self.label(
            "РУЛЬ: КРУТИ ЗА ОБОД ИЛИ ВЕДИ ПАЛЬЦЕМ В ЦЕНТРЕ",
            hint + vec2(0., 32.),
            14.,
            SOFT,
        );
        self.label(
            "ПЕДАЛИ: НАЖМИ ДЛЯ 100% / ПОТЯНИ ВНИЗ ДЛЯ МЕНЬШЕГО УСИЛИЯ",
            hint + vec2(0., 55.),
            13.,
            SOFT,
        );
        self.label(
            "ПОТЯНИ ВВЕРХ ДЛЯ ПОЛНОГО НАЖАТИЯ",
            hint + vec2(0., 77.),
            13.,
            SOFT,
        );
        let back = center + vec2(0., 235.);
        self.pill(back, 306., 61., WHITE);
        self.label("НАЗАД", back, 20., 0xff192630);
    }
    fn route_map(&mut self, g: &Game) {
        let mid=g.layout*0.5;
        let (c, origin, scale)=crate::map_layout(g.layout);
        let project=|p:Vec2|origin+p*scale;
        let left=c.x*2.;
        self.rect(mid,g.layout,0xff123549);
        // Draw the actual connected terrain, not a decorative island marker.
        // Horizontal strips follow the world height field including the channel.
        for z in (-384..408).step_by(6) {
            let mut begin=None;
            for x in (-408..=888).step_by(6) {
                let land=g.world.ground(vec2(x as f32,z as f32))>0.45;
                if land && begin.is_none() {begin=Some(x);}
                if (!land||x==888)&&begin.is_some(){
                    let a=project(vec2(begin.take().unwrap() as f32,z as f32));
                    let b=project(vec2(x as f32,z as f32+6.));
                    self.rect((a+b)*0.5,(b-a).max(Vec2::splat(1.)),0xff355854);
                }
            }
        }
        // Subtle map grid within the chart area.
        for x in (-400..=800).step_by(100) {
            self.line(project(vec2(x as f32,-370.)),project(vec2(x as f32,370.)),0.75,0x12ffffff);
        }
        for z in (-300..=300).step_by(100) {
            self.line(project(vec2(-400.,z as f32)),project(vec2(870.,z as f32)),0.75,0x12ffffff);
        }
        self.label("COSTA LUCE",project(vec2(-50.,-340.)),13.,SOFT);
        self.label("БЕРЁЗОВКА",project(vec2(665.,-32.)),16.,WHITE);
        self.label("МОСТ",project(vec2(388.,145.)),13.,ACCENT);
        let north = vec2(g.layout.x - 60., 66.);
        self.label("N", north - vec2(0., 21.), 15., WHITE);
        self.tri(
            north - vec2(0., 5.),
            north + vec2(7., 13.),
            north + vec2(-7., 13.),
            WHITE,
        );
        let scale = vec2(g.layout.x - 99., g.layout.y - 43.);
        self.line(scale - vec2(50.*crate::map_layout(g.layout).2, 0.), scale + vec2(50.*crate::map_layout(g.layout).2, 0.), 2., WHITE);
        self.label("100 М", scale - vec2(0., 17.), 13., WHITE);
        self.rect(vec2(left * 0.5, mid.y), vec2(left, g.layout.y), 0xff101d27);
        let pad = project(PLAZA);
        self.disk(pad, 49.*crate::map_layout(g.layout).2, 0xff405a5d);
        for (i, route) in g.world.paths.iter().enumerate() {
            let mut a = project(route[0].xz());
            for p in route.iter().skip(1).step_by(2) {
                let b = project(p.xz());
                self.line(
                    a,
                    b,
                    if i == 0 || i == BRIDGE_ROUTE { 4. } else { 2.6 },
                    if i == BRIDGE_ROUTE { 0xffffab68 } else if i == 0 {0xffe5e7db} else if dirt_route(i){0xffd6ad73}else{0xff88c4b5},
                );
                a = b;
            }
        }
        self.text("VEYRA", c - vec2(0., 265.), 37., WHITE, true, -0.7);
        self.label("БЫСТРЫЙ ПЕРЕЕЗД", c - vec2(0., 209.), 15., ACCENT);
        for (i, name) in ["ПОБЕРЕЖЬЕ", "ДРИФТ-ПАРК", "ПЕРЕВАЛ", "БЕРЁЗОВКА", "МОЙ ГАРАЖ"].iter().enumerate()
        {
            let p = c + vec2(0., if i==4{177.}else{-125.+i as f32*78.});
            self.pill(p, 303., if i==4{53.}else{65.}, 0xff263947);
            self.disk(p - vec2(117., 0.), 22., ORANGE);
            let num = (i + 1).to_string();
            self.text(&num, p - vec2(117., 0.), 19., WHITE, true, 0.);
            self.label(name, p + vec2(16., 0.), 18., WHITE);
            let pin = project(crate::PINS[i]);
            self.disk(pin, 15., 0xff101a1e);
            self.disk(pin, 12., ORANGE);
            self.text(&num, pin, 15., WHITE, true, 0.);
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
        self.line(c+vec2(-132.,298.),c+vec2(-104.,298.),3.,0xffe5e7db);
        self.label("АСФАЛЬТ",c+vec2(-57.,298.),11.,SOFT);
        self.line(c+vec2(28.,298.),c+vec2(55.,298.),3.,0xffd6ad73);
        self.label("ГРУНТ",c+vec2(99.,298.),11.,SOFT);
    }
    fn menu(&mut self, g: &Game, res: (i32, i32)) {
        let center = g.layout * 0.5;
        self.rect(center, g.layout, 0xbc080f19);
        let w = min_menu(g.layout.x);
        self.text("V E Y R A", center - vec2(0., 275.), 37., WHITE, true, 2.);
        let spec=g.car.spec();let performance=format!("{} / AWD / {:.0} CV",spec.name,spec.power_kw*1.35962);
        self.label(
            &performance,
            center - vec2(0., 222.),
            16.,
            ACCENT,
        );
        self.label(
            if g.car.vehicle==crate::vehicle::VehicleId::BlackPanther {"МОДЕЛЬ: SDC PERFORMANCE / CC BY 4.0"}else{"МОДЕЛЬ: VEYRA / ОРИГИНАЛЬНЫЙ КУЗОВ"},
            center - vec2(0., 194.),
            13.,
            SOFT,
        );
        let controls = vec2(g.layout.x - 120., 80.);
        self.pill(controls, 206., 48., 0xdb283947);
        self.label("УПРАВЛЕНИЕ", controls, 15., WHITE);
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
    fn fleet_menu(&mut self,g:&Game){
        let(c,w,_) = crate::fleet::menu_layout(g.layout);
        self.rect(c,g.layout,0xed101721);
        self.text("V E Y R A",c-vec2(0.,285.),32.,ACCENT,true,2.2);
        self.label("ЛИЧНЫЙ АВТОПАРК",c-vec2(0.,233.),32.,WHITE);
        self.label("БЕРЁЗОВКА / МОЙ ГАРАЖ",c-vec2(0.,199.),15.,SOFT);
        let colors=[0xffa4acbc,0xff537fa9,0xffc7a77a,0xff79a18d];
        let categories=["V10 / SUPERCAR","V8 / SPORT","I6 / COMFORT","V8 DIESEL / 4WD"];
        for (i,p) in crate::fleet::card_centers(g.layout).into_iter().enumerate(){
            let id=crate::vehicle::VehicleId::ALL[i];let spec=id.spec();
            let active=g.car.vehicle==id;let installed=crate::fleet_assets::available(id);
            self.rect(p,vec2(w,310.),if active{0xff283845}else{0xff1c2935});
            self.rect(p-vec2(0.,153.),vec2(w,4.),if active{ACCENT}else{colors[i]});
            self.label(&format!("БОКС {:02}",i+1),p-vec2(0.,127.),13.,colors[i]);
            self.text(spec.brand,p-vec2(0.,96.),17.,SOFT,false,1.0);
            let title_size=if spec.name.len()>17{17.}else{20.};
            self.text(spec.name,p-vec2(0.,66.),title_size,WHITE,true,0.0);
            self.line(p-vec2(w*0.43,31.),p+vec2(w*0.43,-31.),1.,0x7799aeb8);
            self.label(&format!("{:.0} CV",spec.power_kw*1.35962),p+vec2(0.,-3.),26.,ACCENT);
            self.label(&format!("{:.0} NM / {:.0} KG",spec.peak_torque,spec.mass),p+vec2(0.,32.),15.,WHITE);
            self.label(categories[i],p+vec2(0.,61.),12.,SOFT);
            let button=p+vec2(0.,113.);
            self.pill(button,w-26.,44.,if active{0xff3f5b64}else if installed{0xffeac28b}else{0xff414b54});
            self.label(if active{"ВЫБРАН"}else if installed{"ВЫБРАТЬ"}else{"НЕДОСТУПЕН"},button,15.,if installed&&!active{0xff16232a}else{WHITE});
        }
        self.pill(c+vec2(0.,245.),274.,54.,WHITE);
        self.label("НАЗАД",c+vec2(0.,245.),18.,0xff1b2730);
        self.label("HURACAN: SDC PERFORMANCE / CC BY 4.0",c+vec2(0.,300.),12.,SOFT);
        self.label("BMW / MERCEDES / TOYOTA: ОРИГИНАЛЬНЫЕ 3D МОДЕЛИ VEYRA",c+vec2(0.,320.),12.,SOFT);
    }
    pub fn draw(&mut self, g: &Game, res: (i32, i32)) {
        self.0.clear();
        if g.fleet_open{self.fleet_menu(g);return;}
        if g.map_open {
            self.route_map(g);
            return;
        }
        if g.paused {
            if g.controls_open {
                self.controls_menu(g);
            } else {
                self.menu(g, res);
            }
            return;
        }
        let (w, h) = (g.layout.x, g.layout.y);
        self.map(g);
        if crate::garage::near(g.car.pos) {
            let p=vec2(w*0.5,45.);
            self.pill(p,290.,39.,0xd71b2931);
            let text=if let Some(bay)=crate::garage::bay(g.car.pos){format!("ГАРАЖ / МЕСТО {:02}",bay+1)}
                else if !crate::garage::wants_open(g.car.pos) {"МОЙ ГАРАЖ / ПОДЪЕЗЖАЙ".into()}
                else if g.world.garage_open<0.64 {"ГАРАЖ / ВОРОТА ОТКРЫВАЮТСЯ".into()}
                else {"МОЙ ГАРАЖ / 4 МЕСТА".into()};
            self.label(&text,p,14.,ACCENT);
            if g.fleet_access(){
                let q=vec2(w*0.5,94.);
                self.pill(q,250.,43.,0xea283b48);
                self.label("АВТОПАРК / ВЫБРАТЬ",q,15.,WHITE);
            }
        }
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
        if g.wheel_controls {
            self.steering_wheel(controls::wheel_center(h), g.wheel_visual);
        } else {
            for s in [-1., 1.] {
                let p = vec2(178. + s * 71., h - 116.);
                self.button(p, 60., g.input.steer * s > 0.);
                for j in [-1., 1.] {
                    self.line(p + vec2(s * 9., 0.), p + vec2(-s * 9., j * 19.), 5.7, WHITE);
                }
            }
        }
        self.accelerator(vec2(w - 91., h - 143.), g.input.gas);
        self.brake_pedal(vec2(w - 231., h - 110.), g.input.brake);
        let p = vec2(w - 231., h - 263.);
        self.button(p, 45., g.input.hand);
        for s in [-1., 1.] {
            self.arc(p, 24., 3., s * TAU * 0.25 - 0.82, 1.64, WHITE);
        }
        self.arc(p, 17.6, 2.7, 0., TAU, WHITE);
        self.rect(p - vec2(0., 3.), vec2(3.6, 11.), WHITE);
        self.disk(p + vec2(0., 6.9), 2.28, WHITE);
        // The speed readout is a game HUD, not a painted instrument cluster.
        // Keep it anchored when the player looks around the original 3D cabin.
        let main = vec2(w * 0.5, h - 121.);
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
                let col = if t<g.car.rpm/if g.car.vehicle==crate::vehicle::VehicleId::BlackPanther{8200.}else{g.car.spec().redline*0.965} {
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
            if g.drift{"DRIFT"}else{match g.car.vehicle{crate::vehicle::VehicleId::BlackPanther|crate::vehicle::VehicleId::M5Competition=>"SPORT",crate::vehicle::VehicleId::S5004Matic=>"COMFORT",crate::vehicle::VehicleId::LandCruiser200=>"4WD"}},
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pedal_fill_is_clipped_to_level_and_silhouette() {
        let mut hud = Hud::default();
        let square = [
            vec2(-10., -10.),
            vec2(10., -10.),
            vec2(10., 10.),
            vec2(-10., 10.),
        ];
        hud.analog_fill(&square, 2.5, ORANGE);
        assert_eq!(hud.0.len(), 6);
        let mut area = 0.;
        for tri in hud.0.chunks_exact(3) {
            let a = Vec2::from_array(tri[0].pos);
            let b = Vec2::from_array(tri[1].pos);
            let c = Vec2::from_array(tri[2].pos);
            for p in [a, b, c] {
                assert!((-10. ..=10.).contains(&p.x));
                assert!((2.5..=10.).contains(&p.y));
            }
            area += (b - a).perp_dot(c - a).abs() * 0.5;
        }
        assert!((area - 150.).abs() < 1e-4);
    }

    #[test]
    fn virtual_wheel_stays_in_touch_region_at_full_lock() {
        let center = vec2(178., 576.);
        for steer in [-1., -0.5, 0., 0.5, 1.] {
            let mut hud = Hud::default();
            hud.steering_wheel(center, steer);
            assert!(!hud.0.is_empty());
            for v in hud.0 {
                let p = Vec2::from_array(v.pos);
                assert!(p.is_finite());
                assert!(p.x > 0. && p.x < 362.);
                assert!(p.y > 450. && p.y < 720.);
            }
        }
    }
}
