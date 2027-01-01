use crate::{controls, road::*, ui_layout::{Box2,PauseLayout,SettingsLayout}, Game};
use glam::{vec2, Mat2, Vec2, Vec3Swizzles};
use std::f32::consts::TAU;
type Color = u32;
const WHITE: u32 = 0xfff9fafb;
const SOFT: u32 = 0xdde3ebe9;
const ORANGE: u32 = 0xffff612d;
const ACCENT: u32 = 0xffffbf70;
const OUTLINE: u32 = 0x87e3ebeb;
const CYAN:Color=0xff75e7ff;
const CYAN_SOFT:Color=0xffc9f5ff;
const MUTED:Color=0xffa8bdc8;
const DARK:Color=0xff111d28;
fn mix(a:Color,b:Color,t:f32)->Color{
    let t=t.clamp(0.,1.);
    [0,8,16,24].into_iter().fold(0,|v,s|{
        let x=((a>>s)&255) as f32;
        let y=((b>>s)&255) as f32;
        v|(((x+(y-x)*t).round() as u32)<<s)
    })
}
#[derive(Clone,Copy)]enum Icon{Play,Drift,Map,Sun,Rain,Screen,Sound,Stats,Vibe,Wheel,Download,Camera,Back,Reset}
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
    fn gradient_quad(&mut self,p:[Vec2;4],c:[Color;4]){
        for i in [0,1,2,0,2,3]{self.0.push(vertex(p[i],Vec2::NEG_X,c[i]));}
    }
    fn shaded_arc(&mut self,p:Vec2,r:f32,t:f32,start:f32,span:f32,outer:Color,inner:Color){
        let n=(r*span.abs()*0.26).clamp(8.,96.) as usize;
        for i in 0..n{
            let a=forward(start+span*i as f32/n as f32);
            let b=forward(start+span*(i+1) as f32/n as f32);
            self.gradient_quad([p+a*r,p+b*r,p+b*(r-t),p+a*(r-t)],[outer,outer,inner,inner]);
        }
    }
    fn rounded_points(p:Vec2,s:Vec2,r:f32)->Vec<Vec2>{
        let h=s*0.5;let r=r.min(h.x).min(h.y).max(0.1);
        let mut v=Vec::with_capacity(32);
        for (corner,start) in [(vec2(h.x-r,-h.y+r),0.),(vec2(h.x-r,h.y-r),TAU*0.25),(vec2(-h.x+r,h.y-r),TAU*0.5),(vec2(-h.x+r,-h.y+r),TAU*0.75)]{
            for j in 0..=7{v.push(p+corner+forward(start+TAU*0.25*j as f32/7.)*r);}
        }v
    }
    fn rounded(&mut self,p:Vec2,s:Vec2,r:f32,top:Color,bottom:Color){
        let v=Self::rounded_points(p,s,r);
        for i in 0..v.len(){
            let a=v[i];let b=v[(i+1)%v.len()];
            let color=|q:Vec2|mix(top,bottom,(q.y-p.y)/s.y+0.5);
            self.0.extend([vertex(p,Vec2::NEG_X,color(p)),vertex(a,Vec2::NEG_X,color(a)),vertex(b,Vec2::NEG_X,color(b))]);
        }
    }
    fn outline(&mut self,p:Vec2,s:Vec2,r:f32,t:f32,c:Color){
        let outer=Self::rounded_points(p,s,r);
        let inner=Self::rounded_points(p,s-Vec2::splat(t*2.),(r-t).max(0.1));
        for i in 0..outer.len(){let j=(i+1)%outer.len();self.quad(outer[i],outer[j],inner[j],inner[i],c);}
    }
    fn weather_preview(&mut self,b:Box2){
        let p=b.center;let size=b.size;let points=Self::rounded_points(p,size,9.);
        let make=|q:Vec2|{
            let t=((q-p)/size+Vec2::splat(0.5)).clamp(Vec2::ZERO,Vec2::ONE);
            let sx=0.61+0.35*t.x;let sy=0.92-0.53*t.y;
            let alpha=(255.*(t.x*3.4).clamp(0.,1.)) as u32;
            vertex(q,vec2(-2.-sx,sy),(alpha<<24)|0xffffff)
        };
        for i in 0..points.len(){
            self.0.extend([make(p),make(points[i]),make(points[(i+1)%points.len()])]);
        }
    }
    fn glass(&mut self,b:Box2,r:f32,active:bool){
        let p=b.center;let s=b.size;
        self.rounded(p+vec2(0.,3.),s+Vec2::splat(2.),r+1.,0x3a030609,0x6503070f);
        if active{
            self.rounded(p,s+Vec2::splat(11.),r+5.,0x25ff9d55,0x10ff5420);
            self.rounded(p,s,r,0xffec702f,0xffe9451c);
            self.outline(p,s,r,2.2,0xfff8bd8d);
            self.outline(p,s-Vec2::splat(8.),(r-4.).max(2.),1.1,0x92ffb989);
        }else{
            self.rounded(p,s,r,0xc5364554,0xd916232e);
            self.outline(p,s,r,1.45,0x85a8b7c0);
            self.outline(p,s-Vec2::splat(3.),(r-1.5).max(2.),0.9,0x36121a23);
        }
    }
    fn text_width(&self,s:&str,size:f32,track:f32)->f32{
        let k=size/47.;
        s.chars().map(|ch|WIDTHS[GLYPHS.chars().position(|x|x==ch).unwrap_or(36)] as f32*k+track).sum::<f32>()-track
    }
    fn left_text(&mut self,s:&str,x:f32,y:f32,size:f32,c:Color,italic:bool,track:f32){
        let width=self.text_width(s,size,track);
        self.text(s,vec2(x+width/2.,y),size,c,italic,track);
    }
    fn right_text(&mut self,s:&str,x:f32,y:f32,size:f32,c:Color){
        let width=self.text_width(s,size,0.5);
        self.text(s,vec2(x-width/2.,y),size,c,false,0.5);
    }
    fn stroke_path(&mut self,points:&[Vec2],th:f32,c:Color){
        for p in points.windows(2){self.line(p[0],p[1],th,c);}
    }
    fn icon(&mut self,p:Vec2,s:f32,i:Icon,c:Color){
        let at=|x:f32,y:f32|p+vec2(x,y)*s;
        let t=1.75*s;
        match i {
            Icon::Play=>self.tri(at(-7.,-12.),at(12.,0.),at(-7.,12.),c),
            Icon::Drift=>{for off in [-6.,6.]{let mut points=Vec::new();for j in 0..=14{
                let a=j as f32/14.;points.push(at(off+(a*TAU).sin()*4.5, -14.+a*28.));
            }self.stroke_path(&points,t,c);}}
            Icon::Map=>self.stroke_path(&[at(-14.,-10.),at(-5.,-14.),at(5.,-10.),at(14.,-14.),at(14.,10.),at(5.,14.),at(-5.,10.),at(-14.,14.),at(-14.,-10.)],t,c),
            Icon::Sun=>{self.arc(p,7.8*s,t,0.,TAU,c);for j in 0..8{let u=forward(j as f32*TAU/8.);self.line(p+u*10.7*s,p+u*15.*s,t,c);}}
            Icon::Rain=>{self.arc(at(-6.,-2.),8.*s,t,-TAU*0.26,TAU*0.54,c);self.arc(at(5.,-4.),10.*s,t,-TAU*0.22,TAU*0.52,c);self.line(at(-13.,2.),at(14.,2.),t,c);for x in [-7.,1.,9.]{self.line(at(x,7.),at(x-2.,13.),t,c);}}
            Icon::Screen=>{self.outline(at(0.,-3.),vec2(28.,19.)*s,3.*s,t,c);self.line(at(0.,7.),at(0.,13.),t,c);self.line(at(-9.,13.),at(9.,13.),t,c);}
            Icon::Sound=>{self.stroke_path(&[at(-13.,-5.),at(-8.,-5.),at(-1.,-12.),at(-1.,12.),at(-8.,5.),at(-13.,5.),at(-13.,-5.)],t,c);for r in [8.,13.]{self.arc(p,r*s,t,TAU*0.16,TAU*0.18,c);}}
            Icon::Stats=>{self.arc(p,13.*s,t,-TAU*0.35,TAU*0.70,c);self.line(p,at(7.,-8.),2.5*s,c);self.disk(p,2.2*s,c);}
            Icon::Vibe=>{self.outline(p,vec2(14.,26.)*s,3.*s,t,c);for f in [-1.,1.]{self.stroke_path(&[at(9.*f,-7.),at(12.*f,0.),at(9.*f,7.)],t,c);}}
            Icon::Wheel=>{self.arc(p,14.*s,2.8*s,0.,TAU,c);self.disk(p,4.7*s,c);for a in [TAU*0.25,TAU*0.50,TAU*0.75]{self.line(p+forward(a)*4.*s,p+forward(a)*12.*s,2.3*s,c);}}
            Icon::Download=>{self.line(at(0.,-13.),at(0.,6.),2.2*s,c);self.stroke_path(&[at(-7.,0.),at(0.,8.),at(7.,0.)],2.2*s,c);self.stroke_path(&[at(-12.,8.),at(-12.,13.),at(12.,13.),at(12.,8.)],t,c);}
            Icon::Camera=>{self.outline(p,vec2(29.,20.)*s,3.*s,t,c);self.rect(at(0.,-12.),vec2(10.,4.)*s,c);self.arc(p,6.*s,t,0.,TAU,c);}
            Icon::Back=>{self.line(at(-11.,0.),at(12.,0.),t,c);self.stroke_path(&[at(-4.,-7.),at(-11.,0.),at(-4.,7.)],t,c);}
            Icon::Reset=>{self.arc(p,10.8*s,2.2*s,-0.85,5.05,c);self.tri(at(-10.,-4.),at(-10.,-14.),at(-1.,-7.),c);}
        }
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
        self.disk(center+vec2(0.,3.),87.,0x4a00060b);
        self.shaded_arc(center,86.,85.,0.,TAU,0xd6101b24,0xb118303b);
        for r in [26.,51.,73.]{self.arc(center,r,0.7,0.,TAU,0x3191beca);}
        for j in 0..8{let v=forward(j as f32*TAU/8.);self.line(center+v*18.,center+v*75.,0.65,0x2aa8c8d2);}
        self.arc(center,86.,1.6,0.,TAU,0xc9c3dde4);
        let f = forward(g.car.yaw);
        let s = right(f);
        let local = |p: Vec2| {
            let d = p - g.car.pos;
            vec2(d.dot(s), -d.dot(f)) * 0.50
        };
        for (i,route) in g.world.paths.iter().enumerate() {
            // Entire remote sector can be ignored by the live minimap.
            if g.car.pos.x<1600.&&i>=crate::winter::BRIDGE_ROUTE || g.car.pos.x>3000.&&i<crate::winter::BRIDGE_ROUTE {continue;}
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
        if g.car.pos.y< -150.{
            for road in &g.world.metro{
                for seg in road.windows(2){
                    if seg[0].xz().distance_squared(g.car.pos)>154.*154.{continue;}
                    let (a,b)=(local(seg[0].xz()),local(seg[1].xz()));
                    if a.length_squared().max(b.length_squared())<76.*76.{
                        self.line(center+a,center+b,if seg[0].y>8.{5.}else{3.},if seg[0].y>8.{ORANGE}else{0xffd9e1e3});
                    }
                }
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
        for (i,ch) in ["N","E","S","W"].iter().enumerate(){
            let u=forward(i as f32*TAU/4.-g.car.yaw);
            self.text(ch,center+u*69.,10.,if i==0{ACCENT}else{SOFT},false,0.);
        }
        let badge=center+vec2(0.,108.);
        self.rounded(badge,vec2(150.,32.),8.,0xc52b3b47,0xc5121e2a);
        self.outline(badge,vec2(150.,32.),8.,1.1,0x7d93a6ad);
        self.icon(badge-vec2(53.,0.),0.57,Icon::Map,SOFT);
        self.label("9 ЛОКАЦИЙ",badge+vec2(9.,0.),13.,WHITE);
    }
    fn button(&mut self, p: Vec2, r: f32, on: bool) {
        self.disk(p+vec2(0.,2.),r+2.,0x3803060a);
        self.shaded_arc(p,r,r,0.,TAU,if on {0xd32b7789}else{0xd1404b55},if on{0xe6104456}else{0xd0172029});
        self.arc(p,r,1.6,0.,TAU,if on {CYAN}else{0xb2c6d1d8});
        if on{self.arc(p,r+3.,3.,0.,TAU,0x3574dfff);}
        self.arc(p,r-3.,0.9,-1.45,2.9,0x68b8c8cb);
    }
    // Wheel stays transparent in the open sectors so the road is still visible.
    // Rotate the actual wheel artwork, not the touch target.
    fn steering_wheel(&mut self,p:Vec2,steer:f32){
        let angle=steer.clamp(-1.,1.)*controls::WHEEL_THROW;
        let turn=Mat2::from_angle(angle);
        let at=|x:f32,y:f32|p+turn*vec2(x,y);
        // The open wheel sectors remain transparent. A continuous
        // gradient rim gives a leather/metal finish without a HUD texture.
        self.arc(p+vec2(0.,3.),119.,37.,0.,TAU,0x4600060a);
        self.arc(p,118.,2.5,0.,TAU,0x544adfff);
        self.shaded_arc(p,116.,14.,0.,TAU,0xff1b252a,0xff0a1117);
        self.shaded_arc(p,102.,20.,0.,TAU,0xff090f14,0xff37464d);
        self.arc(p,115.,1.7,0.,TAU,0xd27fe8ff);
        self.arc(p,81.5,1.7,0.,TAU,0xc66accdf);
        self.shaded_arc(p,113.5,10.,-1.35,2.70,0x887f969e,0x0a172127);
        self.shaded_arc(p,112.,6.,1.75,2.75,0x390d171e,0x99141f25);
        // Fine leather grip grain moves with the wheel. It is a subtle
        // optical texture, not extra hit-testing or simulated hardware.
        for i in 0..72{
            let d=forward(angle+i as f32*TAU/72.);
            let t=right(d);
            let q=p+d*96.;
            self.line(q-t*2.4,q+t*2.4,0.8,if i%2==0{0x40a1bac4}else{0x5605090d});
        }
        for side in [-1.,1.]{
            let a=angle+side*TAU*0.25;
            self.shaded_arc(p,113.,29.,a-0.43,0.86,0xff222e34,0xff0d151b);
            for k in -5..=5{
                let u=forward(a+k as f32*0.073);
                self.line(p+u*85.,p+u*91.,1.15,0x7ab7c8ce);
            }
            // Brushed outer spokes with recessed dark control inserts.
            let q=[at(side*22.,-18.),at(side*85.,-23.),at(side*85.,15.),at(side*25.,21.)];
            self.gradient_quad(q,[0xff748d99,0xffb0c4cc,0xff293d48,0xff15232b]);
            self.quad(at(side*36.,-12.),at(side*75.,-16.),at(side*75.,9.),at(side*36.,12.),0xff18252d);
            for k in 0..3{
                let x=side*(44.+k as f32*11.);
                self.quad(at(x-3.8,-7.),at(x+3.8,-7.),at(x+3.8,1.),at(x-3.8,1.),0xff455864);
                self.line(at(x-2.5,-4.),at(x+2.5,-4.),1.,0xdde3eef1);
            }
            self.line(at(side*31.,15.),at(side*77.,9.),1.7,0xd273e5ff);
            // Small brushed paddle behind the upper spoke.
            self.quad(at(side*65.,-32.),at(side*70.,-43.),at(side*78.,-42.),at(side*83.,-28.),0xbaafc3ce);
        }
        self.gradient_quad([at(-21.,17.),at(21.,17.),at(15.,87.),at(-15.,87.)],
            [0xff9fb1ba,0xff7e929f,0xff172630,0xff465d68]);
        self.quad(at(-9.,38.),at(9.,38.),at(7.,76.),at(-7.,76.),0xff182a34);
        self.line(at(-12.,39.),at(-9.,79.),1.7,0xcd88deef);
        self.line(at(12.,39.),at(9.,79.),1.7,0xcd88deef);
        self.disk(p,42.,0xe908151e);
        self.shaded_arc(p,41.,8.,0.,TAU,0xff7c929d,0xff24323a);
        self.shaded_arc(p,33.,8.,0.,TAU,0xff17242a,0xff40515a);
        self.disk(p,25.,0xff1b2a32);
        self.shaded_arc(p,25.,7.,-1.2,2.4,0xff61747d,0x3b2a3e46);
        self.arc(p,25.,1.5,0.,TAU,0xdca4e3f1);
        // Original VEYRA mark, aligned to the wheel rotation.
        self.line(at(-10.,-5.),at(0.,9.),2.8,0xffe5f5fb);
        self.line(at(0.,9.),at(10.,-5.),2.8,0xffe5f5fb);
        self.arc(p,116.,32.,angle-0.037,0.074,CYAN);
        self.arc(p,120.,3.,-0.032,0.064,WHITE);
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
    fn accelerator(&mut self,p:Vec2,gas:f32){
        let gas=gas.clamp(0.,1.);
        let s=vec2(104.,202.);
        self.rounded(p+vec2(1.,4.),s+Vec2::splat(8.),26.,0x42030105,0x6700060a);
        if gas>0.02{
            self.outline(p,s+Vec2::splat(13.),29.,6.,mix(0x075ee6ff,0x435ee6ff,gas));
        }
        self.rounded(p,s,19.,0xc82b414a,0xea101c27);
        let outline=Self::rounded_points(p,s-Vec2::splat(10.),15.);
        if gas>0.001{self.analog_fill(&outline,p.y+96.-gas*192.,mix(0x0949daff,0x4737bde8,gas));}
        self.outline(p,s,19.,1.9,mix(0x88bec8cf,0xffa1f5ff,gas));
        self.outline(p,s-Vec2::splat(5.),16.5,1.1,0x995d7882);
        for i in 0..7{
            let level=(gas*7.-i as f32).clamp(0.,1.);
            let q=p+vec2(0.,53.-i as f32*20.);
            self.rounded(q,vec2(63.,8.),4.,0x9a82979b,0x5f516572);
            if level>0.001{
                self.rounded(q,vec2(63.+level*6.,12.),6.,mix(0x005de6ff,0x435de6ff,level),0x1f8aeaff);
                self.rounded(q,vec2(63.,8.),4.,mix(0x1c8ee8ff,0xffe5fcff,level),mix(0x259ce7ff,0xff8ae8ff,level));
            }
        }
        self.text(&format!("{:.0}%",gas*100.),p+vec2(0.,79.),18.,WHITE,false,0.6);
    }
    fn brake_pedal(&mut self,p:Vec2,brake:f32){
        let v=brake.clamp(0.,1.);let s=vec2(107.,114.);
        self.rounded(p+vec2(1.,4.),s+Vec2::splat(7.),21.,0x4802070a,0x65000408);
        self.rounded(p,s,17.,0xc53a4652,0xe014222e);
        self.outline(p,s,17.,1.7,mix(0xa0a3afb8,0xfff4b780,v));
        if v>0.02{self.outline(p,s+Vec2::splat(10.),21.,5.,mix(0x08ff753e,0x4aff753e,v));}
        let outline=Self::rounded_points(p,s-Vec2::splat(7.),13.);
        if v>0.001{self.analog_fill(&outline,p.y+54.-v*108.,mix(0x10ff7942,0x65ff5e22,v));}
        for j in 0..4{
            let q=p+vec2(0.,9.-j as f32*14.);
            let c=(v*4.-j as f32).clamp(0.,1.);
            self.rounded(q,vec2(64.,7.),3.5,mix(0x81939da5,0xffffd398,c),mix(0x4b657785,0xffff742e,c));
        }
        self.text(&format!("{:.0}%",v*100.),p+vec2(0.,36.),17.,WHITE,false,0.);
    }
    fn instruments(&mut self,g:&Game){
        let (w,h)=(g.layout.x,g.layout.y);let compact=if g.camera==2{0.76}else{1.};
        let s=(w/1440.).clamp(0.80,1.06)*compact;
        let p=vec2(w*0.5,h-13.);
        let q=|x:f32,y:f32|p+vec2(x,y)*s;
        let start=-1.29;let span=2.58;
        let r=190.*s;
        // Tinted shell and an illuminated semi-circular RPM scale.
        self.shaded_arc(p,r+7.*s,r+7.*s,start,span,0xb82e4450,0xd20b1620);
        self.shaded_arc(p,r+2.*s,6.*s,start,span,0xffc8edf4,0xff5797ab);
        self.shaded_arc(p,r-5.*s,8.*s,start,span,0x755d8292,0x2f12323c);
        self.arc(p,r+5.*s,2.*s,start,span,0x80c5f5ff);
        let rpm=(g.car.rpm/g.car.model.redline()).clamp(0.,1.);
        let green_span=span*rpm.min(0.82);
        if green_span>0.001{
            self.shaded_arc(p,r+6.*s,7.5*s,start,green_span,0x81a0f2ff,0x1264d1ff);
            self.arc(p,r+1.*s,5.*s,start,green_span,CYAN_SOFT);
        }
        let red_start=start+span*0.82;
        self.arc(p,r+1.*s,5.*s,red_start,span*0.18,0x8cfa502e);
        if rpm>0.82{
            self.shaded_arc(p,r+6.*s,9.*s,red_start,span*(rpm-0.82),0xa0ff9c68,0x13ff481e);
            self.arc(p,r+1.*s,5.*s,red_start,span*(rpm-0.82),0xffff6438);
        }
        for i in 0..=72{
            let t=i as f32/72.;let d=forward(start+span*t);
            let l=if i%8==0{10.}else if i%4==0{7.}else{4.};
            self.line(p+d*(r-10.*s),p+d*(r-(10.+l)*s),if i%8==0{1.7*s}else{0.9*s},
                if t<=rpm{if t>0.82{0xffff9874}else{0xffd3f8ff}}else{0x5cabb9c0});
        }
        // RPM needle is generated from the actual engine RPM.
        let d=forward(start+span*rpm);
        self.line(p+d*(r-24.*s),p+d*(r+5.*s),4.*s,if rpm>0.82{0xffffae7a}else{CYAN_SOFT});
        self.line(p+d*(r-20.*s),p+d*(r+3.*s),1.8*s,WHITE);
        let speed=format!("{:.0}",g.car.speed()*3.6);
        self.text(&speed,q(-20.,-121.),72.*s,0x9a070d14,true,-2.5*s);
        self.text(&speed,q(-20.,-123.),72.*s,WHITE,true,-2.5*s);
        let gear=if g.car.reverse{"R".to_string()}else{(g.car.gear+1).to_string()};
        self.disk(q(73.,-134.),16.*s,ORANGE);
        self.text(&gear,q(73.,-134.),20.*s,WHITE,true,0.);
        self.text("КМ/Ч",q(73.,-103.),13.*s,SOFT,true,0.5*s);
        for j in 0..36{
            let t=j as f32/36.;let x=(j as f32-17.5)*6.0;let c=if t<rpm{if t>0.82{ORANGE}else{CYAN_SOFT}}else{0x487d919e};
            self.line(q(x,-75.),q(x+1.0,-83.),3.1*s,c);
        }
        // Real turbo boost signal, not a fabricated pressure/temperature.
        for side in [-1.,1.]{
            let a=start+if side<0.{0.0}else{span-0.43};
            let color=if side<0.{0xc0d8e2ea}else{0xb16ddaf4};
            self.arc(p,r+21.*s,8.*s,a,0.43,0x551d2d37);
            let level=if side<0.{g.input.brake}else{g.car.boost};
            let len=0.43*level.clamp(0.,1.);
            if len>0.001{self.arc(p,r+21.*s,8.*s,if side<0.{a}else{a+0.43-len},len,color);}
        }
        let mode=q(0.,-26.);
        self.rounded(mode,vec2(155.,38.)*s,18.*s,if g.drift{0xffe95c22}else{0xd0134052},if g.drift{0xffa83518}else{0xe5102430});
        self.outline(mode,vec2(155.,38.)*s,18.*s,1.75*s,if g.drift{0xffffab78}else{CYAN});
        self.outline(mode,vec2(165.,48.)*s,23.*s,3.*s,if g.drift{0x3aff8b43}else{0x3271dfff});
        self.text(if g.drift{"DRIFT"}else{"SPORT"},mode,19.*s,WHITE,true,1.45*s);
        self.text(if g.assisted_steering{"ПОМОЩЬ"}else{"СИМУЛЯЦИЯ"},q(-128.,-26.),11.*s,MUTED,false,0.5*s);
        self.text("BOOST",q(132.,-26.),11.*s,CYAN_SOFT,false,1.*s);
        self.text(&format!("{:.0} RPM",g.car.rpm),q(0.,-55.),11.*s,MUTED,false,0.7*s);
    }
    fn controls_menu(&mut self,g:&Game){
        let v=g.layout;let l=SettingsLayout::new(v);let s=l.scale;
        self.rect(v*0.5,v,0xc30a141e);
        self.left_text("VEYRA / НАСТРОЙКИ",l.margin,65.,16.*s,ACCENT,false,0.75);
        self.left_text("УПРАВЛЕНИЕ",l.margin,111.,42.*s,WHITE,true,0.2);
        self.left_text("НАСТРОЙ ПОД СВОЙ СТИЛЬ ВОЖДЕНИЯ",l.margin,159.,17.*s,MUTED,false,0.35);
        for (i,(title,choices,active)) in [
            ("РУЛЕВОЕ",&["РУЛЬ","СТРЕЛКИ"][..],if g.wheel_controls{0}else{1}),
            ("ПОМОЩНИКИ",&["ПОМОЩЬ","СИМУЛЯЦИЯ"][..],if g.assisted_steering{0}else{1}),
            ("ЧУВСТВИТЕЛЬНОСТЬ",&["МЯГКАЯ","СРЕДНЯЯ","ОСТРАЯ"][..],g.steering_sensitivity.min(2)),
        ].iter().enumerate(){
            let r=l.rows[i];self.glass(r,13.,false);
            self.left_text(title,r.left()+16.*s,r.top()+24.,17.*s,WHITE,false,0.5);
            let b=l.segments[i];self.rounded(b.center,b.size,8.,0xc43a4856,0xad26333f);
            self.outline(b.center,b.size,8.,1.,0x3e9faeb7);
            let slot=b.size.x/choices.len() as f32;
            for (j,name) in choices.iter().enumerate(){
                let p=vec2(b.left()+(j as f32+0.5)*slot,b.center.y);
                if j==*active{
                    let chip=Box2{center:p,size:vec2(slot-6.*s,b.size.y-5.)};
                    self.rounded(chip.center,chip.size,7.,0xffff7635,0xffe9441c);
                    self.outline(chip.center,chip.size,7.,1.1,0xffeaa77d);
                }else if j>0 {self.line(vec2(p.x-slot*0.5,p.y-11.),vec2(p.x-slot*0.5,p.y+11.),1.,0x62899daa);}
                let color=if j==*active{WHITE}else{0xffb4c4ce};
                if i==0&&j==0{
                    let width=self.text_width(name,18.*s,0.2);
                    self.icon(p-vec2(width*0.5+11.*s,0.),0.74*s,Icon::Wheel,color);
                    self.text(name,p+vec2(7.*s,0.),18.*s,color,false,0.3);
                }else{self.text(name,p,18.*s,color,false,0.3);}
            }
        }
        let b=l.info;self.glass(b,13.,false);
        let header=b.top()+31.;
        self.icon(vec2(b.left()+29.*s,header),0.82*s,Icon::Wheel,SOFT);
        self.left_text("ОТКЛИК И КАЛИБРОВКА",b.left()+56.*s,header,18.*s,WHITE,false,0.2);
        self.line(vec2(b.left()+1.,b.top()+64.),vec2(b.right()-1.,b.top()+64.),1.,0x6599b0bd);
        // Plot the actual steering sensitivity function, not a decorative
        // latency readout. Reference curve is the linear middle setting.
        let left=b.left()+28.*s;let bottom=b.top()+286.;let gh=191.;
        let gw=(b.size.x-65.*s)*0.66;let origin=vec2(left,bottom);
        for i in 1..=4{let f=i as f32/4.;
            self.line(origin+vec2(gw*f,0.),origin+vec2(gw*f,-gh),0.8,0x385f8395);
            self.line(origin+vec2(0.,-gh*f),origin+vec2(gw,-gh*f),0.8,0x385f8395);
        }
        self.line(origin,origin+vec2(gw+6.,0.),1.6,0xafc1d4dd);
        self.line(origin,origin+vec2(0.,-gh-6.),1.6,0xafc1d4dd);
        self.stroke_path(&[origin+vec2(gw, -4.),origin+vec2(gw+6.,0.),origin+vec2(gw,4.)],1.5,SOFT);
        self.stroke_path(&[origin+vec2(-4.,-gh),origin+vec2(0.,-gh-6.),origin+vec2(4.,-gh)],1.5,SOFT);
        self.line(origin,origin+vec2(gw,-gh),1.2,0x74889fab);
        let curve=|t:f32|origin+vec2(gw*t,-gh*controls::sensitivity(t,g.steering_sensitivity));
        for i in 0..48{let a=curve(i as f32/48.);let z=curve((i+1) as f32/48.);
            self.line(a,z,5.5,0x2883e8ff);self.line(a,z,2.4,CYAN_SOFT);}
        self.disk(curve(1.),4.3,CYAN);
        self.text("РУЛЬ",origin+vec2(gw*0.5,14.),11.*s,MUTED,false,0.3);
        let ix=left+gw+(b.right()-left-gw)*0.48;
        self.icon(vec2(ix,b.top()+133.),2.5*s,Icon::Wheel,0xbb9ebbc9);
        self.rounded(vec2(ix-21.*s,b.top()+222.),vec2(43.,30.)*s,5.,0xb33c5664,0xff132530);
        self.outline(vec2(ix-21.*s,b.top()+222.),vec2(43.,30.)*s,5.,1.5,0xb9b2ccd8);
        self.rounded(vec2(ix+25.*s,b.top()+211.),vec2(30.,65.)*s,6.,0xb9405d6c,0xff132530);
        self.outline(vec2(ix+25.*s,b.top()+211.),vec2(30.,65.)*s,6.,1.5,0xb9b2ccd8);
        for j in 0..3{self.line(vec2(ix-35.*s,b.top()+214.+j as f32*6.*s),vec2(ix-7.*s,b.top()+214.+j as f32*6.*s),1.3,SOFT);}
        self.line(vec2(b.left()+21.*s,b.top()+309.),vec2(b.right()-21.*s,b.top()+309.),1.,0x6089a5b3);
        self.icon(vec2(b.left()+34.*s,b.top()+334.),0.67*s,Icon::Wheel,SOFT);
        self.left_text("РУЛЬ: КРУТИ ЗА ОБОД",b.left()+53.*s,b.top()+334.,15.*s,WHITE,false,0.2);
        self.left_text("ИЛИ ВЕДИ ПАЛЬЦЕМ ПО ЦЕНТРУ",b.left()+53.*s,b.top()+354.,13.*s,MUTED,false,0.1);
        self.icon(vec2(b.left()+34.*s,b.top()+384.),0.66*s,Icon::Stats,CYAN);
        self.left_text("ПЕДАЛИ: НАЖМИ ДЛЯ 100%",b.left()+53.*s,b.top()+381.,15.*s,WHITE,false,0.2);
        self.left_text("ТЯНИ ВНИЗ ДЛЯ ДОЗИРОВАНИЯ",b.left()+53.*s,b.top()+401.,13.*s,MUTED,false,0.1);
        #[cfg(feature="meridian-transit")]
        self.text("АВТОБУС: KURTISMEDIA / CC BY 4.0",vec2(v.x*0.5,l.reset.center.y),12.*s,MUTED,false,0.15);
        self.glass(l.reset,10.,false);self.icon(l.reset.center-vec2(55.*s,0.),0.79*s,Icon::Reset,WHITE);
        self.text("СБРОСИТЬ",l.reset.center+vec2(10.*s,0.),16.*s,WHITE,false,0.4);
        self.rounded(l.back.center,l.back.size,10.,WHITE,0xffdbe9ed);
        self.icon(l.back.center-vec2(45.*s,0.),0.74*s,Icon::Back,DARK);
        self.text("НАЗАД",l.back.center+vec2(12.*s,0.),18.*s,DARK,false,0.4);
    }
    fn route_map(&mut self, g: &Game) {
        let mid=g.layout*0.5;
        let (c, origin, scale)=crate::map_layout(g.layout);
        let project=|p:Vec2|origin+p*scale;
        let left=c.x*2.;
        self.rect(mid,g.layout,0xff123549);
        // Draw the actual connected terrain, not a decorative island marker.
        // Horizontal strips follow the world height field including the channel.
        for z in (-384..=1530).step_by(12) {
            let mut begin=None;
            for x in (-408..=4068).step_by(12) {
                let land=(x>2820||z<=630)&&g.world.ground(vec2(x as f32,z as f32))>0.45;
                if land && begin.is_none() {begin=Some(x);}
                if (!land||x==4068)&&begin.is_some(){
                    let a=project(vec2(begin.take().unwrap() as f32,z as f32));
                    let b=project(vec2(x as f32,z as f32+12.));
                    self.rect((a+b)*0.5,(b-a).max(Vec2::splat(1.)),if x>2820{0xff7f9fab}else{0xff355854});
                }
            }
        }
        for i in 0..196{
            let s=crate::meridian::address(i);
            use crate::meridian::District;
            let color=match s.district{District::Park=>0xff477b61,District::Port=>0xff536776,District::Core=>0xff9e7154,District::Parking=>0xff508791,_=>0xff496369};
            self.rect(project(s.center),vec2(144.,128.)*scale,color);
        }
        for (i,road) in g.world.metro.iter().enumerate(){
            let mut prev=project(road[0].xz());
            for q in road.iter().skip(1).step_by(4).chain(road.last()){
                let next=project(q.xz());
                if next.distance_squared(prev)>0.01{
                    self.line(prev,next,if i==0{3.}else{1.25},if i==0||q.y>7.{ORANGE}else{0xffafc5ca});
                    prev=next;
                }
            }
        }
        self.label("МЕРИДИАН",project(vec2(100.,-3330.)),16.,WHITE);
        let button=crate::city_button(g.layout);
        self.pill(button,286.,51.,0xff087688);
        self.label("9   МЕРИДИАН",button,19.,WHITE);
        self.disk(project(crate::meridian::PIN),8.5,ORANGE);
        self.label("9",project(crate::meridian::PIN),12.,WHITE);
        self.label("ПОРТ",project(vec2(-685.,-2840.)),12.,WHITE);
        self.label("МОСТ МЕРИДИАН",project(vec2(100.,-853.))+vec2(96.,0.),14.,ACCENT);
        for (i,(name,col)) in [("ДЕЛОВОЙ ЦЕНТР",0xffbb805b),("ПАРК",0xff55a675),("ПАРКОВКА",0xff63b6d3),("ЭСТАКАДА",ORANGE)].iter().enumerate(){
            let row=button+vec2(0.,68.+i as f32*31.);
            self.rect(row-vec2(108.,0.),vec2(15.,15.),*col);
            self.label(name,row+vec2(5.,0.),15.,WHITE);
        }
        // Subtle map grid within the chart area.
        for x in (-400..=4000).step_by(300) {
            self.line(project(vec2(x as f32,-370.)),project(vec2(x as f32,1500.)),0.75,0x12ffffff);
        }
        for z in (-300..=1500).step_by(200) {
            self.line(project(vec2(-400.,z as f32)),project(vec2(4050.,z as f32)),0.75,0x12ffffff);
        }
        self.label("COSTA LUCE",project(vec2(-50.,-340.)),13.,SOFT);
        self.label("БЕРЁЗОВКА",project(vec2(665.,-32.)),16.,WHITE);

        self.label("ТАЙГА",project(vec2(1450.,-120.)),18.,WHITE);
        self.label("КАРЬЕР",project(vec2(1450.,482.)),14.,ACCENT);

        self.label("НОРДВИК",project(vec2(3460.,580.)),19.,WHITE);
        self.label("СЕВЕРНЫЙ МОСТ",project(vec2(2320.,410.)),13.,ACCENT);
        self.label("ЛЕДОВЫЙ ТРЕК",project(crate::winter::LAKE+vec2(0.,115.)),13.,WHITE);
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
                    if i == 0 || i == BRIDGE_ROUTE || i==crate::taiga::BRIDGE_ROUTE || i==crate::winter::BRIDGE_ROUTE { 2.8 } else { 1.9 },
                    if i == BRIDGE_ROUTE || i==crate::taiga::BRIDGE_ROUTE || i==crate::winter::BRIDGE_ROUTE { 0xffffab68 } else if i == 0 {0xffe5e7db} else if dirt_route(i){0xffd6ad73}else{0xff88c4b5},
                );
                a = b;
            }
        }
        self.text("VEYRA", c - vec2(0., 265.), 37., WHITE, true, -0.7);
        self.label("БЫСТРЫЙ ПЕРЕЕЗД", c - vec2(0., 209.), 15., ACCENT);
        for (i, name) in ["ПОБЕРЕЖЬЕ", "ДРИФТ-ПАРК", "ПЕРЕВАЛ", "БЕРЁЗОВКА", "МОЙ ГАРАЖ", "ТАЙГА", "КАРЬЕР", "НОРДВИК"].iter().enumerate()
        {
            let p = c + vec2(0., crate::pin_row(i));
            self.pill(p, 303., 50., 0xff263947);
            self.disk(p - vec2(117., 0.), 19., ORANGE);
            let num = (i + 1).to_string();
            self.text(&num, p - vec2(117., 0.), 19., WHITE, true, 0.);
            self.label(name, p + vec2(16., 0.), 18., WHITE);
            let pin = project(crate::PINS[i]);
            self.disk(pin, 11., 0xff101a1e);
            self.disk(pin, 8.5, ORANGE);
            self.text(&num, pin, 12., WHITE, true, 0.);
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
        self.pill(c + vec2(0., 299.), 303., 52., WHITE);
        self.label("ЗА РУЛЬ", c + vec2(0., 299.), 18., 0xff192630);

    }
    fn weather_labels(g:&Game)->(&'static str,&'static str,Icon){
        if g.car.pos.y< -420.{
            let title=match g.climate.mode{1=>"УТРО",2=>"ДЕНЬ",3=>"ЗАКАТ",4=>"НОЧЬ",5=>"ДОЖДЬ",6=>"ОБЛАЧНО",_=>"АВТО / ГОРОД"};
            (title,if g.climate.film>0.18{"МОКРЫЙ АСФАЛЬТ"}else{"СУХОЙ АСФАЛЬТ"},if g.climate.rain>0.1{Icon::Rain}else{Icon::Sun})
        }else if crate::winter::climate(g.car.pos)>0.5{
            (if g.world.wet{"МЕТЕЛЬ"}else{"СНЕГОПАД"},"ЗИМНЕЕ ПОКРЫТИЕ",Icon::Rain)
        }else if g.world.wet{("ВЕЧЕР / ДОЖДЬ","МОКРЫЙ АСФАЛЬТ",Icon::Rain)}
        else{("УТРО / СУХАЯ ДОРОГА","СУХОЙ АСФАЛЬТ",Icon::Sun)}
    }
    fn menu(&mut self,g:&Game,res:(i32,i32)){
        let v=g.layout;let l=PauseLayout::new(v);let s=l.scale;
        self.rect(v*0.5,v,0xbb0a131c);
        self.gradient_quad([vec2(0.,0.),vec2(v.x,0.),vec2(v.x,v.y),vec2(0.,v.y)],[0x4403050b,0x3b07121b,0xbe09131c,0xc70a141d]);
        let mark=vec2(l.margin+25.*s,87.);
        // Own VEYRA emblem: three nested machined chevrons.
        for i in 0..3{let y=mark.y+i as f32*8.*s;
            self.stroke_path(&[vec2(mark.x-18.*s,y-15.*s),vec2(mark.x,y),vec2(mark.x+18.*s,y-15.*s)],3.*s,WHITE);
        }
        self.left_text("V E Y R A",l.margin+57.*s,79.,45.*s,WHITE,true,1.6);
        self.left_text(g.car.model.label(),l.margin,138.,18.*s,WHITE,false,0.25);
        self.left_text(if g.car.model.is_x6(){"МОДЕЛЬ: MK2DESIGN / CC BY 4.0"}else{"МОДЕЛЬ: SDC PERFORMANCE / CC BY 4.0"},l.margin,164.,12.*s,MUTED,false,0.25);
        self.left_text("ТРАФИК: MIPA111 / ANSERKON / MK2DESIGN / CC BY",l.margin,183.,10.8*s,MUTED,false,0.15);
        #[cfg(feature="npc-test")]
        self.left_text("NPC: MAKEHUMAN / QUATERNIUS / CC0",l.margin,199.,9.8*s,MUTED,false,0.15);
        #[cfg(feature="meridian-transit")]
        self.left_text("АВТОБУС: KURTISMEDIA / CC BY 4.0",l.margin,216.,9.8*s,MUTED,false,0.15);
        for (b,icon,title) in [(l.updates,Icon::Download,"ОБНОВЛЕНИЯ"),(l.controls,Icon::Wheel,"УПРАВЛЕНИЕ")]{
            self.glass(b,10.,false);self.icon(vec2(b.left()+22.*s,b.center.y),0.79*s,icon,CYAN_SOFT);
            self.text(title,b.center+vec2(10.*s,0.),15.5*s,WHITE,false,0.35);
        }
        self.glass(l.camera,10.,false);self.icon(l.camera.center,0.82*s,Icon::Camera,WHITE);
        for (i,(title,sub,icon)) in [
            ("ПРОДОЛЖИТЬ","",Icon::Play),
            ("НА ПЛОЩАДКУ ДЛЯ ДРИФТА","РЕЖИМ СВОБОДНОГО ДРИФТА",Icon::Drift),
            ("К КАРТЕ МИРА","9 ТОЧЕК БЫСТРОГО ПЕРЕЕЗДА",Icon::Map),
        ].into_iter().enumerate(){
            let b=l.left[i];self.glass(b,13.,i==0);
            self.icon(vec2(b.left()+34.*s,b.center.y),1.05*s,icon,WHITE);
            let x=b.left()+64.*s;
            if i==0{
                self.left_text(title,x,b.center.y,22.*s,WHITE,false,0.45);
                for k in 0..3{let xx=b.right()-(23.+k as f32*15.)*s;
                    self.stroke_path(&[vec2(xx-10.*s,b.center.y-18.),vec2(xx+5.*s,b.center.y),vec2(xx-10.*s,b.center.y+18.)],5.*s,0x55ffd6b9);}
            }else{
                self.left_text(title,x,b.center.y-11.,18.*s,WHITE,false,0.18);
                self.left_text(sub,x,b.center.y+15.,13.*s,MUTED,false,0.35);
            }
        }
        let (title,sub,icon)=Self::weather_labels(g);
        let b=l.weather;self.glass(b,13.,false);
        let photo=Box2::at(b.right()-122.*s-3.,b.top()+3.,122.*s,b.size.y-6.);
        self.weather_preview(photo);
        self.icon(vec2(b.left()+32.*s,b.center.y),1.10*s,icon,WHITE);
        let tx=b.left()+63.*s;
        let room=(photo.left()-tx-5.*s).max(60.);
        let normal=21.*s;
        let size=normal*(room/self.text_width(title,normal,0.18)).min(1.);
        self.left_text(title,tx,b.center.y-13.,size,WHITE,false,0.18);
        // Only a city has a real moving clock; never invent a time in
        // another island's fixed weather mode.
        let detail=if g.car.pos.y< -420.{
            let mins=(g.climate.hour*60.).round() as i32;
            format!("{} / {:02}:{:02}",sub,(mins/60).rem_euclid(24),mins.rem_euclid(60))
        }else{sub.to_string()};
        let normal=14.*s;let size=normal*(room/self.text_width(&detail,normal,0.15)).min(1.);
        self.left_text(&detail,tx,b.center.y+15.,size,MUTED,false,0.15);
        let mode=["ЭКО","БАЛАНС","УЛЬТРА"][g.quality as usize];
        for (i,(title,sub,icon,on)) in [
            ("ГРАФИКА",mode,Icon::Screen,false),
            ("ЗВУК",if g.muted{"ВЫКЛ"}else{"ВКЛ"},Icon::Sound,!g.muted),
            ("ПОКАЗАТЕЛИ",if g.stats{"ВКЛ"}else{"ВЫКЛ"},Icon::Stats,g.stats),
            ("ВИБРАЦИЯ",if g.vibration{"ВКЛ"}else{"ВЫКЛ"},Icon::Vibe,g.vibration),
        ].into_iter().enumerate(){
            let b=l.tiles[i];self.glass(b,13.,false);
            self.icon(vec2(b.left()+27.*s,b.top()+29.),0.96*s,icon,WHITE);
            self.left_text(title,b.left()+17.*s,b.top()+69.,19.*s,WHITE,false,0.15);
            self.left_text(sub,b.left()+17.*s,b.top()+101.,15.*s,MUTED,false,0.35);
            if i==0{let p=vec2(b.right()-21.*s,b.top()+101.);self.stroke_path(&[p-vec2(3.*s,6.),p+vec2(3.*s,0.),p+vec2(-3.*s,6.)],1.4,SOFT);}
            else{
                let p=vec2(b.right()-32.*s,b.top()+101.);
                self.rounded(p,vec2(39.,19.)*s,9.*s,if on{0xbb338496}else{0xb253626e},if on{0xc3225a6a}else{0xc42a3941});
                self.outline(p,vec2(39.,19.)*s,9.*s,1.,0x809bb6c3);
                self.disk(p+vec2(if on{9.*s}else{-9.*s},0.),7.*s,if on{WHITE}else{0xff9cb0bc});
            }
        }
        let y=v.y-79.;
        self.line(vec2(l.margin,y),vec2(v.x-l.margin,y),1.,0x638fa6b4);
        self.left_text(&format!("ЛУЧШИЙ ЗАНОС: {:.0} PTS",g.best),l.margin,y+29.,13.*s,SOFT,false,0.3);
        self.text("УДЕРЖИВАЙ ТОРМОЗ ДЛЯ ЗАДНЕГО ХОДА",vec2(v.x*0.5,y+29.),13.*s,SOFT,false,0.3);
        self.right_text(&format!("РАЗРЕШЕНИЕ: {} × {}",res.0,res.1),v.x-l.margin,y+29.,13.*s,SOFT);
    }
    fn garage_picker(&mut self,g:&Game){
        let v=g.layout;let (a,b,back)=crate::garage_cards(v);
        self.rect(v*0.5,v,0xd7081018);
        self.text("МОЙ ГАРАЖ",vec2(v.x*0.5,112.),38.,WHITE,true,1.1);
        self.text("ДВА АВТОМОБИЛЯ / ВЫБЕРИ МАШИНУ",vec2(v.x*0.5,155.),17.,MUTED,false,0.45);
        for (p,model,spec,detail) in [(a,crate::physics::Vehicle::Panther,"V10 / 1001 CV / AWD","BLACK PANTHER"),
                                       (b,crate::physics::Vehicle::X6,"V8 / 625 CV / M XDRIVE","X6 M COMPETITION")]{
            let active=g.car.model==model;
            self.rounded(p,vec2(404.,220.),17.,0xf9253542,0xf9121e29);
            self.outline(p,vec2(404.,220.),17.,if active{2.5}else{1.2},if active{CYAN_SOFT}else{0x8e91a5b1});
            self.text(if active{"СЕЙЧАС ЗА РУЛЁМ"}else if model.is_x6(){"МЕСТО 03 / В ГАРАЖЕ"}else{"МЕСТО 02 / В ГАРАЖЕ"},p-vec2(0.,68.),15.,if active{CYAN_SOFT}else{ACCENT},false,0.4);
            self.text(detail,p-vec2(0.,25.),23.,WHITE,true,0.5);
            self.text(spec,p+vec2(0.,15.),16.,MUTED,false,0.35);
            self.pill(p+vec2(0.,71.),278.,48.,if active{0xff293d48}else{ORANGE});
            self.label(if active{"ПРОДОЛЖИТЬ"}else{"СЕСТЬ ЗА РУЛЬ"},p+vec2(0.,71.),17.,WHITE);
        }
        self.pill(back,230.,58.,0xff263640);self.label("НАЗАД",back,17.,WHITE);
    }
    pub fn draw(&mut self, g: &Game, res: (i32, i32)) {
        self.0.clear();
        if g.garage_menu{self.garage_picker(g);return;}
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
            self.pill(p,if g.car.speed()<=1.5{350.}else{290.},39.,0xd71b2931);
            let text=if g.car.speed()<=1.5{"МОЙ ГАРАЖ / ВЫБРАТЬ АВТО".into()}else if let Some(bay)=crate::garage::bay(g.car.pos){format!("ГАРАЖ / МЕСТО {:02}",bay+1)}
                else if !crate::garage::wants_open(g.car.pos) {"МОЙ ГАРАЖ / ПОДЪЕЗЖАЙ".into()}
                else if g.world.garage_open<0.64 {"ГАРАЖ / ВОРОТА ОТКРЫВАЮТСЯ".into()}
                else {"МОЙ ГАРАЖ / 4 МЕСТА".into()};
            self.label(&text,p,14.,ACCENT);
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
            let tray=vec2(178.,h-116.);
            self.rounded(tray,vec2(275.,126.),61.,0xb3293640,0x9a121c24);
            self.outline(tray,vec2(275.,126.),61.,1.8,0x8cabb8bf);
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
        self.text("P",p,19.,WHITE,true,0.);
        self.instruments(g);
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
            #[cfg(feature="vulkan-lab")]
            if let Some(d)=g.vulkan_stats {
                let submit=d.submit_fps.map_or("-".into(),|f|format!("{f:.1}"));
                let display=d.display_fps.map_or("N/A".into(),|f|format!("{f:.1} FPS"));
                let gpu=d.gpu_ms.map_or("-".into(),|ms|format!("{ms:.1} MS"));
                let p95=d.display_p95_ms.map_or("N/A".into(),|ms|format!("{ms:.1} MS"));
                #[cfg(not(feature="astc-textures"))]
                self.rounded(vec2(w-240.,200.),vec2(420.,191.),12.,0xd5111b24,0xd5111b24);
                #[cfg(feature="astc-textures")]
                self.rounded(vec2(w-240.,211.),vec2(420.,213.),12.,0xd5111b24,0xd5111b24);
                self.right_text(&format!("VULKAN | DISPLAY {display}"),w-42.,120.,13.,WHITE);
                self.right_text(&format!("SUBMIT {submit} FPS | GPU {gpu}"),w-42.,140.,13.,WHITE);
                self.right_text(&format!("P95 {p95} | {}×{} / {}×{} | S{}",d.scene.0,d.scene.1,d.screen.0,d.screen.1,d.shadow_size),w-42.,160.,11.,WHITE);
                if let Some(r)=d.route_result{
                    self.right_text(&format!("120S {} | {:.1} FPS | P99 {:.1} MS | {:.1}% JANK",if r.passed{"PASS"}else{"FAIL"},r.fps,r.p99_ms,r.missed_fraction*100.),w-42.,180.,11.,if r.passed{WHITE}else{ACCENT});
                }else if let Some(t)=d.route_seconds{
                    self.right_text(&format!("DISPLAY TEST {:.0}/120 S",t),w-42.,180.,11.,WHITE);
                }else{
                    self.right_text("DISPLAY TEST N/A",w-42.,180.,11.,SOFT);
                }
                if let Some([stat,dyn_shadow,refl,main,post,display])=d.pass_ms{
                    self.right_text(&format!("SHADOW {:.1}+{:.1} | REFLECT {:.1} MS",stat,dyn_shadow,refl),w-42.,201.,11.,WHITE);
                    self.right_text(&format!("SCENE {:.1} | POST {:.1} | OUT {:.1} MS",main,post,display),w-42.,221.,11.,WHITE);
                }
                if let Some([wait,sim,city,plan,actors,prep,send])=d.cpu_ms{
                    self.right_text(&format!("CPU WAIT {:.1} SIM {:.1} CITY {:.1} PLAN {:.1}",wait,sim,city,plan),w-42.,242.,11.,WHITE);
                    self.right_text(&format!("ACTOR {:.1} PREP {:.1} SUBMIT {:.1} MS",actors,prep,send),w-42.,262.,11.,WHITE);
                }
                #[cfg(feature="astc-textures")]
                self.right_text(&format!("ASTC {} | BANK {:.1} MIB",if d.astc.0>0{format!("4X4 ({})",d.astc.0)}else{"FALLBACK".into()},d.astc.1 as f64/1048576.),w-42.,283.,11.,WHITE);
                return;
            }
            #[cfg(feature="vulkan-lab")]
            if g.engine2_fallback {
                self.right_text("GLES FALLBACK | VULKAN FAILED",w-38.,19.,13.,ACCENT);
                return;
            }
            let fps=g.fps.max(0.);
            let value=if fps>0.1{format!("{:.0} FPS / {:.1} MS",fps,1000./fps)}else{"FPS / - MS".into()};
            self.right_text(&value,w-38.,19.,13.,WHITE);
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
    fn cockpit_and_menus_fit_phone_and_tablet_without_invalid_vertices() {
        let mut game=Game::new();
        game.car.vel=forward(game.car.yaw)*(124./3.6);
        game.car.rpm=6300.;
        game.input.gas=1.;
        for v in [vec2(1040.,720.),vec2(1440.,720.),vec2(1728.,720.),vec2(1280.,800.)]{
            game.layout=v;
            for view in 0..4{
                game.paused=view>=2;game.controls_open=view==3;game.wheel_controls=view!=1;
                let mut hud=Hud::default();
                hud.draw(&game,(v.x as i32,v.y as i32));
                assert!(!hud.0.is_empty()&&hud.0.len()<32000,"HUD vertex budget: {}",hud.0.len());
                for vertex in &hud.0{
                    let p=Vec2::from_array(vertex.pos);
                    assert!(p.is_finite()&&p.x>=-2.&&p.y>=-2.&&p.x<=v.x+2.&&p.y<=v.y+2.,"{v:?} {view} {p:?}");
                }
            }
        }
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
