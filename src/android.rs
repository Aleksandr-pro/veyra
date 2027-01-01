//! NativeActivity bridge. Android owns both ANativeWindow and AInputQueue.
//! Their destruction callbacks wait for the render thread to release the
//! corresponding resources. Game state lives longer than any EGL context.
use crate::{Game, Renderer};
use crate::pacing::{Cadence, FrameStats};
use std::cell::Cell;
#[path = "haptics.rs"]
mod haptics;
#[path="android_performance.rs"]
mod performance;
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
use std::thread::{self, JoinHandle};
use std::time::Instant;

type Handle = *mut c_void;
type Activity = *mut NativeActivity;
type Lifecycle = Option<unsafe extern "C" fn(Activity)>;
type Resource = Option<unsafe extern "C" fn(Activity, Handle)>;

// NDK android/native_activity.h. Only the prefix through instance is accessed.
#[repr(C)]
struct NativeActivity {
    callbacks: *mut Callbacks,
    vm: Handle,
    env: Handle,
    clazz: Handle,
    internal_data_path: *const c_char,
    external_data_path: *const c_char,
    sdk_version: i32,
    instance: Handle,
}

#[repr(C)]
struct Callbacks {
    start: Lifecycle,
    resume: Lifecycle,
    save_instance_state: Option<unsafe extern "C" fn(Activity, *mut usize) -> Handle>,
    pause: Lifecycle,
    stop: Lifecycle,
    destroy: Lifecycle,
    focus: Option<unsafe extern "C" fn(Activity, i32)>,
    window_created: Resource,
    window_resized: Resource,
    window_redraw: Resource,
    window_destroyed: Resource,
    queue_created: Resource,
    queue_destroyed: Resource,
    content_rect: Option<unsafe extern "C" fn(Activity, *const i32)>,
    configuration: Lifecycle,
    low_memory: Lifecycle,
}

#[link(name = "android")]
extern "C" {
    fn ANativeActivity_setWindowFlags(a: Activity, set: u32, clear: u32);
    fn ANativeActivity_finish(a: Activity);
    fn ANativeWindow_setBuffersGeometry(w: Handle, width: i32, height: i32, format: i32) -> i32;
    #[cfg(any(feature="android-vulkan-presenter-lab",feature="android-vulkan-live"))]
    fn ANativeWindow_getWidth(w:Handle)->i32;
    #[cfg(any(feature="android-vulkan-presenter-lab",feature="android-vulkan-live"))]
    fn ANativeWindow_getHeight(w:Handle)->i32;
    fn AChoreographer_getInstance() -> Handle;
    // API 24 entry point for the API 26 floor. The callback only signals
    // a pulse, so it is independent of the width of the C long timestamp.
    fn AChoreographer_postFrameCallback(
        choreographer: Handle,
        callback: unsafe extern "C" fn(std::ffi::c_long, Handle),
        data: Handle,
    );
    fn ALooper_prepare(opts: i32) -> Handle;
    fn ALooper_acquire(looper: Handle);
    fn ALooper_release(looper: Handle);
    fn ALooper_wake(looper: Handle);
    fn ALooper_pollOnce(timeout: i32, fd: *mut i32, events: *mut i32, data: *mut Handle) -> i32;
    fn AInputQueue_attachLooper(
        q: Handle,
        l: Handle,
        id: i32,
        callback: Option<unsafe extern "C" fn(i32, i32, Handle) -> i32>,
        data: Handle,
    );
    fn AInputQueue_detachLooper(q: Handle);
    fn AInputQueue_getEvent(q: Handle, e: *mut Handle) -> i32;
    fn AInputQueue_preDispatchEvent(q: Handle, e: Handle) -> i32;
    fn AInputQueue_finishEvent(q: Handle, e: Handle, handled: i32);
    fn AInputEvent_getType(e: Handle) -> i32;
    fn AKeyEvent_getAction(e: Handle) -> i32;
    fn AKeyEvent_getKeyCode(e: Handle) -> i32;
    fn AKeyEvent_getRepeatCount(e: Handle) -> i32;
    fn AMotionEvent_getAction(e: Handle) -> i32;
    fn AMotionEvent_getPointerCount(e: Handle) -> usize;
    fn AMotionEvent_getPointerId(e: Handle, i: usize) -> i32;
    fn AMotionEvent_getX(e: Handle, i: usize) -> f32;
    fn AMotionEvent_getY(e: Handle, i: usize) -> f32;
}

