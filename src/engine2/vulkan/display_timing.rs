//! Actual display timestamps (not CPU submit rate). Optional driver support;
//! no inferred display FPS on devices that do not expose presentation timing.
use ash::vk;
use std::collections::VecDeque;
#[derive(Clone, Copy, Debug)]
pub struct DisplaySample {
    pub fps: f32,
    pub p95_ms: f32,
    pub count: usize,
}
#[derive(Clone, Copy, Debug)]
pub struct DisplayRoute {
    pub seconds: f32,
    pub fps: f32,
    pub p99_ms: f32,
    pub missed_fraction: f32,
    pub passed: bool,
}
#[derive(Default)]
pub(super) struct DisplayHistory {
    times: VecDeque<u64>,
    last_id: Option<u32>,
    first_id: u32,
    route: Vec<u64>,
    result: Option<DisplayRoute>,
}
impl DisplayHistory {
    pub fn reset(&mut self, next_id: u32) {
        self.times.clear();
        self.last_id = None;
        self.first_id = next_id;
        self.route.clear();
        self.result = None;
    }
    pub fn record(&mut self, mut records: Vec<vk::PastPresentationTimingGOOGLE>) {
        records.sort_unstable_by_key(|x| x.actual_present_time);
        for r in records {
            if r.actual_present_time == 0
                || r.present_id < self.first_id
                || self.last_id.is_some_and(|id| r.present_id <= id)
                || self
                    .times
                    .back()
                    .is_some_and(|t| r.actual_present_time <= *t)
            {
                continue;
            }
            self.times.push_back(r.actual_present_time);
            if self.result.is_none() && self.route.len() < 30_000 {
                self.route.push(r.actual_present_time);
                let span = self.route.last().unwrap() - self.route[0];
                if span >= 120_000_000_000 {
                    let mut gaps = self
                        .route
                        .windows(2)
                        .map(|p| p[1] - p[0])
                        .collect::<Vec<_>>();
                    gaps.sort_unstable();
                    let n = gaps.len();
                    let fps = (n as f64 * 1e9 / span as f64) as f32;
                    let p99 = gaps[(n * 99).div_ceil(100).saturating_sub(1)] as f32 / 1e6;
                    let missed = gaps.iter().filter(|&&d| d > 40_000_000).count() as f32 / n as f32;
                    self.result = Some(DisplayRoute {
                        seconds: span as f32 / 1e9,
                        fps,
                        p99_ms: p99,
                        missed_fraction: missed,
                        passed: fps >= 29.7 && fps <= 30.6 && missed <= 0.01 && p99 <= 40.,
                    });
                }
            }
            self.last_id = Some(r.present_id);
            while self.times.len() > 240
                || self
                    .times
                    .front()
                    .is_some_and(|t| r.actual_present_time.saturating_sub(*t) > 2_000_000_000)
            {
                self.times.pop_front();
            }
        }
    }
    pub fn seconds(&self) -> f32 {
        self.result.map_or_else(
            || {
                self.route
                    .last()
                    .zip(self.route.first())
                    .map_or(0., |(a, b)| (a - b) as f32 / 1e9)
            },
            |r| r.seconds,
        )
    }
    pub fn route(&self) -> Option<DisplayRoute> {
        self.result
    }
    pub fn sample(&self) -> Option<DisplaySample> {
        if self.times.len() < 10 {
            return None;
        }
        let span = self.times.back()?.saturating_sub(*self.times.front()?);
        if span < 500_000_000 {
            return None;
        }
        let mut gaps = self
            .times
            .iter()
            .zip(self.times.iter().skip(1))
            .map(|(a, b)| b - a)
            .collect::<Vec<_>>();
        gaps.sort_unstable();
        let index = ((gaps.len() * 95).div_ceil(100)).saturating_sub(1);
        Some(DisplaySample {
            fps: (gaps.len() as f64 * 1e9 / span as f64) as f32,
            p95_ms: gaps[index] as f32 / 1e6,
            count: self.times.len(),
        })
    }
}
#[test]
fn display_history_requires_actual_ordered_times_and_discards_paused_records() {
    let mut h = DisplayHistory::default();
    h.reset(100);
    let period = 33_333_333;
    let records = (100..=130)
        .rev()
        .map(|id| vk::PastPresentationTimingGOOGLE {
            present_id: id,
            actual_present_time: 1_000_000_000 + (id - 100) as u64 * period,
            ..Default::default()
        })
        .collect::<Vec<_>>();
    h.record(records.clone());
    let s = h.sample().unwrap();
    assert!((s.fps - 30.).abs() < 0.001);
    assert!((s.p95_ms - 33.3333).abs() < 0.001);
    h.record(records.clone());
    assert_eq!(h.sample().unwrap().count, s.count);
    h.reset(131);
    h.record(records);
    assert!(h.sample().is_none());
}

#[test]
fn route_gate_matches_120_second_physical_gate_thresholds() {
    for (period, pass) in [(33_333_334u64, true), (66_666_667, false)] {
        let mut h = DisplayHistory::default();
        let count = 120_000_000_000u64.div_ceil(period) + 1;
        h.record(
            (0..count)
                .map(|i| vk::PastPresentationTimingGOOGLE {
                    present_id: i as u32 + 1,
                    actual_present_time: 1_000_000_000 + i * period,
                    ..Default::default()
                })
                .collect(),
        );
        let r = h.route().unwrap();
        assert!(r.seconds >= 120.);
        assert_eq!(r.passed, pass);
    }
}
