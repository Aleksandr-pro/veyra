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
    fn eglSwapBuffers(d:Ptr,s:Ptr)->i32;
    fn eglDestroyContext(d: Ptr, c: Ptr) -> i32;
    fn eglDestroySurface(d: Ptr, s: Ptr) -> i32;
    fn eglTerminate(d: Ptr) -> i32;
}
#[link(name = "libGLESv2.so.2", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    #[link_name = "glActiveTexture"]
    fn raw_active_texture(unit: u32);
    fn glPixelStorei(pname: u32, param: i32);
    fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, t: u32, p: *mut u8);
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClearDepthf(z: f32);
    fn glFinish();
    fn glGetError() -> u32;
    fn glDeleteBuffers(n: i32, b: *const u32);
    fn glDeleteVertexArrays(n: i32, b: *const u32);
}
// The production cache reset assumes texture unit zero. Our diagnostic
// repeatedly allocates/destroys city meshes after different texture units
// were active. Explicitly synchronize the real GL state before invalidating
// the cache so the next depth pass cannot sample stale foliage.
unsafe fn reset_reference_cache() {
    raw_active_texture(0x84c0);
    reset_driver_cache();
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
            reset_reference_cache();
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
        "mirror" | "windowMirror" => "grain",
        "skyMap" => "panorama",
        "atlas" => "trafficAtlas",
        "surfaceView" => "waves",
        "groundMap" => "ground",
        "scans" => "ruralColor",
        "normalMap" => "ruralNrm",
        _ => name,
    }
}
unsafe fn texture(src: &LabTexture) -> GlesTexture {
    // All LabTexture data is tightly packed, notably Nordvik's 421-wide
    // R8 seabed. Default four-byte unpack alignment would skew every row
    // and read beyond the authored bytes, unrelated to Vulkan visual parity.
    glPixelStorei(0x0cf5, 1);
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
    glPixelStorei(0x0cf5, 4);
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
            reset_reference_cache();
        }
    }
}
impl Mesh {
    pub(super) fn new(g: &Geometry) -> Self {
        unsafe {
            reset_reference_cache();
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
struct GlesSurfaces {
    mirrors: Vec<Target>,
    water: Mesh,
    panes: [Mesh; 2],
    pane_counts: [i32; 2],
    sea: Vec<Program>,
    glass: Program,
}
struct GlesActors {
    meshes: Vec<Mesh>,
    counts: Vec<i32>,
    programs: Vec<(Family, Program)>,
}
pub(super) struct Reference {
    bank: BTreeMap<&'static str, GlesTexture>,
    shadow: Target,
    target: Target,
    programs: Vec<Program>,
    depth: Program,
    sky: Vec<Program>,
    empty: u32,
    surface: Option<GlesSurfaces>,
    actors: Option<GlesActors>,
    _egl: Egl,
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
                surface: None,
                actors: None,
            })
        }
    }
    pub(super) fn enable_surfaces(
        &mut self,
        world: &World,
        geometry: &SurfaceGeometry,
    ) -> LabResult<()> {
        unsafe {
            reset_reference_cache();
            for (name, src) in crate::sea::engine2_textures(world) {
                self.bank.insert(name, texture(&src));
            }
            let mirrors = ReflectionKind::ALL
                .into_iter()
                .map(|k| {
                    let (w, h) = k.dimensions();
                    let mut t = Target::new(false);
                    t.resize(w as i32, h as i32);
                    t
                })
                .collect();
            let water = Mesh::new(&geometry.water);
            let panes = [Mesh::new(&geometry.panes[0]), Mesh::new(&geometry.panes[1])];
            let pane_counts = geometry.panes.each_ref().map(|g| g.indices.len() as i32);
            let sea = [Family::SeaSummer, Family::SeaWinter]
                .into_iter()
                .map(|f| {
                    let (v, p) = f.gles();
                    Program::new(v, p)
                })
                .collect();
            let (v, p) = Family::Glass.gles();
            let glass = Program::new(v, p);
            self.surface = Some(GlesSurfaces {
                mirrors,
                water,
                panes,
                pane_counts,
                sea,
                glass,
            });
            reset_reference_cache();
            let e = glGetError();
            if e != 0 {
                return Err(format!("GLES surface upload: {e:#x}"));
            }
        }
        Ok(())
    }
    pub(super) fn enable_actors(&mut self, g: &ActorGeometry) -> LabResult<()> {
        unsafe {
            reset_reference_cache();
            self.bank.insert(
                "pbrMap",
                texture(&crate::materials::lab_texture("pbrMap").ok_or("missing SUV PBR")?),
            );
            let meshes = g.meshes.iter().map(Mesh::new).collect();
            let counts = g.meshes.iter().map(|g| g.indices.len() as i32).collect();
            let programs = [
                Family::Summer,
                Family::Winter,
                Family::Suv,
                Family::City,
                Family::CityContact,
                Family::ActorDepth,
                Family::TrafficDepth,
            ]
            .into_iter()
            .map(|f| {
                let (v, p) = f.gles();
                (f, Program::new(v, p))
            })
            .collect();
            self.actors = Some(GlesActors {
                meshes,
                counts,
                programs,
            });
            reset_reference_cache();
            let e = glGetError();
            if e != 0 {
                return Err(format!("GLES actor initialization {e:#x}"));
            }
        }
        Ok(())
    }
    unsafe fn draw_actors(&self, draws: &[ActorDraw], road: Option<(&str, u32)>) {
        let ext = self.actors.as_ref().expect("GLES actors");
        for draw in draws {
            let family = draw.params.family;
            let program = &ext.programs.iter().find(|(f, _)| *f == family).unwrap().1;
            let over = if family == Family::Suv {
                Some(("winterSky", self.bank["winterPanorama"].handle))
            } else if matches!(
                family,
                Family::Summer | Family::Winter | Family::City | Family::CityContact
            ) {
                road
            } else {
                None
            };
            self.bind_params_override(program, &draw.params, over);
            let blend = family == Family::CityContact;
            if blend {
                glEnable(BLEND);
                glBlendFunc(0x0302, 0x0303);
                glDepthMask(0);
            }
            glBindVertexArray(ext.meshes[draw.mesh].vao);
            glDrawElementsInstanced(
                4,
                ext.counts[draw.mesh],
                0x1405,
                std::ptr::null(),
                draw.instances as i32,
            );
            if blend {
                glDepthMask(1);
                glDisable(BLEND);
            }
        }
    }
    unsafe fn bind_params(&self, program: &Program, params: &Params) {
        self.bind_params_override(program, params, None)
    }
    unsafe fn draw_ranges(&self, mesh: &Mesh, candidates: &[Candidate], vp: Mat4) {
        glBindVertexArray(mesh.vao);
        let planes = PlaneSet::from_matrix(vp, ClipDepth::GlMinusOneToOne);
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
    }
    unsafe fn draw_sky(&self, view: View, params: &Params) {
        self.bind_params(
            &self.sky[usize::from(view.family == Family::Winter)],
            params,
        );
        glBindVertexArray(self.empty);
        glDepthMask(0);
        glDrawArrays(4, 0, 3);
        glDepthMask(1);
    }
    unsafe fn bind_params_override(
        &self,
        program: &Program,
        params: &Params,
        override_image: Option<(&str, u32)>,
    ) {
        program.bind();
        for (i, &name) in params.family.samplers().iter().enumerate() {
            let t = &self.bank[alias(name)];
            if let Some((_, handle)) = override_image.filter(|(key, _)| *key == name) {
                bind(i as u32, handle);
            } else if t.array {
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
        self.render_inner(mesh, candidates, shadow_candidates, view, None, None)
    }
    pub(super) fn render_surface_frame(
        &mut self,
        mesh: &Mesh,
        candidates: &[Candidate],
        shadow_candidates: &[Candidate],
        plan: &FramePlan,
        reflection: bool,
        surfaces: bool,
    ) -> LabResult<Vec<u8>> {
        self.render_inner(
            mesh,
            candidates,
            shadow_candidates,
            plan.view,
            Some((plan, reflection, surfaces)),
            None,
        )
    }
    pub(super) fn render_actor_frame(
        &mut self,
        mesh: &Mesh,
        candidates: &[Candidate],
        shadow_candidates: &[Candidate],
        plan: &FramePlan,
        passes: &ActorPasses,
        dynamic: bool,
    ) -> LabResult<Vec<u8>> {
        self.render_inner(
            mesh,
            candidates,
            shadow_candidates,
            plan.view,
            Some((plan, true, true)),
            Some((passes, dynamic)),
        )
    }
    fn render_inner(
        &mut self,
        mesh: &Mesh,
        candidates: &[Candidate],
        shadow_candidates: &[Candidate],
        view: View,
        extra: Option<(&FramePlan, bool, bool)>,
        actors: Option<(&ActorPasses, bool)>,
    ) -> LabResult<Vec<u8>> {
        unsafe {
            let family = view.family;
            let lighting = view.lighting();
            let params = extra.map_or_else(
                || view.params(lighting),
                |(p, r, _)| p.material_params(None, r),
            );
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
            if let Some((p, true)) = actors {
                self.draw_actors(&p.depth, None);
            }
            if let Some((plan, true, surfaces)) = extra {
                let ext = self
                    .surface
                    .as_ref()
                    .ok_or("GLES surface renderer not initialized")?;
                for job in plan
                    .jobs
                    .iter()
                    .filter(|j| surfaces || j.kind == ReflectionKind::Road)
                {
                    ext.mirrors[job.kind.index()].begin();
                    glClearColor(0.12, 0.18, 0.24, 1.);
                    glClearDepthf(1.);
                    glClear(0x4100);
                    self.bind_params(program, &plan.material_params(Some(job), false));
                    self.draw_ranges(mesh, &job.candidates, job.view.vp);
                    if let Some((p, _)) = actors {
                        self.draw_actors(&p.reflected[job.kind.index()], None);
                    }
                    self.draw_sky(job.view, &plan.sky_params(job.view));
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
            let road = extra.and_then(|(p, r, _)| {
                if r && p.job(ReflectionKind::Road).is_some() {
                    Some((
                        "mirror",
                        self.surface.as_ref().unwrap().mirrors[ReflectionKind::Road.index()].color,
                    ))
                } else {
                    None
                }
            });
            self.bind_params_override(program, &params, road);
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
            if let Some((p, _)) = actors {
                self.draw_actors(&p.main, road);
            }
            self.draw_sky(
                view,
                &extra.map_or_else(|| lighting.sky_params(view), |(p, _, _)| p.sky_params(view)),
            );
            if let Some((plan, reflection, true)) = extra {
                let ext = self.surface.as_ref().unwrap();
                let p = plan.water_params(reflection);
                let bay = if reflection && plan.job(ReflectionKind::Sea).is_some() {
                    Some((
                        "surfaceView",
                        ext.mirrors[ReflectionKind::Sea.index()].color,
                    ))
                } else {
                    None
                };
                self.bind_params_override(
                    &ext.sea[usize::from(p.family == Family::SeaWinter)],
                    &p,
                    bay,
                );
                self.draw_ranges(&ext.water, &plan.water, view.vp);
                if plan.glass {
                    let window = if reflection && plan.job(ReflectionKind::Window).is_some() {
                        Some((
                            "windowMirror",
                            ext.mirrors[ReflectionKind::Window.index()].color,
                        ))
                    } else {
                        None
                    };
                    glEnable(BLEND);
                    glBlendFunc(0x0302, 0x0303);
                    glDepthMask(0);
                    for side in plan.pane_order() {
                        self.bind_params_override(
                            &ext.glass,
                            &plan.glass_params(side, reflection),
                            window,
                        );
                        glBindVertexArray(ext.panes[side].vao);
                        glDrawElements(4, ext.pane_counts[side], 0x1405, std::ptr::null());
                    }
                    glDepthMask(1);
                    glDisable(BLEND);
                }
            }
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

// Isolated original post/ambient/HUD reference fed exactly the raw Vulkan
// scene RGB(A) and sampled depth. Only the diagnostic reads the scene back.
pub(super) struct FinalReference {
    _egl: Egl,
    scene: u32,
    depth: u32,
    atlas: u32,
    ao: Target,
    out: Target,
    programs: Vec<(Family, Program)>,
    empty: u32,
    hud: crate::gl::Buffer,
}
impl FinalReference {
    pub(super) fn new() -> LabResult<Self> {
        let egl = Egl::new()?;
        unsafe {
            let scene = crate::gl::texture();
            let depth = crate::gl::texture();
            glTexParameteri(TEX, 0x2800, 0x2600);
            glTexParameteri(TEX, 0x2801, 0x2600);
            let atlas = crate::gl::mono(
                1024,
                384,
                include_bytes!("../../../../assets/inter.r8"),
                false,
            );
            let mut ao = Target::new(false);
            ao.resize((WIDTH / 2) as i32, (HEIGHT / 2) as i32);
            let mut out = Target::new(false);
            out.resize(WIDTH as i32, HEIGHT as i32);
            let programs=[Family::FinalAo,Family::FinalSummer,Family::FinalWinter,Family::FinalCopy,Family::Hud]
                .into_iter().map(|f|{let(v,p)=f.gles();
                    let p=p.replace("uniform sampler2D sceneDepth;","uniform highp sampler2D sceneDepth;").replace("uniform sampler2D scene,ambientOcclusion,sceneDepth;","uniform sampler2D scene,ambientOcclusion;\nuniform highp sampler2D sceneDepth;");
                    (f,Program::new(v,&p))}).collect();
            let mut empty = 0;
            glGenVertexArrays(1, &mut empty);
            let hud = crate::gl::Buffer::new(true);
            Ok(Self {
                _egl: egl,
                scene,
                depth,
                atlas,
                ao,
                out,
                programs,
                empty,
                hud,
            })
        }
    }
    unsafe fn bind_final(&self, p: &Params) {
        let program = &self
            .programs
            .iter()
            .find(|(f, _)| *f == p.family)
            .expect("final family")
            .1;
        program.bind();
        for (i, &name) in p.family.samplers().iter().enumerate() {
            let tex = match name {
                "scene" | "scenePreview" => self.scene,
                "sceneDepth" => self.depth,
                "ambientOcclusion" => self.ao.color,
                "atlas" => self.atlas,
                _ => unreachable!(),
            };
            bind(i as u32, tex);
            let n = CString::new(name).unwrap();
            glUniform1i(glGetUniformLocation(program.0, n.as_ptr()), i as i32);
        }
        for f in p.family.fields() {
            let n = CString::new(f.name).unwrap();
            let loc = glGetUniformLocation(program.0, n.as_ptr());
            if loc >= 0 {
                let a = std::array::from_fn(|i| {
                    f32::from_ne_bytes(
                        p.bytes[f.offset + i * 4..f.offset + i * 4 + 4]
                            .try_into()
                            .unwrap(),
                    )
                });
                vec(loc, Vec4::from_array(a));
            }
        }
    }
    pub(super) fn compose(
        &mut self,
        raw: &[u8],
        depth: &[f32],
        frame: &FinalFrame,
    ) -> LabResult<Vec<u8>> {
        self.compose_split(raw, depth, frame, (WIDTH, HEIGHT), (WIDTH, HEIGHT))
    }
    pub(super) fn compose_split(
        &mut self,
        raw: &[u8],
        depth: &[f32],
        frame: &FinalFrame,
        scene: (u32, u32),
        display: (u32, u32),
    ) -> LabResult<Vec<u8>> {
        let (w, h) = scene;
        let (dw, dh) = display;
        if raw.len() != (w * h * 4) as usize || depth.len() != (w * h) as usize {
            return Err("bad final reference inputs".into());
        }
        unsafe {
            reset_reference_cache();
            bind(0, self.scene);
            glTexImage2D(
                TEX,
                0,
                0x8058,
                w as i32,
                h as i32,
                0,
                0x1908,
                0x1401,
                raw.as_ptr().cast(),
            );
            bind(0, self.depth);
            glTexImage2D(
                TEX,
                0,
                0x822e,
                w as i32,
                h as i32,
                0,
                0x1903,
                0x1406,
                depth.as_ptr().cast(),
            );
            glDisable(DEPTH);
            glDisable(BLEND);
            glDepthMask(0);
            if frame.use_ao {
                self.ao.resize(
                    (w / frame.ao_div).max(1) as i32,
                    (h / frame.ao_div).max(1) as i32,
                );
                self.ao.begin();
                self.bind_final(&frame.ao);
                glBindVertexArray(self.empty);
                glDrawArrays(4, 0, 3);
            }
            self.out.resize(dw as i32, dh as i32);
            self.out.begin();
            self.bind_final(&frame.resolve);
            glBindVertexArray(self.empty);
            glDrawArrays(4, 0, 3);
            if frame.draw_hud && !frame.vertices.is_empty() {
                self.bind_final(&frame.hud);
                glEnable(BLEND);
                glBlendFunc(0x0302, 0x0303);
                self.hud.set(&frame.vertices, true);
                self.hud.all();
                glDisable(BLEND);
            }
            glDepthMask(1);
            glFinish();
            let mut bytes = vec![0u8; dw as usize * dh as usize * 4];
            glReadPixels(
                0,
                0,
                dw as i32,
                dh as i32,
                0x1908,
                0x1401,
                bytes.as_mut_ptr(),
            );
            let err = glGetError();
            if err != 0 {
                return Err(format!("GLES final reference {err:#x}"));
            }
            Ok(bytes)
        }
    }
}

/// Exercise the original production GLES renderer and its first successful
/// swap (not the material reference renderer). On Android, the same startup
/// protocol is driven by WindowBackend::Gles::draw.
pub(super) fn verify_loading_fallback(output:&std::path::Path)->LabResult<()>{
    use crate::startup::{Startup,Stage,Frame};
    use std::io::Write;
    let mut flow=Startup::default();flow.stage(Stage::World);
    let mut game=crate::Game::new();
    flow.stage(Stage::Renderer);flow.stage(Stage::FirstFrame);
    assert_eq!(flow.frame(Frame::Failed),None);
    flow.stage(Stage::Fallback);
    let egl=Egl::new()?;
    let mut renderer=crate::Renderer::new();
    flow.stage(Stage::FirstFrame);
    game.frame(&mut renderer,WIDTH,HEIGHT,0.);
    let mut pixels=vec![0u8;(WIDTH*HEIGHT*4)as usize];
    unsafe{glFinish();glReadPixels(0,0,WIDTH as i32,HEIGHT as i32,0x1908,0x1401,pixels.as_mut_ptr());
        if glGetError()!=0||eglSwapBuffers(egl.d,egl.s)==0{return Err("GLES first swap failed".into());}}
    assert_eq!(flow.frame(Frame::Presented),Some(Stage::Ready));
    let mut f=std::fs::File::create(output.join("first-frame-gles.ppm")).map_err(err)?;
    write!(f,"P6\n{WIDTH} {HEIGHT}\n255\n").map_err(err)?;
    for row in pixels.chunks_exact(WIDTH as usize*4).rev(){f.write_all(&row.chunks_exact(4).flat_map(|p|p[..3].iter().copied()).collect::<Vec<_>>()).map_err(err)?;}
    drop(renderer);drop(egl);
    println!("PASS startup GLES production first visible swap; fallback did not dismiss before swap");
    Ok(())
}
