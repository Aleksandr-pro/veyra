//! Per-sector device-local residency. Existing visible geometry is never
//! regenerated or uploaded when an unrelated sector crosses a tier boundary.
//! All offsets refer to triangle-aligned original u16 index pages.
use super::city_prefetch::CityPrefetch;
use super::*;
use std::collections::BTreeMap;
use std::ops::Range;

#[derive(Default)]
struct Slots {
    cap: usize,
    free: BTreeMap<usize, usize>,
}
impl Slots {
    fn release(&mut self, r: Range<usize>) {
        if r.is_empty() {
            return;
        }
        let (mut lo, mut hi) = (r.start, r.end);
        if let Some((&p, &n)) = self.free.range(..=lo).next_back() {
            assert!(p + n <= lo, "overlapping free slot");
            if p + n == lo {
                lo = p;
                self.free.remove(&p);
            }
        }
        if let Some((&p, &n)) = self.free.range(lo..).next() {
            assert!(hi <= p, "overlapping free slot");
            if hi == p {
                hi = p + n;
                self.free.remove(&p);
            }
        }
        self.free.insert(lo, hi - lo);
    }
    fn alloc(&mut self, n: usize, quantum: usize) -> Range<usize> {
        assert!(n > 0);
        loop {
            if let Some((&start, &size)) = self.free.iter().find(|(_, size)| **size >= n) {
                self.free.remove(&start);
                if size > n {
                    self.free.insert(start + n, size - n);
                }
                return start..start + n;
            }
            let old = self.cap;
            // Modest geometric growth, never allocate one giant fixed budget.
            let extra = n.max(old / 4).max(quantum).div_ceil(quantum) * quantum;
            self.cap = old.checked_add(extra).expect("city arena capacity");
            self.release(old..self.cap);
        }
    }
}
#[derive(Clone)]
struct Resident {
    tier: u8,
    vertices: Range<usize>,
    indices: Range<usize>,
    pages: Vec<indexed::IndexPage>,
    ranges: Vec<Candidate>,
    glass: Vec<Candidate>,
    bounds: crate::visibility::Bounds,
    walls: Vec<[Vec3;4]>,
    #[cfg(feature="software-hiz")] faces:Vec<crate::engine2::hiz::Face>,
    cutouts: Vec<Range<u32>>,
    materials:Vec<MaterialRun>,
    #[cfg(feature="software-meshlets")]
    meshlets:Option<crate::engine2::meshlets::Group>,
}
#[derive(Default, Clone, Copy, Debug)]
pub(in crate::engine2::vulkan::material) struct CityStats {
    pub batches: u64,
    pub added: u64,
    pub evicted: u64,
    pub uploaded_bytes: u64,
    pub growths: u64,
    pub prefetch_hits: u64,
    pub sync_builds: u64,
    pub prefetch_requested: u64,
    pub prefetch_ready_bytes: usize,
    pub resident_sectors: usize,
    pub resident_bytes: usize,
    pub capacity_bytes: usize,
}
struct CitySector {
    range: Range<usize>,
    tier: u8,
    distance: f32,
    bounds: crate::visibility::Bounds,
    walls: Vec<[Vec3;4]>,
}
pub(in crate::engine2::vulkan::material) struct CityFrame {
    pub ranges: Vec<Candidate>,
    pub distances: Vec<f32>,
    pub glass: Vec<Candidate>,
    pub changed: bool,
    sectors: Vec<CitySector>,
}
impl CityFrame {
    /// Original opaque facade volumes, near-to-far, main view only. Never
    /// apply the camera's occlusion result to shadows, mirrors or glass.
    pub fn visible_opaque(&self, view: View) -> Vec<Candidate> {
        let f = crate::visibility::Frustum::from_matrix(view.vp);
        let mut masks = Vec::<[Vec4;5]>::with_capacity(24);
        let mut out = Vec::new();
        for sector in &self.sectors {
            let b=sector.bounds.padded(0.35);
            if f.classify(b)==crate::visibility::Visibility::Outside { continue; }
            let behind=|b:crate::visibility::Bounds, m:&[Vec4;5]|m.iter().all(|&p|b.projection(p).0>0.16);
            if sector.distance>190. && masks.iter().any(|m|behind(b,m)) { continue; }
            let relevant=masks.iter().filter(|m|sector.distance>190.&&m.iter().all(|&p|b.projection(p).1>0.16)).collect::<Vec<_>>();
            out.extend(self.ranges[sector.range.clone()].iter().copied().filter(|c|{
                let b=crate::visibility::Bounds{lo:Vec3::new(c.min[0],c.min[1],c.min[2]),hi:Vec3::new(c.max[0],c.max[1],c.max[2])};
                !relevant.iter().any(|m|behind(b,m))
            }));
            if sector.tier==2 {
                for &wall in &sector.walls {
                    if masks.len()>=24 { break; }
                    if (wall[0]+wall[2]).xz().distance_squared(view.eye.xz()*2.)<170.*170. {
                        masks.push(crate::meridian::engine2_occluder(wall,view.eye));
                    }
                }
            }
        }
        out
    }
}
#[derive(Default)]
pub(in crate::engine2::vulkan::material) struct CityArena<'a> {
    mesh: Option<GpuMesh<'a>>,
    vslots: Slots,
    islots: Slots,
    residents: BTreeMap<usize, Resident>,
    stats: CityStats,
    prefetch: Option<CityPrefetch>,
    last_eye: Option<Vec3>,
}
impl<'a> CityArena<'a> {
    pub fn mesh(&self) -> LabResult<&GpuMesh<'a>> {
        self.mesh.as_ref().ok_or("empty city arena".into())
    }
    pub fn with_prefetch() -> Self {
        Self {
            prefetch: CityPrefetch::new(),
            ..Self::default()
        }
    }
    pub fn stats(&self) -> CityStats {
        let mut s = self.stats;
        if let Some(p) = &self.prefetch {
            s.prefetch_requested = p.requested;
            s.prefetch_ready_bytes = p.ready_bytes;
        }
        s
    }
    fn harvest(&mut self) {
        let residents = &self.residents;
        if let Some(p) = &mut self.prefetch {
            p.poll(|(id, tier)| residents.get(&id).is_some_and(|r| r.tier == tier));
        }
    }
    fn warm_for(&mut self, eye: Vec3) {
        self.harvest();
        if let Some(p) = &mut self.prefetch {
            for (id, tier, _) in crate::meridian::engine2_city_specs(eye) {
                if self.residents.get(&id).is_none_or(|r| r.tier != tier) {
                    p.request((id, tier));
                }
            }
        }
    }
    fn predict(&mut self, eye: Vec3) {
        if let Some(last) = self.last_eye.replace(eye) {
            let delta = eye - last;
            // A camera cut/teleport is not a velocity observation. Ordinary
            // driving looks ahead ~24 frames, bounded to 90 metres.
            if delta.length_squared() > 0.0025 && delta.length_squared() < 6400. {
                self.warm_for(eye + (delta * 24.).clamp_length_max(90.));
            }
        }
    }
    #[cfg(target_os = "linux")]
    pub fn diagnostic_warm(&mut self, eye: Vec3) -> usize {
        self.warm_for(eye);
        self.prefetch.as_ref().map_or(0, |p| {
            crate::meridian::engine2_city_specs(eye)
                .iter()
                .filter(|(id, tier, _)| {
                    self.residents.get(id).is_none_or(|r| r.tier != *tier)
                        && p.has_ready((*id, *tier))
                })
                .count()
        })
    }
    fn allocate(
        ctx: &'a Context,
        size: usize,
        usage: vk::BufferUsageFlags,
    ) -> LabResult<LocalBuffer<'a>> {
        if size == 0 {
            return Err("empty city arena buffer".into());
        }
        let d = &ctx.device;
        let handle = unsafe {
            d.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(size as u64)
                    .usage(
                        usage
                            | vk::BufferUsageFlags::TRANSFER_SRC
                            | vk::BufferUsageFlags::TRANSFER_DST,
                    )
                    .sharing_mode(vk::SharingMode::EXCLUSIVE),
                None,
            )
        }
        .map_err(err)?;
        let mut b = LocalBuffer {
            d,
            handle,
            memory: vk::DeviceMemory::null(),
        };
        unsafe {
            b.memory = device_memory(ctx, d.get_buffer_memory_requirements(handle))?;
            d.bind_buffer_memory(handle, b.memory, 0).map_err(err)?;
        }
        Ok(b)
    }
    fn barrier(d: &Device, cmd: vk::CommandBuffer, buffer: vk::Buffer) {
        unsafe {
            d.cmd_pipeline_barrier(
                cmd,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::VERTEX_INPUT | vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[vk::BufferMemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(
                        vk::AccessFlags::VERTEX_ATTRIBUTE_READ
                            | vk::AccessFlags::INDEX_READ
                            | vk::AccessFlags::TRANSFER_READ,
                    )
                    .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                    .buffer(buffer)
                    .size(vk::WHOLE_SIZE)],
                &[],
            );
        }
    }
    /// Update only after the live renderer's existing frame fence has retired.
    /// A rare arena growth copies unchanged sectors device-to-device without
    /// recreating or CPU uploading their geometry. Each update has one batched
    /// staging upload, irrespective of how many sectors change.
    pub(super) fn update(
        &mut self,
        ctx: &'a Context,
        upload: &mut Immediate<'a>,
        eye: Vec3,
    ) -> LabResult<CityFrame> {
        self.harvest();
        let specs = crate::meridian::engine2_city_specs(eye);
        if specs.is_empty() {
            return Err("empty city residency selection".into());
        }
        if specs.len() == self.residents.len()
            && specs
                .iter()
                .all(|(id, tier, _)| self.residents.get(id).is_some_and(|r| r.tier == *tier))
        {
            self.predict(eye);
            return self.frame(specs, false);
        }
        let desired = specs
            .iter()
            .map(|&(id, tier, _)| (id, tier))
            .collect::<BTreeMap<_, _>>();
        let remove = self
            .residents
            .iter()
            .filter(|(id, r)| desired.get(id) != Some(&r.tier))
            .map(|(id, _)| *id)
            .collect::<Vec<_>>();
        let mut changed = !remove.is_empty();
        for id in remove {
            let r = self.residents.remove(&id).unwrap();
            self.vslots.release(r.vertices);
            self.islots.release(r.indices);
            self.stats.evicted += 1;
        }
        let old_v = self.vslots.cap;
        let old_i = self.islots.cap;
        // Only unchanged resident ranges need preserving across a growth.
        let retained = self
            .residents
            .values()
            .map(|r| (r.vertices.clone(), r.indices.clone()))
            .collect::<Vec<_>>();
        let mut staging = Vec::<u8>::new();
        let mut vcopies = Vec::new();
        let mut icopies = Vec::new();
        let mut additions = Vec::new();
        #[cfg(feature="software-meshlets")]
        let mut meshlet_bytes=self.residents.values().filter_map(|r|r.meshlets.as_ref()).map(|g|g.bytes()).sum::<usize>();
        for &(id, tier, _) in &specs {
            if self.residents.contains_key(&id) {
                continue;
            }
            let data = self.prefetch.as_mut().and_then(|p| p.take((id, tier)));
            let data = if let Some(data) = data {
                self.stats.prefetch_hits += 1;
                data
            } else {
                self.stats.sync_builds += 1;
                city_prefetch::prepare_data(id,tier)
            };
            let (g, mut ranges, mut glass, bounds, walls)=data.raw;
            if g.vertices.is_empty() || g.indices.is_empty() {
                return Err("empty city sector".into());
            }
            let rotated = rotated_indices(&g.indices);
            let mut pages = indexed::index_pages(&rotated)
                .ok_or("city sector cannot fit lossless u16 pages")?;
            let verts = self.vslots.alloc(g.vertices.len(), 16384);
            let padded = rotated.len().next_multiple_of(2);
            let inds = self.islots.alloc(padded, 65536);
            #[cfg(feature="software-meshlets")]
            let meshlets=data.meshlets.and_then(|blocks|crate::engine2::meshlets::Group::new(inds.start.try_into().ok()?,blocks)).filter(|g|{
                if meshlet_bytes.saturating_add(g.bytes())>crate::engine2::meshlets::MAX_TABLE_BYTES{return false;}
                meshlet_bytes+=g.bytes();true
            });
            #[cfg(feature="software-hiz")] let faces=data.faces.into_iter().filter_map(|f|f.shifted(inds.start.try_into().ok()?)).collect();
            let cutouts=mesh_cutouts(&g,inds.start.try_into().map_err(err)?);
            let materials=mesh_material_runs(&g,inds.start.try_into().map_err(err)?,false);
            // Packed indices are page-local; retain exactly the original triangle order.
            let vo = staging.len();
            staging.extend_from_slice(vertex_bytes(&g.vertices));
            vcopies.push(vk::BufferCopy {
                src_offset: vo as u64,
                dst_offset: (verts.start * 20) as u64,
                size: (g.vertices.len() * 20) as u64,
            });
            let io = staging.len();
            for p in &pages {
                for &i in &rotated[p.first..p.first + p.count] {
                    let relative = u16::try_from(i - p.base).map_err(err)?;
                    staging.extend_from_slice(&relative.to_ne_bytes());
                }
            }
            if padded != rotated.len() {
                staging.extend_from_slice(&[0, 0]);
            }
            icopies.push(vk::BufferCopy {
                src_offset: io as u64,
                dst_offset: (inds.start * 2) as u64,
                size: (padded * 2) as u64,
            });
            for p in &mut pages {
                p.first += inds.start;
                p.base = p
                    .base
                    .checked_add(u32::try_from(verts.start).map_err(err)?)
                    .ok_or("city vertex base overflow")?;
            }
            for c in ranges.iter_mut().chain(glass.iter_mut()) {
                c.first_index = c
                    .first_index
                    .checked_add(u32::try_from(inds.start).map_err(err)?)
                    .ok_or("city index base overflow")?;
            }
            additions.push((
                id,
                Resident {
                    tier,
                    vertices: verts,
                    indices: inds,
                    pages,
                    ranges,
                    glass,
                    bounds,
                    walls,
                    #[cfg(feature="software-hiz")] faces,
                    cutouts,
                    materials,
                    #[cfg(feature="software-meshlets")] meshlets,
                },
            ));
        }
        if !additions.is_empty() {
            changed = true;
        }
        let grew_v = self.vslots.cap != old_v;
        let grew_i = self.islots.cap != old_i;
        if self.mesh.is_none() {
            let vertex = Self::allocate(
                ctx,
                self.vslots.cap * 20,
                vk::BufferUsageFlags::VERTEX_BUFFER,
            )?;
            let index =
                Self::allocate(ctx, self.islots.cap * 2, vk::BufferUsageFlags::INDEX_BUFFER)?;
            self.mesh = Some(GpuMesh {
                generation: 0,
                vertex,
                index,
                pages: Some(vec![]),
                #[cfg(feature="software-hiz")] occluders:Default::default(),
                cutout_runs: vec![],
                material_runs: vec![],
                #[cfg(feature="software-meshlets")] meshlet_index: Default::default(),
                bytes: 0,
                index_bytes: 0,
            });
            self.stats.growths += 1;
        } else if grew_v || grew_i {
            let m = self.mesh.as_mut().unwrap();
            let nv = if grew_v {
                Some(Self::allocate(
                    ctx,
                    self.vslots.cap * 20,
                    vk::BufferUsageFlags::VERTEX_BUFFER,
                )?)
            } else {
                None
            };
            let ni = if grew_i {
                Some(Self::allocate(
                    ctx,
                    self.islots.cap * 2,
                    vk::BufferUsageFlags::INDEX_BUFFER,
                )?)
            } else {
                None
            };
            let d = &ctx.device;
            upload.run(|cmd| {
                unsafe {
                    if let Some(b) = &nv {
                        let regions = retained
                            .iter()
                            .map(|r| vk::BufferCopy {
                                src_offset: (r.0.start * 20) as u64,
                                dst_offset: (r.0.start * 20) as u64,
                                size: (r.0.len() * 20) as u64,
                            })
                            .collect::<Vec<_>>();
                        if !regions.is_empty() {
                            d.cmd_copy_buffer(cmd, m.vertex.handle, b.handle, &regions);
                            Self::barrier(d, cmd, b.handle);
                        }
                    }
                    if let Some(b) = &ni {
                        let regions = retained
                            .iter()
                            .map(|r| vk::BufferCopy {
                                src_offset: (r.1.start * 2) as u64,
                                dst_offset: (r.1.start * 2) as u64,
                                size: (r.1.len() * 2) as u64,
                            })
                            .collect::<Vec<_>>();
                        if !regions.is_empty() {
                            d.cmd_copy_buffer(cmd, m.index.handle, b.handle, &regions);
                            Self::barrier(d, cmd, b.handle);
                        }
                    }
                }
                Ok(())
            })?;
            if let Some(b) = nv {
                m.vertex = b;
            }
            if let Some(b) = ni {
                m.index = b;
            }
            self.stats.growths += 1;
        }
        if !staging.is_empty() {
            let input = Buffer::new(
                ctx,
                staging.len() as u64,
                vk::BufferUsageFlags::TRANSFER_SRC,
            )?;
            input.write_bytes(&staging)?;
            let m = self.mesh.as_ref().unwrap();
            let d = &ctx.device;
            upload.run(|cmd| {
                unsafe {
                    d.cmd_copy_buffer(cmd, input.handle, m.vertex.handle, &vcopies);
                    d.cmd_copy_buffer(cmd, input.handle, m.index.handle, &icopies);
                    Self::barrier(d, cmd, m.vertex.handle);
                    Self::barrier(d, cmd, m.index.handle);
                }
                Ok(())
            })?;
            self.stats.batches += 1;
            self.stats.added += additions.len() as u64;
            self.stats.uploaded_bytes += staging.len() as u64;
        }
        for (id, r) in additions {
            self.residents.insert(id, r);
        }
        if changed {
            let m = self.mesh.as_mut().unwrap();
            let mut pages = self
                .residents
                .values()
                .flat_map(|r| r.pages.iter().copied())
                .collect::<Vec<_>>();
            pages.sort_unstable_by_key(|p| p.first);
            m.pages = Some(pages);
            m.cutout_runs=self.residents.values().flat_map(|r|r.cutouts.iter().cloned()).collect();
            m.cutout_runs.sort_unstable_by_key(|r|r.start);
            m.material_runs=self.residents.values().flat_map(|r|r.materials.iter().cloned()).collect();
            m.material_runs.sort_unstable_by_key(|r|r.range.start);
            #[cfg(feature="software-meshlets")]
            {m.meshlet_index=crate::engine2::meshlets::MeshletIndex::new(self.residents.values().filter_map(|r|r.meshlets.clone()).collect());}
            #[cfg(feature="software-hiz")] {m.occluders=crate::engine2::hiz::FaceTable::new(self.residents.values().flat_map(|r|r.faces.iter().copied()).take(24_000).collect());}
            m.index_bytes = self.residents.values().map(|r| r.indices.len() * 2).sum();
            m.bytes = m.index_bytes
                + self
                    .residents
                    .values()
                    .map(|r| r.vertices.len() * 20)
                    .sum::<usize>();
            self.stats.resident_sectors = self.residents.len();
            self.stats.resident_bytes = m.bytes;
            self.stats.capacity_bytes = self.vslots.cap * 20 + self.islots.cap * 2;
        }
        self.predict(eye);
        self.frame(specs, changed)
    }
    fn frame(&self, specs: Vec<(usize, u8, f32)>, changed: bool) -> LabResult<CityFrame> {
        // Exact current per-sector distance and original near-to-far order.
        let mut ranges = Vec::new();
        let mut distances = Vec::new();
        let mut glass = vec![];
        let mut sectors=vec![];
        for &(id, _, d) in specs.iter().rev() {
            let r = self.residents.get(&id).ok_or("city glass sector missing")?;
            if r.tier >= 1 && d <= 430. {
                glass.extend_from_slice(&r.glass);
            }
        }
        for (id, _, d) in specs {
            let r = self
                .residents
                .get(&id)
                .ok_or("city sector missing after upload")?;
            sectors.push(CitySector{range:ranges.len()..ranges.len()+r.ranges.len(),tier:r.tier,distance:d,bounds:r.bounds,walls:r.walls.clone()});
            ranges.extend_from_slice(&r.ranges);
            distances.extend(std::iter::repeat(d).take(r.ranges.len()));
        }
        Ok(CityFrame {
            ranges,
            distances,
            glass,
            changed,
            sectors,
        })
    }
    pub(super) fn set_generation(&mut self, generation: u64) {
        self.mesh.as_mut().unwrap().generation = generation;
    }
}
#[test]
fn sector_slots_reuse_and_coalesce_exactly() {
    let mut a = Slots::default();
    let x = a.alloc(20, 64);
    let y = a.alloc(20, 64);
    let z = a.alloc(24, 64);
    assert_eq!(a.cap, 64);
    assert_eq!(x, 0..20);
    assert_eq!(y, 20..40);
    assert_eq!(z, 40..64);
    a.release(y);
    a.release(x);
    assert_eq!(a.alloc(40, 64), 0..40);
    a.release(z);
    a.release(0..40);
    assert_eq!(a.alloc(64, 64), 0..64);
    assert_eq!(a.alloc(16, 64), 64..80);
}
