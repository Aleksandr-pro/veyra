//! A clock, cloud cover, rainfall and a separate water film on the road.
use crate::road::smooth;
use glam::{vec3, vec4, Vec3, Vec4};
#[derive(Clone, Copy, Debug)]
pub struct Climate {
    pub hour: f32,
    pub cloud: f32,
    pub rain: f32,
    pub film: f32,
    pub mode: usize,
    phase: f32,
}
impl Default for Climate {
    fn default() -> Self {
        Self {
            hour: 9.2,
            cloud: 0.18,
            rain: 0.,
            film: 0.,
            mode: 0,
            phase: 0.,
        }
    }
}
impl Climate {
    pub fn label(&self) -> &'static str {
        [
            "ГОРОД  /  АВТО",
            "ГОРОД  /  УТРО",
            "ГОРОД  /  ДЕНЬ",
            "ГОРОД  /  ЗАКАТ",
            "ГОРОД  /  НОЧЬ",
            "ГОРОД  /  ДОЖДЬ",
            "ГОРОД  /  ОБЛАЧНО",
        ][self.mode]
    }
    pub fn preset(&mut self, mode: usize) {
        self.mode = mode % 7;
        if self.mode != 0 {
            self.hour = [0., 6.85, 13.2, 17.75, 22.6, 18.25, 10.5][self.mode];
            self.cloud = [0., 0.14, 0.11, 0.34, 0.22, 0.97, 0.89][self.mode];
            self.rain = if self.mode == 5 { 0.95 } else { 0. };
            self.film = self.rain;
        }
    }
    pub fn tick(&mut self, dt: f32) {
        if self.mode != 0 {
            return;
        }
        self.hour = (self.hour + dt / 60.).rem_euclid(24.);
        self.phase = (self.phase + dt * 0.018).rem_euclid(std::f32::consts::TAU);
        let cloud = 0.12 + 0.87 * smooth((0.36 - self.phase.cos()) / 1.24);
        self.cloud += (cloud - self.cloud) * (dt / 6.).min(1.);
        self.rain += (smooth((self.cloud - 0.74) / 0.24) - self.rain) * (dt / 7.).min(1.);
        let drying = (0.006 + 0.013 * self.light().x) * (1. - self.cloud * 0.75);
        self.film = (self.film + dt * (self.rain * 0.059 - drying)).clamp(0., 1.);
    }
    fn angle(self) -> f32 {
        (self.hour - 6.) * std::f32::consts::PI / 12.
    }
    pub fn sun(self) -> Vec3 {
        let (h, x) = self.angle().sin_cos();
        vec3(x, (h * 0.86).max(0.079), -0.32 + 0.5 * h).normalize()
    }
    // daylight, gold, cloud, precipitation
    pub fn light(self) -> Vec4 {
        let h = self.angle().sin();
        vec4(
            smooth((h + 0.19) / 0.36),
            1. - smooth((h.abs() - 0.06) / 0.45),
            self.cloud,
            self.rain,
        )
    }
}
