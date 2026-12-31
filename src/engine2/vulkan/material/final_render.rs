//! Engine 2.0 opt-in final image composition. All art/UI is generated from
//! the original Game and source shaders, never a separate UI mockup.
use super::*;
use crate::hud::{Hud, UiVertex};
use crate::road::smooth;
use glam::Vec4Swizzles;
pub(super) struct FinalFrame {
    pub ao: Params,
    pub resolve: Params,
    pub hud: Params,
    pub vertices: Vec<UiVertex>,
    pub use_ao: bool,
    pub ao_div: u32,
    pub draw_hud: bool,
}
const _: () = assert!(size_of::<UiVertex>() == 20);
impl FinalFrame {
    pub fn from_game(
        game: &crate::Game,
        plan: &FramePlan,
        w: u32,
        h: u32,
        post: bool,
        hud: bool,
    ) -> Self {
        // Compatibility with the established standalone parity fixtures.
        Self::compose(game, plan, (w, h), (w, h), post, hud, false)
    }
    pub(super) fn from_game_live(
        game: &crate::Game,
        plan: &FramePlan,
        scene: (u32, u32),
        screen: (u32, u32),
        post: bool,
        hud: bool,
    ) -> Self {
        Self::compose(game, plan, scene, screen, post, hud, true)
    }
    fn compose(
        game: &crate::Game,
        plan: &FramePlan,
        scene: (u32, u32),
        screen: (u32, u32),
        post: bool,
        hud: bool,
        source_ao: bool,
    ) -> Self {
        let (w, h) = scene;
        let view = plan.view;
        let light = plan.light;
        let cold = light.winter.x;
        let urban = light.urban;
        let night = urban * (1. - light.city_light.x);
        let near = if game.camera == 2 {
            0.042
        } else if game.camera == 3 {
            0.075
        } else {
            0.102
        };
        let aspect = screen.0 as f32 / screen.1 as f32;
        let quality = game.quality;
        let div = if quality == 0 { 3 } else { 2 };
        let aw = (w / div).max(1);
        let ah = (h / div).max(1);
        let use_ao = post && (cold > 0.01 || urban > 0.01);
        let mut ao = Params::new(Family::FinalAo);
        ao.vec(
            "params",
            Vec4::new(near, aspect, (view.fov * 0.5).tan(), cold.max(urban)),
        );
        ao.vec(
            "pixelSize",
            // Original live GLES samples depth at the internal scene texel
            // spacing, not at the downsampled AO target spacing.
            if source_ao {
                Vec4::new(1. / w as f32, 1. / h as f32, 0., 0.)
            } else {
                Vec4::new(1. / aw as f32, 1. / ah as f32, 0., 0.)
            },
        );
        let family = if !post {
            Family::FinalCopy
        } else if use_ao {
            Family::FinalWinter
        } else {
            Family::FinalSummer
        };
        let mut resolve = Params::new(family);
        let viewport = Vec4::new(1. / w as f32, 1. / h as f32, aspect, quality as f32);
        resolve.vec("viewport", viewport);
        if post {
            resolve.vec(
                "speedFX",
                Vec4::new(
                    game.motion.speed * if game.camera == 2 { 0.48 } else { 1. },
                    game.motion.lean,
                    game.view_pitch,
                    0.,
                ),
            );
            let spot = view.vp * light.sun.extend(0.);
            let sun_uv = spot.xy() / spot.w.max(0.001) * 0.5 + 0.5;
            let visible = light.city_light.x
                * (1. - light.city_light.z * 0.91)
                * (1. - cold * 0.92)
                * if crate::garage::inside(view.eye.xz()) {
                    0.
                } else {
                    1.
                }
                * smooth((spot.w - 0.42) * 4.)
                * smooth((1.08 - sun_uv.x) * 6.)
                * smooth((sun_uv.x + 0.08) * 6.)
                * smooth((1.07 - sun_uv.y) * 5.);
            let wet = light.film > 0.08;
            resolve.vec(
                "glow",
                Vec4::new(
                    sun_uv.x,
                    sun_uv.y,
                    visible,
                    (wet || urban > 0.5 && light.city_light.y > 0.48) as u8 as f32,
                ),
            );
            if use_ao {
                resolve.vec(
                    "aoParams",
                    Vec4::new(near, cold, 1. / aw as f32, 1. / ah as f32),
                );
                // The new particle system supplies actual world-space rain.
                // Avoid stacking the old screen-space rain on top of it.
                resolve.vec("rainFX", Vec4::new(urban, 0., game.clock, night));
            }
        }
        let mut p = Params::new(Family::Hud);
        p.vec(
            "screen",
            Vec4::new(2. / game.layout.x, -2. / game.layout.y, 0., 0.),
        );
        let mut vertices = Hud::default();
        if hud {
            vertices.draw(game, (w as i32, h as i32));
        }
        Self {
            ao,
            resolve,
            hud: p,
            vertices: vertices.0,
            use_ao,
            ao_div: div,
            draw_hud: hud,
        }
    }
}
pub(super) fn graph(ao: bool, hud: bool, readback: bool) -> crate::engine2::graph::Graph {
    use crate::engine2::graph::{Access as A, Graph};
    let mut g = Graph::default();
    let scene = g.resource("main scene color", false);
    let depth = g.resource("main scene depth", false);
    let ao_tex = g.resource("half-resolution AO", false);
    let atlas = g.resource("authored font atlas", true);
    let verts = g.resource("live HUD vertices", true);
    let out = g.resource("final composited image", false);
    g.pass(
        "world+actors+vegetation+effects",
        &[(scene, A::ColorWrite), (depth, A::DepthWrite)],
    );
    if ao {
        g.pass(
            "depth-aware AO",
            &[(depth, A::Sample), (ao_tex, A::ColorWrite)],
        );
    }
    let mut resolve = vec![(scene, A::Sample), (out, A::ColorWrite)];
    if ao {
        resolve.extend([(depth, A::Sample), (ao_tex, A::Sample)]);
    }
    g.pass("final resolve", &resolve);
    if hud {
        g.pass(
            "live HUD",
            &[
                (scene, A::Sample),
                (atlas, A::Sample),
                (verts, A::VertexRead),
                (out, A::ColorLoadStore),
            ],
        );
    }
    g.pass(
        if readback {
            "diagnostic readback"
        } else {
            "GPU handoff"
        },
        &[(out, if readback { A::TransferRead } else { A::Sample })],
    );
    g
}
#[test]
fn final_render_graph_all_modes_have_closed_dependencies() {
    for ao in [false, true] {
        for hud in [false, true] {
            for rb in [false, true] {
                let g = graph(ao, hud, rb);
                let plan = g.compile().unwrap();
                assert_eq!(plan.ordered.len(), 3 + ao as usize + hud as usize);
                assert!(plan
                    .barriers
                    .iter()
                    .any(|b| b.from == crate::engine2::graph::Access::ColorWrite
                        && b.to == crate::engine2::graph::Access::Sample));
            }
        }
    }
}

pub(super) struct DecalFrame {
    pub vertices: Vec<Vertex>,
    pub params: Params,
}
impl DecalFrame {
    pub fn from_game(game: &crate::Game, plan: &FramePlan) -> Self {
        let winter = plan.view.family == Family::Winter;
        let v = View {
            family: if winter {
                Family::Winter
            } else {
                Family::Summer
            },
            ..plan.view
        };
        let mut params = v.params(plan.light);
        params.family = if winter {
            Family::DecalWinter
        } else {
            Family::DecalSummer
        };
        params.vec("car", plan.car);
        Self {
            vertices: game.effects.engine2_marks().0,
            params,
        }
    }
}
