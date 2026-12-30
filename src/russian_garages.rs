// Small rural outbuildings. Distinct construction types, permanent structure
// in the long-range tile, fasteners and weathering only in the near tile.
// Each garage retains the precise original 5.5 x 6.2 m collision envelope.
use super::*;

const LOG: u32 = 45 << 24;
const BOARD: u32 = 46 << 24;
const SHEET: u32 = 47 << 24;
const RUST: u32 = 48 << 24;
const MASONRY: u32 = 49 << 24;
const HW: f32 = 2.75;
const HD: f32 = 3.10;

// Roof geometry with a timber or masonry gable behind the thin eaves.
// An asphalt-felt low mono-pitch version is common on older brick garages.
fn shell_roof(m: &mut Mesh, o: Vec3, s: Vec3, f: Vec3, h: f32,
              rise: f32, mono: bool, wall: u32, paint: u32) {
    let rw = HW + 0.23;
    let rd = HD + 0.28;
    let p = |x: f32, z: f32, y: f32| o + s*x + f*z + Y*y;
    let height = |x: f32| h + if mono {
        rise*(1.0 - (x + HW)/(2.0*HW))
    } else {
        rise*(1.0 - x.abs()/HW)
    };
    let roof_y = |x: f32| height(x) + 0.08;
    if mono {
        m.quad(p(-rw,-rd,roof_y(-rw)),p(-rw,rd,roof_y(-rw)),
               p(rw,rd,roof_y(rw)),p(rw,-rd,roof_y(rw)),paint);
        for z in [-HD, HD] {
            // Opposite winding on the back face.
            let (a,b) = if z > 0. { (-HW,HW) } else { (HW,-HW) };
            m.quad(p(a,z,h-0.015),p(b,z,h-0.015),
                   p(b,z,height(b)),p(a,z,height(a)),wall);
        }
        // Close tall side below sloping roof.
        box_at(m,o-s*(HW-0.055)+Y*(h+rise*0.5),s,f,0.11,rise,HD*2.,wall);
    } else {
        m.quad(p(-rw,-rd,roof_y(-rw)),p(-rw,rd,roof_y(-rw)),
               p(0.,rd,roof_y(0.)),p(0.,-rd,roof_y(0.)),paint);
        m.quad(p(0.,-rd,roof_y(0.)),p(0.,rd,roof_y(0.)),
               p(rw,rd,roof_y(rw)),p(rw,-rd,roof_y(rw)),paint);
        for z in [-HD, HD] {
            if z > 0. {
                m.tri(p(-HW,z,h-0.015),p(HW,z,h-0.015),p(0.,z,h+rise),wall);
            } else {
                m.tri(p(HW,z,h-0.015),p(-HW,z,h-0.015),p(0.,z,h+rise),wall);
            }
        }
        m.beam(p(0.,-rd,roof_y(0.)+0.035),p(0.,rd,roof_y(0.)+0.035),0.22,0.11,tint(paint,0.82));
    }
    // Fascia hides the end of thin sheet metal and gives a solid eave.
    // The roof overhang is above the car, not an extra ground obstacle.
    for x in [-rw,rw] {
        m.beam(p(x,-rd,roof_y(x)-0.09),p(x,rd,roof_y(x)-0.09),0.12,0.17,tint(paint,0.65));
    }
    for z in [-rd,rd] {
        let spans = if mono {[(-rw,rw),(rw,rw)]} else {[(-rw,0.),(0.,rw)]};
        for (a,b) in spans {
            if b>a {
                m.beam(p(a,z,roof_y(a)-0.04),p(b,z,roof_y(b)-0.04),0.11,0.14,tint(paint,0.70));
            }
        }
    }
}