// Choreographer dispatches on this thread's ALooper. A one-shot callback
// never holds a pointer to an EGL context, window, or stack-owned state.
thread_local! {
    static PULSE: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "C" fn vsync(_: std::ffi::c_long, _: Handle) {
    PULSE.with(|p| p.set(true));
}

#[link(name = "log")]
extern "C" {
    fn __android_log_write(priority: i32, tag: *const c_char, msg: *const c_char) -> i32;
}

fn error(message: &str) {
    if let Ok(text) = CString::new(message) {
        unsafe {
            __android_log_write(6, c"Veyra".as_ptr(), text.as_ptr());
        }
    }
}

#[link(name = "EGL")]
extern "C" {
    fn eglGetDisplay(native: Handle) -> Handle;
    fn eglInitialize(d: Handle, major: *mut i32, minor: *mut i32) -> u32;
    fn eglChooseConfig(
        d: Handle,
        attrs: *const i32,
        cfg: *mut Handle,
        max: i32,
        count: *mut i32,
    ) -> u32;
    fn eglGetConfigAttrib(d: Handle, cfg: Handle, key: i32, result: *mut i32) -> u32;
    fn eglCreateContext(d: Handle, cfg: Handle, share: Handle, attrs: *const i32) -> Handle;
    fn eglCreateWindowSurface(d: Handle, cfg: Handle, w: Handle, attrs: *const i32) -> Handle;
    fn eglMakeCurrent(d: Handle, draw: Handle, read: Handle, ctx: Handle) -> u32;
    fn eglSwapInterval(d: Handle, interval: i32) -> u32;
    fn eglQuerySurface(d: Handle, s: Handle, key: i32, value: *mut i32) -> u32;
    fn eglSwapBuffers(d: Handle, s: Handle) -> u32;
    fn eglDestroySurface(d: Handle, s: Handle) -> u32;
    fn eglDestroyContext(d: Handle, ctx: Handle) -> u32;
    fn eglTerminate(d: Handle) -> u32;
    fn eglGetError() -> i32;
    fn eglReleaseThread() -> u32;
}

struct Egl {
    display: Handle,
    surface: Handle,
    context: Handle,
    gpu: Option<Renderer>,
    stats: FrameStats,
    hints: Option<performance::Hints>,
}

unsafe fn egl_error(op: &str) {
    error(&format!("{op} failed (EGL {:#x})", eglGetError()));
}

impl Egl {
    unsafe fn open(window: Handle, game: &mut Game) -> Option<Self> {
        let d = eglGetDisplay(null_mut());
        if d.is_null() || eglInitialize(d, null_mut(), null_mut()) == 0 {
            egl_error("eglInitialize");
            return None;
        }
        let mut egl = Self {
            display: d,
            surface: null_mut(),
            context: null_mut(),
            gpu: None,
            stats: FrameStats::default(),
            hints: None,
        };
        let mut cfg = null_mut();
        let mut count = 0;
        const END: i32 = 0x3038; // EGL_NONE
        for depth in [24, 16] {
            #[rustfmt::skip]
            let attrs = [
                0x3033, 4,    // EGL_SURFACE_TYPE, EGL_WINDOW_BIT
                0x3040, 0x40, // EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT
                0x3024, 8, 0x3023, 8, 0x3022, 8, // RGB
                0x3025, depth, END,
            ];
            if eglChooseConfig(d, attrs.as_ptr(), &mut cfg, 1, &mut count) != 0 && count > 0 {
                break;
            }
            count = 0;
        }
        if count == 0 {
            error("No GLES 3 window config with RGB8 and depth");
            return None;
        }
        let mut format = 0;
        if eglGetConfigAttrib(d, cfg, 0x302e, &mut format) == 0 {
            egl_error("eglGetConfigAttrib(EGL_NATIVE_VISUAL_ID)");
            return None;
        }
        if ANativeWindow_setBuffersGeometry(window, 0, 0, format) != 0 {
            error("ANativeWindow_setBuffersGeometry failed");
            return None;
        }
        egl.context = eglCreateContext(d, cfg, null_mut(), [0x3098, 3, END].as_ptr());
        if egl.context.is_null() {
            egl_error("eglCreateContext");
            return None;
        }
        egl.surface = eglCreateWindowSurface(d, cfg, window, null());
        let s = egl.surface;
        if s.is_null() || eglMakeCurrent(d, s, s, egl.context) == 0 {
            egl_error("eglCreateWindowSurface / eglMakeCurrent");
            return None;
        }
        if eglSwapInterval(d, 1) == 0 {
            egl_error("eglSwapInterval");
        }
        egl.gpu = Some(Renderer::load(game));
        egl.hints=Some(performance::Hints::new(window));
        Some(egl)
    }

    unsafe fn draw(&mut self, game: &mut Game, dt: f32) -> bool {
        let (d, s) = (self.display, self.surface);
        let (mut width, mut height) = (0, 0);
        if eglQuerySurface(d, s, 0x3057, &mut width) == 0
            || eglQuerySurface(d, s, 0x3056, &mut height) == 0
        {
            egl_error("eglQuerySurface");
            return false;
        }
        if width < 1 || height < 1 {
            return false;
        }
        let gpu = self.gpu.as_mut().unwrap();
        let start = Instant::now();
        game.frame(gpu, width as u32, height as u32, dt);
        let swap = Instant::now();
        if eglSwapBuffers(d, s) == 0 {
            egl_error("eglSwapBuffers");
            return false;
        }
        let wait = swap.elapsed().as_micros() as u32;
        let work=swap.duration_since(start);
        let submit = work.as_micros() as u32;
        // Optional lookahead upload only uses headroom from the preceding
        // real frame. Required geometry keeps its original visibility/LOD.
        gpu.set_stream_headroom(submit.saturating_add(wait) < 28_000);
        if !game.paused {
            if let Some(hints)=self.hints.as_mut(){hints.report_work(work.as_nanos().min(u64::MAX as u128) as u64);}
        }
        let interval = if game.paused { 0 } else { (dt * 1e6) as u32 };
        if let Some(report) = self.stats.record(interval, submit, wait, gpu.stream_us) {
            // This is CPU-side diagnostics, not screen FPS. Record exact
            // quality/render resolution to catch accidental scale reductions.
            let report=format!("{report} quality={} scale={:.3} render={}x{} surface={}x{} tris={} draws={} city_bytes={}",
                game.quality,game.scale,gpu.res.0,gpu.res.1,width,height,gpu.triangles,gpu.draws,gpu.metro_gpu_bytes);
            if let Ok(line) = CString::new(report) {
                __android_log_write(4, c"VeyraFrame".as_ptr(), line.as_ptr());
            }
        }
        true
    }
}

impl Drop for Egl {
    fn drop(&mut self) {
        // GL deletes must run on this thread, while its context is current.
        self.gpu = None;
        unsafe {
            let d = self.display;
            eglMakeCurrent(d, null_mut(), null_mut(), null_mut());
            if !self.surface.is_null() {
                eglDestroySurface(d, self.surface);
            }
            if !self.context.is_null() {
                eglDestroyContext(d, self.context);
            }
            eglTerminate(d);
        }
    }
}

#[cfg(feature="android-vulkan-live")]
struct LiveFrameStats{
    start:Instant, presents:u32, defers:u32, sum_us:u64, max_us:u64,
}
#[cfg(feature="android-vulkan-live")]
impl LiveFrameStats{
    fn new()->Self{Self{start:Instant::now(),presents:0,defers:0,sum_us:0,max_us:0}}
    unsafe fn report(&mut self,stats:crate::engine2::vulkan::wsi::PresentStats,outcome:crate::engine2::vulkan::wsi::FrameOutcome,w:u32,h:u32,quality:i32,wall:std::time::Duration){
        use crate::engine2::vulkan::wsi::FrameOutcome;
        match outcome{FrameOutcome::Presented{..}=>self.presents+=1,_=>self.defers+=1}
        let us=wall.as_micros().min(u64::MAX as u128) as u64;
        self.sum_us=self.sum_us.saturating_add(us);self.max_us=self.max_us.max(us);
        let elapsed=self.start.elapsed().as_secs_f32();
        if elapsed>=1.2{
            let attempts=(self.presents+self.defers).max(1);
            let line=format!("submit_rate={:.2} presented={} deferred={} cpu_wall_mean_us={} cpu_wall_max_us={} surface={}x{} quality={} cumulative_rebuilds={}",self.presents as f32/elapsed,self.presents,self.defers,self.sum_us/attempts as u64,self.max_us,w,h,quality,stats.rebuilds);
            if let Ok(line)=CString::new(line){__android_log_write(4,c"VeyraVulkanLive".as_ptr(),line.as_ptr());}
            *self=Self::new();
        }
    }
}
enum WindowBackend {
    Gles(Egl),
    #[cfg(feature="android-vulkan-live")]
    Vulkan(crate::engine2::vulkan::material::AndroidWindow,LiveFrameStats),
}
impl WindowBackend {
    unsafe fn draw(&mut self,game:&mut Game,_window:Handle,dt:f32)->crate::startup::Frame{
        use crate::startup::Frame;
        match self {
            Self::Gles(egl)=>{
                #[cfg(feature="android-vulkan-live")]
                {game.vulkan_stats=None;game.engine2_fallback=true;}
                if egl.draw(game,dt){Frame::Presented}else{Frame::Failed}
            },
            #[cfg(feature="android-vulkan-live")]
            Self::Vulkan(vk,stats)=>{
                let began=Instant::now();
                let w=ANativeWindow_getWidth(_window).max(0) as u32;
                let h=ANativeWindow_getHeight(_window).max(0) as u32;
                match vk.draw(game,w,h,dt){
                    Ok(outcome)=>{
                        stats.report(vk.stats(),outcome,w,h,game.quality,began.elapsed());
                        if let Some(report)=vk.take_profile_report(){
                            let (rw,rh)=vk.scene_extent();
                            let display=vk.actual_display_sample().map_or("display_timing=unavailable".into(),|s|format!("display_fps={:.2} display_p95_ms={:.2} display_samples={}",s.fps,s.p95_ms,s.count));
                            if let Ok(line)=CString::new(format!("surface={}x{} internal={}x{} quality={} {} {}",w,h,rw,rh,game.quality,display,report)){
                                __android_log_write(4,c"VeyraVulkanGpu".as_ptr(),line.as_ptr());
                            }
                        }
                        if matches!(outcome,crate::engine2::vulkan::wsi::FrameOutcome::Presented{..}){Frame::Presented}else{Frame::Deferred}
                    },
                    Err(e)=>{error(&format!("Vulkan live backend failed: {e}"));Frame::Failed}
                }
            }
        }
    }
    #[cfg(feature="android-vulkan-live")]
    fn is_vulkan(&self)->bool{matches!(self,Self::Vulkan(..))}
}

unsafe fn motion(game: &mut Game, e: Handle) -> bool {
    let action = AMotionEvent_getAction(e);
    let count = AMotionEvent_getPointerCount(e);
    let changed = ((action >> 8) & 255) as usize;
    let send = |game: &mut Game, i, down| {
        game.touch(
            AMotionEvent_getPointerId(e, i),
            AMotionEvent_getX(e, i),
            AMotionEvent_getY(e, i),
            down,
        );
    };
    match action & 255 {
        0 | 5 if changed < count => send(game, changed, true),
        1 | 6 if changed < count => send(game, changed, false),
        2 => {
            for i in 0..count {
                game.touch_move(
                    AMotionEvent_getPointerId(e, i),
                    AMotionEvent_getX(e, i),
                    AMotionEvent_getY(e, i),
                );
            }
        }
        3 => game.cancel_input(),
        _ => return false,
    }
    true
}

unsafe fn dispatch(game: &mut Game, q: Handle, active: bool) {
    // Bound the batch so a flood of MOVE events cannot starve lifecycle requests.
    for _ in 0..128 {
        let mut e = null_mut();
        if AInputQueue_getEvent(q, &mut e) < 0 {
            break;
        }
        if AInputQueue_preDispatchEvent(q, e) != 0 {
            continue;
        }
        let handled = match AInputEvent_getType(e) {
            1 if active && AKeyEvent_getKeyCode(e) == 4 => {
                if AKeyEvent_getAction(e) == 0 && AKeyEvent_getRepeatCount(e) == 0 {
                    game.pause();
                }
                true
            }
            2 if active => motion(game, e),
            _ => false,
        };
        AInputQueue_finishEvent(q, e, handled as i32);
    }
}

enum Command {
    Resumed(bool),
    Focus(bool),
    Window(Handle),
    Queue(Handle),
    Redraw,
    Quit,
}

// SAFETY: NDK window and queue handles can be used on the render thread.
// Android's main thread cannot return from either destruction callback
// before the renderer acknowledges teardown. No JNI pointers cross threads.
unsafe impl Send for Command {}
type Message = (Command, Option<SyncSender<()>>);

struct Bridge {
    tx: Sender<Message>,
    looper: Handle,
    worker: JoinHandle<()>,
}

impl Bridge {
    unsafe fn post(&self, command: Command, wait: bool) {
        let (ack, reply) = if wait {
            let (tx, rx) = sync_channel(1);
            (Some(tx), Some(rx))
        } else {
            (None, None)
        };
        if self.tx.send((command, ack)).is_ok() {
            ALooper_wake(self.looper);
            if let Some(rx) = reply {
                let _ = rx.recv();
            }
        }
    }
}

unsafe fn render_loop(
    rx: Receiver<Message>,
    looper: Handle,
    haptics: Option<haptics::Haptics>,
    settings_path: Option<PathBuf>,
) {
    use crate::startup::{Startup,Stage,Frame};
    let mut startup=Startup::default();
    let notify=|stage:Option<Stage>|{if let (Some(stage),Some(bridge))=(stage,haptics.as_ref()){bridge.loading_stage(stage as i32);}};
    notify(startup.stage(Stage::World));
    let mut game = Game::new();
    if let Some(p) = settings_path
        .as_deref()
        .and_then(crate::ControlPreferences::load)
    {
        game.set_control_preferences(p);
    }
    let mut settings_saved = game.control_preferences();
    let garage_path=settings_path.as_ref().map(|p|p.with_file_name("garage.v1"));
    if let Some(p)=garage_path.as_deref(){game.restore_vehicle(crate::garage::load_vehicle(p));}
    let mut saved_vehicle=game.car.model;
    let mut egl: Option<WindowBackend> = None;
    #[cfg(feature="android-vulkan-live")]
    let mut vulkan_failed=false;
    #[cfg(all(feature="android-vulkan-presenter-lab",not(feature="android-vulkan-live")))]
    let mut vulkan_attempted=false;
    let (mut queue, mut window): (Handle, Handle) = (null_mut(), null_mut());
    let (mut resumed, mut focused) = (false, false);
    let mut last = None;
    let mut timeout = -1;
    let choreographer = AChoreographer_getInstance();
    let mut queued = false;
    let mut cadence = Cadence::default();
    let epoch = Instant::now();
    'running: loop {
        let event = ALooper_pollOnce(timeout, null_mut(), null_mut(), null_mut());
        if event == -4 {
            error("ALooper_pollOnce failed");
        }
        let pulse = PULSE.with(|p| p.replace(false));
        if pulse { queued = false; }
        let mut redraw = None;
        while let Ok((cmd, ack)) = rx.try_recv() {
            match cmd {
                Command::Quit => break 'running,
                Command::Window(next) => {
                    egl = None;
                    if !window.is_null() {
                        game.suspend();
                    }
                    window = next;
                    last = None;
                }
                Command::Queue(next) => {
                    if !queue.is_null() {
                        AInputQueue_detachLooper(queue);
                    }
                    game.cancel_input();
                    queue = next;
                    if !queue.is_null() {
                        AInputQueue_attachLooper(queue, looper, 1, None, null_mut());
                    }
                }
                Command::Focus(value) => {
                    focused = value;
                    if !focused {
                        game.suspend();
                        last = None;
                    }
                }
                Command::Resumed(value) => {
                    resumed = value;
                    if !resumed {
                        game.suspend();
                        last = None;
                    }
                }
                Command::Redraw => {
                    redraw = ack;
                    continue;
                }
            }
            if let Some(done) = ack {
                let _ = done.send(());
            }
        }
        let active = resumed && focused && !window.is_null();
        if !queue.is_null() && event == 1 {
            // Keep finishing input events during loading; prevent accidental
            // invisible gameplay taps until the first frame really presented.
            dispatch(&mut game, queue, active&&startup.ready());
        }
        if game.take_update_request() {
            if let Some(bridge) = &haptics {
                bridge.request_update();
            }
        }
        let now_settings = game.control_preferences();
        if now_settings != settings_saved {
            if let Some(path) = settings_path.as_deref() {
                if now_settings.save(path).is_err() {
                    error("Could not save control preferences");
                }
            }
            settings_saved = now_settings;
        }
        if game.car.model!=saved_vehicle{
            if let Some(path)=garage_path.as_deref(){
                if crate::garage::save_vehicle(path,game.car.model).is_err(){error("Could not save garage selection");}
            }
            saved_vehicle=game.car.model;
        }
        timeout = -1; // Block on the input looper when paused, no busy-waiting.
        if active {
            if egl.is_none() {
                // Internal calibration *only*. No stable build enables this
                // feature. The Vulkan surface, swapchain and device are
                // destroyed before EGL claims the native window, including
                // every error path. Never retry a failed calibration during
                // this NativeActivity lifetime; resume ordinary GLES.
                #[cfg(all(feature="android-vulkan-presenter-lab",not(feature="android-vulkan-live")))]
                if !vulkan_attempted{
                    vulkan_attempted=true;
                    let width=ANativeWindow_getWidth(window).max(0) as u32;
                    let height=ANativeWindow_getHeight(window).max(0) as u32;
                    match crate::engine2::vulkan::wsi::android_calibration(window,width,height){
                        Ok(stats)=>if let Ok(msg)=CString::new(format!("WSI calibration submitted {} presents; continuing GLES",stats.presented)){
                            __android_log_write(4,c"VeyraVulkanLab".as_ptr(),msg.as_ptr());
                        },
                        Err(e)=>error(&format!("WSI calibration unavailable, continuing GLES: {e}")),
                    }
                }
                #[cfg(feature="android-vulkan-live")]
                if !vulkan_failed {
                    notify(startup.stage(Stage::Renderer));
                    let w=ANativeWindow_getWidth(window).max(0) as u32;
                    let h=ANativeWindow_getHeight(window).max(0) as u32;
                    if w>0&&h>0{
                        match crate::engine2::vulkan::material::AndroidWindow::open(window,&mut game,w,h,settings_path.as_ref().map(|p|p.with_file_name("vulkan-pipelines.v1"))){
                            Ok(v)=>egl=Some(WindowBackend::Vulkan(v,LiveFrameStats::new())),
                            Err(e)=>{error(&format!("Vulkan initialization failed, GLES fallback: {e}"));vulkan_failed=true;}
                        }
                    }
                }
                if egl.is_none(){
                    #[cfg(feature="android-vulkan-live")]
                    if vulkan_failed {notify(startup.stage(Stage::Fallback));egl=Egl::open(window,&mut game).map(WindowBackend::Gles);}
                    #[cfg(not(feature="android-vulkan-live"))]
                    {notify(startup.stage(Stage::Renderer));egl=Egl::open(window,&mut game).map(WindowBackend::Gles);}
                }
            }
            timeout = 250; // Back off if Android temporarily has no drawable.
            if let Some(surface) = egl.as_mut() {
                let now = Instant::now();
                if last.is_none() || game.paused || redraw.is_some() {
                    cadence = Cadence::default();
                }
                if !game.paused {
                    // Queue before drawing so a long swap cannot miss the
                    // wakeup. Touch and lifecycle commands already ran above.
                    if !queued && !choreographer.is_null() {
                        AChoreographer_postFrameCallback(choreographer, vsync, null_mut());
                        queued = true;
                    }
                    if let Some(wait) = cadence.poll(
                        now.duration_since(epoch).as_nanos() as u64, pulse, !choreographer.is_null()
                    ) {
                        // An explicit Redraw resets the cadence and must
                        // always reach its acknowledgement below.
                        debug_assert!(redraw.is_none());
                        timeout = wait;
                        continue;
                    }
                }
                let dt = last
                    .replace(now)
                    .map_or(0.0, |t| now.duration_since(t).as_secs_f32());
                notify(startup.stage(Stage::FirstFrame));
                let frame=surface.draw(&mut game,window,dt);
                notify(startup.frame(frame));
                if frame!=Frame::Failed {
                    let pulse = std::mem::take(&mut game.motion.pulse);
                    if pulse > 0 && !game.paused && game.vibration {
                        if let Some(v) = &haptics {
                            v.play(pulse);
                        }
                    }
                    if game.paused { last = None; }
                    timeout = if game.paused { 120 } else { 0 };
                } else {
                    #[cfg(feature="android-vulkan-live")]
                    if surface.is_vulkan(){vulkan_failed=true;}
                    egl = None;
                    game.suspend();
                    last = None;
                }
            }
        }
        if let Some(done) = redraw {
            let _ = done.send(());
        }
    }
    if !queue.is_null() {
        AInputQueue_detachLooper(queue);
    }
    game.suspend();
    drop(egl);
    eglReleaseThread();
}

