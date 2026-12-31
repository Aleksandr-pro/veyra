// Linux EGL pbuffer smoke test and offscreen capture. Writes binary RGB PPM.
use std::ffi::c_void;
use std::io::Write;
use std::ptr::null;
use veyra::*;
type Ptr = *mut c_void;
#[link(name = "libEGL.so.1", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn eglGetDisplay(p: Ptr) -> Ptr;
    fn eglInitialize(d: Ptr, m: *mut i32, n: *mut i32) -> i32;
    fn eglChooseConfig(d: Ptr, a: *const i32, c: *mut Ptr, n: i32, b: *mut i32) -> i32;
    fn eglCreatePbufferSurface(d: Ptr, c: Ptr, a: *const i32) -> Ptr;
    fn eglCreateContext(d: Ptr, c: Ptr, s: Ptr, a: *const i32) -> Ptr;
    fn eglMakeCurrent(d: Ptr, r: Ptr, w: Ptr, c: Ptr) -> i32;
    fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, t: u32, p: *mut u8);
    fn glGetError() -> u32;
    fn glFinish();
}
unsafe fn frame_digest(w:i32,h:i32,i:usize){
    if std::env::var_os("VEYRA_FRAME_DIGEST").is_none(){return;}
    use std::hash::{Hash,Hasher};
    let mut pixels=vec![0u8;(w*h*4) as usize];
    glReadPixels(0,0,w,h,0x1908,0x1401,pixels.as_mut_ptr());assert_eq!(glGetError(),0);
    let mut hash=std::collections::hash_map::DefaultHasher::new();pixels.hash(&mut hash);
    eprintln!("FRAME {i:03} {:016x}",hash.finish());
}
fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let w = args.get(1).and_then(|x| x.parse().ok()).unwrap_or(1440);
    let h = args.get(2).and_then(|x| x.parse().ok()).unwrap_or(720);
    let mode = args.get(3).map_or("start", |s| s.as_str());
    unsafe {
        std::env::set_var("EGL_PLATFORM", "surfaceless");
        let d = eglGetDisplay(null::<u8>() as Ptr);
        let mut n = 0;
        let mut cfg = std::ptr::null_mut();
        assert_ne!(eglInitialize(d, &mut n, &mut 0), 0);
        let attr = [
            0x3033, 1, 0x3040, 0x40, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3038,
        ];
        assert_ne!(eglChooseConfig(d, attr.as_ptr(), &mut cfg, 1, &mut n), 0);
        assert!(n > 0);
        let surface = eglCreatePbufferSurface(d, cfg, [0x3057, w, 0x3056, h, 0x3038].as_ptr());
        let ctx = eglCreateContext(d, cfg, std::ptr::null_mut(), [0x3098, 3, 0x3038].as_ptr());
        assert_ne!(eglMakeCurrent(d, surface, surface, ctx), 0);
        let t = std::time::Instant::now();
        let mut game = Game::new();
        eprintln!("Map {:?}", t.elapsed());
        let mut renderer = Renderer::new();
        if mode.starts_with("wet") || mode == "film" {
            game.key(13, true);
        }
        if mode=="perf-sweep" {
            let p=game.world.nearest(glam::vec2(1479.,201.));
            game.car=physics::Car::on_surface(&game.world,p.pos,road::heading(p.dir));
            for _ in 0..180{game.advance(physics::DT);}
            game.frame(&mut renderer,w as u32,h as u32,0.);glFinish();
            let unit=(h as f32/720.).min(w as f32/1040.);
            let lookx=w as f32*0.50;let looky=h as f32*0.31;
            game.touch(86,lookx,looky,true);game.key(0,true);
            let mut min=usize::MAX;let mut max=0usize;let mut cuts=0usize;
            let mut ms=Vec::new();
            for i in 0..48{
                // Sweep all the way around the car while moving; the second
                // half also exercises wet reflection clipping and draw passes.
                let yaw=i as f32/47.*std::f32::consts::TAU;
                game.touch_move(86,lookx+yaw/0.007*unit,looky);
                if i==24{game.world.wet=true;}
                if i==40{game.key(0,false);game.key(1,true);}
                let t=std::time::Instant::now();
                game.frame(&mut renderer,w as u32,h as u32,1./60.);glFinish();
                assert_eq!(glGetError(),0);assert!(game.car.pos.is_finite());
                let elapsed=t.elapsed();ms.push(elapsed.as_secs_f64()*1000.);
                renderer.set_stream_headroom(elapsed.as_micros()<28_000);frame_digest(w,h,i);
                min=min.min(renderer.triangles);max=max.max(renderer.triangles);cuts+=renderer.bvh_rejected_tiles;
            }
            ms.sort_by(|a,b|a.total_cmp(b));
            eprintln!("48 moving 360-degree frames, dry/wet; tris {min}..{max}, {cuts} rejected tiles, p50 {:.1} ms, p95 {:.1} ms, position {:?}",ms[24],ms[45],game.car.pos);
            assert!(min<max&&cuts>100&&game.world.drive_bounds(game.car.pos));return;
        }
        if mode == "wetpad" {
            game.key(11, true);
        }
        if mode == "wetmenu" {
            game.pause();
        }
        if mode.ends_with("hood") || mode.ends_with("cabin") {
            for _ in 0..if mode.ends_with("hood") { 3 } else { 2 } {
                game.key(6, true);
                game.key(6, false);
            }
        }
        if mode == "leftcabin" || mode == "rightcabin" {
            game.frame(&mut renderer, w as u32, h as u32, 0.);
            let unit = h as f32 / 720.;
            let x = w as f32 * 0.46;
            let y = h as f32 * 0.34;
            let yaw = if mode == "leftcabin" { -0.52 } else { 0.52 };
            game.touch(98, x, y, true);
            game.touch(98, x + yaw / 0.007 * unit, y, true);
            for _ in 0..45 {
                game.advance(physics::DT);
            }
        }
        if mode == "drivecabin" || mode == "brakecabin" {
            game.key(0, true);
            for _ in 0..350 {
                game.advance(physics::DT);
            }
            if mode == "brakecabin" {
                game.key(0, false);
                game.key(1, true);
                for _ in 0..35 {
                    game.advance(physics::DT);
                }
            }
        }
        if matches!(mode, "controls" | "wheelinputs" | "arrows" | "arrowsinputs") {
            game.frame(&mut renderer, w as u32, h as u32, 0.);
            let unit = (h as f32 / 720.).min(w as f32 / 1040.);
            let lw = w as f32 / unit;
            let lh = h as f32 / unit;
            if mode == "controls" {
                game.pause();
                game.touch(88, (lw - 120.) * unit, 80. * unit, true);
                game.touch(88, (lw - 120.) * unit, 80. * unit, false);
            } else {
                if mode.starts_with("arrows") {
                    game.set_control_preferences(ControlPreferences {
                        wheel: false,
                        assisted: true,
                        sensitivity: 1,
                    });
                }
                if mode.ends_with("inputs") {
                    let center_y = if mode.starts_with("arrows") {
                        lh - 116.
                    } else {
                        lh - 144.
                    };
                    let center_x = if mode.starts_with("arrows") {
                        249.
                    } else {
                        178.
                    };
                    game.touch(21, center_x * unit, center_y * unit, true);
                    if !mode.starts_with("arrows") {
                        game.touch_move(21, (center_x + 57.) * unit, center_y * unit);
                    }
                    game.touch(22, (lw - 91.) * unit, (lh - 143.) * unit, true);
                    game.touch_move(22, (lw - 91.) * unit, (lh - 143. + 48.) * unit);
                    game.touch(23, (lw - 231.) * unit, (lh - 110.) * unit, true);
                    game.touch_move(23, (lw - 231.) * unit, (lh - 110. + 66.) * unit);
                    for _ in 0..20 {
                        game.advance(physics::DT);
                    }
                }
            }
        }
        if mode == "coast" {
            let mut video = std::io::BufWriter::new(std::io::stdout().lock());
            let mut pixels = vec![0u8; (w * h * 4) as usize];
            game.key(6, true);
            game.key(6, false);
            game.frame(&mut renderer, w as u32, h as u32, 0.);
            let unit = h as f32 / 720.;
            game.touch(90, 530. * unit, 215. * unit, true);
            for i in 0..144 {
                if i == 30 {
                    game.key(0, true);
                }
                if i == 99 {
                    game.key(0, false);
                }
                if i == 72 {
                    game.key(13, true);
                }
                let x = 1.36 - 1.29 * (i as f32 / 143.).powf(1.45);
                game.touch(90, (530. + x / 0.007) * unit, 215. * unit, true);
                game.frame(&mut renderer, w as u32, h as u32, 1. / 24.);
                glReadPixels(0, 0, w, h, 0x1908, 0x1401, pixels.as_mut_ptr());
                assert_eq!(glGetError(), 0);
                video.write_all(&pixels).unwrap();
            }
            return;
        }
        if mode=="glassorbit" {
            // Real orbit control, viewed from behind the parked Huracan.
            game.car=physics::Car::on_surface(&game.world,glam::vec2(550.0,193.2),-1.86);
            for _ in 0..180 {game.advance(physics::DT);}
            game.frame(&mut renderer,w as u32,h as u32,0.);
            let unit=(h as f32/720.).min(w as f32/1040.);
            let lookx=w as f32*0.48;let looky=h as f32*0.33;
            game.touch(92,lookx,looky,true);
            let mut video=std::io::BufWriter::new(std::io::stdout().lock());
            let mut pixels=vec![0u8;(w*h*4)as usize];
            let mut mirror_updates=0;
            for i in 0..144 {
                let orbit=-0.32+0.72*road::smooth(i as f32/143.);
                game.touch_move(92,lookx+orbit/0.007*unit,looky);
                game.frame(&mut renderer,w as u32,h as u32,1./24.);
                mirror_updates+=renderer.glass_reflections;
                glReadPixels(0,0,w,h,0x1908,0x1401,pixels.as_mut_ptr());assert_eq!(glGetError(),0);
                video.write_all(&pixels).unwrap();
            }
            eprintln!("Glass orbit: 144 actual frames, {mirror_updates} planar texture refreshes");
            assert!(mirror_updates>=3);
            return;
        }
        if mode=="mygaragetour" {
            // Real game controls: approach closed shutters, wait for the
            // automatic gate, enter a marked bay and stop under the lights.
            let p=glam::vec2(559.0,garage::BAY_Z[1]);
            game.car=physics::Car::on_surface(&game.world,p,-std::f32::consts::FRAC_PI_2);
            game.world.garage_open=0.;
            for _ in 0..120 {game.advance(physics::DT);}
            game.frame(&mut renderer,w as u32,h as u32,0.);
            let unit=(h as f32/720.).min(w as f32/1040.);
            let lw=w as f32/unit;let lh=h as f32/unit;
            let gx=(lw-91.)*unit;let gy=(lh-143.)*unit;
            let bx=(lw-231.)*unit;let by=(lh-110.)*unit;
            game.touch(71,gx,gy,true);game.touch_move(71,gx,gy+126.*unit);
            game.touch(72,bx,by,true);game.touch_move(72,bx,by+99.*unit);
            let mut mix=sound::Synth::default();
            let mut audio=std::io::BufWriter::new(std::fs::File::create("synth.f32").unwrap());
            let mut video=std::io::BufWriter::new(std::io::stdout().lock());
            let mut pixels=vec![0u8;(w*h*4)as usize];let mut chunk=[0f32;2000];
            let mut peak=0f32;let mut stopped=false;
            for i in 0..240 {
                let dist=(game.car.pos.x-538.4).max(0.);
                let target=(dist*1.3).min(3.3);
                let speed=game.car.speed();let error=target-speed;
                let gas=if stopped||dist<0.3{0.}else{(0.08+error*0.20).clamp(0.,0.55)};
                let brake=if stopped{0.}else{(-error*0.28).clamp(0.,0.65)};
                if dist<0.42&&speed<0.35 {stopped=true;game.touch(71,gx,gy,false);game.touch(72,bx,by,false);}
                if !stopped {game.touch_move(71,gx,gy+(1.-gas)*126.*unit);game.touch_move(72,bx,by+(1.-brake)*99.*unit);}
                if i==205{for _ in 0..3{game.key(6,true);game.key(6,false);}}
                game.frame(&mut renderer,w as u32,h as u32,1./24.);
                peak=peak.max(game.car.impact);
                glReadPixels(0,0,w,h,0x1908,0x1401,pixels.as_mut_ptr());assert_eq!(glGetError(),0);
                video.write_all(&pixels).unwrap();mix.fill(&mut chunk,48000.);
                for s in chunk {audio.write_all(&s.to_le_bytes()).unwrap();}
                if i%24==0{eprintln!("garage frame={i} pos={:?} speed={:.2} open={:.3} impact={:.4}",game.car.pos,game.car.speed()*3.6,game.world.garage_open,peak);}
            }
            eprintln!("garage final {:?}, peak {peak:.4}, gate {:.3}, speed {:.3}",game.car.pos,game.world.garage_open,game.car.speed());
            assert!(garage::inside(game.car.pos)&&peak<0.02);
            return;
        }
        if mode=="islandtour"||mode=="dirttour"||mode=="wetdirttour"||mode=="villagetour" {
            let dirt=mode.contains("dirt");
            let (x,z)=if mode=="villagetour"{(580.,175.)}else if mode=="wetdirttour"{(666.,337.)}else if dirt{(621.,25.)}else{(418.,175.)};
            let nearest=game.world.nearest(glam::vec2(x,z));
            game.car=physics::Car::on_surface(&game.world,nearest.pos+road::right(nearest.dir)*if dirt{0.75}else{2.2},road::heading(nearest.dir));
            for _ in 0..180 {game.advance(physics::DT);}
            game.frame(&mut renderer,w as u32,h as u32,0.);
            let unit=(h as f32/720.).min(w as f32/1040.);
            let lw=w as f32/unit;let lh=h as f32/unit;
            let wx=178.*unit;let wy=(lh-144.)*unit;
            let gx=(lw-91.)*unit;let gy=(lh-143.)*unit;
            let bx=(lw-231.)*unit;let by=(lh-110.)*unit;
            game.touch(70,wx,wy,true);
            game.touch(71,gx,gy,true);
            game.touch(72,bx,by,true);
            game.touch_move(72,bx,by+99.*unit);
            let mut mix=sound::Synth::default();
            let mut audio=std::io::BufWriter::new(std::fs::File::create("synth.f32").unwrap());
            let mut video=std::io::BufWriter::new(std::io::stdout().lock());
            let mut pixels=vec![0u8;(w*h*4)as usize];let mut chunk=[0f32;2000];
            let mut peak=0f32;
            let lookx=lw*0.49*unit;let looky=230.*unit;
            game.touch(73,lookx,looky,true);
            for i in 0..216 {
                let f=road::forward(game.car.yaw);let speed=game.car.speed();
                let mut aim=game.world.nearest(game.car.pos+f*(7.+speed*0.35));
                if aim.dir.dot(f)<0. {aim.dir=-aim.dir;}
                let offset=if dirt{0.65}else{2.1};
                let dir=(aim.pos+road::right(aim.dir)*offset-game.car.pos).normalize_or_zero();
                let steer=(f.perp_dot(dir)*2.0-game.car.spin*0.14).clamp(-1.,1.);
                let target=if mode=="villagetour"{9.2}else if dirt{13.0}else{24.0};
                let error=target-speed;
                let gas=(0.14+error*0.19).clamp(0.,1.);
                let brake=(-error*0.15).clamp(0.,0.65);
                game.touch_move(70,wx+steer*104.*unit,wy);
                game.touch_move(71,gx,gy+(1.-gas)*126.*unit);
                game.touch_move(72,bx,by+(1.-brake)*99.*unit);
                let look=if mode=="villagetour"{0.93*road::smooth((i as f32-12.)/28.)-1.82*road::smooth((i as f32-95.)/42.)}else{road::smooth((i as f32-62.)/32.)*(1.-road::smooth((i as f32-167.)/38.))*0.92};
                game.touch_move(73,lookx+look/0.007*unit,looky);
                game.frame(&mut renderer,w as u32,h as u32,1./24.);
                peak=peak.max(game.car.impact);
                assert!(game.car.pos.is_finite() && game.world.drive_bounds(game.car.pos));
                glReadPixels(0,0,w,h,0x1908,0x1401,pixels.as_mut_ptr());assert_eq!(glGetError(),0);
                video.write_all(&pixels).unwrap();mix.fill(&mut chunk,48000.);
                for s in chunk{audio.write_all(&s.to_le_bytes()).unwrap();}
                if i%48==0 {eprintln!("tour frame={i} pos={:?} speed={:.1} dirt={:.2} peak={peak:.3}",game.car.pos,game.car.speed()*3.6,game.car.roughness);}
            }
            eprintln!("Tour final {:?}, peak impact {peak:.4}, coating {:?}, water {:.3}",game.car.pos,game.car.grime,game.car.water_mix);
            assert!(peak<0.02);
            return;
        }
        if mode == "film" || mode == "pulse" {
            let mut mix = sound::Synth::default();
            let mut audio = std::io::BufWriter::new(std::fs::File::create("synth.f32").unwrap());
            let mut video = std::io::BufWriter::new(std::io::stdout().lock());
            let mut pixels = vec![0u8; (w * h * 4) as usize];
            let mut chunk = [0f32; 2000];
            let demo = mode == "pulse";
            if demo {
                game.frame(&mut renderer, w as u32, h as u32, 0.);
            }
            for i in 0..if demo { 192 } else { 264 } {
                if demo {
                    // A preview driver follows the coastal centre line with the
                    // same touch/keyboard events as a human player.
                    let f = road::forward(game.car.yaw);
                    let ahead = 7. + game.car.speed() * 0.44;
                    let aim = game.world.nearest(game.car.pos + f * ahead);
                    let d = (aim.pos + road::right(aim.dir) * 2.36 - game.car.pos).normalize();
                    let steer = (f.perp_dot(d) * 1.75 - game.car.spin * 0.085).clamp(-1., 1.);
                    let unit = h as f32 / 720.;
                    if i == 0 {
                        game.touch(42, 178. * unit, 576. * unit, true);
                    }
                    game.touch_move(42, (178. + steer * 104.) * unit, 576. * unit);
                    if i == 62 || i == 156 {
                        for _ in 0..2 {
                            game.key(6, true);
                            game.key(6, false);
                        }
                    }
                    // Exercise the real pedal touch path, not keyboard gas.
                    let logical_w = w as f32 / unit;
                    let gx = (logical_w - 91.) * unit;
                    let gy = 577. * unit;
                    let bx = (logical_w - 231.) * unit;
                    let by = 610. * unit;
                    match i {
                        8 | 157 => game.touch(43, gx, gy, true),
                        80 => game.touch_move(43, gx, gy + 48. * unit),
                        128 => game.touch(43, gx, gy, false),
                        136 => game.touch(44, bx, by, true),
                        143 => game.touch_move(44, bx, by + 33. * unit),
                        154 => game.touch(44, bx, by, false),
                        _ => (),
                    }
                } else {
                    if i < 32 {
                        let x = (1.0 - i as f32 / 32.).powi(2) * 0.98;
                        if i == 0 {
                            game.touch(99, 520., 214., true);
                        }
                        game.touch(99, 520. + x / 0.007 * h as f32 / 720., 214., true);
                        if i == 31 {
                            game.touch(99, 520., 214., false);
                        }
                    }
                    match i {
                        22 => game.key(0, true),
                        102 => game.key(2, true),
                        110 => game.key(4, true),
                        117 => game.key(4, false),
                        119 => game.key(0, false),
                        124 => game.key(2, false),
                        158 => {
                            game.key(11, true);
                            game.key(8, true);
                            game.key(0, true);
                            game.key(6, true);
                        }
                        193 => game.key(3, true),
                        201 => game.key(4, true),
                        208 => game.key(4, false),
                        227 => game.key(3, false),
                        243 => game.key(0, false),
                        _ => (),
                    }
                }
                game.frame(&mut renderer, w as u32, h as u32, 1. / 24.);
                glReadPixels(0, 0, w, h, 0x1908, 0x1401, pixels.as_mut_ptr());
                assert_eq!(glGetError(), 0);
                video.write_all(&pixels).unwrap();
                mix.fill(&mut chunk, 48000.);
                for s in chunk {
                    audio.write_all(&s.to_le_bytes()).unwrap();
                }
                if i % 24 == 0 {
                    eprintln!(
                        "Frame {i}: speed {:.0}, slip {:.0}, position {:?}",
                        game.car.speed() * 3.6,
                        game.car.slide.to_degrees(),
                        game.car.pos
                    );
                }
            }
            return;
        }
        if mode == "drift" || mode == "speed" {
            game.key(0, true);
            if mode == "drift" {
                game.key(8, true);
            }
            for i in 0..548 {
                if i == 400 {
                    game.key(2, true);
                }
                if i == 438 && mode == "drift" {
                    game.key(4, true);
                }
                if i == 473 {
                    game.key(4, false);
                }
                if i == 500 {
                    game.key(2, false);
                }
                game.advance(physics::DT);
            }
        }
        if mode.starts_with("berez") || mode.starts_with("bridge") || mode.starts_with("dirt") || mode.starts_with("wetdirt") || mode.starts_with("wetpuddle") {
            let (x,z,orbit)=match mode {
                "bridge"=>(283.,176.,0.0),
                "bridgewide"=>(305.,175.,0.66),
                "bridgeexit"=>(515.,175.,0.0),
                "berezleft"=>(617.,175.,-1.12),
                "berezright"=>(642.,175.,1.12),
                "berezshop"=>(708.,175.,-0.94),
                "berezgrove"=>(626.,80.,0.62),
                "dirtroad"=>(667.,278.,0.0),
                "dirtshore"=>(666.,337.,0.42),
                "dirtforest"=>(621.,25.,-0.27),
                "wetdirtforest"=>(621.,25.,-0.27),
                "wetdirtshore"=>(666.,337.,0.42),
                "dirtlow"=>(621.,25.,0.0),
                "wetdirtlow"=>(621.,25.,0.0),
                "wetpuddle"=>(698.,332.,0.0),
                "wetpuddlelow"=>(698.,332.,0.0),
                _=>(589.,175.,0.0),
            };
            let pos=glam::vec2(x,z);
            let nearest=game.world.nearest(pos);
            game.car=physics::Car::on_surface(&game.world,nearest.pos+road::right(nearest.dir)*if mode.contains("dirt"){1.15}else{1.9},road::heading(nearest.dir));
            for _ in 0..180 {game.advance(physics::DT);}
            if mode.ends_with("low") {for _ in 0..3{game.key(6,true);game.key(6,false);}}
            if orbit!=0. {
                game.frame(&mut renderer,w as u32,h as u32,0.);
                let unit=h as f32/720.;
                game.touch(91,720.*unit,280.*unit,true);
                game.touch_move(91,(720.+orbit/0.007)*unit,280.*unit);
                game.touch(91,(720.+orbit/0.007)*unit,280.*unit,false);
            }
        }
        if mode.starts_with("mygarage-") {
            let (x,z,yaw,view)=match mode {
                "mygarage-glass-north"=>(538.5,187.7,std::f32::consts::PI,3),
                "mygarage-glass-close"=>(538.5,191.1,std::f32::consts::PI,3),
                "mygarage-glass-angle"=>(545.8,189.,-2.29,3),
                "mygarage-glass-grazing"=>(550.0,193.0,-1.86,3),
                "mygarage-glass-south"=>(538.5,222.,0.,3),
                "mygarage-glass-interior"=>(538.5,203.,0.,3),
                "mygarage-glass-in-angle"=>(542.0,207.,0.27,3),
                "mygarage-glass-night"=>(538.5,222.,0.,3),
                "mygarage-glass-eco"=>(538.5,190.5,std::f32::consts::PI,3),
                "mygarage-workbench1"=>(535.2,198.4,-std::f32::consts::FRAC_PI_2,3),
                "mygarage-workbench2"=>(535.2,202.8,-std::f32::consts::FRAC_PI_2,3),
                "mygarage-workbench3"=>(535.2,207.2,-std::f32::consts::FRAC_PI_2,3),
                "mygarage-workbench4"=>(535.2,211.6,-std::f32::consts::FRAC_PI_2,3),
                "mygarage-storage1"=>(533.15,199.7,0.,3),
                "mygarage-storage2"=>(533.15,210.3,std::f32::consts::PI,3),
                "mygarage-storage-wide"=>(533.15,201.5,0.,3),
                "mygarage-storage-angle"=>(535.0,200.0,-0.48,3),
                "mygarage-workshopview"=>(539.,207.2,-std::f32::consts::FRAC_PI_2,0),
                "mygarage-supplyangle"=>(536.4,210.2,-0.72,3),
                "mygarage-closed"=>(562.,205.,-std::f32::consts::FRAC_PI_2,3),
                "mygarage-open"=>(553.7,205.,-std::f32::consts::FRAC_PI_2,0),
                "mygarage-angle"=>(554.,213.,-1.12,0),
                "mygarage-inside"=>(537.9,207.2,-std::f32::consts::FRAC_PI_2,0),
                "mygarage-workshop"=>(539.,212.,0.,3),
                "mygarage-bench"=>(535.4,202.8,-std::f32::consts::FRAC_PI_2,3),
                "mygarage-evening"=>(539.3,207.2,-std::f32::consts::FRAC_PI_2,0),
                "mygarage-exit"=>(535.5,198.4,std::f32::consts::FRAC_PI_2,3),
                _=>(553.,205.,-std::f32::consts::FRAC_PI_2,0),
            };
            if mode=="mygarage-evening"||mode=="mygarage-glass-night" {game.world.wet=true;}
            if mode=="mygarage-glass-eco" {
                game.pause();
                for i in 0..2{game.touch(80+i,1039.,309.,true);game.touch(80+i,1039.,309.,false);}
                if game.paused{game.pause();}
            }
            game.car=physics::Car::on_surface(&game.world,glam::vec2(x,z),yaw);
            for _ in 0..260 {game.advance(physics::DT);}
            for _ in 0..view{game.key(6,true);game.key(6,false);}
        }
        if mode.starts_with("izba")||mode.starts_with("yard")||mode.starts_with("garage-detail")||mode.starts_with("shop-detail")||mode.starts_with("wetizba") {
            // A real parked car approaching the individual lots, not a
            // detached model renderer or an image composited onto the road.
            let (x,z,yaw,hood)=match mode {
                "izba-log"=>(592.,163.,0.,true),
                "izba-blue"=>(642.,189.,std::f32::consts::PI,true),
                "izba-painted"=>(617.,163.,0.,true),
                "izba-street"=>(642.,186.,std::f32::consts::PI,false),
                "wetizba"=>(592.,163.,0.,true),
                "yard-front"=>(610.,156.,0.,true),
                "yard-greenhouse"=>(585.,148.,0.,true),
                "yard-garden"=>(636.,147.,0.,true),
                "garage-detail"=>(622.6,151.,0.,true),
                "garage-detail2"=>(598.3,151.,0.,true),
                "shop-detail"=>(717.,165.,0.,true),
                _=>(592.,163.,0.,false),
            };
            game.car=physics::Car::on_surface(&game.world,glam::vec2(x,z),yaw);
            for _ in 0..180 {game.advance(physics::DT);}
            if hood{for _ in 0..3{game.key(6,true);game.key(6,false);}}
        }
        if mode.starts_with("winter-") {
            let (point,turn,wet)=match mode {
                "winter-bridge"=>(glam::vec2(2050.,540.),0.,false),
                "winter-tower"=>(glam::vec2(2120.,598.),0.,false),
                "winter-entry"=>(veyra::winter::PIN,0.,false),
                "winter-forest"|"winter-forest-eco"|"winter-forest-ultra"=>(glam::vec2(3210.,690.),0.,false),
                "winter-ridge"=>(glam::vec2(3610.,795.),0.0,false),
                "winter-storm"=>(glam::vec2(3230.,1152.),0.,true),
                "winter-reference"=>(glam::vec2(3230.,1152.),0.,false),
                "winter-lake"=>(veyra::winter::LAKE-glam::vec2(56.,0.),0.,false),
                "winter-spray"=>(glam::vec2(3330.,1155.),0.1,true),
                _=>(veyra::winter::PIN,0.,false),
            };
            game.world.wet=wet;
            let p=game.world.nearest(point);
            let spawn=if mode=="winter-lake"{point}else{p.pos};
            game.car=physics::Car::on_surface(&game.world,spawn,road::heading(p.dir)+turn);
            if mode=="winter-forest-eco"||mode=="winter-forest-ultra" {
                game.frame(&mut renderer,w as u32,h as u32,0.);
                game.pause();
                let unit=(h as f32/720.).min(w as f32/1040.);
                for i in 0..if mode.ends_with("-eco"){2}else{1}{
                    game.touch(65+i,w as f32*0.5,h as f32*0.5+61.*unit,true);
                    game.touch(65+i,w as f32*0.5,h as f32*0.5+61.*unit,false);
                }
                if game.paused{game.pause();}
            }
            if mode=="winter-spray"{
                game.key(8,true);game.key(8,false);game.key(0,true);
                for i in 0..240{if i==145{game.key(3,true);}if i==165{game.key(4,true);}if i==182{game.key(4,false);}game.advance(physics::DT);}
            }else{for _ in 0..170{game.advance(physics::DT);}}
            if mode=="winter-map"{game.key(12,true);}
        }
        if mode.starts_with("taiga-") {
            let (x,z,orbit,wet)=match mode {
                "taiga-bridge"=>(902.,175.,0.18,false),
                "taiga-bridge-shore"=>(848.,174.,-0.25,false),
                "taiga-forest"|"taiga-earth-eco"|"taiga-earth-ultra"|"taiga-earth-hood"=>(1230.,15.,0.,false),
                "taiga-pines"=>(1260.,82.,0.0,false),
                "taiga-wet"=>(1660.,0.,0.0,true),
                "taiga-quarry-rim"=>(1320.,187.,0.34,false),
                "taiga-quarry-haul"=>(1570.,183.,0.32,false),
                "taiga-quarry-floor"|"taiga-quarry-eco"|"taiga-quarry-ultra"=>(1479.,201.,0.30,false),
                "taiga-quarry-piles"=>(1465.,202.,0.,false),
                "taiga-quarry-machine"=>(1515.,254.,0.,false),
                "taiga-quarry-wet"=>(1479.,201.,0.30,true),
                "taiga-quarry-closehood"=>(1465.,202.,0.0,false),
                "taiga-quarry-lake"=>(1507.,267.,-0.40,false),
                _=>(1140.,90.,0.,false),
            };
            let pos=if mode=="taiga-quarry-machine"{game.world.quarry_machine.unwrap_or(glam::vec2(x,z))}else{glam::vec2(x,z)};
            let nearest=game.world.nearest(pos);
            game.world.wet=wet;
            let mut spawn=nearest.pos+road::right(nearest.dir)*1.3;
            if mode=="taiga-quarry-machine" {
                let base=game.world.ground(pos);
                let candidates=[glam::vec2(0.,11.),glam::vec2(-10.,0.),glam::vec2(10.,0.),glam::vec2(0.,-11.),glam::vec2(8.,8.),glam::vec2(-8.,8.),glam::vec2(12.,5.),glam::vec2(-12.,5.)];
                if let Some(p)=candidates.into_iter().map(|d|pos+d).find(|p| (game.world.ground(*p)-base).abs()<1.6 && veyra::taiga::slope(&game.world,*p)<0.39 && veyra::taiga::lake_radius(*p)>1.15 && !game.world.nearby(*p).iter().any(|o|p.distance(o.center)<o.radius+1.75)) {spawn=p;}
            }
            let heading=if mode=="taiga-quarry-piles"||mode=="taiga-quarry-closehood" {road::heading(glam::Vec2::NEG_Y)}
                else if mode=="taiga-quarry-machine" {road::heading((pos-spawn).normalize_or_zero())}
                else{road::heading(nearest.dir)};
            game.car=physics::Car::on_surface(&game.world,spawn,heading);
            for _ in 0..180 {game.advance(physics::DT);}
            if mode=="taiga-earth-eco"||mode=="taiga-earth-ultra"||mode=="taiga-quarry-eco"||mode=="taiga-quarry-ultra" {
                game.frame(&mut renderer,w as u32,h as u32,0.);
                game.pause();
                let unit=(h as f32/720.).min(w as f32/1040.);
                for i in 0..if mode.ends_with("-eco"){2}else{1}{
                    game.touch(65+i,w as f32*0.5, h as f32*0.5+61.*unit,true);
                    game.touch(65+i,w as f32*0.5, h as f32*0.5+61.*unit,false);
                }
                if game.paused{game.pause();}
            }
            if orbit!=0. {
                game.frame(&mut renderer,w as u32,h as u32,0.);
                let unit=h as f32/720.;
                game.touch(91,720.*unit,280.*unit,true);
                game.touch_move(91,(720.+orbit/0.007)*unit,280.*unit);
                game.touch(91,(720.+orbit/0.007)*unit,280.*unit,false);
            }
        }
        if mode == "map" {
            game.key(12, true);
        }
        if mode == "pause" || mode=="ui-pause" || mode=="ui-controls" {
            game.pause();
            if mode=="ui-controls"{
                game.set_control_preferences(veyra::ControlPreferences{wheel:false,assisted:false,sensitivity:2});
                game.frame(&mut renderer,w as u32,h as u32,0.);
                let unit=(h as f32/720.).min(w as f32/1040.);
                let lw=w as f32/unit;let s=(lw/1440.).clamp(0.70,1.15);
                let x=(lw-224.5*s)*unit;let y=78.5*unit;
                game.touch(71,x,y,true);game.touch(71,x,y,false);
            }
        }
        if mode=="hud-wheel"||mode=="hud-arrows"{
            // A reproducible presentation pose for the real game HUD:
            // actual Car state, not an overlaid speed or RPM mockup.
            game.set_control_preferences(veyra::ControlPreferences{wheel:mode=="hud-wheel",assisted:true,sensitivity:1});
            game.frame(&mut renderer,w as u32,h as u32,0.);
            let unit=(h as f32/720.).min(w as f32/1040.);
            game.touch(98,w as f32-91.*unit,h as f32-143.*unit,true);
            game.car.vel=road::forward(game.car.yaw)*(124./3.6);
            game.car.gear=2;
            game.car.rpm=6250.;
            game.car.boost=0.77;
            game.input.gas=1.;
        }
        if mode == "pad" {
            game.key(11, true);
        }
        if mode == "side" {
            game.touch(0, 600., 300., true);
            game.touch(0, 780., 300., true);
        }
        if mode == "huracanfront" || mode == "huracanrear" {
            game.frame(&mut renderer, w as u32, h as u32, 0.);
            let unit = h as f32 / 720.;
            let x = w as f32 * 0.45;
            let y = h as f32 * 0.40;
            let orbit = if mode == "huracanfront" { 2.42 } else { 0.67 };
            game.touch(90, x, y, true);
            game.touch(90, x + orbit / 0.007 * unit, y, true);
            game.touch(90, x + orbit / 0.007 * unit, y, false);
        }
        if mode.contains("village") || mode.contains("villa") {
            let close = mode.contains("villa") && !mode.contains("village");
            let z = if mode.ends_with('2') {
                144.
            } else if close {
                103.
            } else {
                121.
            };
            let hit = game.world.nearest(glam::vec2(236., z));
            let pos = hit.pos - road::right(hit.dir) * (if close { 4.1 } else { 2.5 });
            game.car = physics::Car::on_surface(&game.world, pos, road::heading(hit.dir));
            game.touch(41, 810., 274., true);
            game.touch(
                41,
                if close { 635. } else { 702. },
                if mode.contains("low") { 274. } else { 438. },
                true,
            );
            game.key(6, true);
            game.key(6, false);
        }
        if mode.contains("grove")
            || mode.contains("field")
            || mode.contains("bend")
            || mode == "meadow"
            || mode == "forest"
            || mode == "grass"
        {
            let (x, z, angle, tilt) = if mode.contains("grove") {
                (-195., 142., -0.46, 0.112)
            } else if mode == "grass" {
                (64., 168., 1.17, 0.092)
            } else if mode == "forest" || mode == "meadow" {
                (-237., 68., 0.54, 0.124)
            } else if mode.contains("field") {
                (64., 168., 1.12, -0.065)
            } else {
                (211., -205., -0.36, 0.09)
            };
            let nearest = game.world.nearest(glam::vec2(x, z));
            let f = nearest.dir;
            let yaw = road::heading(f);
            let offset = if mode == "grass" {
                10.7
            } else if mode.contains("field") {
                6.1
            } else {
                1.9
            };
            game.car =
                physics::Car::on_surface(&game.world, nearest.pos + road::right(f) * offset, yaw);
            for _ in 0..180 {
                game.advance(physics::DT);
            }
            if mode == "meadow" {
                let mut video = std::io::BufWriter::new(std::io::stdout().lock());
                let mut pixels = vec![0u8; (w * h * 4) as usize];
                game.frame(&mut renderer, w as u32, h as u32, 0.);
                let unit = h as f32 / 720.;
                game.touch(90, 530. * unit, 215. * unit, true);
                for i in 0..120 {
                    if i == 15 {
                        game.key(0, true);
                    }
                    if i == 99 {
                        game.key(0, false);
                    }
                    let t = i as f32 / 119.;
                    let x = 1.12 - 1.33 * t * t * (3. - 2. * t);
                    game.touch(90, (530. + x / 0.007) * unit, 215. * unit, true);
                    game.frame(&mut renderer, w as u32, h as u32, 1. / 24.);
                    glReadPixels(0, 0, w, h, 0x1908, 0x1401, pixels.as_mut_ptr());
                    assert_eq!(glGetError(), 0);
                    video.write_all(&pixels).unwrap();
                }
                return;
            }
            game.touch(91, 788., 278., true);
            game.touch(91, 788. + angle / 0.007, 278. + tilt / 0.00185, true);
        }
        if mode == "profiles" {
            for _ in 0..3 {
                game.pause();
                game.touch(24, 1039., 309., true);
                game.touch(24, 1039., 309., false);
                game.pause();
                for _ in 0..2 {
                    game.key(13, true);
                    game.key(13, false);
                    game.frame(&mut renderer, w as u32, h as u32, 1. / 60.);
                    assert_eq!(glGetError(), 0);
                }
            }
        }
        if mode.contains("bay") {
            game.key(6, true);
            game.key(6, false);
            game.touch(0, 600., 300., true);
            game.touch(0, 743., 300., true);
            if mode.ends_with('2') {
                for _ in 0..90 {
                    game.advance(physics::DT);
                }
            }
        }
        if mode.starts_with("coast-detail-") {
            let (p,target,ride,wet)=match mode{
                "coast-detail-lighthouse"=>(glam::vec2(343.,-55.),glam::vec2(307.,-35.),4.1,false),
                "coast-detail-cliff"=>(glam::vec2(263.,-96.),glam::vec2(223.,-61.),3.5,false),
                "coast-detail-village"=>(glam::vec2(670.,402.),glam::vec2(660.,343.),5.5,false),
                "coast-detail-wet"=>(glam::vec2(343.,-55.),glam::vec2(307.,-35.),4.1,true),
                _=>panic!("unknown coastal inspection pose")
            };
            // Off-sea diagnostic camera using the real native hood view,
            // not a gameplay travel point or new reachable terrain.
            game.world.wet=wet;
            game.car=physics::Car::on_surface(&game.world,p,road::heading((target-p).normalize()));
            game.car.ride.initialize([ride;4]);
            for _ in 0..3{game.key(6,true);game.key(6,false);}
            game.frame(&mut renderer,w as u32,h as u32,0.);
            let unit=(h as f32/720.).min(w as f32/1040.);
            let lw=w as f32/unit;let lh=h as f32/unit;
            let scale=(lw/1440.).clamp(0.70,1.15);let margin=56.*scale;let gap=23.*scale;
            let usable=lw-2.*margin-2.*gap;
            let gx=(margin+usable*0.66+2.*gap+(usable*0.34-16.*scale)/4.)*unit;
            let gy=(lh*0.5-115.+64.5)*unit;
            game.pause();game.touch(92,gx,gy,true);game.touch(92,gx,gy,false);game.pause();
            let x=w as f32*0.48;let y=h as f32*0.29;
            game.touch(91,x,y,true);game.touch_move(91,x,y+20.*unit);
        }
        if mode.starts_with("vessel-") {
            // Native geometry inspection only. These sea/deck poses are
            // not drivable map pins. Use the unchanged hood camera.
            let (p,target,ride,preset)=match mode {
                "vessel-yacht"=>(glam::vec2(37.,-1349.),glam::vec2(29.9,-1335.8),3.1,2),
                "vessel-sail-moored"=>(glam::vec2(-0.4,-1346.),glam::vec2(9.9,-1335.8),3.5,2),
                "vessel-motor-side"=>(glam::vec2(43.,-1334.),glam::vec2(29.9,-1335.8),3.6,2),
                "vessel-marina"=>(glam::vec2(27.,-1368.),glam::vec2(20.,-1335.),6.,2),
                "vessel-sail"=>(glam::vec2(57.,-1290.),glam::vec2(41.9,-1270.),4.9,2),
                "vessel-cargo"=>(glam::vec2(-1015.,-2539.),glam::vec2(-976.,-2498.),9.2,2),
                "vessel-cargo-side"=>(glam::vec2(-965.,-2528.),glam::vec2(-976.,-2496.),6.,2),
                "vessel-tug"=>(glam::vec2(-997.,-2394.),glam::vec2(-974.,-2370.),5.6,2),
                "vessel-night"=>(glam::vec2(-1015.,-2539.),glam::vec2(-976.,-2498.),9.2,4),
                "vessel-rain"=>(glam::vec2(37.,-1349.),glam::vec2(29.9,-1335.8),3.1,5),
                _=>panic!("unknown vessel pose"),
            };
            let yaw=road::heading((target-p).normalize());
            game.climate.preset(preset);game.world.city_wet=game.climate.film;
            game.car=physics::Car::on_surface(&game.world,p,yaw);
            game.car.ride.initialize([ride;4]);
            for _ in 0..3{game.key(6,true);game.key(6,false);}
            // Look slightly upward for masts and ship superstructures.
            game.frame(&mut renderer,w as u32,h as u32,0.);
            let unit=(h as f32/720.).min(w as f32/1040.);
            let lw=w as f32/unit;let lh=h as f32/unit;
            let scale=(lw/1440.).clamp(0.70,1.15);let margin=56.*scale;let gap=23.*scale;
            let usable=lw-2.*margin-2.*gap;
            let gx=(margin+usable*0.66+2.*gap+(usable*0.34-16.*scale)/4.)*unit;
            let gy=(lh*0.5-115.+64.5)*unit;
            game.pause();game.touch(92,gx,gy,true);game.touch(92,gx,gy,false);game.pause();
            let x=w as f32*0.48;let y=h as f32*0.29;
            game.touch(91,x,y,true);game.touch_move(91,x,y+if mode=="vessel-sail"{65.*unit}else if mode=="vessel-cargo"||mode=="vessel-night"{50.*unit}else{24.*unit});
        }
        if mode.starts_with("harbor-") {
            // Inspection camera via the shipped hood perspective. Poses on
            // visual docks are capture-only, never available as travel pins.
            let (p,yaw,ride,preset)=match mode {
                "harbor-road"=>(glam::vec2(-903.,-2384.),-1.10,6.,2),
                "harbor-berth"=>(glam::vec2(-965.,-2340.),-0.22,6.,2),
                "harbor-face"=>(glam::vec2(-986.,-2385.),1.58,2.8,2),
                "harbor-face-angle"=>(glam::vec2(-986.,-2403.),2.04,2.8,2),
                "harbor-night"=>(glam::vec2(-965.,-2340.),-0.22,6.,4),
                "harbor-rain"=>(glam::vec2(-965.,-2340.),-0.22,6.,5),
                "harbor-marina"=>(glam::vec2(27.,-1368.),3.38,6.,2),
                "harbor-pontoon"=>(glam::vec2(21.5,-1344.),3.10,1.36,2),
                _=>panic!("unknown harbor inspection pose"),
            };
            game.climate.preset(preset);game.world.city_wet=game.climate.film;
            if mode=="harbor-road"{
                game.car=physics::Car::on_surface(&game.world,p,yaw);
                for _ in 0..180{game.advance(physics::DT);}
            }else{
                game.car=physics::Car::on_surface(&game.world,p,yaw);
                game.car.ride.initialize([ride;4]);
                for _ in 0..3{game.key(6,true);game.key(6,false);}
            }
        }
        if mode.starts_with("x6-"){
            // The real garage selection flow, followed by capture-only
            // scene positioning (not a replacement mesh or concept image).
            game.car=physics::Car::on_surface(&game.world,garage::SPAWN,-core::f32::consts::FRAC_PI_2);
            for _ in 0..100{game.advance(physics::DT);}
            if mode=="x6-picker"{
                game.touch(99,w as f32*0.5,45.*h as f32/720.,true);game.touch(99,0.,0.,false);
            }else{
                assert!(game.select_garage_vehicle(physics::Vehicle::X6));
                if mode!="x6-garage"{
                    let (p,yaw)=if mode=="x6-city"||mode=="x6-night"||mode=="x6-rain"{
                        (glam::vec2(107.,-1899.),0.68)
                    }else{game.world.start()};
                    game.car=physics::Car::on_surface_model(&game.world,p,yaw,physics::Vehicle::X6);
                    if mode=="x6-night"{game.climate.preset(4);}
                    if mode=="x6-rain"{game.climate.preset(5);game.world.city_wet=game.climate.film;}
                    for _ in 0..180{game.advance(physics::DT);}
                    if mode=="x6-front"||mode=="x6-side"{
                        let x=w as f32*0.5;let y=h as f32*0.34;game.touch(99,x,y,true);
                        game.touch_move(99,x+if mode=="x6-front"{410.}else{224.},y-28.);
                    }
                    if mode=="x6-drive" {game.key(0,true);for _ in 0..400{game.advance(physics::DT);}}
                }
            }
        }
        if mode.starts_with("meridian-") {
            game.key(14,true);
            let preset=if mode.starts_with("meridian-restaurant"){if mode.ends_with("-night"){4}else if mode.ends_with("-rain"){5}else if mode.ends_with("-sunset"){3}else{2}}else{match mode{
                "meridian-morning"=>1,"meridian-sunset"|"meridian-park-sunset"|"meridian-crane-sunset"=>3,"meridian-night"|"meridian-street-night"|"meridian-park-night"|"meridian-car-night"|"meridian-architecture-night"|"meridian-residential-night"|"meridian-warehouse-night"|"meridian-container-night"|"meridian-crane-night"=>4,
                "meridian-rain"|"meridian-street-rain"|"meridian-park-rain"|"meridian-car-rain"|"meridian-architecture-rain"|"meridian-warehouse-rain"|"meridian-container-rain"|"meridian-crane-rain"=>5,"meridian-cloud"=>6,_=>2,
            }};
            game.climate.preset(preset);
            game.world.city_wet=game.climate.film;
            let (x,z,yaw)=match mode{
                m if m.starts_with("meridian-restaurant")=>{let k=if m.starts_with("meridian-restaurant-terra"){1}else if m.starts_with("meridian-restaurant-marea"){2}else if m.starts_with("meridian-restaurant-aura"){3}else{0};let (p,y)=if m.contains("parking"){meridian::restaurant_parking_preview(k)}else{meridian::restaurant_preview(k,m.contains("terrace"))};(p.x,p.y,y)},
                "meridian-car-detail"|"meridian-car-night"|"meridian-car-rain"|"meridian-car-rear"|"meridian-car-2"|"meridian-car-3"=>{
                    let id=match mode{"meridian-car-2"=>1,"meridian-car-3"=>2,_=>0};
                    let (p,y)=meridian::parked_preview(id);
                    let f=road::forward(y);let r=road::right(f);
                    let at=p+f*(if mode=="meridian-car-rear"{-4.6}else{4.5})+r*3.7;
                    let look=road::heading((p-at).normalize());
                    (at.x,at.y,look)
                },
                "meridian-architecture"|"meridian-architecture-night"|"meridian-architecture-rain"=>(107.,-2192.,0.42),
                "meridian-residential"|"meridian-residential-night"=>(828.,-1741.,0.72),
                "meridian-residential-balcony"=>(326.,-1659.,0.15),
                "meridian-facade-close"=>(188.,-1925.,std::f32::consts::PI),
                "meridian-bridge"=>(103.5,-732.,0.),
                "meridian-street-detail"|"meridian-street-night"|"meridian-street-rain"=>(107.,-1899.,0.68),
                "meridian-shelter"=>(172.,-1924.,std::f32::consts::PI),
                "meridian-shelter-close"=>(172.,-1920.,std::f32::consts::PI),
                "meridian-park"|"meridian-park-night"|"meridian-park-rain"|"meridian-park-sunset"|"meridian-park-path"=>(57.,-2112.,-1.5707963),
                "meridian-park-road"=>(93.,-2131.,0.2),
                "meridian-costa"=>(102.7,-328.,0.),
                "meridian-tunnel"=>(104.,-2465.,0.),
                "meridian-ramp"=>(-490.,-2492.,std::f32::consts::FRAC_PI_2),
                "meridian-parking"=>(260.,-1984.,std::f32::consts::FRAC_PI_2),
                "meridian-warehouse"|"meridian-warehouse-night"|"meridian-warehouse-rain"|"meridian-warehouse-close"|"meridian-warehouse-2"|"meridian-warehouse-3"=>{
                    let i=match mode{"meridian-warehouse-2"=>1,"meridian-warehouse-3"=>2,_=>0};
                    let (p,y)=meridian::warehouse_preview(i,mode=="meridian-warehouse-close");(p.x,p.y,y)
                },
                "meridian-port"=>(-903.,-2355.,0.),
                "meridian-crane"|"meridian-crane-night"|"meridian-crane-rain"|"meridian-crane-sunset"=>(-905.,-2315.,-2.59),
                "meridian-crane-detail"|"meridian-crane-base"=>(-909.,-2263.,-2.04),
                "meridian-container"|"meridian-container-night"|"meridian-container-rain"=>(-910.,-2344.,-1.80),
                "meridian-container-end"=>(-909.,-2331.,-2.10),
                _=>(meridian::PIN.x,meridian::PIN.y,0.)
            };
            game.car=physics::Car::on_surface(&game.world,glam::vec2(x,z),yaw);
            if mode=="meridian-ramp"{game.car.ride.initialize([14.;4]);}
            for _ in 0..170{game.advance(physics::DT);}
            if (mode.starts_with("meridian-restaurant")&&!mode.contains("parking")) || (mode=="meridian-crane-detail"||mode=="meridian-crane-base") || mode.starts_with("meridian-container") || mode=="meridian-warehouse-close" || mode=="meridian-shelter-close" || mode=="meridian-park" || mode.starts_with("meridian-park-") || mode.starts_with("meridian-car-") || (mode=="meridian-facade-close" || mode=="meridian-residential-balcony"){for _ in 0..3{game.key(6,true);game.key(6,false);}}
            if mode.starts_with("meridian-crane")&&mode!="meridian-crane-base"{
                // Use the actual game's look gesture to frame the tall crane.
                // No camera modifications or post-render compositing.
                game.frame(&mut renderer,w as u32,h as u32,0.);
                let x=w as f32*0.49;let y=h as f32*0.18;
                game.touch(31,x,y,true);
                game.touch_move(31,x,y+h as f32*0.40);
            }
            if mode=="meridian-series" {
                // A single fixed camera, pose, traffic phase and clock. Only
                // the same climate selector used by the pause menu changes.
                for (i,label) in ["morning","day","sunset","night","rain"].iter().enumerate(){
                    game.climate.preset(i+1);
                    game.world.city_wet=game.climate.film;
                    game.frame(&mut renderer,w as u32,h as u32,0.);
                    let mut pixels=vec![0u8;(w*h*4)as usize];
                    glReadPixels(0,0,w,h,0x1908,0x1401,pixels.as_mut_ptr());
                    assert_eq!(glGetError(),0);
                    assert!(pixels.chunks_exact(4).any(|p|p[1]>140));
                    let mut file=std::fs::File::create(format!("meridian-{label}.ppm")).unwrap();
                    write!(file, "P6\n{w} {h}\n255\n").unwrap();
                    for row in pixels.chunks_exact(w as usize*4).rev(){
                        file.write_all(&row.chunks_exact(4).flat_map(|p|p[..3].iter().copied()).collect::<Vec<_>>()).unwrap();
                    }
                    eprintln!("{label} {:?}, {} draws, {} triangles, {} bytes of streamed meshes",game.car.pos,renderer.draws,renderer.triangles,renderer.metro_gpu_bytes);
                }
                return;
            }
            if mode=="meridian-sweep" {
                // Exercise every adaptive profile and both reflection budgets
                // while driving through a sector boundary on real controls.
                let mut timings=Vec::new();
                let mut max_bytes=0;
                let mut peak=0;
                game.frame(&mut renderer,w as u32,h as u32,0.);
                glFinish();
                for pass in 0..3 {
                    for i in 0..10 {
                        if i==5 || i==0 {
                            game.climate.preset(if i==0 {2} else {5});
                            game.world.city_wet=game.climate.film;
                        }
                        game.key(0,true);
                        game.advance(0.10);game.advance(0.10);
                        let start=std::time::Instant::now();
                        game.frame(&mut renderer,w as u32,h as u32,0.);
                        glFinish();assert_eq!(glGetError(),0);
                        let elapsed=start.elapsed();timings.push(elapsed.as_secs_f64()*1000.);
                        renderer.set_stream_headroom(elapsed.as_micros()<28_000);
                        frame_digest(w,h,pass*10+i);
                        max_bytes=max_bytes.max(renderer.metro_gpu_bytes);
                        peak=peak.max(renderer.triangles);
                    }
                    if pass<2 {
                        game.pause();
                        let unit=(h as f32/720.).min(w as f32/1040.);
                        let x=w as f32*0.5;let y=h as f32*0.5+61.*unit;
                        game.touch(19,x,y,true);game.touch(19,x,y,false);game.pause();
                    }
                }
                timings.sort_by(f64::total_cmp);
                assert!(game.car.pos.y<meridian::PIN.y-25. && max_bytes>0 && max_bytes<48*1024*1024);
                eprintln!("30 moving EGL frames at {w}x{h}, p50 {:.2} ms, p95 {:.2} ms, peak {peak} tris, {max_bytes} bytes of streamed meshes, end {:?}",timings[15],timings[28],game.car.pos);
                if let Ok(mem)=std::fs::read_to_string("/proc/self/status"){for line in mem.lines().filter(|l|l.starts_with("VmHWM:")||l.starts_with("VmRSS:")){eprintln!("{line}");}}
                return;
            }
            if mode=="meridian-map"{game.key(12,true);}
            eprintln!("Meridian {:?}, hour {}, film {}",game.car.pos,game.climate.hour,game.world.city_wet);
        }
        if mode == "high" {
            game.key(6, true);
        }
        game.frame(&mut renderer, w as u32, h as u32, 0.);
        assert_eq!(glGetError(), 0);
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        glReadPixels(0, 0, w, h, 0x1908, 0x1401, pixels.as_mut_ptr());
        assert_eq!(glGetError(), 0);
        eprintln!(
            "Image {:?}, {} map draws, {} tris, {} glass reflections",
            t.elapsed(),
            renderer.draws,
            renderer.triangles,renderer.glass_reflections
        );
        eprintln!("World source vertices {}, unique {}, GPU bytes {}, chunks {}, submitted {} triangles, water {} triangles, visible/rejected chunks {}/{}",renderer.map_source_vertices,renderer.map_unique_vertices,renderer.map_gpu_bytes,renderer.map_chunks,renderer.map_triangles,renderer.water_triangles,renderer.visible_chunks,renderer.culled_chunks);
        eprintln!("Visibility BVH visited {} nodes, rejected {} whole tiles",renderer.bvh_nodes,renderer.bvh_rejected_tiles);
        if std::env::var_os("VEYRA_BENCH_FRAMES").is_some(){
            let n=std::env::var("VEYRA_BENCH_FRAMES").unwrap().parse::<u32>().unwrap_or(5).clamp(1,30);
            let start=std::time::Instant::now();
            let mut frame_ms=Vec::with_capacity(n as usize);
            let mut sum_tri=0usize;let mut sum_draw=0usize;let(mut requested,mut submitted,mut uniforms,mut writes,mut logical,mut actual)=(0,0,0,0,0,0);
            for _ in 0..n {let f=std::time::Instant::now();game.frame(&mut renderer,w as u32,h as u32,0.);glFinish();assert_eq!(glGetError(),0);frame_ms.push(f.elapsed().as_secs_f64()*1000.);sum_tri+=renderer.triangles;sum_draw+=renderer.draws;let stat=renderer.driver_stats;requested+=stat.requested;submitted+=stat.submitted;uniforms+=stat.uniform_requested;writes+=stat.uniform_submitted;logical+=stat.logical_draws;actual+=stat.actual_draws;}
            eprintln!("Driver per frame: state {}/{} issued, uniforms {}/{} issued",submitted/n as u64,requested/n as u64,writes/n as u64,uniforms/n as u64);
            eprintln!("Ordered indexed batches: {}/{} actual/individual draws per frame",actual/n as u64,logical/n as u64);
            frame_ms.sort_by(|a,b|a.total_cmp(b));
            eprintln!("Steady software EGL {} frames: {:.1} ms/frame, p50 {:.1} ms, p95 {:.1} ms, {} tris/frame, {} draws/frame",n,start.elapsed().as_secs_f64()*1000./n as f64,frame_ms[n as usize/2],frame_ms[((n as f64*0.95).ceil()as usize).saturating_sub(1).min(n as usize-1)],sum_tri/n as usize,sum_draw/n as usize);
        }
        eprintln!("Urban sector VBO bytes {}; static car/sea index bytes saved {}",renderer.metro_gpu_bytes,renderer.static_index_savings());
        let mut file = std::fs::File::create(format!("{mode}.ppm")).unwrap();
        write!(file, "P6\n{w} {h}\n255\n").unwrap();
        for row in pixels.chunks_exact(w as usize * 4).rev() {
            let rgb = row
                .chunks_exact(4)
                .flat_map(|px| px[..3].iter().copied())
                .collect::<Vec<_>>();
            file.write_all(&rgb).unwrap();
        }
    }
}