fn gutter(m: &mut Mesh,o: Vec3,s: Vec3,f: Vec3,h: f32,roof_rise:f32,mono:bool) {
    let rw=HW+0.28;
    let rd=HD+0.27;
    let paint=0x788384;
    // Real half-round gutters on both low eaves, or the low side of a lean-to.
    for sign in [-1.,1.] {
        if mono && sign<0. {continue}
        let y=h+ if mono {-roof_rise*0.05} else {-roof_rise*0.09};
        let a=o+s*(rw*sign)-f*rd+Y*y;
        let b=o+s*(rw*sign)+f*rd+Y*y;
        m.pipe(a,b,0.067,0.067,paint,6);
        for z in [-2.2,0.,2.2] {
            let p=o+s*(rw*sign)+f*z+Y*y;
            m.obb(p,s*0.18,Y*0.055,f*0.08,0x515c5d);
        }
        // Rear downpipe, kept tucked against the wall (no free obstacles).
        let x=sign*(HW-0.07);
        let q=o+s*x-f*(HD-0.14);
        let t=q+Y*(y-0.23);
        m.pipe(a,t,0.047,0.047,paint,5);
        m.pipe(t,q+Y*0.27,0.045,0.045,paint,6);
        m.pipe(q+Y*0.27,q+Y*0.13-f*0.14,0.045,0.045,paint,6);
    }
}

// Slatted timber, pressed corrugated sheets and painted welded steel doors.
// Heavy framing exists at range. Hinges/staples and hinges' mounting plates
// use actual geometry rather than a flat painted decal.
fn gates(m: &mut Mesh,o:Vec3,s:Vec3,f:Vec3,dw:f32,dh:f32,style:usize,paint:u32,detail:bool) {
    let base=o+Y*0.10+f*(HD-0.065);
    let p=|x:f32,y:f32,z:f32|base+s*x+Y*y+f*z;
    let frame=if style==0 || style==3 {BOARD|0x574b3c} else {RUST|0x4d5654};
    let metal=RUST|0x484e4f;
    if !detail {
        // Two independent leaves and the dark daylight gap along the seam.
        box_at(m,p(0.,dh/2.,-0.025),s,f,dw+0.13,dh+0.11,0.075,0x303433);
        for sign in [-1.,1.] {
            let width=dw*0.5-0.025;
            box_at(m,p(sign*dw*0.25,dh*0.5,0.),s,f,width,dh,0.12,paint);
        }
        for sign in [-1.,1.] {
            box_at(m,p(sign*(dw*0.5+0.045),dh*0.5,0.025),s,f,0.11,dh+0.10,0.08,frame);
        }
        box_at(m,p(0.,dh+0.06,0.025),s,f,dw+0.22,0.12,0.08,frame);
        return;
    }
    // Recessed perimeter, panel folds, and visible external frame.
    for sign in [-1.,1.] {
        let x=sign*dw*0.25;
        let half=dw*0.25-0.05;
        for y in [0.13,dh-0.13] {
            box_at(m,p(x,y,0.071),s,f,half*2.,0.09,0.026,frame);
        }
        if style==0 || style==3 {
            // Braces on plank doors: diagonal members between lower and upper rail.
            for k in 0..7 {
                let xx=x-half+k as f32*(half*2./7.);
                box_at(m,p(xx,dh*0.5,0.063),s,f,0.025,dh-0.32,0.015,tint(paint,0.75));
            }
            let a=p(x-sign*(half-0.05),0.23,0.085);
            let b=p(x+sign*(half-0.05),dh-0.23,0.085);
            // Quad facing the exterior; avoids vertical-beam degeneracy.
            let u=s*0.055;
            m.quad(a-u,a+u,b+u,b-u,tint(frame,1.17));
        } else if style==1 || style==4 {
            // Pressed-metal flutes catch the low afternoon light.
            for k in 0..8 {
                let xx=x-half+0.07+k as f32*(half*2.-0.14)/7.;
                box_at(m,p(xx,dh*0.5,0.069),s,f,0.035,dh-0.28,0.024,tint(paint,1.13));
            }
        } else {
            for y in [dh*0.37,dh*0.68] {
                box_at(m,p(x,y,0.068),s,f,half*1.89,0.062,0.027,tint(paint,1.10));
            }
        }
        // Three strap hinges per leaf; hinge axis aligned with the jamb.
        for y in [0.30,dh*0.50,dh-0.31] {
            let hinge_x=sign*(dw*0.5-0.035);
            box_at(m,p(hinge_x-sign*0.17,y,0.089),s,f,0.39,0.075,0.042,metal);
            m.pipe(p(hinge_x,y-0.095,0.103),p(hinge_x,y+0.095,0.103),0.036,0.036,metal,6);
            for n in [0.11,0.27] {
                box_at(m,p(hinge_x-sign*n,y,0.115),s,f,0.035,0.035,0.018,0x9b9c8b);
            }
        }
    }
    // Steel hasp and padlock; separate grab handles for the two doors.
    box_at(m,p(0.,1.03,0.087),s,f,0.35,0.09,0.042,metal);
    for sign in [-1.,1.] {
        let x=sign*0.26;
        m.pipe(p(x,1.09,0.09),p(x,1.09,0.16),0.018,0.018,metal,5);
        m.pipe(p(x,0.91,0.09),p(x,0.91,0.16),0.018,0.018,metal,5);
        m.pipe(p(x,0.91,0.16),p(x,1.09,0.16),0.018,0.018,metal,5);
    }
    m.pipe(p(-0.045,0.99,0.125),p(-0.045,0.93,0.125),0.025,0.025,0xa6aaa5,6);
    box_at(m,p(-0.045,0.89,0.13),s,f,0.10,0.095,0.055,0x736b4b);
}

