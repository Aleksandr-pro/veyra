    use super::*;
// CI includes this probe in meridian::render in both trees. Measure only
// Metro::stream and completion of its uploads, not the whole rendered frame.
#[test]
fn geometry_probe_route() {
    use std::{hash::{Hash, Hasher}, time::{Duration, Instant}, ffi::c_void};
    type Ptr = *mut c_void;
    #[link(name = "libEGL.so.1", kind = "dylib", modifiers = "+verbatim")]
    extern "C" {
        fn eglGetDisplay(p: Ptr) -> Ptr;
        fn eglInitialize(d: Ptr, m: *mut i32, n: *mut i32) -> i32;
        fn eglChooseConfig(d: Ptr, a: *const i32, c: *mut Ptr, n: i32, b: *mut i32) -> i32;
        fn eglCreatePbufferSurface(d: Ptr, c: Ptr, a: *const i32) -> Ptr;
        fn eglCreateContext(d: Ptr, c: Ptr, s: Ptr, a: *const i32) -> Ptr;
        fn eglMakeCurrent(d: Ptr, r: Ptr, w: Ptr, c: Ptr) -> i32;
        fn glGetError() -> u32;
        fn glFinish();
    }

    unsafe {
        let d = eglGetDisplay(std::ptr::null_mut());
        let mut n = 0;
        let mut cfg = std::ptr::null_mut();
        assert_ne!(eglInitialize(d, &mut n, &mut 0), 0);
        let attr = [0x3033,1,0x3040,0x40,0x3024,8,0x3023,8,0x3022,8,0x3038];
        assert_ne!(eglChooseConfig(d,attr.as_ptr(),&mut cfg,1,&mut n), 0);
        assert!(n > 0);
        let surface = eglCreatePbufferSurface(d, cfg, [0x3057,16,0x3056,16,0x3038].as_ptr());
        let ctx = eglCreateContext(d,cfg,std::ptr::null_mut(),[0x3098,3,0x3038].as_ptr());
        assert_ne!(eglMakeCurrent(d,surface,surface,ctx), 0);
        reset_driver_cache();
        let mut city = Metro::new();
        glFinish();
        assert_eq!(glGetError(), 0);
        let mut trace = std::collections::hash_map::DefaultHasher::new();
        let mut changed = Vec::new();
        let mut times = Vec::new();
        let mut peak = 0;
        let mut last = [-1i8; SECTORS];
        // 2.5 m/step simulates 270 km/h at 30 Hz. Eight milliseconds
        // between submissions leaves the workers less time than a real frame.
        for frame in 0..1200 {
            let p = if frame < 900 {
                vec2(106., -20. - frame as f32 * 2.5)
            } else {
                vec2(106. - (frame - 900) as f32 * 2.5, -2270.)
            };
            let start = Instant::now();
            let shadow = city.stream(p, 1, 1.);
            glFinish();
            let elapsed = start.elapsed().as_micros();
            assert!(city.warm_bytes<=12*1024*1024);
            assert!(city.cells.iter().all(|c|c.lod<0||c.lod==c.resident));
            assert_eq!(city.resident_bytes(), city.bytes+city.warm_bytes);
            let actual:usize=city.cells.iter().map(|c|Metro::gpu_bytes(c)+c.staged.as_ref().map_or(0,|s|Metro::gpu_bytes(s))).sum::<usize>()+city.vehicles.iter().flatten().map(IndexedBuffer::bytes).sum::<usize>()+city.contact.count as usize*20;
            assert_eq!(city.resident_bytes(),actual);
            assert_eq!(glGetError(), 0);
            let lod: [i8; SECTORS] = std::array::from_fn(|id| city.cells[id].lod);
            shadow.hash(&mut trace);
            lod.hash(&mut trace);
            city.bytes.hash(&mut trace);
            peak = peak.max(city.bytes);
            if lod != last { changed.push(elapsed); }
            times.push(elapsed);
            last = lod;
            std::thread::sleep(Duration::from_millis(8));
        }
        assert!(changed.len() > 50);
        assert!(peak > 0);
        let entry = changed[0];
        changed.sort_unstable();
        let n = changed.len();
        println!("STREAM frames={} transitions={n} enter_us={entry} changed_p95_us={} max_us={} total_us={} peak_bytes={peak}",
            times.len(), changed[(95*n).div_ceil(100)-1], changed[n-1], times.iter().sum::<u128>());
        println!("RESIDENCY warm_uploads={} active_uploads={} promotions={}",city.warm_uploads,city.active_uploads,city.staged_promotions);
        assert!(city.warm_uploads>0);assert!(city.staged_promotions>0);
        println!("GEOMETRY route {:016x}", trace.finish());
        // A teleport, reversal, graphics-preset change and re-entry may
        // invalidate predicted work; never display stale resident data.
        for (p,q) in [(vec2(0.,100.),1),(vec2(105.,-1894.),2),
                      (vec2(-700.,-2400.),0),(vec2(0.,100.),2),
                      (vec2(105.,-1894.),1),(vec2(0.,100.),1)] {
            city.stream(p,q,1.);glFinish();assert_eq!(glGetError(),0);
            assert!(city.cells.iter().all(|c|c.lod<0||c.lod==c.resident));
            assert!(city.warm_bytes<=12*1024*1024);
            assert_eq!(city.resident_bytes(),city.bytes+city.warm_bytes);
        }

    }
}
