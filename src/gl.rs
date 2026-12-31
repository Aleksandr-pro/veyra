// The same narrow GLES 3 API is imported by the optional WebGL 2 host.
#![allow(non_snake_case)]
use glam::{Mat4, Vec4};
use std::ffi::{c_char, c_void};
use std::ptr::null;
#[cfg_attr(target_os = "android", link(name = "GLESv3"))]
#[cfg_attr(
    target_os = "linux",
    link(name = "libGLESv2.so.2", kind = "dylib", modifiers = "+verbatim")
)]
extern "C" {
    pub fn glCreateShader(kind: u32) -> u32;
    pub fn glShaderSource(s: u32, count: i32, src: *const *const u8, len: *const i32);
    pub fn glCompileShader(s: u32);
    pub fn glGetShaderiv(s: u32, k: u32, v: *mut i32);
    pub fn glGetShaderInfoLog(s: u32, n: i32, len: *mut i32, data: *mut u8);
    pub fn glCreateProgram() -> u32;
    pub fn glAttachShader(p: u32, s: u32);
    pub fn glLinkProgram(p: u32);
    pub fn glGetProgramiv(p: u32, k: u32, v: *mut i32);
    pub fn glGetProgramInfoLog(p: u32, n: i32, len: *mut i32, data: *mut u8);
    #[link_name = "glUseProgram"]
    fn raw_glUseProgram(p: u32);
    pub fn glDeleteShader(s: u32);
    pub fn glGetUniformLocation(p: u32, k: *const c_char) -> i32;
    #[link_name = "glUniformMatrix4fv"]
    fn raw_glUniformMatrix4fv(l: i32, count: i32, tr: u8, v: *const f32);
    #[link_name = "glUniform4fv"]
    fn raw_glUniform4fv(l: i32, count: i32, v: *const f32);
    #[link_name = "glUniform1i"]
    fn raw_glUniform1i(l: i32, v: i32);
    pub fn glGenVertexArrays(n: i32, out: *mut u32);
    #[link_name = "glBindVertexArray"]
    fn raw_glBindVertexArray(v: u32);
    pub fn glGenBuffers(n: i32, out: *mut u32);
    #[link_name = "glBindBuffer"]
    fn raw_glBindBuffer(t: u32, b: u32);
    pub fn glBufferData(t: u32, n: isize, p: *const c_void, usage: u32);
    pub fn glBufferSubData(t:u32,offset:isize,n:isize,p:*const c_void);
    pub fn glEnableVertexAttribArray(i: u32);
    pub fn glVertexAttribPointer(i: u32, n: i32, ty: u32, norm: u8, stride: i32, p: *const c_void);
    pub fn glDrawArrays(mode: u32, first: i32, count: i32);
    pub fn glDrawElements(mode:u32,count:i32,kind:u32,offset:*const c_void);
    pub fn glDrawElementsInstanced(mode:u32,count:i32,kind:u32,offset:*const c_void,instances:i32);
    pub fn glDrawArraysInstanced(mode: u32, first: i32, count: i32, instances: i32);
    pub fn glVertexAttribDivisor(index: u32, divisor: u32);
    pub fn glGenTextures(n: i32, out: *mut u32);
    #[link_name = "glBindTexture"]
    fn raw_glBindTexture(t: u32, tex: u32);
    pub fn glTexParameteri(t: u32, k: u32, v: i32);
    #[cfg(not(target_arch="wasm32"))]
    pub fn glGetString(k: u32) -> *const u8;
    #[cfg(not(target_arch="wasm32"))]
    pub fn glGetFloatv(k: u32, value: *mut f32);
    #[cfg(not(target_arch="wasm32"))]
    pub fn glTexParameterf(t: u32, k: u32, v: f32);
    pub fn glTexImage2D(
        t: u32,
        level: i32,
        internal: i32,
        w: i32,
        h: i32,
        border: i32,
        format: u32,
        ty: u32,
        data: *const c_void,
    );
    pub fn glTexImage3D(t:u32,level:i32,internal:i32,w:i32,h:i32,depth:i32,border:i32,format:u32,ty:u32,data:*const c_void);
    pub fn glTexSubImage3D(t:u32,level:i32,x:i32,y:i32,z:i32,w:i32,h:i32,depth:i32,format:u32,ty:u32,data:*const c_void);
    pub fn glGenerateMipmap(t: u32);
    pub fn glGenFramebuffers(n: i32, out: *mut u32);
    pub fn glBindFramebuffer(t: u32, f: u32);
    pub fn glFramebufferTexture2D(t: u32, a: u32, target: u32, tex: u32, level: i32);
    pub fn glCheckFramebufferStatus(t: u32) -> u32;
    pub fn glInvalidateFramebuffer(t:u32,n:i32,attachments:*const u32);
    pub fn glDrawBuffers(n: i32, mode: *const u32);
    pub fn glReadBuffer(mode: u32);
    #[link_name = "glActiveTexture"]
    fn raw_glActiveTexture(t: u32);
    pub fn glViewport(x: i32, y: i32, w: i32, h: i32);
    pub fn glClear(mask: u32);
    #[link_name = "glEnable"]
    fn raw_glEnable(t: u32);
    #[link_name = "glDisable"]
    fn raw_glDisable(t: u32);
    #[link_name = "glDepthFunc"]
    fn raw_glDepthFunc(t: u32);
    #[link_name = "glDepthMask"]
    fn raw_glDepthMask(on: u8);
    #[link_name = "glBlendFunc"]
    fn raw_glBlendFunc(a: u32, b: u32);
}
type MultiDrawElements=unsafe extern "C" fn(u32,*const i32,u32,*const *const c_void,i32);
#[cfg(any(target_os="android",target_os="linux"))]
#[cfg_attr(target_os="android",link(name="EGL"))]
#[cfg_attr(target_os="linux",link(name="libEGL.so.1",kind="dylib",modifiers="+verbatim"))]
extern "C"{fn eglGetProcAddress(name:*const c_char)->*const c_void;}
unsafe fn multi_draw_extension()->Option<MultiDrawElements>{
    #[cfg(any(target_os="android",target_os="linux"))]
    {
        #[cfg(target_os="linux")]
        if std::env::var_os("VEYRA_DISABLE_MULTIDRAW").is_some(){return None;}
        let ext=glGetString(0x1f03);
        if ext.is_null()||!std::ffi::CStr::from_ptr(ext.cast()).to_bytes().split(|&c|c==b' ')
            .any(|e|e==b"GL_EXT_multi_draw_arrays"){return None;}
        let p=eglGetProcAddress(c"glMultiDrawElementsEXT".as_ptr());
        if !p.is_null(){return Some(std::mem::transmute::<*const c_void,MultiDrawElements>(p));}
    }
    None
}
// GLES state is local to the current context/render thread. Every state
// mutation used by the engine passes through these wrappers. Reinitialize
// on context creation (Android surface recreation included); the optional
// WebGL host forwards directly because it can also own GL state.
#[derive(Default, Clone, Copy, Debug)]
pub struct DriverStats { pub requested: u64, pub submitted: u64, pub uniform_requested: u64, pub uniform_submitted: u64, pub logical_draws:u64, pub actual_draws:u64 }
#[derive(Default)]
struct DriverState {
    program: Option<u32>, vao: Option<u32>, array: Option<u32>,
    active_texture: Option<usize>, textures: [[Option<u32>;2];32],
    depth: Option<bool>, blend: Option<bool>,
    depth_func: Option<u32>, depth_mask: Option<u8>, blend_func: Option<(u32,u32)>,
    // Only setters for the engine's linked uniform locations occur here.
    // Same location + bit-identical values (including array length) is a no-op.
    uniforms: std::collections::HashMap<(u32,i32,u8),Vec<u32>>,
    stats: DriverStats,
    multi:Option<MultiDrawElements>,
}
thread_local! { static DRIVER: std::cell::RefCell<DriverState> = Default::default(); }
#[inline]
fn changed<T:Copy+PartialEq>(slot:&mut Option<T>,value:T)->bool{
    if *slot==Some(value){false}else{*slot=Some(value);true}
}
pub unsafe fn reset_driver_cache(){
    let mut state=DriverState::default();state.active_texture=Some(0);state.multi=multi_draw_extension();
    DRIVER.with(|s|*s.borrow_mut()=state);
}
pub(crate) fn multi_draw_enabled()->bool{DRIVER.with(|s|s.borrow().multi.is_some())}
pub fn frame_driver_stats()->DriverStats{DRIVER.with(|s|std::mem::take(&mut s.borrow_mut().stats))}
#[inline]
fn state_change(f:impl FnOnce(&mut DriverState)->bool)->bool{
    if cfg!(target_arch="wasm32"){return true;}
    DRIVER.with(|state|{
        let mut s=state.borrow_mut();let issue=f(&mut s);
        s.stats.requested+=1;s.stats.submitted+=issue as u64;issue
    })
}
#[inline]
pub unsafe fn glUseProgram(p:u32){if state_change(|s|changed(&mut s.program,p)){raw_glUseProgram(p)}}
#[inline]
pub unsafe fn glBindVertexArray(v:u32){if state_change(|s|changed(&mut s.vao,v)){raw_glBindVertexArray(v)}}
#[inline]
pub unsafe fn glBindBuffer(t:u32,b:u32){
    // Element bindings belong to VAOs, not global driver state.
    if t!=0x8892||state_change(|s|changed(&mut s.array,b)){raw_glBindBuffer(t,b)}
}
#[inline]
pub unsafe fn glActiveTexture(t:u32){
    let i=t.wrapping_sub(0x84c0) as usize;
    if state_change(|s|changed(&mut s.active_texture,i)){raw_glActiveTexture(t)}
}
#[inline]
pub unsafe fn glBindTexture(t:u32,tex:u32){
    if state_change(|s|{
        let target=match t{0x0de1=>0,0x8c1a=>1,_=>return true};
        if let Some(i)=s.active_texture.filter(|&i|i<s.textures.len()){
            changed(&mut s.textures[i][target],tex)
        }else{true}
    }){raw_glBindTexture(t,tex)}
}
#[inline]
fn cap_change(s:&mut DriverState,t:u32,value:bool)->bool{
    match t{0x0b71=>changed(&mut s.depth,value),0x0be2=>changed(&mut s.blend,value),_=>true}
}
pub unsafe fn glEnable(t:u32){if state_change(|s|cap_change(s,t,true)){raw_glEnable(t)}}
pub unsafe fn glDisable(t:u32){if state_change(|s|cap_change(s,t,false)){raw_glDisable(t)}}
pub unsafe fn glDepthFunc(t:u32){if state_change(|s|changed(&mut s.depth_func,t)){raw_glDepthFunc(t)}}
pub unsafe fn glDepthMask(on:u8){if state_change(|s|changed(&mut s.depth_mask,on)){raw_glDepthMask(on)}}
pub unsafe fn glBlendFunc(a:u32,b:u32){if state_change(|s|changed(&mut s.blend_func,(a,b))){raw_glBlendFunc(a,b)}}
#[inline]
fn uniform_change(l:i32,kind:u8,bits:&[u32])->bool{
    if cfg!(target_arch="wasm32"){return true;}
    DRIVER.with(|state|{
        let mut s=state.borrow_mut();s.stats.uniform_requested+=1;
        if l<0{return false;} // GLES specifies inactive locations are ignored.
        let Some(p)=s.program else{s.stats.uniform_submitted+=1;return true};
        // No uniform is written through an offset location in the renderer:
        // scalar locations and whole/base arrays are the only callers.
        let entry=s.uniforms.entry((p,l,kind)).or_default();
        if entry.as_slice()==bits{return false;}
        entry.clear();entry.extend_from_slice(bits);
        s.stats.uniform_submitted+=1;true
    })
}
pub unsafe fn glUniform1i(l:i32,v:i32){
    if uniform_change(l,0,&[v as u32]){raw_glUniform1i(l,v)}
}
pub unsafe fn glUniform4fv(l:i32,count:i32,v:*const f32){
    if count<=0{raw_glUniform4fv(l,count,v);return;}
    let bits=std::slice::from_raw_parts(v.cast::<u32>(),count as usize*4);
    if uniform_change(l,1,bits){raw_glUniform4fv(l,count,v)}
}
pub unsafe fn glUniformMatrix4fv(l:i32,count:i32,tr:u8,v:*const f32){
    if count<=0||tr!=0{raw_glUniformMatrix4fv(l,count,tr,v);return;}
    let bits=std::slice::from_raw_parts(v.cast::<u32>(),count as usize*16);
    if uniform_change(l,2,bits){raw_glUniformMatrix4fv(l,count,tr,v)}
}
/// Ordered indexed draws on a single bound VAO/program. Optional extension
/// represents the same sequence of GLES DrawElements commands. On unsupported
/// drivers, run the exact original commands (including WebGL).
pub(crate) struct DrawBatch{
    counts:[i32;64],offsets:[*const c_void;64],len:usize,kind:u32,index_bytes:usize,
}
impl DrawBatch{
    pub(crate) fn new(index_bytes:usize)->Self{
        Self{counts:[0;64],offsets:[null();64],len:0,kind:if index_bytes==2{0x1403}else{0x1405},index_bytes}
    }
    pub(crate) unsafe fn push(&mut self,first:usize,count:usize)->usize{
        if count==0{return 0}
        let flushed=if self.len==self.counts.len(){self.flush()}else{0};
        self.counts[self.len]=count as i32;self.offsets[self.len]=(first*self.index_bytes)as *const c_void;
        self.len+=1;flushed
    }
    pub(crate) unsafe fn flush(&mut self)->usize{
        if self.len==0{return 0}
        let n=self.len;self.len=0;
        let multi=DRIVER.with(|s|s.borrow().multi);
        let calls=if n>1&&multi.is_some(){
            multi.unwrap()(4,self.counts.as_ptr(),self.kind,self.offsets.as_ptr(),n as i32);1
        }else{
            for i in 0..n{glDrawElements(4,self.counts[i],self.kind,self.offsets[i]);}n
        };
        DRIVER.with(|s|{let mut s=s.borrow_mut();s.stats.logical_draws+=n as u64;s.stats.actual_draws+=calls as u64;});
        calls
    }
}
pub const FB: u32 = 0x8d40;
pub const TEX: u32 = 0x0de1;
pub const TEX_ARRAY:u32=0x8c1a;
pub const DEPTH: u32 = 0x0b71;
pub const BLEND: u32 = 0x0be2;
pub struct Program(pub u32, std::cell::RefCell<std::collections::HashMap<usize,i32>>);
impl Program {
    pub unsafe fn new(v: &str, f: &str) -> Self {
        let p = glCreateProgram();
        for (kind, code) in [(0x8b31, v), (0x8b30, f)] {
            let s = glCreateShader(kind);
            glShaderSource(s, 1, &code.as_ptr(), &(code.len() as i32));
            glCompileShader(s);
            let mut ok = 0;
            glGetShaderiv(s, 0x8b81, &mut ok);
            if ok == 0 {
                let mut buf = [0; 2048];
                let mut n = 0;
                glGetShaderInfoLog(s, 2048, &mut n, buf.as_mut_ptr());
                panic!(
                    "Shader error {}",
                    String::from_utf8_lossy(&buf[..n as usize])
                );
            }
            glAttachShader(p, s);
            glDeleteShader(s);
        }
        glLinkProgram(p);
        let mut ok = 0;
        glGetProgramiv(p, 0x8b82, &mut ok);
        if ok == 0 {
            let mut buf = [0; 2048];
            let mut n = 0;
            glGetProgramInfoLog(p, 2048, &mut n, buf.as_mut_ptr());
            panic!(
                "Program error {}",
                String::from_utf8_lossy(&buf[..n as usize])
            );
        }
        glUseProgram(p);
        Self(p, std::cell::RefCell::new(std::collections::HashMap::new()))
    }
    pub unsafe fn loc(&self, name: &'static std::ffi::CStr) -> i32 {
        // Uniform locations belong to this linked program and never change.
        // Avoid repeated GLES driver lookups during every render pass.
        let key=name.as_ptr() as usize;
        if let Some(&loc)=self.1.borrow().get(&key){return loc;}
        let loc=glGetUniformLocation(self.0,name.as_ptr());self.1.borrow_mut().insert(key,loc);loc
    }
    pub unsafe fn sampler(&self, name: &'static std::ffi::CStr, unit: i32) {
        glUniform1i(self.loc(name), unit)
    }
    pub unsafe fn bind(&self) {
        glUseProgram(self.0);
    }
}
pub unsafe fn mat(l: i32, m: Mat4) {
    glUniformMatrix4fv(l, 1, 0, m.as_ref().as_ptr())
}
pub unsafe fn vec(l: i32, v: Vec4) {
    glUniform4fv(l, 1, v.as_ref().as_ptr())
}
pub struct Buffer {
    pub vao: u32,
    pub vbo: u32,
    pub count: i32,
}
impl Buffer {
    pub unsafe fn new(ui: bool) -> Self {
        let (mut vao, mut vbo) = (0, 0);
        glGenVertexArrays(1, &mut vao);
        glBindVertexArray(vao);
        glGenBuffers(1, &mut vbo);
        glBindBuffer(0x8892, vbo);
        let attr = |i, n, t, norm, offset: usize| {
            glEnableVertexAttribArray(i);
            glVertexAttribPointer(i, n, t, norm, 20, offset as *const c_void);
        };
        if ui {
            attr(0, 4, 0x1406, 0, 0);
            attr(1, 4, 0x1401, 1, 16);
        } else {
            attr(0, 3, 0x1406, 0, 0);
            attr(1, 4, 0x1400, 1, 12);
            attr(2, 4, 0x1401, 1, 16);
        }
        Self { vao, vbo, count: 0 }
    }
    pub unsafe fn set<T>(&mut self, data: &[T], dynamic: bool) {
        assert_eq!(size_of::<T>(), 20);
        self.count = data.len() as i32;
        glBindBuffer(0x8892, self.vbo);
        glBufferData(
            0x8892,
            std::mem::size_of_val(data) as isize,
            data.as_ptr().cast(),
            if dynamic { 0x88e0 } else { 0x88e4 },
        );
    }
    pub unsafe fn bind(&self) {
        glBindVertexArray(self.vao)
    }
    pub unsafe fn all(&self) {
        self.bind();
        glDrawArrays(4, 0, self.count);
    }
}
// GLES 3 core indexed triangle buffer. One VAO, one vertex buffer and one
// 32-bit index buffer; no vendor extension or loss of vertex precision.
pub struct IndexedBuffer { pub(crate) buffer:Buffer, ebo:u32, index_bytes:usize, pub count:i32, pub(crate) bounds:crate::visibility::Bounds }
impl IndexedBuffer{
    pub unsafe fn new()->Self{
        let buffer=Buffer::new(false);let mut ebo=0;glGenBuffers(1,&mut ebo);
        glBindBuffer(0x8893,ebo);
        Self{buffer,ebo,index_bytes:4,count:0,bounds:crate::visibility::Bounds::empty()}
    }
    pub unsafe fn set(&mut self,g:&crate::indexed::Geometry){
        self.index_bytes=4;self.buffer.bind();self.buffer.set(&g.vertices,false);
        glBindBuffer(0x8893,self.ebo);
        glBufferData(0x8893,std::mem::size_of_val(g.indices.as_slice())as isize,g.indices.as_ptr().cast(),0x88e4);
        self.count=g.indices.len().try_into().expect("indexed mesh too large");
        let mut bounds=crate::visibility::Bounds::empty();for v in &g.vertices{bounds.add(glam::Vec3::from(v.p));}
        self.bounds=bounds.padded(0.025);
    }
    // Streamed sectors and individual models usually fit in 16-bit indices.
    // Exact vertices and triangle order are preserved; large sectors fall back
    // to 32 bits. Reuse the same VAO/EBO when the detail tier changes.
    pub unsafe fn set_compact(&mut self,g:&crate::indexed::Geometry,dynamic:bool){
        self.buffer.bind();self.buffer.set(&g.vertices,dynamic);
        glBindBuffer(0x8893,self.ebo);
        self.index_bytes=if g.vertices.len()<=65536 {2}else{4};
        let usage=if dynamic {0x88e0}else{0x88e4};
        if self.index_bytes==2 {
            let indices:Vec<u16>=g.indices.iter().map(|&i|u16::try_from(i).expect("compact index")).collect();
            glBufferData(0x8893,std::mem::size_of_val(indices.as_slice())as isize,indices.as_ptr().cast(),usage);
        }else{
            glBufferData(0x8893,std::mem::size_of_val(g.indices.as_slice())as isize,g.indices.as_ptr().cast(),usage);
        }
        self.count=g.indices.len().try_into().expect("indexed mesh too large");
    }
    // No conversion or per-upload index allocation on the graphics thread.
    pub(crate) unsafe fn stream(&mut self, mesh: &crate::indexed::Upload) {
        use crate::indexed::Elements;
        self.buffer.bind();
        self.buffer.set(&mesh.vertices, true);
        glBindBuffer(0x8893, self.ebo);
        let (width, count, data) = match &mesh.elements {
            Elements::Short(v) => (2, v.len(), v.as_ptr().cast::<c_void>()),
            Elements::Wide(v) => (4, v.len(), v.as_ptr().cast::<c_void>()),
        };
        glBufferData(0x8893, (width * count) as isize, data, 0x88e0);
        self.index_bytes = width;
        self.count = count.try_into().expect("streamed mesh too large");
    }
    pub fn bytes(&self)->usize{self.buffer.count as usize*20+self.count as usize*self.index_bytes}
    pub(crate) fn index_savings(&self)->usize{self.count as usize*(4-self.index_bytes)}
    fn index_type(&self)->u32{if self.index_bytes==2{0x1403}else{0x1405}}
    pub unsafe fn instances(&self,n:i32){
        glDrawElementsInstanced(4,self.count,self.index_type(),null(),n);
    }
    pub unsafe fn from_vertices(v:&[crate::mesh::Vertex])->Self{
        let g=crate::indexed::Geometry::single(v);let mut b=Self::new();b.set_compact(&g,false);
        let mut bounds=crate::visibility::Bounds::empty();for v in &g.vertices{bounds.add(glam::Vec3::from(v.p));}b.bounds=bounds.padded(0.025);b
    }
    pub unsafe fn bind(&self){self.buffer.bind();}
    pub unsafe fn range(&self,first:usize,count:usize){
        debug_assert!(first+count<=self.count as usize);
        glDrawElements(4,count as i32,self.index_type(),(first*self.index_bytes) as *const c_void);
    }
    pub unsafe fn all(&self){self.bind();self.range(0,self.count as usize);}
    pub(crate) fn draw_batch(&self)->DrawBatch{DrawBatch::new(self.index_bytes)}
}
// One shared world VBO/EBO, small VAOs offset into vertex pages. GLES 3.0
// has no base-vertex draw call; the attribute offset provides the same
// result without requiring GLES 3.2 or a vendor extension.
pub(crate) struct WorldIndexed{
    mesh:IndexedBuffer,
    pages:Vec<(crate::indexed::IndexPage,u32)>,
    bytes:usize,
}
impl WorldIndexed{
    pub unsafe fn new()->Self{Self{mesh:IndexedBuffer::new(),pages:vec![],bytes:0}}
    pub unsafe fn set(&mut self,g:&crate::indexed::Geometry){
        assert!(self.pages.is_empty(),"world upload is one-time");
        let Some(pages)=crate::indexed::index_pages(&g.indices)else{
            self.mesh.set(g);self.bytes=self.mesh.bytes();return;
        };
        self.mesh.buffer.bind();self.mesh.buffer.set(&g.vertices,false);
        glBindBuffer(0x8893,self.mesh.ebo);
        // Allocate the compact element buffer once, upload exact local
        // index pages through a bounded reusable staging vector. Avoid an
        // additional full 24 MB conversion copy during world initialization.
        glBufferData(0x8893,(g.indices.len()*2) as isize,null(),0x88e4);
        let mut indices=Vec::new();
        for p in &pages{
            indices.clear();
            indices.extend(g.indices[p.first..p.first+p.count].iter().map(|&i|u16::try_from(i-p.base).expect("page index")));
            glBufferSubData(0x8893,(p.first*2) as isize,(p.count*2) as isize,indices.as_ptr().cast());
        }
        self.mesh.count=g.indices.len() as i32;self.mesh.index_bytes=2;self.bytes=self.mesh.bytes();
        for page in pages{
            let mut vao=0;glGenVertexArrays(1,&mut vao);glBindVertexArray(vao);
            glBindBuffer(0x8892,self.mesh.buffer.vbo);glBindBuffer(0x8893,self.mesh.ebo);
            let base=page.base as usize*20;
            for (i,n,t,norm,offset) in [(0,3,0x1406,0,0),(1,4,0x1400,1,12),(2,4,0x1401,1,16)]{
                glEnableVertexAttribArray(i);glVertexAttribPointer(i,n,t,norm,20,(base+offset) as *const c_void);
            }
            self.pages.push((page,vao));
        }
    }
    pub fn bytes(&self)->usize{self.bytes}
    pub(crate) fn index_savings(&self)->usize{self.mesh.count as usize*(4-self.mesh.index_bytes)}
    pub unsafe fn ranges(&self,ranges:&[(usize,usize,u8)],bound:&mut Option<usize>)->usize{
        let mut batch=DrawBatch::new(self.mesh.index_bytes);let mut calls=0;
        for &(first,count,_) in ranges{
            if count==0{continue}
            if self.pages.is_empty(){
                if bound.is_none(){self.mesh.bind();*bound=Some(0);}
                calls+=batch.push(first,count);continue;
            }
            let mut i=self.pages.partition_point(|(p,_)|p.first+p.count<=first);
            let end=first+count;let mut cursor=first;
            while cursor<end{
                let (page,vao)=self.pages[i];debug_assert!(page.first<=cursor);
                let stop=end.min(page.first+page.count);
                if *bound!=Some(i){
                    calls+=batch.flush();glBindVertexArray(vao);*bound=Some(i);
                }
                calls+=batch.push(cursor,stop-cursor);cursor=stop;i+=1;
            }
        }
        calls+batch.flush()
    }
}
pub unsafe fn bind(unit: u32, t: u32) {
    glActiveTexture(0x84c0 + unit);
    glBindTexture(TEX, t)
}
pub unsafe fn bind_array(unit:u32,t:u32){glActiveTexture(0x84c0+unit);glBindTexture(TEX_ARRAY,t);}
pub unsafe fn begin_texture_array(w:i32,h:i32,layers:i32)->u32 {
    let mut t=0;
    glGenTextures(1,&mut t);glBindTexture(TEX_ARRAY,t);
    for(k,v)in[(0x2801,0x2703),(0x2800,0x2601),(0x2802,0x2901),(0x2803,0x2901)] {glTexParameteri(TEX_ARRAY,k,v);}
    // Allocate storage without a temporary packed copy of all layers.
    glTexImage3D(TEX_ARRAY,0,0x8051,w,h,layers,0,0x1907,0x1401,null());
    t
}
pub unsafe fn texture_array_layer(w:i32,h:i32,layer:i32,pixels:&[u8]){
    assert_eq!(pixels.len(),w as usize*h as usize*3);
    glTexSubImage3D(TEX_ARRAY,0,0,0,layer,w,h,1,0x1907,0x1401,pixels.as_ptr().cast());
}
pub unsafe fn finish_texture_array(){
    glGenerateMipmap(TEX_ARRAY);
    // Preserve detail at low chase-camera angles. Extension is optional on
    // GLES3 and disabled entirely when unavailable (including the web host).
    #[cfg(not(target_arch="wasm32"))]
    {
        let ext=glGetString(0x1f03);
        if !ext.is_null() && std::ffi::CStr::from_ptr(ext.cast()).to_bytes().split(|&c|c==b' ').any(|s|s==b"GL_EXT_texture_filter_anisotropic") {
            let mut limit=1.;glGetFloatv(0x84ff,&mut limit);
            if limit.is_finite()&&limit>=2.{glTexParameterf(TEX_ARRAY,0x84fe,limit.min(4.));}
        }
    }
}
pub unsafe fn texture() -> u32 {
    let mut t = 0;
    glGenTextures(1, &mut t);
    glBindTexture(TEX, t);
    for (k, v) in [
        (0x2801, 0x2601),
        (0x2800, 0x2601),
        (0x2802, 0x812f),
        (0x2803, 0x812f),
    ] {
        glTexParameteri(TEX, k, v);
    }
    t
}
pub unsafe fn mono(w: i32, h: i32, data: &[u8], repeat: bool) -> u32 {
    let t = texture();
    if repeat {
        glTexParameteri(TEX, 0x2802, 0x2901);
        glTexParameteri(TEX, 0x2803, 0x2901);
    }
    glTexImage2D(
        TEX,
        0,
        0x8229,
        w,
        h,
        0,
        0x1903,
        0x1401,
        data.as_ptr().cast(),
    );
    glTexParameteri(TEX, 0x2801, 0x2703);
    glGenerateMipmap(TEX);
    t
}
pub struct Target {
    pub fb: u32,
    pub color: u32,
    pub depth: u32,
    pub w: i32,
    pub h: i32,
}
impl Target {
    pub unsafe fn new(shadow: bool) -> Self {
        Self::create(shadow, true)
    }
    pub unsafe fn color_only() -> Self {
        Self::create(false, false)
    }
    unsafe fn create(shadow: bool, with_depth: bool) -> Self {
        let mut fb = 0;
        glGenFramebuffers(1, &mut fb);
        glBindFramebuffer(FB, fb);
        let color = if shadow {
            glDrawBuffers(1, &0);
            glReadBuffer(0);
            0
        } else {
            texture()
        };
        let depth = if with_depth { texture() } else { 0 };
        if shadow {
            glTexParameteri(TEX, 0x884c, 0x884e);
            glTexParameteri(TEX, 0x884d, 0x0203);
        } else if with_depth {
            glTexParameteri(TEX, 0x2801, 0x2600);
            glTexParameteri(TEX, 0x2800, 0x2600);
        }
        Self {
            fb,
            color,
            depth,
            w: 0,
            h: 0,
        }
    }
    pub unsafe fn resize(&mut self, w: i32, h: i32) {
        if w == self.w && h == self.h {
            return;
        }
        self.w = w;
        self.h = h;
        glBindFramebuffer(FB, self.fb);
        if self.depth != 0 {
            bind(0, self.depth);
            glTexImage2D(TEX, 0, 0x81a6, w, h, 0, 0x1902, 0x1405, null());
            glFramebufferTexture2D(FB, 0x8d00, TEX, self.depth, 0);
        }
        if self.color != 0 {
            bind(0, self.color);
            glTexImage2D(TEX, 0, 0x8058, w, h, 0, 0x1908, 0x1401, null());
            glFramebufferTexture2D(FB, 0x8ce0, TEX, self.color, 0);
        }
        assert_eq!(
            glCheckFramebufferStatus(FB),
            0x8cd5,
            "incomplete framebuffer"
        );
    }
    pub unsafe fn begin(&self) {
        glBindFramebuffer(FB, self.fb);
        glViewport(0, 0, self.w, self.h);
    }
}