pub(super) fn build(b:&mut Builder,w:&mut World,gp:Vec2,side:Vec3,front:Vec3,id:usize) {
    let style=id%5;
    let mut rng=Rng(413957+id as u32*389);
    let wall=[LOG|0x80705b,MASONRY|0xab8972,MASONRY|0x9c604b,BOARD|0x66766b,SHEET|0x8c9188][style];
    let roof_paint=[SHEET|0x656769,ROOF|0x596062,SHEET|0x6d7976,SHEET|0x737267,SHEET|0x655e55][style];
    let gate=[BOARD|0x74664f,RUST|0x58665a,RUST|0x5c7778,BOARD|0x788271,RUST|0x775c4c][style];
    let eave=[2.72,2.68,2.92,2.51,2.64][style]+rng.range(-0.04,0.04);
    let rise=[1.02,0.47,0.86,0.78,0.61][style];
    let mono=style==1;
    let door_w=[3.74,4.11,4.05,3.82,4.18][style];
    let door_h=(eave-0.35).min(2.48);
    let y=building_ground(w,gp,side,front,HW,HD)+0.12;
    let o=lift(gp,y);
    let mut low=y;
    for x in [-HW,0.,HW] {
        for z in [-HD,0.,HD] {
            low=low.min(w.ground(gp+(side*x+front*z).xz()));
        }
    }
    let depth=(y-low+0.22).max(0.55);
    // Continuous masonry plinth to avoid floating foundations on hill lots.
    let m=b.here(o,false);
    box_at(m,o-Y*(depth*0.5-0.025),side,front,HW*2.,depth+0.05,HD*2.,CEMENT|0x928a7c);
    // Build the actual facade aperture, rather than placing doors onto a
    // solid featureless box: face of gate ends at the original wall plane.
    box_at(m,o-front*(HD-0.09)+Y*(eave*0.5),side,front,HW*2.,eave,0.18,wall);
    for sign in [-1.,1.] {
        box_at(m,o+side*(sign*(HW-0.09))+Y*(eave*0.5),side,front,0.18,eave,HD*2.,wall);
        let colw=(HW*2.-door_w-0.16)*0.5;
        box_at(m,o+side*(sign*(HW-colw*0.5))+front*(HD-0.09)+Y*(eave*0.5),
               side,front,colw,eave,0.18,wall);
    }
    let lintel=eave-door_h-0.1;
    box_at(m,o+front*(HD-0.09)+Y*(eave-lintel*0.5),side,front,door_w+0.16,lintel,0.18,wall);
    // Raised threshold: the physical closure still uses the complete box.
    box_at(m,o+front*(HD-0.07)+Y*0.05,side,front,door_w+0.16,0.10,0.14,CEMENT|0x9e9d91);
    shell_roof(m,o,side,front,eave,rise,mono,wall,roof_paint);
    gates(m,o,side,front,door_w,door_h,style,gate,false);

    let m=b.here(o,true);
    // A little plinth line and characteristic corner boards catch light.
    for sign in [-1.,1.] {
        if style==0 || style==3 || style==4 {
            for z in [-1.,1.] {
                box_at(m,o+side*(sign*(HW-0.07))+front*(z*(HD-0.07))+Y*(eave*0.5),
                       side,front,0.14,eave,0.14,tint(wall,0.76));
            }
        }
        let p=o+side*(sign*(HW-0.04))+Y*0.15;
        box_at(m,p,side,front,0.08,0.15,HD*2.,CEMENT|0x8b8778);
    }
    gates(m,o,side,front,door_w,door_h,style,gate,true);
    if style!=3 {gutter(m,o,side,front,eave,rise,mono);}
    // Small high ventilation grille and clerestory: sheds should have no
    // huge shiny windows. Slightly recessed from the fascia.
    let side_normal=side;
    let v=o+side*(HW+0.003)+front*(-0.39*HD)+Y*(eave-0.7);
    let u=Y.cross(side_normal);
    box_at(m,v,u,side_normal,0.70,0.44,0.04,RUST|0x545a54);
    box_at(m,v+side_normal*0.024,u,side_normal,0.61,0.34,0.026,0x26312f);
    for i in -2..=2 {
        box_at(m,v+side_normal*0.042+Y*(i as f32*0.06),u,side_normal,0.56,0.027,0.025,0x828881);
    }
    // Patch of differently coloured board/brick repairs, lying flush with
    // the wall. Irregular weathered tone, not giant fake black staining.
    for _ in 0..5 {
        let z=rng.range(-2.4,2.4);
        let yy=rng.range(0.21,0.63);
        let c=tint(wall,rng.range(0.73,0.90));
        let p=o-side*(HW+0.002)+front*z+Y*yy;
        let half=rng.range(0.10,0.35);
        m.quad(p-front*half-Y*0.055,p+front*half-Y*0.055,
               p+front*half+Y*0.055,p-front*half+Y*0.055,c);
    }
    // Porcelain/steel outdoor lamp above the doors, small number plate.
    let lamp=o+Y*(eave-0.075)+front*(HD-0.015)+side*(door_w*0.49);
    box_at(m,lamp,side,front,0.21,0.17,0.08,0x555850);
    box_at(m,lamp-front*0.005-Y*0.029,side,front,0.16,0.09,0.105,0xd0c6a2);
    let plaque=o+front*(HD+0.009)+side*(HW-0.38)+Y*(eave-0.36);
    box_at(m,plaque,side,front,0.27,0.15,0.025,0x646d63);
    box_at(m,plaque+front*0.017,side,front,0.22,0.10,0.014,0xc8c2a7);

    // Door apron follows the terrain, never floats or cuts through the
    // existing house. It is deliberately a short threshold rather than a
    // fictitious road through lots or an extra driveway collider.
    let a=gp+front.xz()*(HD+0.02);
    let end=gp+front.xz()*(HD+0.86);
    let half=door_w*0.47;
    let mut safe=true;
    for t in [0.,0.5,1.] {
        for x in [-half,0.,half] {
            let q=a.lerp(end,t)+side.xz()*x;
            if w.ground(q)>y+0.22 || w.ground(q)<y-0.40
                || w.nearby(q).iter().any(|obs|q.distance(obs.center)<obs.radius+0.17) {
                safe=false;
            }
        }
    }
    if safe {
        let a_l=a-side.xz()*half;
        let a_r=a+side.xz()*half;
        let e_l=end-side.xz()*half;
        let e_r=end+side.xz()*half;
        let at=|q|lift(q,w.terrain(q)+0.046);
        let mesh=b.here(o,true);
        mesh.quad(at(a_l),at(e_l),at(e_r),at(a_r),CEMENT|0xa6a193);
        for t in [0.2,0.55,0.9] {
            let q=a.lerp(end,t);
            // Clear grass only along the short approach, not the whole lot.
            for x in [-half*0.7,0.,half*0.7] {
                w.clear_grass(q+side.xz()*x,half*0.36);
            }
        }
    }
    wall_box(w,gp,side,front,HW,HD);
}
