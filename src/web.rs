// The host owns WebGL, events and audio device. All game state lives in Rust.
use crate::{Game, Renderer};
use std::cell::RefCell;
thread_local! {static APP:RefCell<Option<(Game,Renderer)>>=const{RefCell::new(None)};}
extern "C" {
    fn log_error(ptr: *const u8, len: usize);
}
#[no_mangle]
pub extern "C" fn start() {
    std::panic::set_hook(Box::new(|info| {
        let msg = info.to_string();
        unsafe { log_error(msg.as_ptr(), msg.len()) }
    }));
    APP.with(|app| *app.borrow_mut() = Some((Game::new(), Renderer::new())));
}
#[no_mangle]
pub extern "C" fn frame(w: u32, h: u32, dt: f32) {
    APP.with(|app| {
        if let Some((g, r)) = app.borrow_mut().as_mut() {
            g.frame(r, w, h, dt);
        }
    })
}
fn edit(f: impl FnOnce(&mut Game)) {
    APP.with(|a| {
        if let Some((g, _)) = a.borrow_mut().as_mut() {
            f(g)
        }
    })
}
#[no_mangle]
pub extern "C" fn input(id: u32, down: i32) {
    edit(|g| g.key(id, down != 0))
}
#[no_mangle]
pub extern "C" fn touch(id: i32, x: f32, y: f32, down: i32) {
    edit(|g| g.touch(id, x, y, down != 0))
}
#[no_mangle]
pub extern "C" fn touch_move(id: i32, x: f32, y: f32) {
    edit(|g| g.touch_move(id, x, y))
}
#[no_mangle]
pub extern "C" fn blur() {
    edit(|g| g.suspend())
}
#[no_mangle]
pub extern "C" fn speed() -> f32 {
    let mut v = 0.;
    edit(|g| v = g.car.speed());
    v
}
thread_local! {
    static MIXER:RefCell<(crate::sound::Synth,[f32;2048])>=RefCell::new((crate::sound::Synth::default(),[0.;2048]));
}
#[no_mangle]
pub extern "C" fn audio(rate: f32) -> *const f32 {
    MIXER.with(|x| {
        let mut m = x.borrow_mut();
        let (synth, block) = &mut *m;
        synth.fill(block, rate);
        block.as_ptr()
    })
}
