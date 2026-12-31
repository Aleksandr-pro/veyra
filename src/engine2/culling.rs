//! Vulkan indirect draw ABI, conservative view planes, and exact source bounds.
//! Zero a rejected command's index count; never compact/reorder material draws.
use glam::{Mat4, Vec3, Vec4};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate {
    pub min: [f32; 4],
    pub max: [f32; 4],
    pub index_count: u32,
    pub first_index: u32,
    pub vertex_offset: i32,
    pub first_instance: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DrawCommand {
    pub index_count: u32,
    pub instance_count: u32,
    pub first_index: u32,
    pub vertex_offset: i32,
    pub first_instance: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct PlaneSet {
    pub planes: [[f32; 4]; 6],
}
// Required ABI: every byte in these repr(C) records belongs to a field.
const _: () = assert!(std::mem::size_of::<Candidate>() == 48);
const _: () = assert!(std::mem::size_of::<DrawCommand>() == 20);
#[derive(Clone, Copy, Debug)]
pub enum ClipDepth {
    GlMinusOneToOne,
    VulkanZeroToOne,
}
impl PlaneSet {
    pub fn from_matrix(vp: Mat4, depth: ClipDepth) -> Self {
        let r = vp.transpose();
        let w = r.w_axis;
        let near = match depth {
            ClipDepth::GlMinusOneToOne => w + r.z_axis,
            ClipDepth::VulkanZeroToOne => r.z_axis,
        };
        let planes = [
            w + r.x_axis,
            w - r.x_axis,
            w + r.y_axis,
            w - r.y_axis,
            near,
            w - r.z_axis,
        ];
        Self {
            planes: planes.map(|p| {
                let len = p.truncate().length();
                if p.is_finite() && len > 1e-8 && len.is_finite() {
                    (p / len).to_array()
                } else {
                    [0.; 4]
                }
            }),
        }
    }
    /// Fail open for invalid boxes, including non-finite values. GPU/CPU both
    /// use a scaled tolerance in addition to the existing 2 mm conservative
    /// threshold, so sub-ULP precision differences cannot hide a boundary.
    pub fn visible(&self, c: &Candidate) -> bool {
        let lo = Vec3::from_array(c.min[..3].try_into().unwrap());
        let hi = Vec3::from_array(c.max[..3].try_into().unwrap());
        if !lo.is_finite() || !hi.is_finite() || lo.cmpgt(hi).any() {
            return true;
        }
        let center = lo * 0.5 + hi * 0.5;
        let extent = hi * 0.5 - lo * 0.5;
        self.planes.iter().all(|p| {
            let p = Vec4::from_array(*p);
            let n = p.truncate();
            let signed = n.dot(center) + p.w + n.abs().dot(extent);
            let error = 0.003 + 2.0e-6 * (n.abs().dot(center.abs() + extent) + p.w.abs());
            !signed.is_finite() || !error.is_finite() || signed >= -error
        })
    }
    pub fn commands(&self, candidates: &[Candidate]) -> Vec<DrawCommand> {
        candidates
            .iter()
            .map(|c| DrawCommand {
                index_count: if self.visible(c) { c.index_count } else { 0 },
                instance_count: 1,
                first_index: c.first_index,
                vertex_offset: c.vertex_offset,
                first_instance: c.first_instance,
            })
            .collect()
    }
}
/// Compact only provably visible contiguous index intervals. Retains source
/// primitive order, base vertex and instance identity. Mobile GPUs no longer
/// have to consume thousands of indirect zero-count commands or wait on a
/// compute-to-indirect barrier for CPU-resident bounds.
pub fn compact_commands(planes: &PlaneSet, candidates: &[Candidate]) -> Vec<DrawCommand> {
    let mut out: Vec<DrawCommand> = Vec::with_capacity(candidates.len().min(256));
    for c in candidates {
        if c.index_count == 0 || !planes.visible(c) { continue; }
        if let Some(last) = out.last_mut() {
            if last.vertex_offset == c.vertex_offset
                && last.first_instance == c.first_instance
                && last.first_index.checked_add(last.index_count) == Some(c.first_index)
            {
                if let Some(n) = last.index_count.checked_add(c.index_count) {
                    last.index_count = n;
                    continue;
                }
            }
        }
        out.push(DrawCommand { index_count: c.index_count, instance_count: 1,
            first_index: c.first_index, vertex_offset: c.vertex_offset, first_instance: c.first_instance });
    }
    out
}
#[test]
fn compact_keeps_visible_index_identity_and_order() {
    let p = PlaneSet::from_matrix(Mat4::IDENTITY, ClipDepth::GlMinusOneToOne);
    let mut commands = (0..12).map(|i| Candidate::new(Vec3::splat(-0.5),Vec3::splat(0.5),3,i*3)).collect::<Vec<_>>();
    commands[3].min = [10.,10.,10.,0.]; commands[3].max = [11.,11.,11.,0.];
    commands[7].vertex_offset = 65536;
    commands[8].first_instance = 1;
    commands[10].first_index = 99;
    let expand = |v: Vec<DrawCommand>| v.into_iter().flat_map(|x| (x.first_index..x.first_index+x.index_count).map(move|i|(i,x.vertex_offset,x.first_instance))).collect::<Vec<_>>();
    let compact = compact_commands(&p,&commands);
    assert!(compact.len() < commands.len());
    assert_eq!(expand(compact),expand(p.commands(&commands)));
}

impl Candidate {
    pub fn new(lo: Vec3, hi: Vec3, index_count: u32, first_index: u32) -> Self {
        Self {
            min: lo.extend(0.).to_array(),
            max: hi.extend(0.).to_array(),
            index_count,
            first_index,
            vertex_offset: 0,
            first_instance: 0,
        }
    }
}
/// Obtain existing world chunk ranges, not fabricated points or decimated
/// meshes. This is a diagnostic data source, not called by the GLES renderer.
pub fn existing_world_candidates() -> Vec<Candidate> {
    let mut world = crate::road::World::new();
    let prepared = crate::indexed::prepare(crate::scenery::build(&mut world), true);
    prepared
        .tiles
        .iter()
        .flat_map(|t| t.chunks.iter())
        .map(|c| {
            Candidate::new(
                c.bounds.lo,
                c.bounds.hi,
                c.count.try_into().expect("u32 index count"),
                c.first.try_into().expect("u32 index offset"),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indirect_abi() {
        assert_eq!(std::mem::size_of::<Candidate>(), 48);
        assert_eq!(std::mem::offset_of!(Candidate, index_count), 32);
        assert_eq!(std::mem::size_of::<DrawCommand>(), 20);
        assert_eq!(std::mem::offset_of!(DrawCommand, vertex_offset), 12);
        assert_eq!(std::mem::size_of::<PlaneSet>(), 96);
    }
    #[test]
    fn clips_and_near_plane() {
        for (matrix, kind) in [
            (
                Mat4::perspective_rh_gl(1., 2., 0.1, 100.),
                ClipDepth::GlMinusOneToOne,
            ),
            (
                Mat4::perspective_rh(1., 2., 0.1, 100.),
                ClipDepth::VulkanZeroToOne,
            ),
        ] {
            let p = PlaneSet::from_matrix(matrix, kind);
            let bbox = |c: Vec3, r: f32| Candidate::new(c - r, c + r, 36, 0);
            assert!(p.visible(&bbox(Vec3::new(0., 0., -10.), 1.)));
            assert!(!p.visible(&bbox(Vec3::new(0., 0., 10.), 1.)));
            assert!(!p.visible(&bbox(Vec3::new(0., 0., -0.02), 0.005)));
            assert!(p.visible(&bbox(Vec3::new(0., 0., -0.1), 0.01)));
            assert!(p.visible(&bbox(Vec3::splat(f32::NAN), 1.)));
        }
    }
    #[test]
    fn never_reject_legacy_visible() {
        use crate::visibility::{Bounds, Frustum, Visibility};
        let view = Mat4::perspective_rh_gl(1.08, 2., 0.1, 2400.)
            * Mat4::look_at_rh(
                Vec3::new(1450., 14., 230.),
                Vec3::new(1483., 11., 205.),
                Vec3::Y,
            );
        for m in [view, view * Mat4::from_scale(Vec3::new(1., -1., 1.))] {
            let old = Frustum::from_matrix(m);
            let new = PlaneSet::from_matrix(m, ClipDepth::GlMinusOneToOne);
            for x in (1000..1900).step_by(7) {
                for z in (-300..900).step_by(7) {
                    let p = Vec3::new(x as f32, 12., z as f32);
                    let r = if x % 3 == 0 { 4. } else { 0.05 };
                    let b = Bounds {
                        lo: p - r,
                        hi: p + r,
                    };
                    let c = Candidate::new(b.lo, b.hi, 36, 0);
                    if old.classify(b) != Visibility::Outside {
                        assert!(new.visible(&c));
                    }
                }
            }
        }
    }
}

/// Full-detail Meridian ranges in deterministic, hypothetical packed-arena
/// order; diagnostic only (the existing GLES buffers are still per sector).
#[cfg(not(target_arch = "wasm32"))]
pub fn existing_city_candidates() -> Vec<Candidate> {
    crate::meridian::engine2_city_candidates()
}

/// Compare the exact legacy classifier to the new conservative compute path.
pub fn legacy_gl_visible(vp: Mat4, c: &Candidate) -> bool {
    let f = crate::visibility::Frustum::from_matrix(vp);
    let lo = Vec3::new(c.min[0], c.min[1], c.min[2]);
    let hi = Vec3::new(c.max[0], c.max[1], c.max[2]);
    f.classify(crate::visibility::Bounds { lo, hi }) != crate::visibility::Visibility::Outside
}
