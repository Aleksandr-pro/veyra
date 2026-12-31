//! Nonblocking GLES timing for physical Android devices. No glFinish,
//! no waiting for query results, no assumption that CPU submit == GPU work.
use std::{ffi::{c_char,c_void,CStr}};
const TIME_ELAPSED:u32=0x88bf;
const RESULT:u32=0x8866;
const AVAILABLE:u32=0x8867;
const DISJOINT:u32=0x8fbb;
const SLOTS:usize=6;
type GenQueries=unsafe extern "C" fn(i32,*mut u32);
type DeleteQueries=unsafe extern "C" fn(i32,*const u32);
type BeginQuery=unsafe extern "C" fn(u32,u32);
type EndQuery=unsafe extern "C" fn(u32);
type Query32=unsafe extern "C" fn(u32,u32,*mut u32);
type Query64=unsafe extern "C" fn(u32,u32,*mut u64);

#[link(name="GLESv3")]
extern "C" {
    fn glGetIntegerv(pname:u32,value:*mut i32);
    fn glGetString(name:u32)->*const u8;
}
#[link(name="EGL")]
extern "C" {fn eglGetProcAddress(name:*const c_char)->*const c_void;}
#[derive(Clone,Copy,Default)]
struct Pending{busy:bool,valid:bool}
pub(crate) struct Timer {
    ids:[u32;SLOTS],
    pending:[Pending;SLOTS],
    active:Option<usize>,
    delete:DeleteQueries,
    begin:BeginQuery,
    end:EndQuery,
    query32:Query32,
    query64:Query64,
    cursor:usize,
    ticks:u32,
    latest:Option<u32>,
}
impl Timer {
    pub(crate) unsafe fn new()->Option<Self>{
        let extensions=glGetString(0x1f03);
        if extensions.is_null()||
            !CStr::from_ptr(extensions.cast()).to_bytes().split(|&c|c==b' ')
                .any(|e|e==b"GL_EXT_disjoint_timer_query"){return None;}
        let symbols=[c"glGenQueriesEXT",c"glDeleteQueriesEXT",
            c"glBeginQueryEXT",c"glEndQueryEXT",c"glGetQueryObjectuivEXT",
            c"glGetQueryObjectui64vEXT"].map(|n|eglGetProcAddress(n.as_ptr()));
        if symbols.iter().any(|p|p.is_null()){return None;}
        let gen:GenQueries=std::mem::transmute(symbols[0]);
        let delete:DeleteQueries=std::mem::transmute(symbols[1]);
        let mut ids=[0;SLOTS];gen(SLOTS as i32,ids.as_mut_ptr());
        if ids.contains(&0){delete(SLOTS as i32,ids.as_ptr());return None;}
        Some(Self{ids,pending:[Pending::default();SLOTS],active:None,delete,
            begin:std::mem::transmute(symbols[2]),end:std::mem::transmute(symbols[3]),
            query32:std::mem::transmute(symbols[4]),query64:std::mem::transmute(symbols[5]),
            cursor:0,ticks:0,latest:None})
    }
    pub(crate) unsafe fn poll(&mut self)->Option<u32>{
        let mut disjoint=0;glGetIntegerv(DISJOINT,&mut disjoint);
        if disjoint!=0 {
            for p in &mut self.pending{p.valid=false;}
            self.latest=None;
        }
        // Visit oldest outstanding queries first so the newest ready
        // sample wins. Never fetch GL_QUERY_RESULT before availability.
        for off in 0..SLOTS {
            let n=(self.cursor+off)%SLOTS;
            if !self.pending[n].busy{continue;}
            let mut ready=0;(self.query32)(self.ids[n],AVAILABLE,&mut ready);
            if ready==0{continue;}
            if self.pending[n].valid {
                let mut ns=0;
                (self.query64)(self.ids[n],RESULT,&mut ns);
                if ns>0{self.latest=Some((ns/1000).min(u32::MAX as u64) as u32);}
            }
            self.pending[n]=Pending::default();
        }
        self.latest
    }
    pub(crate) unsafe fn begin(&mut self,enabled:bool){
        self.ticks=self.ticks.wrapping_add(1);
        // Sparse sampling, and skip if the GPU falls behind the fixed pool.
        if !enabled||self.ticks%4!=0||self.active.is_some(){return;}
        for off in 0..SLOTS{
            let n=(self.cursor+off)%SLOTS;
            if self.pending[n].busy{continue;}
            (self.begin)(TIME_ELAPSED,self.ids[n]);self.active=Some(n);
            self.cursor=(n+1)%SLOTS;return;
        }
    }
    pub(crate) unsafe fn end(&mut self){
        if let Some(n)=self.active.take(){
            (self.end)(TIME_ELAPSED);self.pending[n]=Pending{busy:true,valid:true};
        }
    }
}
impl Drop for Timer{
    fn drop(&mut self){unsafe{
        self.end();
        (self.delete)(SLOTS as i32,self.ids.as_ptr());
    }}
}
