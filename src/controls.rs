// Touch control geometry and responses in the same logical design coordinates
// as the HUD. Pure helpers make the gesture and preference rules testable.
use crate::road::{heading, wrap};
use glam::{vec2, Vec2};

pub(crate) fn wheel_center(h: f32) -> Vec2 {
    vec2(178., h - 144.)
}
pub(crate) const WHEEL_THROW: f32 = 2.1; // +/-120 deg on-screen
pub(crate) const WHEEL_DRAG: f32 = 104.;
pub(crate) fn radial_grip(p: Vec2, c: Vec2) -> bool {
    p.distance(c) > 57.
}
pub(crate) fn wheel_delta(older: Vec2, newer: Vec2, center: Vec2, radial: bool) -> f32 {
    if radial {
        let a = older - center;
        let b = newer - center;
        // Crossing the centre has no defined wheel angle. Rebase, never jump.
        let segment = b - a;
        let t = (-a.dot(segment) / segment.length_squared().max(1e-6)).clamp(0., 1.);
        if (a + segment * t).length() < 35. {
            return 0.;
        }
        wrap(heading(b) - heading(a)) / WHEEL_THROW
    } else {
        (newer.x - older.x) / WHEEL_DRAG
    }
}
pub(crate) fn pedal_value(origin: Vec2, p: Vec2, h: f32, gas: bool) -> f32 {
    // Tap supplies full pedal; drag toward the bottom edge to dose it. The
    // travel adapts to the grab point so a thumb near the edge can still
    // smoothly release without leaving its captured pedal.
    let max_travel = if gas { 126. } else { 99. };
    let travel = (h - origin.y - 3.).clamp(10., max_travel);
    (1. - (p.y - origin.y) / travel).clamp(0., 1.)
}
pub(crate) fn sensitivity(v: f32, mode: usize) -> f32 {
    let k = match mode {
        0 => 1.35,
        2 => 0.74,
        _ => 1.,
    };
    let v = v.clamp(-1., 1.);
    v.signum() * v.abs().powf(k)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlPreferences {
    pub wheel: bool,
    pub assisted: bool,
    pub sensitivity: usize,
}
impl Default for ControlPreferences {
    fn default() -> Self {
        Self {
            wheel: true,
            assisted: true,
            sensitivity: 1,
        }
    }
}
impl ControlPreferences {
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(crate) fn encode(self) -> [u8; 6] {
        [
            b'V',
            b'C',
            1,
            self.wheel as u8,
            self.assisted as u8,
            self.sensitivity.min(2) as u8,
        ]
    }
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(crate) fn decode(bytes: &[u8]) -> Option<Self> {
        match bytes {
            [b'V', b'C', 1, w @ 0..=1, a @ 0..=1, s @ 0..=2] => Some(Self {
                wheel: *w == 1,
                assisted: *a == 1,
                sensitivity: *s as usize,
            }),
            _ => None,
        }
    }
    #[cfg(any(target_os = "android", test))]
    pub(crate) fn load(path: &std::path::Path) -> Option<Self> {
        if std::fs::metadata(path).ok()?.len() != 6 {
            return None;
        }
        Self::decode(&std::fs::read(path).ok()?)
    }
    #[cfg(any(target_os = "android", test))]
    pub(crate) fn save(self, path: &std::path::Path) -> std::io::Result<()> {
        use std::io::Write;
        let temp = path.with_extension("tmp");
        let mut f = std::fs::File::create(&temp)?;
        f.write_all(&self.encode())?;
        f.sync_data()?;
        drop(f);
        std::fs::rename(&temp, path)?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rim_rotation_centre_and_sensitivity() {
        let c = wheel_center(720.);
        // Quarter turn from the top of the rim to the right.
        let d = wheel_delta(c + vec2(0., -104.), c + vec2(104., 0.), c, true);
        assert!((d - std::f32::consts::FRAC_PI_2 / WHEEL_THROW).abs() < 0.001);
        assert_eq!(wheel_delta(c, c + vec2(104., 0.), c, true), 0.);
        assert_eq!(
            wheel_delta(c - vec2(104., 0.), c + vec2(104., 0.), c, true),
            0.
        );
        // Angle wrap across the lower seam must not spin around.
        assert!(wheel_delta(c + vec2(-2., 102.), c + vec2(2., 102.), c, true).abs() < 0.03);
        assert_eq!(wheel_delta(c, c + vec2(WHEEL_DRAG, 0.), c, false), 1.);
        for i in 0..3 {
            assert_eq!(sensitivity(0., i), 0.);
            assert_eq!(sensitivity(-1., i), -1.);
        }
        assert!(sensitivity(0.3, 0) < 0.3 && sensitivity(0.3, 2) > 0.3);
    }
    #[test]
    fn preferences_persist_atomically_and_corruption_falls_back() {
        let dir = std::env::temp_dir().join(format!("veyra-controls-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("controls.v1");
        let before = ControlPreferences {
            wheel: false,
            assisted: false,
            sensitivity: 0,
        };
        let after = ControlPreferences {
            wheel: true,
            assisted: true,
            sensitivity: 2,
        };
        before.save(&path).unwrap();
        assert_eq!(ControlPreferences::load(&path), Some(before));
        after.save(&path).unwrap();
        assert_eq!(ControlPreferences::load(&path), Some(after));
        assert!(!path.with_extension("tmp").exists());
        std::fs::write(&path, [b'V', b'C', 1, 1, 1, 99]).unwrap();
        assert_eq!(ControlPreferences::load(&path), None);
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn pedals_and_preference_validation() {
        let o = vec2(1349., 577.);
        assert_eq!(pedal_value(o, o, 720., true), 1.);
        assert!((pedal_value(o, o + vec2(0., 63.), 720., true) - 0.5).abs() < 0.001);
        assert_eq!(pedal_value(o, o + vec2(0., 126.), 720., true), 0.);
        assert_eq!(pedal_value(o, o - vec2(0., 70.), 720., true), 1.);
        let p = ControlPreferences {
            wheel: false,
            assisted: false,
            sensitivity: 2,
        };
        assert_eq!(ControlPreferences::decode(&p.encode()), Some(p));
        assert!(ControlPreferences::decode(b"bad").is_none());
        assert!(ControlPreferences::decode(&[b'V', b'C', 1, 1, 0, 99]).is_none());
    }
}
