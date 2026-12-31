//! Optional Android-native scheduling hints. Never require a newer API than
//! the existing minimum SDK; unsupported devices keep the same cadence.
use std::ffi::{c_char,c_void};
use std::ptr::null_mut;
type Handle=*mut c_void;
#[link(name="dl")]
extern "C" {
    fn dlopen(name:*const c_char,flags:i32)->Handle;
    fn dlsym(handle:Handle,name:*const c_char)->Handle;
    fn dlclose(handle:Handle)->i32;
}
extern "C" { fn gettid()->i32; }
type FrameRate=unsafe extern "C" fn(Handle,f32,i8)->i32;
type Manager=unsafe extern "C" fn()->Handle;
type Create=unsafe extern "C" fn(Handle,*const i32,usize,i64)->Handle;
type Report=unsafe extern "C" fn(Handle,i64)->i32;
type Close=unsafe extern "C" fn(Handle);

pub(super) struct Hints {
    lib:Handle,session:Handle,report:Option<Report>,close:Option<Close>,
}
impl Hints{
    pub(super) unsafe fn new(window:Handle)->Self{
        let lib=dlopen(c"libandroid.so".as_ptr(),2);
        let mut this=Self{lib,session:null_mut(),report:None,close:None};
        if lib.is_null(){return this;}
        let sym=|name:&std::ffi::CStr|dlsym(lib,name.as_ptr());
        let rate=sym(c"ANativeWindow_setFrameRate");
        if !rate.is_null() {
            let f:FrameRate=std::mem::transmute(rate);
            // API 30+ hint, DEFAULT compatibility. The OS may refuse; the
            // existing Choreographer cadence still handles its actual rate.
            let _=f(window,30.,0);
        }
        let manager=sym(c"APerformanceHint_getManager");
        let create=sym(c"APerformanceHint_createSession");
        let report=sym(c"APerformanceHint_reportActualWorkDuration");
        let close=sym(c"APerformanceHint_closeSession");
        if [manager,create,report,close].iter().all(|x|!x.is_null()){
            let manager:Manager=std::mem::transmute(manager);
            let create:Create=std::mem::transmute(create);
            let mgr=manager();
            if !mgr.is_null(){
                let tid=gettid();
                // 26ms CPU-work target leaves headroom in the 33.3ms frame.
                // Do not request permanent max CPU frequency or bypass OS
                // thermal policy: Android owns the actual scheduling.
                this.session=create(mgr,&tid,1,26_000_000);
                if !this.session.is_null(){
                    this.report=Some(std::mem::transmute::<Handle,Report>(report));
                    this.close=Some(std::mem::transmute::<Handle,Close>(close));
                }
            }
        }
        this
    }
    pub(super) unsafe fn report_work(&mut self,ns:u64){
        if let Some(report)=self.report {
            if report(self.session,ns.clamp(1,i64::MAX as u64) as i64)!=0 {
                // Disable a failed hint path, not the render loop.
                self.report=None;
            }
        }
    }
}
impl Drop for Hints{
    fn drop(&mut self){unsafe{
        if let Some(close)=self.close {close(self.session);}
        if !self.lib.is_null(){dlclose(self.lib);}
    }}
}