unsafe fn post(a: Activity, cmd: Command, wait: bool) {
    let bridge = &*((*a).instance.cast::<Bridge>());
    bridge.post(cmd, wait);
}
unsafe extern "C" fn resume(a: Activity) {
    post(a, Command::Resumed(true), false);
}
unsafe extern "C" fn pause(a: Activity) {
    post(a, Command::Resumed(false), false);
}
unsafe extern "C" fn focus(a: Activity, value: i32) {
    post(a, Command::Focus(value != 0), false);
}
unsafe extern "C" fn window_created(a: Activity, w: Handle) {
    post(a, Command::Window(w), false);
}
unsafe extern "C" fn window_destroyed(a: Activity, _: Handle) {
    post(a, Command::Window(null_mut()), true);
}
unsafe extern "C" fn redraw(a: Activity, _: Handle) {
    post(a, Command::Redraw, true);
}
unsafe extern "C" fn queue_created(a: Activity, q: Handle) {
    post(a, Command::Queue(q), false);
}
unsafe extern "C" fn queue_destroyed(a: Activity, _: Handle) {
    post(a, Command::Queue(null_mut()), true);
}

unsafe extern "C" fn destroy(a: Activity) {
    let bridge = Box::from_raw((*a).instance.cast::<Bridge>());
    (*a).instance = null_mut();
    bridge.post(Command::Quit, false);
    if bridge.worker.join().is_err() {
        error("Render thread panicked");
    }
    ALooper_release(bridge.looper);
}

