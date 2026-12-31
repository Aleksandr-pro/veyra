//! Non-waiting query readback for the shared, fence-retired live frame arena.
//! Boundaries use top/bottom pipeline timestamps, not CPU submission clocks.
use super::*;
const COUNT: usize = 7;
pub const PASS_NAMES: [&str; COUNT - 1] = [
    "static_shadow_cull",
    "dynamic_shadow",
    "reflections",
    "main_scene",
    "post_hud",
    "display",
];
#[derive(Clone, Debug)]
pub struct Sample {
    pub intervals_us: [f64; COUNT - 1],
    pub total_us: f64,
    pub static_shadow_cached: bool,
}
fn delta(start: u64, end: u64, bits: u32) -> u64 {
    let d = end.wrapping_sub(start);
    if bits == 64 {
        d
    } else {
        d & ((1u64 << bits) - 1)
    }
}
fn sample(t: [u64; COUNT], bits: u32, ns: f32, cached: bool) -> Option<Sample> {
    if !(1..=64).contains(&bits) || !ns.is_finite() || ns <= 0. {
        return None;
    }
    let intervals_us =
        std::array::from_fn(|i| delta(t[i], t[i + 1], bits) as f64 * f64::from(ns) / 1000.);
    let total_us = delta(t[0], t[COUNT - 1], bits) as f64 * f64::from(ns) / 1000.;
    // Avoid presenting corrupted samples when a narrow counter wraps more
    // than once or timestamps arrive out of sequence.
    if (intervals_us.iter().sum::<f64>() - total_us).abs() > 0.01 {
        return None;
    }
    Some(Sample {
        intervals_us,
        total_us,
        static_shadow_cached: cached,
    })
}
pub(super) struct GpuTimer<'a> {
    d: &'a Device,
    pool: vk::QueryPool,
    bits: u32,
    ns: f32,
    pending: Option<bool>,
}
impl<'a> GpuTimer<'a> {
    pub fn new(ctx: &'a Context) -> LabResult<Option<Self>> {
        let bits = ctx.caps.timestamp_valid_bits;
        let ns = ctx.caps.timestamp_period_ns;
        if !(1..=64).contains(&bits) || !ns.is_finite() || ns <= 0. {
            return Ok(None);
        }
        let pool = unsafe {
            ctx.device.create_query_pool(
                &vk::QueryPoolCreateInfo::default()
                    .query_type(vk::QueryType::TIMESTAMP)
                    .query_count(COUNT as u32),
                None,
            )
        }
        .map_err(err)?;
        Ok(Some(Self {
            d: &ctx.device,
            pool,
            bits,
            ns,
            pending: None,
        }))
    }
    pub unsafe fn begin(&self, cmd: vk::CommandBuffer) {
        self.d.cmd_reset_query_pool(cmd, self.pool, 0, COUNT as u32);
        self.d
            .cmd_write_timestamp(cmd, vk::PipelineStageFlags::TOP_OF_PIPE, self.pool, 0);
    }
    pub unsafe fn mark(&self, cmd: vk::CommandBuffer, index: u32) {
        self.d.cmd_write_timestamp(
            cmd,
            vk::PipelineStageFlags::BOTTOM_OF_PIPE,
            self.pool,
            index,
        );
    }
    pub fn submitted(&mut self, cached: bool) {
        self.pending = Some(cached)
    }
    /// Caller has already retired all submissions using the shared arena.
    /// Still use availability, never WAIT, and never introduce a new fence.
    pub fn collect(&mut self) -> Option<Sample> {
        let cached = self.pending.take()?;
        let mut values = [[0u64; 2]; COUNT];
        let flags = vk::QueryResultFlags::TYPE_64 | vk::QueryResultFlags::WITH_AVAILABILITY;
        let result = unsafe {
            self.d
                .get_query_pool_results(self.pool, 0, &mut values, flags)
        };
        if result.is_err() || values.iter().any(|x| x[1] == 0) {
            return None;
        }
        sample(values.map(|x| x[0]), self.bits, self.ns, cached)
    }
}
impl Drop for GpuTimer<'_> {
    fn drop(&mut self) {
        unsafe { self.d.destroy_query_pool(self.pool, None) }
    }
}
#[test]
fn timestamp_period_and_wrap() {
    let s = sample([250, 252, 255, 3, 7, 8, 10], 8, 2., true).unwrap();
    assert_eq!(s.intervals_us, [0.004, 0.006, 0.008, 0.008, 0.002, 0.004]);
    assert_eq!(s.total_us, 0.032);
    assert!(s.static_shadow_cached);
    assert_eq!(delta(u64::MAX - 1, 1, 64), 3);
    assert!(sample([0, 20, 10, 30, 40, 50, 60], 8, 1., false).is_none());
    assert!(sample([0; 7], 0, 1., false).is_none());
}
