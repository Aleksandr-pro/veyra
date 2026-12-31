//! Linux-only isolated GLES reference. Uses original shaders and same decoded
//! inputs, original triangle order, the same camera and depth rules. Never
//! substituted for the default gameplay renderer.
use super::*;
use crate::gl::*;
use std::ffi::{c_void, CString};
type Ptr = *mut c_void;
#[link(name = "libEGL.so.1", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn eglGetDisplay(p: Ptr) -> Ptr;
    fn eglInitialize(d: Ptr, m: *mut i32, n: *mut i32) -> i32;
    fn eglChooseConfig(d: Ptr, a: *const i32, c: *mut Ptr, n: i32, b: *mut i32) -> i32;
    fn eglCreatePbufferSurface(d: Ptr, c: Ptr, a: *const i32) -> Ptr;
    fn eglCreateContext(d: Ptr, c: Ptr, s: Ptr, a: *const i32) -> Ptr;
    fn eglMakeCurrent(d: Ptr, r: Ptr, w: Ptr, c: Ptr) -> i32;
    fn eglDestroyContext(d: Ptr, c: Ptr) -> i32;
    fn eglDestroySurface(d: Ptr, s: Ptr) -> i32;
    fn eglTerminate(d: Ptr) -> i32;
}
#[link(name = "libGLESv2.so.2", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, t: u32, p: *mut u8);
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClearDepthf(z: f32);
    fn glFinish();
    fn glGetError() -> u32;
    fn glDeleteBuffers(n: i32, b: *const u32);
    fn glDeleteVertexArrays(n: i32, b: *const u32);
}
struct Egl {
    d: Ptr,
    s: Ptr,
    c: Ptr,
}
impl Drop for Egl {
    fn drop(&mut self) {
        unsafe {
            if !self.d.is_null() {
                eglMakeCurrent(
                    self.d,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                );
                if !self.c.is_null() {
                    eglDestroyContext(self.d, self.c);
                }
                if !self.s.is_null() {
                    eglDestroySurface(self.d, self.s);
                }
                eglTerminate(self.d);
            }
        }
    }
}
impl Egl {
    fn new() -> LabResult<Self> {
        unsafe {
            let d = eglGetDisplay(std::ptr::null_mut());
            if d.is_null() {
                return Err("EGL display failed".into());
            }
            let mut e = Self {
                d,
                s: std::ptr::null_mut(),
                c: std::ptr::null_mut(),
            };
            if eglInitialize(d, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
                return Err("EGL init failed".into());
            }
            let mut cfg = std::ptr::null_mut();
            let mut n = 0;
            let attrs = [
                0x3033, 1, 0x3040, 0x40, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3038,
            ];
            if eglChooseConfig(d, attrs.as_ptr(), &mut cfg, 1, &mut n) == 0 || n == 0 {
                return Err("EGL config failed".into());
            }
            e.s = eglCreatePbufferSurface(
                d,
                cfg,
                [0x3057, WIDTH as i32, 0x3056, HEIGHT as i32, 0x3038].as_ptr(),
            );
            e.c = eglCreateContext(d, cfg, std::ptr::null_mut(), [0x3098, 3, 0x3038].as_ptr());
            if e.s.is_null() || e.c.is_null() || eglMakeCurrent(d, e.s, e.s, e.c) == 0 {
                return Err("EGL surface/context failed".into());
            }
            reset_driver_cache();
            Ok(e)
        }
    }
}
struct GlesTexture {
    handle: u32,
    array: bool,
}
fn alias(name: &str) -> &str {
    match name {
        "mirror" => "grain",
        "groundMap" => "ground",
        "scans" => "ruralColor",
        "normalMap" => "ruralNrm",
        _ => name,
    }
}
unsafe fn texture(src: &LabTexture) -> GlesTexture {
    let mut t = 0;
    glGenTextures(1, &mut t);
    let target = if src.array { TEX_ARRAY } else { TEX };
    glBindTexture(target, t);
    let addr = |repeat| if repeat { 0x2901 } else { 0x812f };
    for (k, v) in [
        (0x2800, 0x2601),
        (0x2801, 0x2703),
        (0x2802, addr(src.repeat_x)),
        (0x2803, addr(src.repeat_y)),
    ] {
        glTexParameteri(target, k, v);
    }
    let (internal, format) = match src.channels {
        1 => (0x8229, 0x1903),
        3 => (0x8051, 0x1907),
        4 => (0x8058, 0x1908),
        _ => unreachable!(),
    };
    if src.array {
        glTexImage3D(
            target,
            0,
            internal,
            src.width as i32,
            src.height as i32,
            src.layers as i32,
            0,
            format,
            0x1401,
            src.bytes.as_ptr().cast(),
        );
    } else {
        glTexImage2D(
            target,
            0,
            internal,
            src.width as i32,
            src.height as i32,
            0,
            format,
            0x1401,
            src.bytes.as_ptr().cast(),
        );
    }
    glGenerateMipmap(target);
    GlesTexture {
        handle: t,
        array: src.array,
    }
}
pub(super) struct Mesh {
    vao: u32,
    vertex: u32,
    index: u32,
}
impl Drop for Mesh {
    fn drop(&mut self) {
        unsafe {
            // The isolated reference allocates and deletes city arenas. GL may
            // recycle numeric names; invalidate the old driver-cache entries.
            glBindVertexArray(0);
            glBindBuffer(0x8892, 0);
            glDeleteVertexArrays(1, &self.vao);
            glDeleteBuffers(1, &self.vertex);
            glDeleteBuffers(1, &self.index);
            reset_driver_cache();
        }
    }
}
impl Mesh {
    pub(super) fn new(g: &Geometry) -> Self {
        unsafe {
            reset_driver_cache();
            let mut m = Self {
                vao: 0,
                vertex: 0,
                index: 0,
            };
            glGenVertexArrays(1, &mut m.vao);
            glBindVertexArray(m.vao);
            glGenBuffers(1, &mut m.vertex);
            glBindBuffer(0x8892, m.vertex);
            glBufferData(
                0x8892,
                (g.vertices.len() * 20) as isize,
                g.vertices.as_ptr().cast(),
                0x88e4,
            );
            for (i, n, ty, normalized, offset) in [
                (0, 3, 0x1406, 0, 0usize),
                (1, 4, 0x1400, 1, 12),
                (2, 4, 0x1401, 1, 16),
            ] {
                glEnableVertexAttribArray(i);
                glVertexAttribPointer(i, n, ty, normalized, 20, offset as *const c_void);
            }
            glGenBuffers(1, &mut m.index);
            glBindBuffer(0x8893, m.index);
            glBufferData(
                0x8893,
                (g.indices.len() * 4) as isize,
                g.indices.as_ptr().cast(),
                0x88e4,
            );
            assert_eq!(glGetError(), 0, "reference geometry upload");
            m
        }
    }
}
pub(super) struct Reference {
    _egl: Egl,
    bank: BTreeMap<&'static str, GlesTexture>,
    shadow: Target,
    target: Target,
    programs: Vec<Program>,
    depth: Program,
    sky: Vec<Program>,
    empty: u32,
}
impl Reference {
    pub(super) fn new() -> LabResult<Self> {
        let egl = Egl::new()?;
        let mut bank = BTreeMap::new();
        unsafe {
            for &entry in Family::Summer
                .samplers()
                .iter()
                .chain(Family::City.samplers())
                .chain(Family::WinterSky.samplers())
            {
                let name = alias(entry);
                if bank.contains_key(name) || name == "shade" {
                    continue;
                }
                let src = crate::materials::lab_texture(name)
                    .ok_or_else(|| format!("missing source {name}"))?;
                bank.insert(name, texture(&src));
                let e = glGetError();
                if e != 0 {
                    return Err(format!("GLES texture {name}: {e:#x}"));
                }
            }
            let mut shadow = Target::new(true);
            shadow.resize(SHADOW_SIZE as i32, SHADOW_SIZE as i32);
            shadow.begin();
            glClearDepthf(1.);
            glDepthMask(1);
            glClear(0x0100);
            bank.insert(
                "shade",
                GlesTexture {
                    handle: shadow.depth,
                    array: false,
                },
            );
            let mut target = Target::new(false);
            target.resize(WIDTH as i32, HEIGHT as i32);
            let programs = [Family::Summer, Family::Winter, Family::City]
                .map(|f| {
                    let (v, p) = f.gles();
                    Program::new(v, p)
                })
                .into_iter()
                .collect();
            let (v, p) = Family::Depth.gles();
            let depth = Program::new(v, p);
            let sky = [Family::Sky, Family::WinterSky]
                .into_iter()
                .map(|f| {
                    let (v, p) = f.gles();
                    Program::new(v, p)
                })
                .collect();
            let mut empty = 0;
            glGenVertexArrays(1, &mut empty);
            Ok(Self {
                _egl: egl,
                bank,
                shadow,
                target,
                programs,
                depth,
                sky,
                empty,
            })
        }
    }
    unsafe fn bind_params(&self, program: &Program, params: &Params) {
        program.bind();
        for (i, &name) in params.family.samplers().iter().enumerate() {
            let t = &self.bank[alias(name)];
            if t.array {
                bind_array(i as u32, t.handle)
            } else {
                bind(i as u32, t.handle)
            }
            let s = CString::new(name).unwrap();
            glUniform1i(glGetUniformLocation(program.0, s.as_ptr()), i as i32);
        }
        for field in params.family.fields() {
            let mut name = field.name.to_owned();
            if field.count > 1 {
                name.push_str("[0]")
            }
            let name = CString::new(name).unwrap();
            let loc = glGetUniformLocation(program.0, name.as_ptr());
            if loc < 0 {
                continue;
            }
            let data = &params.bytes[field.offset..];
            match field.kind {
                FieldKind::Mat4 => {
                    let a = std::array::from_fn(|i| {
                        f32::from_ne_bytes(data[i * 4..i * 4 + 4].try_into().unwrap())
                    });
                    mat(loc, Mat4::from_cols_array(&a));
                }
                FieldKind::Vec4 => {
                    let a = data[..4 * 4 * field.count]
                        .chunks_exact(4)
                        .map(|b| f32::from_ne_bytes(b.try_into().unwrap()))
                        .collect::<Vec<_>>();
                    glUniform4fv(loc, field.count as i32, a.as_ptr());
                }
                FieldKind::Int => {
                    glUniform1i(loc, i32::from_ne_bytes(data[..4].try_into().unwrap()))
                }
            }
        }
    }
    pub(super) fn render(
        &mut self,
        mesh: &Mesh,
        candidates: &[Candidate],
        shadow_candidates: &[Candidate],
        view: View,
    ) -> LabResult<Vec<u8>> {
        unsafe {
            let family = view.family;
            let lighting = view.lighting();
            let params = view.params(lighting);
            let program = &self.programs[match family {
                Family::Summer => 0,
                Family::Winter => 1,
                Family::City => 2,
                _ => unreachable!(),
            }];
            self.shadow.begin();
            glEnable(DEPTH);
            glDepthFunc(0x0203);
            glDepthMask(1);
            glDisable(BLEND);
            glClearDepthf(1.);
            glClear(0x0100);
            self.bind_params(&self.depth, &lighting.depth_params());
            glBindVertexArray(mesh.vao);
            let light_planes = PlaneSet::from_matrix(lighting.light, ClipDepth::GlMinusOneToOne);
            for c in shadow_candidates {
                if light_planes.visible(c) {
                    glDrawElements(
                        4,
                        c.index_count as i32,
                        0x1405,
                        (c.first_index as usize * 4) as *const c_void,
                    );
                }
            }
            self.target.begin();
            glEnable(DEPTH);
            glDepthFunc(0x0203);
            glDepthMask(1);
            glDisable(BLEND);
            glClearColor(0.12, 0.18, 0.24, 1.);
            glClearDepthf(1.);
            glClear(0x4100);
            self.bind_params(program, &params);
            glBindVertexArray(mesh.vao);
            let planes = PlaneSet::from_matrix(view.vp, ClipDepth::GlMinusOneToOne);
            for c in candidates {
                if planes.visible(c) {
                    glDrawElements(
                        4,
                        c.index_count as i32,
                        0x1405,
                        (c.first_index as usize * 4) as *const c_void,
                    );
                }
            }
            self.bind_params(
                &self.sky[usize::from(view.family == Family::Winter)],
                &lighting.sky_params(view),
            );
            glBindVertexArray(self.empty);
            glDepthMask(0);
            glDrawArrays(4, 0, 3);
            glDepthMask(1);
            glFinish();
            let mut b = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
            glReadPixels(
                0,
                0,
                WIDTH as i32,
                HEIGHT as i32,
                0x1908,
                0x1401,
                b.as_mut_ptr(),
            );
            let error = glGetError();
            if error != 0 {
                return Err(format!("GLES reference error {error:#x}"));
            }
            Ok(b)
        }
    }
}