#[no_mangle]
unsafe extern "C" fn ANativeActivity_onCreate(a: Activity, _saved: Handle, _size: usize) {
    // AWINDOW_FLAG_FULLSCREEN | AWINDOW_FLAG_KEEP_SCREEN_ON.
    ANativeActivity_setWindowFlags(a, 0x400 | 0x80, 0);
    let (tx, rx) = channel();
    let (ready, start) = sync_channel(1);
    // NativeActivity owns the global Activity reference until destroy joins us.
    let vm = (*a).vm as usize;
    let activity = (*a).clazz as usize;
    // internalDataPath belongs to Android and is copied before moving to
    // the render thread. No account, shared storage or extra permission.
    let settings_path = if (*a).internal_data_path.is_null() {
        None
    } else {
        Some(
            PathBuf::from(
                CStr::from_ptr((*a).internal_data_path)
                    .to_string_lossy()
                    .into_owned(),
            )
            .join("controls.v1"),
        )
    };
    let worker = thread::Builder::new()
        .name("VeyraRender".into())
        .spawn(move || {
            let looper = ALooper_prepare(1); // ALOOPER_PREPARE_ALLOW_NON_CALLBACKS
            if looper.is_null() {
                return;
            }
            ALooper_acquire(looper);
            if ready.send(looper as usize).is_err() {
                ALooper_release(looper);
                return;
            }
            let haptics = haptics::Haptics::attach(vm as *mut _, activity as *mut _);
            render_loop(rx, looper, haptics, settings_path);
        });
    let Ok(worker) = worker else {
        error("Could not start the render thread");
        ANativeActivity_finish(a);
        return;
    };
    let Ok(address) = start.recv() else {
        error("Could not create the input looper");
        let _ = worker.join();
        ANativeActivity_finish(a);
        return;
    };
    (*a).instance = Box::into_raw(Box::new(Bridge {
        tx,
        looper: address as Handle,
        worker,
    }))
    .cast();
    let cb = &mut *(*a).callbacks;
    cb.resume = Some(resume);
    cb.pause = Some(pause);
    cb.stop = Some(pause);
    cb.focus = Some(focus);
    cb.window_created = Some(window_created);
    cb.window_destroyed = Some(window_destroyed);
    cb.window_redraw = Some(redraw);
    cb.queue_created = Some(queue_created);
    cb.queue_destroyed = Some(queue_destroyed);
    cb.destroy = Some(destroy);
}
