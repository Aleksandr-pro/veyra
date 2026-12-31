//! A 30 Hz presentation budget independent of the 120 Hz simulation.
//! All times are monotonic nanoseconds. No sleeping in the input handler.
const PERIOD: u64 = 1_000_000_000 / 30;
const EARLY: u64 = 2_000_000;

#[derive(Default)]
pub(crate) struct Cadence {
    next: Option<u64>,
}

impl Cadence {
    // None means render. Otherwise return a timeout for the Android looper.
    // The wakeup may be a touch, a lifecycle command, a vsync or a timeout.
    pub(crate) fn poll(&mut self, now: u64, pulse: bool, has_vsync: bool) -> Option<i32> {
        let next = self.next.unwrap_or(now);
        // EGL already synchronizes swap with Android's compositor. Never
        // require a second vsync callback after the monotonic deadline:
        // delayed looper callbacks under GPU load would cost another refresh.
        // A timely pulse may wake up to 2ms early, but a missing pulse cannot
        // delay an already-due frame.
        let early = pulse && has_vsync && now.saturating_add(EARLY) >= next;
        if self.next.is_some() && now < next && !early {
            return Some((next - now).div_ceil(1_000_000) as i32);
        }
        // Keep the fractional phase at 60/90/120 Hz. After an overrun, never
        // launch a series of catch-up frames that would fill the swap queue.
        self.next = Some(if now.saturating_sub(next) >= PERIOD / 3 {
            now + PERIOD
        } else {
            next + PERIOD
        });
        None
    }
}

const WINDOW: usize = 150;
#[derive(Clone, Copy, Default)]
struct Sample {
    interval: u32,
    submit: u32,
    swap: u32,
    stream: u32,
}

pub(crate) struct FrameStats {
    samples: [Sample; WINDOW],
    len: usize,
}

impl Default for FrameStats {
    fn default() -> Self {
        Self { samples: [Sample::default(); WINDOW], len: 0 }
    }
}

impl FrameStats {
    // Rolling batches of real starts and swaps. These are CPU-side durations,
    // not on-GPU timestamps. No allocation or logging between batch reports.
    pub(crate) fn record(&mut self, interval: u32, submit: u32, swap: u32, stream: u32) -> Option<String> {
        if interval == 0 { self.len = 0; return None; }
        self.samples[self.len] = Sample { interval, submit, swap, stream };
        self.len += 1;
        if self.len < WINDOW { return None; }
        self.len = 0;
        let mut delta = self.samples.map(|x| x.interval);
        let mut cpu = self.samples.map(|x| x.submit);
        let mut wait = self.samples.map(|x| x.swap);
        let mut city = self.samples.map(|x| x.stream);
        for a in [&mut delta, &mut cpu, &mut wait, &mut city] { a.sort_unstable(); }
        let p95 = (WINDOW * 95).div_ceil(100) - 1;
        let fps = 1_000_000. * WINDOW as f64 / delta.iter().map(|&x| x as f64).sum::<f64>();
        let slow = delta.iter().filter(|&&t| t > 40_000).count();
        Some(format!(
            "n={WINDOW} fps={fps:.2} interval_us p50={} p95={} p99={} over40ms={slow} submit_p95_us={} swap_p95_us={} stream_max_us={}",
            delta[WINDOW/2-1], delta[p95], delta[(WINDOW*99).div_ceil(100)-1],
            cpu[p95], wait[p95], city[WINDOW-1]
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cadence_tracks_30hz_even_with_input_between_vsyncs() {
        for hz in [60u64, 90, 120, 144] {
            let mut clock = Cadence::default();
            let mut frames = Vec::new();
            for tick in 0..hz * 10 {
                let t = tick * 1_000_000_000 / hz;
                let t = t + (tick % 5) * 110_000;
                if clock.poll(t, true, true).is_none() { frames.push(t); }
                assert!(clock.poll(t + 1_000_000, false, true).is_some());
            }
            assert_eq!(frames.len(), 300, "refresh {hz}");
            assert!(frames.windows(2).all(|x| (25_000_000..42_000_000).contains(&(x[1]-x[0]))));
        }
    }

    #[test]
    fn stalls_reanchor_and_timer_has_no_busy_loop() {
        let mut c = Cadence::default();
        assert_eq!(c.poll(0,false,true), None);
        assert_eq!(c.poll(1,false,true), Some(34));
        assert_eq!(c.poll(38_000_000,false,true), None);
        assert_eq!(c.poll(39_000_000,false,true), Some(28));
        assert_eq!(c.poll(400_000_000,true,true), None);
        assert!(c.poll(416_666_667,true,true).is_some());
        assert_eq!(c.poll(433_333_333,true,true), None);
        let mut fallback = Cadence::default();
        let count = (0..1000).filter(|i| fallback.poll(i*1_000_000,false,false).is_none()).count();
        assert_eq!(count, 30);
    }

    #[test]
    fn missing_or_delayed_vsync_never_adds_a_refresh_to_busy_frames() {
        for _hz in [60u64, 90, 120] {
            let mut c=Cadence::default();
            let mut now=0;
            let mut frames=Vec::new();
            while frames.len()<300 {
                if let Some(wait)=c.poll(now,false,true) {
                    now+=wait as u64*1_000_000;
                } else {
                    frames.push(now);
                    // Simulated render/eglSwapBuffers occupancy. Sometimes it
                    // exceeds budget; do not sleep another refresh afterwards.
                    now+=if frames.len()%19==0 {42_000_000} else {26_000_000};
                }
            }
            assert!(frames.windows(2).all(|x|x[1]-x[0]<=43_000_000));
        }
    }

    #[test]
    fn exact_deadline_is_not_blocked_by_a_stale_choreographer() {
        let mut c=Cadence::default();
        assert_eq!(c.poll(0,false,true),None);
        assert_eq!(c.poll(PERIOD-1,false,true),Some(1));
        assert_eq!(c.poll(PERIOD,false,true),None);
        assert_eq!(c.poll(PERIOD*2,false,true),None);
    }

    #[test]
    fn reports_real_intervals_and_resets_after_pause() {
        let mut stats = FrameStats::default();
        stats.record(60_000,3,4,6);
        stats.record(0,0,0,0);
        for _ in 1..WINDOW { assert!(stats.record(33_333,20,10,7).is_none()); }
        let s = stats.record(51_000,15,8,21).unwrap();
        assert!(s.contains("p95=33333") && s.contains("over40ms=1") && s.contains("stream_max_us=21"));
    }
}
