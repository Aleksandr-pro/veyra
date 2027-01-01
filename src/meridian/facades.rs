// Native Meridian facade modules. UVs use 16-bit local horizontal metric coordinates and exact world heights:
// windows align with actual jambs across all distance tiers. Each lot has a
// stable seed in the spare packed-normal byte, no texture/material duplication.
use super::*;
pub const CURTAIN:u8=157;
pub const STONE_OFFICE:u8=158;
pub const GRAPHITE:u8=159;
pub const BRICK_HOME:u8=160;
pub const STONE_HOME:u8=161;
pub const WHITE_HOME:u8=162;
pub const MIXED:u8=163;
pub const STOREFRONT:u8=169;
pub const STORE_GLASS:u8=170;
const INTERIOR:u32=171<<24;
const INTERIOR_LIGHT:u32=172<<24;
pub const CAST:u32=165<<24;
pub const CLADDING:u32=166<<24;
pub const DARK_TILE:u32=167<<24;
pub const ANODIZED:u32=(113<<24)|0x52595e;
pub const SILVER:u32=(113<<24)|0xa9adb2;
pub const RAIL:u32=(113<<24)|0x35454c;
#[derive(Clone,Copy)]
pub struct Profile{pub module:Vec2,pub half:Vec2,pub inset:f32,pub trim:u32}
pub fn profile(m:u8)->Profile{
    let(a,b,c,d,inset,trim)=match m{
        CURTAIN=>(2.64,3.6,0.455,0.395,0.17,ANODIZED),
        STONE_OFFICE=>(3.05,3.6,0.322,0.335,0.32,CLADDING|0xc5bba9),
        GRAPHITE=>(3.50,3.6,0.456,0.305,0.20,ANODIZED),
        BRICK_HOME=>(3.20,3.2,0.299,0.327,0.28,CAST|0xd1bda5),
        STONE_HOME=>(3.50,3.2,0.365,0.325,0.26,CLADDING|0xd8cebe),
        WHITE_HOME=>(3.80,3.2,0.426,0.325,0.23,SILVER),
        _=>(3.55,3.6,0.427,0.310,0.21,ANODIZED),
    };
    Profile{module:vec2(a,b),half:vec2(c,d),inset,trim}
}
pub fn style(s:District,k:usize)->u8{
    match s{
        District::Residential=>[BRICK_HOME,STONE_HOME,WHITE_HOME][(k>>8)%3],
        District::Retail=>[STONE_OFFICE,MIXED,CURTAIN,STONE_OFFICE,MIXED][(k>>8)%5],
        District::Core=>[CURTAIN,STONE_OFFICE,GRAPHITE][(k>>8)%3],
        _=>MIXED,
    }
}
pub fn quad(m:&mut Mesh,ps:[Vec3;4],ns:[Vec3;4],uv:[Vec2;4],kind:u8,seed:u32){
    for i in [0,1,2,0,2,3]{
        // Horizontal distance uses all sixteen bits; vertical distance
        // comes directly from the actual world-space floor height.
        // This aligns physical jambs to within 2mm, avoiding edge shimmer.
        let u=(uv[i].x/128.*65535.).round().clamp(0.,65535.) as u16;
        let mut vertex=Vertex::new(ps[i],ns[i],0);
        vertex.n[3]=(seed&127) as i8;
        vertex.c=[(u>>8) as u8,(u&255) as u8,0,kind];
        m.0.push(vertex);
    }
}
#[derive(Clone,Copy)]
pub struct Face{
    pub o:Vec3,pub u:Vec3,pub n:Vec3,pub width:f32,pub base:f32,pub kind:u8,pub seed:u32,
}
impl Face{
    fn point(self,u:f32,v:f32,depth:f32)->Vec3{
        self.o+self.u*(u-self.width*0.5)+Y*(self.base+v)+self.n*depth
    }
    fn panel(self,m:&mut Mesh,a:f32,b:f32,c:f32,d:f32,depth:f32){
        if b-a<0.002||d-c<0.002{return}
        let uv=[vec2(a,c),vec2(b,c),vec2(b,d),vec2(a,d)];
        quad(m,uv.map(|p|self.point(p.x,p.y,depth)),[self.n;4],uv,self.kind,self.seed)
    }
    pub fn upper(self,m:&mut Mesh,height:f32,rows:usize){
        let p=profile(self.kind);let count=rows.min((height/p.module.y).floor() as usize);
        for row in 0..count{
            let bottom=row as f32*p.module.y;
            let top=bottom+p.module.y;
            let cy=bottom+p.module.y*0.5;
            let low=cy-p.half.y*p.module.y;let high=cy+p.half.y*p.module.y;
            // Full-width spandrels and only one narrow wall segment between
            // adjacent punched openings. Cutout panes are never coincident.
            self.panel(m,0.,self.width,bottom,low,0.);
            self.panel(m,0.,self.width,high,top,0.);
            let mut x=0.;
            for column in 0..(self.width/p.module.x).ceil() as usize{
                let center=(column as f32+0.5)*p.module.x;
                let l=center-p.half.x*p.module.x;let r=center+p.half.x*p.module.x;
                if l<0.03||r>self.width-0.03{continue}
                self.panel(m,x,l,low,high,0.);
                self.panel(m,l,r,low,high,-p.inset);
                // The four 3D surfaces of each punched opening, including
                // a shade-casting sill and recessed top return.
                let a=self.point(l,low,0.);let b=self.point(r,low,0.);
                let c=self.point(r,high,0.);let d=self.point(l,high,0.);
                let s=self.n*p.inset;
                m.quad(a,b,b-s,a-s,p.trim);
                m.quad(d,d-s,c-s,c,p.trim);
                m.quad(a,a-s,d-s,d,p.trim);
                m.quad(b,c,c-s,b-s,p.trim);
                // A very slender real frame. Texture and shader windows pick
                // up the matching narrow mullions from these metric UVs.
                if matches!(self.kind,STONE_OFFICE|BRICK_HOME|STONE_HOME){
                    let o=(a+b)*0.5+self.n*0.065+Y*0.045;
                    m.quad(o-self.u*((r-l)*0.5+0.10)-self.n*0.09,o+self.u*((r-l)*0.5+0.10)-self.n*0.09,o+self.u*((r-l)*0.5+0.10)+self.n*0.075,o-self.u*((r-l)*0.5+0.10)+self.n*0.075,CLADDING|0xc8c7c0);
                }
                x=r;
            }
            self.panel(m,x,self.width,low,high,0.);
        }
        self.panel(m,0.,self.width,count as f32*p.module.y,height,0.);
    }
    pub fn ribs(self,m:&mut Mesh,height:f32,lod:u8){
        if lod==0{return}
        let profile=profile(self.kind);
        let spaced=match self.kind{CURTAIN=>2,GRAPHITE=>3,STONE_OFFICE=>2,BRICK_HOME=>4,STONE_HOME=>3,WHITE_HOME=>4,_=>3};
        let interval=profile.module.x*spaced as f32;
        let tall=height;
        for i in 1..(self.width/interval).floor() as usize{
            let x=i as f32*interval;
            let depth=if matches!(self.kind,CURTAIN|GRAPHITE){0.14}else{0.19};
            let wide=if matches!(self.kind,CURTAIN|GRAPHITE){0.11}else{0.16};
            // Put architectural piers exactly at module boundaries, never
            // over the glass. Full-body boxes are only these sparse ribs.
            let at=self.point(x,tall*0.5,depth*0.5);
            m.obb(at,self.u*wide,Y*tall,self.n*depth,profile.trim);
        }
    }
    pub fn balconies(self,m:&mut Mesh,height:f32,close:bool){
        if !close{return}
        let p=profile(self.kind);
        let cols=(self.width/p.module.x).floor() as usize;
        if cols<4{return}
        let levels=(height/p.module.y).floor() as usize;
        // Three residential arrangements: pairs of staggered terraces,
        // narrow single stacks and broad recessed loggias.
        let style=(self.seed>>7)%3;
        let columns=[(cols/4).max(1),(cols*3/4).min(cols-1)];
        for (stack,col) in columns.into_iter().enumerate(){
            let center=(col as f32+0.5)*p.module.x;
            let spread=p.module.x*(if style==2{0.91}else{0.78});
            for row in 1..levels{
                if row>=11&&row%2!=0{continue}
                if style==0 && (row+stack)%3==2 {continue}
                let v=row as f32*p.module.y;
                let depth=if style==2{1.50}else{1.22};
                let a=self.point(center-spread*0.5,v,-0.01);
                let b=self.point(center+spread*0.5,v,-0.01);
                let c=b+self.n*depth;let d=a+self.n*depth;
                let slab=if self.kind==BRICK_HOME{CAST|0xd8c7b7}else{CLADDING|0xddd9cd};
                m.quad(a,b,c,d,slab);m.quad(a-Y*0.17,d-Y*0.17,c-Y*0.17,b-Y*0.17,slab);
                m.quad(d,c,c-Y*0.17,d-Y*0.17,slab);
                m.quad(a,d,d-Y*0.17,a-Y*0.17,slab);
                m.quad(c,b,b-Y*0.17,c-Y*0.17,slab);
                // Transparent railings in existing late-glazing pass, with
                // true metal handrail and end posts. Solid lower fascia.
                for (q,r) in [(d,c),(a,d),(c,b)]{
                    m.quad(q+Y*0.12,r+Y*0.12,r+Y*1.04,q+Y*1.04,(SHELTER_GLASS as u32)<<24|0x7d9a9d);
                    let t=r-q;let n=t.cross(Y).normalize_or_zero();
                    m.obb((q+r)*0.5+Y*1.057,t,Y*0.052,n*0.052,RAIL);
                }
                for pt in [d,c,(c+d)*0.5]{
                    m.obb(pt+Y*0.54,self.u*0.055,Y*1.08,self.n*0.055,RAIL);
                }
                // One occasional planter, adds distinct lived-in silhouettes.
                if (self.seed as usize+row*7+stack)%5==0{
                    let pos=d+self.u*0.25-self.n*0.24+Y*0.18;
                    m.obb(pos,self.u*0.43,Y*0.35,self.n*0.38,CAST|0xb1aa95);
                    m.oval(pos+Y*0.21,vec3(0.28,0.24,0.23),0x536b37,5);
                }
            }
        }
    }
}
// Actual ground-floor shop buildings: substantial stone piers, recessed
// display glass, real jambs, lower plinth and narrow canopy/door modules.
// Vertex UVs share the 4.55 m glass bay spacing of the virtual room shader.
// A bounded shallow display room inside the existing building footprint.
// Real surfaces, furniture and light fixtures visible through late glass;
// no simulation or walkable interior is needed for the driving viewpoint.
fn display_room(m:&mut Mesh,p:Vec3,u:Vec3,n:Vec3,w:f32,h:f32,seed:u32){
    let first=m.0.len();
    let depth=2.68;
    let half=w*0.5;
    let floor=if seed%3==0{INTERIOR|0x8b6248}else{INTERIOR|0xb7b2a8};
    let wall=[0xe0d5bf,0xb9c4c8,0xd4c4ac,0x999e9b][(seed as usize>>4)%4]|INTERIOR;
    let trim=INTERIOR|0x5a5149;
    let top=INTERIOR|0xe7dfd0;
    let a=p-u*half;
    let b=p+u*half;
    let c=b-n*depth;
    let d=a-n*depth;
    let roof=Y*(h-0.18);
    // Close the recess so the actual building on the other side can never
    // be seen through the shop, even at an oblique driving camera angle.
    m.quad(a+Y*0.026,b+Y*0.026,c+Y*0.026,d+Y*0.026,floor);
    m.quad(a+roof,d+roof,c+roof,b+roof,top);
    m.quad(d,c,c+roof,d+roof,wall);
    m.quad(a,d,d+roof,a+roof,wall);
    m.quad(c,b,b+roof,c+roof,wall);
    let mid=p-n*1.3+Y*(h-0.24);
    // Real suspended linear fixtures, their own visible diffusers.
    for k in [-1.,1.]{
        let at=mid+u*k*half*0.48;
        let front=at+n*0.19;
        m.quad(front-u*0.45-Y*0.05,front+u*0.45-Y*0.05,front+u*0.45+Y*0.05,front-u*0.45+Y*0.05,trim);
        let q=at-Y*0.055;
        m.quad(q-u*0.42-n*0.15,q+u*0.42-n*0.15,q+u*0.42+n*0.15,q-u*0.42+n*0.15,INTERIOR_LIGHT|0xffedd4);
    }
    match seed%4{
        0=>{
            // Reception/showroom: rear wall relief and a low counter.
            let at=p-n*2.28+u*half*0.27;
            m.obb(at+Y*0.55,u*(w*0.48),Y*1.08,n*0.67,INTERIOR|0x8f7254);
            m.obb(at+Y*1.11,u*(w*0.52),Y*0.10,n*0.82,INTERIOR|0xd5cbbc);
            let q=p-n*2.65+Y*1.85;
            m.quad(q-u*half*0.82-Y*0.38,q+u*half*0.82-Y*0.38,q+u*half*0.82+Y*0.38,q-u*half*0.82+Y*0.38,INTERIOR|0x56616a);
            for k in [-1.,1.]{
                let base=p+u*k*half*0.76-n*0.85;
                m.obb(base+Y*0.25,u*0.35,Y*0.48,n*0.35,INTERIOR|0x777f76);
                greenery::shrub(m,base+Y*0.36,0.34,seed as f32%6.283,false);
            }
        }
        1=>{
            // Cafe: low seating, a service counter and open menu board.
            let at=p-n*2.13;
            m.obb(at+Y*0.53,u*(w*0.82),Y*1.04,n*0.59,INTERIOR|0x72503c);
            m.obb(at+Y*1.08,u*(w*0.86),Y*0.075,n*0.67,INTERIOR|0xc7ae89);
            let table=p-n*0.79-u*half*0.45;
            m.obb(table+Y*0.40,u*0.084,Y*0.74,n*0.084,INTERIOR|0x343b3a);
            m.obb(table+Y*0.79,u*0.78,Y*0.071,n*0.70,INTERIOR|0xb08a62);
            m.obb(table+u*0.61+Y*0.24,u*0.36,Y*0.45,n*0.40,INTERIOR|0x8c6a50);
            m.obb(table-u*0.58+Y*0.24,u*0.36,Y*0.45,n*0.40,INTERIOR|0x8c6a50);
            let menu=p-n*2.65+Y*2.12;
            m.quad(menu-u*half*0.74-Y*0.31,menu+u*half*0.74-Y*0.31,menu+u*half*0.74+Y*0.31,menu-u*half*0.74+Y*0.31,INTERIOR|0x42443e);
            for j in -1..=1{
                let q=menu+Y*j as f32*0.13+n*0.006;
                m.quad(q-u*half*0.53-Y*0.009,q+u*half*0.46-Y*0.009,q+u*half*0.46+Y*0.009,q-u*half*0.53+Y*0.009,INTERIOR|0xd8cbb1);
            }
        }
        _=>{
            // Shop displays: shallow shelving, differently sized stock and
            // a warm/neutral rear panel. No real brands or fake posters.
            let at=p-n*2.37;
            let frame=INTERIOR|[0x6c6255,0x5c686c,0x82775f][(seed as usize>>3)%3];
            for row in 0..3{
                let y=0.42+row as f32*0.63;
                m.obb(at+Y*y,u*w*0.86,Y*0.070,n*0.43,frame);
                for j in 0..3{
                    let width=w*0.15;
                    let shift=(j as f32-1.)*w*0.23;
                    let hy=0.18+((seed as usize+row*3+j)%4) as f32*0.043;
                    let color=[0xb19370,0x829a93,0xc4bbb0,0x9d725b,0x575f66,0xd2b58e][(seed as usize+row*7+j*3)%6]|INTERIOR;
                    // Tiny products use the visible front and top, not twelve
                    // triangles for a box whose back is hidden by the shelves.
                    let q=at+u*shift+Y*(y+hy*0.5+0.05)+n*0.13;
                    let a=q-u*width*0.5-Y*hy*0.5;let b=q+u*width*0.5-Y*hy*0.5;
                    let c=b+Y*hy;let d=a+Y*hy;
                    m.quad(a,b,c,d,color);m.quad(d,c,c-n*0.26,d-n*0.26,color);
                }
            }
            let desk=p+u*half*0.50-n*0.94;
            m.obb(desk+Y*0.39,u*w*0.29,Y*0.78,n*0.57,INTERIOR|0x847769);
            m.obb(desk+Y*0.82,u*w*0.31,Y*0.07,n*0.62,INTERIOR|0xd7c5ab);
        }
    }
    // Every interior and its light fixtures share a stable occupancy seed.
    // Lighting changes with time, not randomly per polygon.
    for v in &mut m.0[first..]{
        if matches!(v.c[3],171|172){v.n[3]=(seed&127) as i8;}
    }
}
pub fn storefront(m:&mut Mesh,o:Vec3,u:Vec3,n:Vec3,width:f32,h:f32,seed:u32,lod:u8){
    let bay=4.55;
    let full=width*2.;
    let wall=if seed%3==0 {CAST|0xafa79b}else{CLADDING|0xc9c0b4};
    let point=|x:f32,y:f32,z:f32|o+u*(x-width)+Y*y+n*z;
    let block=|m:&mut Mesh,a:f32,b:f32,lo:f32,hi:f32,depth:f32,color:u32|{
        if b-a>0.002&&hi-lo>0.002{
            m.quad(point(a,lo,depth),point(b,lo,depth),point(b,hi,depth),point(a,hi,depth),color);
        }
    };
    let lo=0.31;let hi=h-0.65;
    block(m,0.,full,0.,lo,0.,wall);
    block(m,0.,full,hi,h,0.,wall);
    let mut prev=0.;
    for j in 0..(full/bay).ceil() as usize{
        let center=(j as f32+0.5)*bay;
        let a=center-bay*0.44;let b=center+bay*0.44;
        if a<0.04||b>full-0.04{continue}
        block(m,prev,a,lo,hi,0.,wall);
        let d=if lod==2{0.23}else{0.};
        if lod==2{
            let a0=point(a,lo,0.);let b0=point(b,lo,0.);
            let a1=point(a,hi,0.);let b1=point(b,hi,0.);
            m.quad(a0,b0,b0-n*d,a0-n*d,wall);
            m.quad(a1,a1-n*d,b1-n*d,b1,wall);
            m.quad(a0,a0-n*d,a1-n*d,a1,wall);
            m.quad(b0,b1,b1-n*d,b0-n*d,wall);
        }
        if lod==2 {
            display_room(m,point(center,0.,-d-0.012),u,n,b-a,h,seed.rotate_left((j*5%32) as u32));
            block(m,a,b,lo,hi,-d,(STORE_GLASS as u32)<<24|0x98afb4);
        }else{
            let coords=[vec2(a,lo),vec2(b,lo),vec2(b,hi),vec2(a,hi)];
            quad(m,coords.map(|q|point(q.x,q.y,-d)),[n;4],coords,STOREFRONT,seed);
        }
        let tone=if (seed.rotate_left((j%32) as u32))&2==0{ANODIZED}else{SILVER};
        // Actual narrow steel mullions divide display units, without
        // z-fighting a second procedural window plane.
        if lod==2{
            let mid=point(center,(lo+hi)*0.5,-d+0.026);
            m.obb(mid,u*0.075,Y*(hi-lo),n*0.047,tone);
            let above=point(center,hi-0.11,-d+0.03);
            m.obb(above,u*(b-a),Y*0.065,n*0.055,tone);
            if j%3==1{
                let door_x=a+0.89;
                let door=point(door_x,(lo+hi)*0.5,-d+0.044);
                for edge in [-1.,1.]{
                    m.obb(door+u*edge*0.67,u*0.08,Y*(hi-lo),n*0.06,ANODIZED);
                }
                m.obb(door+Y*0.98,u*1.35,Y*0.071,n*0.062,ANODIZED);
                m.obb(door+u*0.48-Y*0.12+n*0.12,u*0.046,Y*0.61,n*0.06,SILVER);
            }
            if j%4==0 && (center-width).abs()>4.8{
                let sign=point(center,h-0.31,0.08);
                m.obb(sign,u*2.76,Y*0.49,n*0.125,ANODIZED);
                sign_panel(m,sign+n*0.069,u*1.30,Y*0.218,((seed as usize+j*3)%12) as u8);
            }
        }
        // Weather canopy below existing sign band; original glazing and door retained.
        #[cfg(feature="city-life")]
        if j%5==(seed as usize%3)+1 && h>=3.5 {
            let q=point(center,h-0.50,0.64);
            // Width is a scalar in local facade coordinates. Never shadow
            // the bay limits with world-space endpoints (scalar - Vec3
            // otherwise produces enormous position-dependent support beams).
            let bay_width:f32=b-a;
            let cover=(113<<24)|if seed&4==0{0x39484d}else{0x8d958d};
            m.obb(q,u*(bay_width+0.22),Y*0.14,n*1.33,cover);
            m.obb(q+n*0.65-Y*0.022,u*(bay_width+0.24),Y*0.18,n*0.065,ANODIZED);
            if lod==2{
                for side in [-1.,1.]{
                    let offset=u*(side*bay_width*0.41);
                    let anchor=q+offset-n*0.61+Y*0.25;
                    let tip=q+offset+n*0.52+Y*0.06;
                    debug_assert!(anchor.distance(tip)<1.2);
                    m.beam(anchor,tip,0.035,0.035,SILVER);
                }
                let l=q-Y*0.076+n*0.45;
                m.quad(l-u*bay_width*0.46-n*0.027,l+u*bay_width*0.46-n*0.027,
                       l+u*bay_width*0.46+n*0.027,l-u*bay_width*0.46+n*0.027,(213<<24)|0xffddb1);
            }
        }
        prev=b;
    }
    block(m,prev,full,lo,hi,0.,wall);
}
pub fn residential_entry(m:&mut Mesh,o:Vec3,u:Vec3,n:Vec3,seed:u32){
    let stone=CLADDING|0xc8beb2;
    let at=o+n*0.07;
    // Portal, independently set back double doors, weather canopy and
    // practical warm entrance light, no commercial advertising.
    m.obb(at+Y*1.35,u*2.85,Y*2.70,n*0.27,ANODIZED);
    for s in [-1.,1.]{
        m.obb(at+u*s*1.55+Y*1.43,u*0.28,Y*2.86,n*0.48,stone);
        let q=at+u*s*0.685+Y*1.40+n*0.15;
        m.quad(q-u*0.64-Y*1.18,q+u*0.64-Y*1.18,q+u*0.64+Y*1.18,q-u*0.64+Y*1.18,(136<<24)|0x42565c);
        m.obb(q-u*s*0.52+Y*0.03+n*0.075,u*0.048,Y*0.58,n*0.08,SILVER);
    }
    m.obb(at+Y*2.79+n*0.69,u*3.38,Y*0.23,n*1.69,stone);
    m.obb(at+Y*2.94+n*0.69,u*3.38,Y*0.071,n*1.75,ANODIZED);
    for s in [-1.,1.]{
        let q=at+Y*2.66+n*0.62+u*s*0.75;
        m.quad(q-u*0.10-n*0.10,q+u*0.10-n*0.10,q+u*0.10+n*0.10,q-u*0.10+n*0.10,(119<<24)|0xffd5a4);
    }
    m.obb(at+Y*0.10+n*0.20,u*3.2,Y*0.19,n*0.61,stone);
    // Door number in raised cast-metal digits on a practical wall plate.
    let plate=at+u*1.76+Y*1.85+n*0.29;
    m.obb(plate,u*0.49,Y*0.32,n*0.105,ANODIZED);
    let digits=[((seed%99+1)/10) as usize,((seed%99+1)%10) as usize];
    let patterns=[0b1110111,0b0010010,0b1011101,0b1011011,0b0111010,0b1101011,0b1101111,0b1010010,0b1111111,0b1111011];
    let bars=[(u*0.+Y*0.095,u*0.055,Y*0.009),(Y*0.,u*0.055,Y*0.009),(-Y*0.095,u*0.055,Y*0.009),
      (u*0.065+Y*0.049,u*0.009,Y*0.041),(u*0.065-Y*0.049,u*0.009,Y*0.041),
      (-u*0.065+Y*0.049,u*0.009,Y*0.041),(-u*0.065-Y*0.049,u*0.009,Y*0.041)];
    for (i,digit) in digits.into_iter().enumerate(){
        let q=plate+u*(i as f32-0.5)*0.19+n*0.057;
        for (k,(p,a,b)) in bars.into_iter().enumerate(){
            if (patterns[digit]>>k)&1!=0{
                let p=p+q;
                m.quad(p-a-b,p+a-b,p+a+b,p-a+b,0xe4dfc7);
            }
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn punched_windows_have_real_insets_and_bounded_geometry(){
        for style in CURTAIN..=MIXED{
            let f=Face{o:vec3(100.,6.18,-2000.),u:X,n:Z,width:35.,base:3.6,kind:style,seed:301};
            let mut near=Mesh::default();let mut far=Mesh::default();
            f.upper(&mut near,28.,2);f.upper(&mut far,28.,0);
            assert!(near.0.len()<2400&&far.0.len()==6);
            assert!(near.0.iter().any(|v|v.c[3]==style&&v.p[2]<f.o.z-0.10));
            assert!(near.0.iter().filter(|v|v.c[3]==style).all(|v|v.n[3]==45&&Vec3::from(v.p).is_finite()));
        }
    }
}
