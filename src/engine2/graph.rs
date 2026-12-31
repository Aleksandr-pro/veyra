//! Explicit pass/resource contracts. A graph declares accesses in intended
//! logical order, then derives dependencies and barriers for RAW/WAR/WAW.
//! The compiler never reorders independent passes ahead of an earlier declared
//! pass by default: reproducible command ordering matters for VEYRA's raster.
use std::collections::{BTreeSet, HashSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Resource(pub usize);
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Pass(pub usize);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Access {
    HostWrite,
    ComputeRead,
    ComputeWrite,
    IndirectRead,
    VertexRead,
    DepthWrite,
    DepthLoadStore,
    TransferRead,
    TransferWrite,
    ColorWrite,
    ColorLoadStore,
    Sample,
    HostRead,
    Present,
}
impl Access {
    pub fn reads(self) -> bool {
        matches!(
            self,
            Self::ComputeRead
                | Self::IndirectRead
                | Self::VertexRead
                | Self::ColorLoadStore
                | Self::DepthLoadStore
                | Self::TransferRead
                | Self::Sample
                | Self::HostRead
                | Self::Present
        )
    }
    pub fn writes(self) -> bool {
        matches!(
            self,
            Self::HostWrite
                | Self::ComputeWrite
                | Self::DepthWrite
                | Self::DepthLoadStore
                | Self::TransferWrite
                | Self::ColorWrite
                | Self::ColorLoadStore
        )
    }
}
#[derive(Debug, Clone)]
struct ResourceInfo {
    name: &'static str,
    imported: bool,
}
#[derive(Debug, Clone)]
struct Node {
    name: &'static str,
    uses: Vec<(Resource, Access)>,
    deps: Vec<Pass>,
}
#[derive(Default, Debug)]
pub struct Graph {
    resources: Vec<ResourceInfo>,
    passes: Vec<Node>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GraphError {
    InvalidResource(Resource),
    InvalidDependency(Pass),
    DuplicateAccess { pass: Pass, resource: Resource },
    ReadBeforeWrite { pass: Pass, resource: Resource },
    Cycle,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Barrier {
    pub resource: Resource,
    pub before: Pass,
    pub after: Pass,
    pub from: Access,
    pub to: Access,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Lifetime {
    pub resource: Resource,
    pub first: usize,
    pub last: usize,
    pub imported: bool,
}
#[derive(Debug)]
pub struct Plan {
    pub ordered: Vec<Pass>,
    pub barriers: Vec<Barrier>,
    pub lifetimes: Vec<Lifetime>,
    pub dependencies: Vec<Vec<Pass>>,
}
impl Graph {
    /// Imported/cached resources contain valid data *before* this graph begins.
    pub fn resource(&mut self, name: &'static str, imported: bool) -> Resource {
        let id = Resource(self.resources.len());
        self.resources.push(ResourceInfo { name, imported });
        id
    }
    pub fn pass(&mut self, name: &'static str, uses: &[(Resource, Access)]) -> Pass {
        let id = Pass(self.passes.len());
        self.passes.push(Node {
            name,
            uses: uses.to_vec(),
            deps: vec![],
        });
        id
    }
    pub fn depends_on(&mut self, pass: Pass, prerequisite: Pass) -> Result<(), GraphError> {
        if prerequisite.0 >= self.passes.len() {
            return Err(GraphError::InvalidDependency(prerequisite));
        }
        let node = self
            .passes
            .get_mut(pass.0)
            .ok_or(GraphError::InvalidDependency(pass))?;
        node.deps.push(prerequisite);
        Ok(())
    }
    pub fn pass_name(&self, pass: Pass) -> &'static str {
        self.passes[pass.0].name
    }
    pub fn resource_name(&self, r: Resource) -> &'static str {
        self.resources[r.0].name
    }
    pub fn compile(&self) -> Result<Plan, GraphError> {
        let n = self.passes.len();
        let mut deps = vec![BTreeSet::new(); n];
        let mut barriers = Vec::new();
        // Latest writer + all readers since the last write. Keeping all
        // readers is essential for a write-after-read across separate stages.
        let mut writers = vec![None::<(Pass, Access)>; self.resources.len()];
        let mut readers = vec![Vec::<(Pass, Access)>::new(); self.resources.len()];
        for (i, node) in self.passes.iter().enumerate() {
            let this = Pass(i);
            deps[i].extend(node.deps.iter().copied());
            let mut seen = HashSet::new();
            for &(r, access) in &node.uses {
                let res = self
                    .resources
                    .get(r.0)
                    .ok_or(GraphError::InvalidResource(r))?;
                if !seen.insert(r) {
                    return Err(GraphError::DuplicateAccess {
                        pass: this,
                        resource: r,
                    });
                }
                let previous = writers[r.0];
                if access.reads() && previous.is_none() && !res.imported {
                    return Err(GraphError::ReadBeforeWrite {
                        pass: this,
                        resource: r,
                    });
                }
                let mut add = |(prior, mode): (Pass, Access)| {
                    deps[i].insert(prior);
                    barriers.push(Barrier {
                        resource: r,
                        before: prior,
                        after: this,
                        from: mode,
                        to: access,
                    });
                };
                if let Some(w) = previous {
                    add(w);
                }
                if access.writes() {
                    for reader in readers[r.0].drain(..) {
                        add(reader);
                    }
                    writers[r.0] = Some((this, access));
                } else if access.reads() {
                    readers[r.0].push((this, access));
                }
            }
        }
        let mut outgoing = vec![Vec::<Pass>::new(); n];
        let mut degree = vec![0; n];
        for (i, incoming) in deps.iter().enumerate() {
            degree[i] = incoming.len();
            for p in incoming {
                outgoing[p.0].push(Pass(i));
            }
        }
        let mut ready: BTreeSet<_> = (0..n).filter(|&i| degree[i] == 0).map(Pass).collect();
        let mut ordered = Vec::with_capacity(n);
        while let Some(p) = ready.pop_first() {
            ordered.push(p);
            for &to in &outgoing[p.0] {
                degree[to.0] -= 1;
                if degree[to.0] == 0 {
                    ready.insert(to);
                }
            }
        }
        if ordered.len() != n {
            return Err(GraphError::Cycle);
        }
        let mut lifetimes = vec![None::<(usize, usize)>; self.resources.len()];
        for (i, &p) in ordered.iter().enumerate() {
            for &(r, _) in &self.passes[p.0].uses {
                lifetimes[r.0] = Some((lifetimes[r.0].map_or(i, |v| v.0), i));
            }
        }
        let lifetimes = lifetimes
            .into_iter()
            .enumerate()
            .filter_map(|(i, v)| {
                v.map(|(first, last)| Lifetime {
                    resource: Resource(i),
                    first,
                    last,
                    imported: self.resources[i].imported,
                })
            })
            .collect();
        Ok(Plan {
            ordered,
            barriers,
            lifetimes,
            dependencies: deps.into_iter().map(|d| d.into_iter().collect()).collect(),
        })
    }
}

/// Matches the *existing* renderer's optional passes; separate view-dependent
/// visibility buffers prevent ever reusing camera culling for a shadow/mirror.
/// Cache validity must come from the presenter, not guessed from location.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameOptions {
    pub update_shadow: bool,
    pub update_glass: bool,
    pub use_glass: bool,
    pub coast: bool,
    pub wet: bool,
    pub ao: bool,
}
pub fn frame_graph(opt: FrameOptions) -> Graph {
    use Access::*;
    let mut g = Graph::default();
    let world = g.resource("world geometry", true);
    let bounds = g.resource("ordered draw bounds", true);
    let textures = g.resource("source textures", true);
    let shadow = g.resource("cached shadow depth", !opt.update_shadow);
    let glass = g.resource("cached garage reflection", !opt.update_glass);
    let coast = g.resource("bay reflection", false);
    let wet = g.resource("wet reflection", false);
    let color = g.resource("main color", false);
    let depth = g.resource("main depth", false);
    let ao = g.resource("AO", false);
    let output = g.resource("swapchain image", false);
    // Declare an independent indirect command buffer for every view. No
    // aliasing until an allocator can prove compatibility and fence safety.
    for (enabled, name, indirect, target, mode) in [
        (
            opt.update_shadow,
            "shadow",
            "shadow draws",
            shadow,
            DepthWrite,
        ),
        (
            opt.update_glass,
            "glass reflection",
            "glass draws",
            glass,
            ColorWrite,
        ),
        (opt.coast, "bay reflection", "bay draws", coast, ColorWrite),
        (opt.wet, "wet reflection", "wet draws", wet, ColorWrite),
    ] {
        if enabled {
            let draws = g.resource(indirect, false);
            g.pass(indirect, &[(bounds, ComputeRead), (draws, ComputeWrite)]);
            let mut uses = vec![
                (world, VertexRead),
                (draws, IndirectRead),
                (textures, Sample),
                (target, mode),
            ];
            if mode != DepthWrite {
                uses.push((shadow, Sample));
            }
            g.pass(name, &uses);
        }
    }
    let draws = g.resource("main draws", false);
    g.pass(
        "main visibility",
        &[(bounds, ComputeRead), (draws, ComputeWrite)],
    );
    let mut uses = vec![
        (world, VertexRead),
        (draws, IndirectRead),
        (textures, Sample),
        (shadow, Sample),
        (color, ColorWrite),
        (depth, DepthWrite),
    ];
    if opt.update_glass || opt.use_glass {
        uses.push((glass, Sample));
    }
    if opt.coast {
        uses.push((coast, Sample));
    }
    if opt.wet {
        uses.push((wet, Sample));
    }
    g.pass("main view, sea, vehicles, glass and particles", &uses);
    if opt.ao {
        g.pass("ambient occlusion", &[(depth, Sample), (ao, ColorWrite)]);
    }
    let mut post = vec![(color, Sample), (output, ColorWrite)];
    if opt.ao {
        post.extend([(depth, Sample), (ao, Sample)]);
    }
    g.pass("post", &post);
    g.pass(
        "HUD",
        &[
            (textures, Sample),
            (color, Sample),
            (output, ColorLoadStore),
        ],
    );
    g.pass("present", &[(output, Present)]);
    g
}

/// The moving-actor shadow branch preserves cached static depth and explicitly
/// declares its exact transfer and depth-load/write dependencies.
pub fn vehicle_shadow_graph(refresh_static: bool, dynamic: bool) -> Graph {
    use Access::*;
    let mut g = Graph::default();
    let world = g.resource("static world geometry", true);
    let actors = g.resource("actor vertex arenas", true);
    let uniforms = g.resource("actor snapshot uniforms", false);
    let cached = g.resource("cached static depth", !refresh_static);
    if refresh_static {
        g.pass("static depth", &[(world, VertexRead), (cached, DepthWrite)]);
    }
    g.pass("publish actor uniforms", &[(uniforms, HostWrite)]);
    let depth = if dynamic {
        let merged = g.resource("merged dynamic depth", false);
        g.pass(
            "copy static depth",
            &[(cached, TransferRead), (merged, TransferWrite)],
        );
        g.pass(
            "dynamic actor depth",
            &[
                (actors, VertexRead),
                (uniforms, VertexRead),
                (merged, DepthLoadStore),
            ],
        );
        merged
    } else {
        cached
    };
    g.pass(
        "actors and shaded world",
        &[
            (world, VertexRead),
            (actors, VertexRead),
            (uniforms, VertexRead),
            (depth, Sample),
        ],
    );
    g
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dynamic_shadow_copy_orders_load_and_sampling() {
        for refresh in [false, true] {
            for dynamic in [false, true] {
                let g = vehicle_shadow_graph(refresh, dynamic);
                let p = g.compile().unwrap();
                assert_eq!(
                    g.pass_name(*p.ordered.last().unwrap()),
                    "actors and shaded world"
                );
                if dynamic {
                    assert!(
                        p.barriers
                            .iter()
                            .any(|b| b.from == Access::TransferWrite
                                && b.to == Access::DepthLoadStore)
                    );
                    assert!(p
                        .barriers
                        .iter()
                        .any(|b| b.from == Access::DepthLoadStore && b.to == Access::Sample));
                }
            }
        }
    }
    #[test]
    fn all_frame_variants_compile_with_present_last() {
        for flags in 0..64 {
            let f = |i| flags & (1 << i) != 0;
            let g = frame_graph(FrameOptions {
                update_shadow: f(0),
                update_glass: f(1),
                use_glass: f(2),
                coast: f(3),
                wet: f(4),
                ao: f(5),
            });
            let p = g.compile().unwrap();
            assert_eq!(g.pass_name(*p.ordered.last().unwrap()), "present");
            assert!(p
                .dependencies
                .iter()
                .enumerate()
                .all(|(i, deps)| deps.iter().all(|d| d.0 < i)));
        }
    }
    #[test]
    fn all_reader_dependencies_survive_write() {
        use Access::*;
        let mut g = Graph::default();
        let r = g.resource("r", false);
        let a = g.pass("write", &[(r, ComputeWrite)]);
        let b = g.pass("read1", &[(r, ComputeRead)]);
        let c = g.pass("read2", &[(r, IndirectRead)]);
        let d = g.pass("write2", &[(r, ComputeWrite)]);
        let p = g.compile().unwrap();
        assert_eq!(p.dependencies[d.0], vec![a, b, c]);
        assert_eq!(p.lifetimes[0].last, 3);
    }
    #[test]
    fn uninitialized_read_rejected() {
        let mut g = Graph::default();
        let r = g.resource("r", false);
        let p = g.pass("bad", &[(r, Access::Sample)]);
        assert_eq!(
            g.compile().unwrap_err(),
            GraphError::ReadBeforeWrite {
                pass: p,
                resource: r
            }
        );
    }
    #[test]
    fn load_is_read_and_write() {
        let mut g = Graph::default();
        let r = g.resource("color", false);
        let p = g.pass("load", &[(r, Access::ColorLoadStore)]);
        assert_eq!(
            g.compile().unwrap_err(),
            GraphError::ReadBeforeWrite {
                pass: p,
                resource: r
            }
        );
    }
    #[test]
    fn invalid_resource_and_duplicate_rejected() {
        let mut g = Graph::default();
        let p = g.pass("bad", &[(Resource(0), Access::Sample)]);
        assert_eq!(
            g.compile().unwrap_err(),
            GraphError::InvalidResource(Resource(0))
        );
        assert_eq!(p, Pass(0));
        let mut g = Graph::default();
        let r = g.resource("r", true);
        let p = g.pass("duplicate", &[(r, Access::Sample), (r, Access::ColorWrite)]);
        assert_eq!(
            g.compile().unwrap_err(),
            GraphError::DuplicateAccess {
                pass: p,
                resource: r
            }
        );
    }
    #[test]
    fn detects_explicit_cycle() {
        let mut g = Graph::default();
        let a = g.pass("a", &[]);
        let b = g.pass("b", &[]);
        g.depends_on(a, b).unwrap();
        g.depends_on(b, a).unwrap();
        assert_eq!(g.compile().unwrap_err(), GraphError::Cycle);
    }
    #[test]
    fn world_hazards_are_per_view() {
        let g = frame_graph(FrameOptions {
            update_shadow: true,
            update_glass: true,
            use_glass: true,
            coast: true,
            wet: true,
            ao: true,
        });
        let p = g.compile().unwrap();
        let mut names = vec![];
        for b in &p.barriers {
            if b.from == Access::ComputeWrite && b.to == Access::IndirectRead {
                names.push(g.resource_name(b.resource));
                assert_ne!(b.before, b.after);
            }
        }
        assert_eq!(
            names,
            vec![
                "shadow draws",
                "glass draws",
                "bay draws",
                "wet draws",
                "main draws"
            ]
        );
    }
}
