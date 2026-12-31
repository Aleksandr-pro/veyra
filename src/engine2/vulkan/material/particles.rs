//! Engine 2.0 opt-in fixed-step contact/weather particle simulation.
//! No changes to driving physics, old effects or the stable backend. The
//! emitters read real wheel speeds, surface samples and suspension loads.
//! GPU draws one bounded, camera-sorted instance stream with depth testing.
use super::*;
use crate::{
    meridian::sky::Climate,
    mesh::Rng,
    physics::{Car, DT},
    road::{forward, lift, right, smooth},
    terrain::Surface,
    visibility::Frustum,
};
use glam::vec3;
pub(super) const MAX_PARTICLES: usize = 768;
const MAX_WEATHER: usize = 420;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Kind {
    Dust,
    Smoke,
    Mist,
    Spray,
    Rain,
    Gravel,
    Snow,
    Flake,
    Splash,
}
pub(super) const KINDS: usize = 9;
#[derive(Clone, Copy)]
struct Particle {
    p: Vec3,
    v: Vec3,
    age: f32,
    life: f32,
    size: f32,
    strength: f32,
    seed: f32,
    color: Vec3,
    kind: Kind,
    floor: f32,
}
impl Particle {
    fn new(
        kind: Kind,
        p: Vec3,
        v: Vec3,
        life: f32,
        size: f32,
        strength: f32,
        color: Vec3,
        seed: f32,
        floor: f32,
    ) -> Self {
        Self {
            p,
            v,
            age: 0.,
            life,
            size,
            strength,
            seed,
            color,
            kind,
            floor,
        }
    }
    fn weather(self) -> bool {
        matches!(self.kind, Kind::Rain | Kind::Flake)
    }
    fn cloud(self) -> bool {
        matches!(
            self.kind,
            Kind::Dust | Kind::Smoke | Kind::Mist | Kind::Snow
        )
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ParticleInstance {
    pub center: [f32; 4], // xyz and radius
    pub axis: [f32; 4],   // physical velocity xyz and streak half length
    pub pigment: [f32; 4],
    pub info: [f32; 4], // kind, stable noise seed, normalized age, aspect
}
const _: () = assert!(size_of::<ParticleInstance>() == 64);
#[derive(Clone, Copy, Default, Debug)]
struct Contact {
    ground: f32,
    velocity: Vec2,
    direction: Vec2,
    outward: Vec2,
    p: Vec3,
    dust: f32,
    smoke: f32,
    liquid: f32,
    powder: f32,
    mud: f32,
    loose: f32,
}
fn activation(
    surface: Surface,
    film: f32,
    speed: f32,
    sliding: f32,
    rubber: f32,
    load: f32,
) -> [f32; 4] {
    if load < 0.025 {
        return [0.; 4];
    }
    // Motion and actual friction work; no standing cloud from a parked
    // vehicle, no smoke merely because Sport or Drift mode was selected.
    let rolling = smooth((speed - 0.8) / 15.);
    let shear = smooth((sliding - 1.2) / 10.);
    let motion = (rolling + 0.45 * shear).min(1.);
    let load = load.clamp(0., 1.45);
    if surface.winter > 0.01 {
        return [
            0.,
            0.,
            0.,
            (surface.snow * motion * load * (0.42 + 0.53 * shear)).clamp(0., 1.),
        ];
    }
    let loose = (surface.soil + surface.grass).clamp(0., 1.);
    let wet = film > 0.025 || surface.water > 0.001 || surface.mud > 0.07;
    if wet {
        // Older paved road surfaces do not store water in Surface. The
        // weather film gives a conservative thin-water fallback, not a
        // fictional puddle. Real mud and standing water dominate when present.
        let water = (surface.water / 0.025).clamp(0., 1.);
        let thin = film.clamp(0., 1.) * (0.27 - 0.11 * loose);
        let a = (water.max(thin) + surface.mud * 0.43) * smooth((speed - 1.8) / 16.) * load;
        [0., 0., a.clamp(0., 1.), 0.]
    } else if loose > 0.12 {
        [
            surface.dust * motion * load * (0.46 + 0.43 * shear),
            0.,
            0.,
            0.,
        ]
    } else {
        let smoke = smooth((rubber - 0.23) / 0.62) * shear * load;
        [0., smoke.clamp(0., 1.), 0., 0.]
    }
}
fn contacts(world: &World, car: &Car) -> [Contact; 4] {
    let f = forward(car.yaw);
    let r = right(f);
    std::array::from_fn(|i| {
        let (x, y) = car.model.axles()[i];
        let pos = car.pos + f * y + r * x;
        let d = world.road_distance(pos);
        let tire = car.wheels[i];
        // Wheel load and current surface come from the original 120Hz physics.
        let surface = tire.surface;
        let local = car.vel + (-f * x + r * y) * car.spin;
        let steer = if i < 2 { car.steer } else { 0. };
        let axis = forward(car.yaw + steer);
        let longitudinal = local.dot(axis);
        let lateral = local.dot(right(axis));
        let slip = (tire.omega * car.model.rolling_radius(i) - longitudinal).hypot(lateral);
        let load = tire.load / (car.model.mass() * 9.81 / 4.);
        let [dust, smoke, liquid, powder] = activation(
            surface,
            world.wetness(pos),
            local.length(),
            slip,
            tire.rubber,
            load,
        );
        let ground = world.wheel_height(pos, d, car.ride.height);
        Contact {
            ground,
            velocity: local,
            direction: if longitudinal < -0.3 { -axis } else { axis },
            outward: r * x.signum(),
            p: lift(pos, ground + 0.075),
            dust: dust.min(1.),
            smoke,
            liquid,
            powder,
            mud: surface.mud,
            loose: surface.loose,
        }
    })
}
/// Motion-aware conservative two-piece shell. Both points are in the car's
/// translating frame, with the source suspension pitch and roll removed.
/// This is a collision approximation, not a claim of mesh-level CFD.
fn hit_shell(a: Vec3, b: Vec3, car: &Car) -> Option<(Vec3, Vec3)> {
    if a.xz().distance_squared(car.pos - car.vel * DT) > 12.25
        && b.xz().distance_squared(car.pos) > 12.25
    {
        return None;
    }
    let f = forward(car.yaw);
    let r = right(f);
    let local = |p: Vec3, previous: bool| {
        let q = p.xz() - car.pos + if previous { car.vel * DT } else { Vec2::ZERO };
        let x = q.dot(r);
        let z = q.dot(f);
        vec3(
            x,
            p.y - car.ride.height - car.ride.pitch * z - car.ride.roll * x,
            z,
        )
    };
    let al = local(a, true);
    let bl = local(b, false);
    let d = bl - al;
    let suv = car.model.is_x6();
    let roof = car.model.roof();
    let boxes = [
        (
            vec3(-0.96, 0.13, if suv { -2.36 } else { -2.08 }),
            vec3(
                0.96,
                if suv { 0.92 } else { 0.60 },
                if suv { 2.38 } else { 2.35 },
            ),
        ),
        (
            vec3(
                if suv { -0.83 } else { -0.70 },
                if suv { 0.88 } else { 0.56 },
                if suv { -1.68 } else { -1.04 },
            ),
            vec3(
                if suv { 0.83 } else { 0.70 },
                roof,
                if suv { 0.99 } else { 0.72 },
            ),
        ),
    ];
    let mut best = None::<(f32, Vec3)>;
    for (lo, hi) in boxes {
        // Already inside from numerical tolerance: do not repeatedly spawn.
        if al.cmpge(lo).all() && al.cmple(hi).all() {
            continue;
        }
        let mut enter = 0f32;
        let mut exit = 1f32;
        let mut normal = Vec3::ZERO;
        let mut valid = true;
        for i in 0..3 {
            if d[i].abs() < 1e-7 {
                if al[i] < lo[i] || al[i] > hi[i] {
                    valid = false;
                    break;
                }
                continue;
            }
            let t0 = (lo[i] - al[i]) / d[i];
            let t1 = (hi[i] - al[i]) / d[i];
            let t = t0.min(t1);
            if t > enter {
                enter = t;
                normal = Vec3::ZERO;
                normal[i] = -d[i].signum();
            }
            exit = exit.min(t0.max(t1));
            if enter > exit {
                valid = false;
                break;
            }
        }
        if valid
            && enter >= 0.
            && enter <= 1.
            && normal.length_squared() > 0.5
            && best.is_none_or(|(t, _)| enter < t)
        {
            best = Some((enter, normal));
        }
    }
    best.map(|(t, n)| {
        (
            a.lerp(b, t),
            lift(r * n.x + f * n.z, n.y).normalize_or_zero(),
        )
    })
}
#[derive(Default, Clone, Copy, Debug)]
pub(super) struct Counters {
    pub born: [usize; KINDS],
    pub traffic_mist: usize,
    pub traffic_spray: usize,
    pub body_hits: usize,
    pub ground_hits: usize,
    pub max_live: usize,
    pub dropped: usize,
}
pub(super) struct System {
    particles: Vec<Particle>,
    rng: Rng,
    carry: [[f32; 4]; 4],
    heat: [f32; 4],
    traffic_carry: [f32; 54],
    last: Option<Vec2>,
    clock: f32,
    pub counters: Counters,
}
impl Default for System {
    fn default() -> Self {
        Self {
            particles: Vec::with_capacity(MAX_PARTICLES + MAX_WEATHER),
            rng: Rng(0x5ca1a221),
            carry: [[0.; 4]; 4],
            heat: [0.; 4],
            traffic_carry: [0.; 54],
            last: None,
            clock: 0.,
            counters: Counters::default(),
        }
    }
}
impl System {
    fn push(&mut self, p: Particle) {
        if self.particles.len() >= MAX_PARTICLES + MAX_WEATHER {
            self.counters.dropped += 1;
            return;
        }
        self.counters.born[p.kind as usize] += 1;
        self.particles.push(p);
    }
    fn birth(&mut self, kind: Kind, c: Contact, power: f32) {
        let r = &mut self.rng;
        let s = c.velocity.length();
        let road = c.direction;
        let lateral = c.outward;
        // Actual contact position plus a little tread-width variation.
        let p = c.p
            + lift(
                lateral * r.range(0.04, 0.20) - road * r.range(0.04, 0.18),
                r.range(0., 0.05),
            );
        let random = r.next_f() * 100.;
        let (v, life, size, strength, color) = match kind {
            Kind::Dust => {
                let tone = if p.x > 1060. && p.x < 1850. && crate::taiga::pit_radius(p.xz()) < 1.15
                {
                    vec3(0.76, 0.70, 0.60)
                } else if p.x > 1060. && p.x < 1850. {
                    vec3(0.70, 0.58, 0.45)
                } else {
                    vec3(0.68, 0.54, 0.40)
                };
                (
                    lift(
                        c.velocity * 0.58 - road * (0.55 + s * 0.067)
                            + lateral * r.range(0.4, 1.35),
                        r.range(0.28, 0.68),
                    ),
                    r.range(0.70, 1.48),
                    r.range(0.18, 0.28),
                    0.14 + 0.21 * power,
                    tone * r.range(0.87, 1.08),
                )
            }
            Kind::Smoke => (
                lift(
                    c.velocity * 0.66 - road * (0.42 + s * 0.055) + lateral * r.range(0.28, 1.0),
                    r.range(0.25, 0.70),
                ),
                r.range(1.0, 1.85),
                r.range(0.19, 0.30),
                0.11 + 0.16 * power,
                vec3(0.76, 0.77, 0.76) * r.range(0.91, 1.03),
            ),
            Kind::Mist => (
                lift(
                    c.velocity * 0.57 - road * (0.7 + s * 0.095) + lateral * r.range(0.55, 1.3),
                    r.range(0.28, 0.85),
                ),
                r.range(0.38, 0.76),
                r.range(0.14, 0.24),
                0.10 + 0.17 * power,
                vec3(0.67, 0.76, 0.80).lerp(vec3(0.43, 0.33, 0.23), c.mud * 0.65),
            ),
            Kind::Spray => (
                lift(
                    c.velocity * 0.46 - road * (1. + s * 0.19) + lateral * r.range(1.5, 4.2),
                    r.range(0.7, 2.45) * (0.46 + 0.54 * power),
                ),
                r.range(0.29, 0.65),
                r.range(0.012, 0.028),
                0.23 + 0.24 * power,
                vec3(0.72, 0.80, 0.87).lerp(vec3(0.45, 0.32, 0.19), c.mud),
            ),
            Kind::Gravel => (
                lift(
                    c.velocity * 0.23 - road * r.range(1.0, 4.2) + lateral * r.range(0.55, 1.7),
                    r.range(0.5, 1.6),
                ),
                r.range(0.25, 0.52),
                r.range(0.012, 0.035),
                0.65,
                vec3(0.45, 0.38, 0.29),
            ),
            Kind::Snow => (
                lift(
                    c.velocity * 0.48 - road * (0.9 + s * 0.10) + lateral * r.range(0.55, 1.3),
                    r.range(0.30, 0.9),
                ),
                r.range(0.62, 1.25),
                r.range(0.12, 0.24),
                0.12 + 0.21 * power,
                vec3(0.83, 0.88, 0.94),
            ),
            _ => unreachable!(),
        };
        self.push(Particle::new(
            kind, p, v, life, size, strength, color, random, c.ground,
        ));
    }
    fn rain_amount(world: &World, car: &Car, climate: Climate) -> f32 {
        if crate::garage::inside(car.pos) || crate::meridian::tunnel(car.pos) {
            return 0.;
        }
        let urban = smooth((-car.pos.y - 325.) / 365.);
        let summer = if world.wet { 0.46 } else { 0. };
        summer + (climate.rain - summer) * urban
    }
    pub fn tick(&mut self, world: &World, car: &Car, climate: Climate) {
        if self
            .last
            .is_some_and(|last| last.distance_squared(car.pos) > 25. * 25.)
        {
            self.particles.clear();
            self.carry = [[0.; 4]; 4];
            self.heat = [0.; 4];
            self.traffic_carry = [0.; 54];
        }
        self.last = Some(car.pos);
        self.clock += DT;
        let cold = crate::winter::climate(car.pos);
        let rain = Self::rain_amount(world, car, climate) * (1. - cold);
        let snow = cold * if world.wet { 0.83 } else { 0.31 };
        let wind = vec3(
            0.70 + 0.48 * (self.clock * 0.9 + car.pos.x * 0.02).sin(),
            0.,
            0.36,
        );
        let center = lift(car.pos, car.ride.height + 4.8);
        let mut splashes = Vec::new();
        let roofed = crate::garage::inside(car.pos) || crate::meridian::tunnel(car.pos);
        for p in &mut self.particles {
            p.age += DT;
            let old = p.p;
            match p.kind {
                Kind::Dust | Kind::Smoke | Kind::Snow | Kind::Mist => {
                    let drag = if p.kind == Kind::Mist { 1.75 } else { 1.05 };
                    p.v += (wind - p.v) * DT * drag;
                    p.v.y += DT * if p.kind == Kind::Smoke { 0.69 } else { 0.31 };
                    let phase = p.seed + self.clock * 1.36;
                    p.v += vec3(
                        phase.sin(),
                        (phase * 0.71).cos() * 0.35,
                        (phase * 0.83).cos(),
                    ) * DT
                        * 0.19;
                }
                Kind::Rain => {
                    // Terminal velocity is set by the drop size; the wind
                    // changes lateral trajectory but not the rain's origin.
                    p.v.x += (wind.x * 2. - p.v.x) * DT * 1.4;
                    p.v.z += (wind.z * 2. - p.v.z) * DT * 1.4;
                }
                Kind::Flake => {
                    p.v.x += (wind.x * 3. - p.v.x) * DT * 0.8;
                    p.v.z += (wind.z * 2. - p.v.z) * DT * 0.8;
                }
                _ => {
                    p.v.y -= DT * 9.81;
                    p.v *= 1. - DT * 1.1;
                }
            }
            p.p += p.v * DT;
            if p.weather() {
                let rel = p.p - center;
                if rel.x.abs() > 17. || rel.z.abs() > 17. || rel.y < -8. || rel.y > 10. || roofed {
                    p.age = p.life;
                    continue;
                }
                if p.kind == Kind::Rain {
                    if let Some((point, n)) = hit_shell(old, p.p, car) {
                        p.age = p.life;
                        self.counters.body_hits += 1;
                        if splashes.len() < 8 {
                            let across = right(forward(car.yaw)) * self.rng.range(-0.7, 0.7);
                            let v = lift(car.vel * 0.75 + across, 0.)
                                + n * self.rng.range(0.6, 1.55)
                                + Vec3::Y * 0.45;
                            splashes.push(Particle::new(
                                Kind::Splash,
                                point + n * 0.035,
                                v,
                                0.20,
                                0.012,
                                0.33,
                                vec3(0.79, 0.86, 0.9),
                                p.seed,
                                car.ride.height,
                            ));
                        }
                        continue;
                    }
                }
                // Coarse height is inexpensive and the actual road/bridge
                // surface is resolved only when a drop approaches it.
                let bed = world.ground(p.p.xz());
                if p.p.y < bed.max(car.ride.height) + 0.45 {
                    let d = world.road_distance(p.p.xz());
                    let ground = world.wheel_height(p.p.xz(), d, car.ride.height);
                    if p.p.y < ground + 0.012 {
                        p.age = p.life;
                        self.counters.ground_hits += 1;
                        if p.kind == Kind::Rain
                            && splashes.len() < 4
                            && self.rng.next_f() < 0.13
                            && p.p.xz().distance_squared(car.pos) < 49.
                        {
                            let v = vec3(
                                self.rng.range(-0.4, 0.4),
                                self.rng.range(0.45, 0.95),
                                self.rng.range(-0.4, 0.4),
                            );
                            splashes.push(Particle::new(
                                Kind::Splash,
                                lift(p.p.xz(), ground + 0.025),
                                v,
                                0.15,
                                0.009,
                                0.23,
                                vec3(0.76, 0.81, 0.86),
                                p.seed,
                                ground,
                            ));
                        }
                    }
                }
            } else if p.cloud() {
                // Clouds do not keep expanding down through the contact
                // plane; small height sampling handles real terrain slopes.
                if p.age > 0.13 {
                    p.floor = p.floor.max(world.ground(p.p.xz()) - 0.08);
                }
                p.p.y = p.p.y.max(p.floor + 0.06);
            } else {
                if p.kind == Kind::Spray || p.kind == Kind::Splash {
                    if let Some((point, n)) = hit_shell(old, p.p, car) {
                        p.p = point + n * 0.028;
                        p.v = lift(car.vel * 0.63, 0.) + n * 0.55 + Vec3::Y * 0.25;
                        p.life = p.life.min(p.age + 0.12);
                        self.counters.body_hits += 1;
                    }
                }
                if p.p.y < p.floor.max(world.ground(p.p.xz())) + 0.012 {
                    p.age = p.life;
                }
            }
        }
        self.particles.retain(|p| p.age < p.life && p.p.is_finite());
        for p in splashes {
            self.push(p);
        }
        // Independent fractional emission integrators avoid synchronized
        // dense blobs and make intensity independent of render FPS.
        for (i, c) in contacts(world, car).into_iter().enumerate() {
            self.heat[i] += (c.smoke - self.heat[i]) * (DT * 5.).min(1.);
            let smoke = if c.smoke > 0. {
                (c.smoke * 0.75 + self.heat[i] * 0.25).min(1.)
            } else {
                0.
            };
            let amount = [c.dust, smoke, c.liquid, c.powder];
            let kinds = [Kind::Dust, Kind::Smoke, Kind::Mist, Kind::Snow];
            for j in 0..4 {
                if amount[j] < 0.008 {
                    self.carry[i][j] = 0.;
                    continue;
                }
                self.carry[i][j] += DT * amount[j] * [42., 43., 35., 33.][j];
                if self.carry[i][j] >= 1. {
                    self.carry[i][j] -= 1.;
                    self.birth(kinds[j], c, amount[j]);
                    if j == 0
                        && c.loose > 0.32
                        && c.velocity.length() > 5.
                        && self.rng.next_f() < c.loose * 0.23
                    {
                        self.birth(Kind::Gravel, c, amount[j]);
                    }
                    if j == 2 {
                        for _ in 0..if amount[j] > 0.52 { 3 } else { 2 } {
                            self.birth(Kind::Spray, c, amount[j]);
                        }
                    }
                }
            }
        }
        // Nearby traffic has actual longitudinal speed but no tire-slip
        // solver. Only restrained wet-road spray is justified, never smoke.
        if car.pos.y < -1200. && world.wetness(car.pos) > 0.04 {
            for driver in world.traffic.effect_contacts(car.pos) {
                let film = world.wetness(driver.pos);
                let strength = film * smooth((driver.speed - 3.) / 10.) * 0.42;
                let slot = driver.slot;
                self.traffic_carry[slot] += DT * strength * 14.;
                if self.traffic_carry[slot] < 1. {
                    continue;
                }
                self.traffic_carry[slot] -= 1.;
                let side = right(driver.forward);
                for sign in [-1., 1.] {
                    let point = driver.pos
                        + driver.forward * driver.rear
                        + side * (driver.half_width * sign);
                    let ground = world.wheel_height(point, world.road_distance(point), 6.);
                    let c = Contact {
                        ground,
                        velocity: driver.forward * driver.speed,
                        direction: driver.forward,
                        outward: side * sign,
                        p: lift(point, ground + 0.065),
                        liquid: strength,
                        ..Default::default()
                    };
                    let before = self.counters.born[Kind::Mist as usize];
                    self.birth(Kind::Mist, c, strength * 0.7);
                    self.counters.traffic_mist += self.counters.born[Kind::Mist as usize] - before;
                    let before = self.counters.born[Kind::Spray as usize];
                    self.birth(Kind::Spray, c, strength * 0.7);
                    self.counters.traffic_spray +=
                        self.counters.born[Kind::Spray as usize] - before;
                }
            }
        }
        let goal = ((rain * MAX_WEATHER as f32 + snow * 142.).min(MAX_WEATHER as f32)) as usize;
        let current = self.particles.iter().filter(|p| p.weather()).count();
        // Replenish at most a small number per simulation tick. No instant
        // blizzard or rain wall at transitions. Local volume follows the car.
        let mut add = goal.saturating_sub(current).min(10);
        if roofed {
            add = 0;
        }
        while add > 0 {
            let r = &mut self.rng;
            let rain_kind = rain >= snow;
            let kind = if rain_kind { Kind::Rain } else { Kind::Flake };
            let p = center + vec3(r.range(-14., 14.), r.range(-1., 8.5), r.range(-14., 14.));
            let size = if rain_kind {
                r.range(0.004, 0.010)
            } else {
                r.range(0.018, 0.042)
            };
            let v = if rain_kind {
                vec3(wind.x * 2., -r.range(5.0, 8.4), wind.z * 2.)
            } else {
                vec3(wind.x * 3., -r.range(0.7, 1.9), wind.z * 2.)
            };
            let strength = if rain_kind { 0.22 + rain * 0.20 } else { 0.50 };
            let color = if rain_kind {
                vec3(0.78, 0.83, 0.88)
            } else {
                vec3(0.87, 0.92, 0.98)
            };
            let p = Particle::new(
                kind,
                p,
                v,
                3.2,
                size,
                strength,
                color,
                r.next_f() * 100.,
                car.ride.height - 5.,
            );
            self.push(p);
            add -= 1;
        }
        if current > goal + 4 {
            // Weather cessation by most recently recycled drops; existing
            // airborne streaks naturally leave the local volume.
            let mut excess = (current - goal).min(5);
            self.particles.retain(|p| {
                if p.weather() && excess > 0 {
                    excess -= 1;
                    false
                } else {
                    true
                }
            });
        }
        self.counters.max_live = self.counters.max_live.max(self.particles.len());
    }
    pub fn live(&self) -> [usize; KINDS] {
        let mut n = [0; KINDS];
        for p in &self.particles {
            n[p.kind as usize] += 1;
        }
        n
    }
    pub fn frame(&self, plan: &FramePlan) -> ParticleFrame {
        let view = plan.view;
        let frustum = Frustum::from_matrix(view.vp);
        let mut visible =
            Vec::<(f32, usize, ParticleInstance)>::with_capacity(self.particles.len());
        let mut kinds = [0usize; KINDS];
        for (i, p) in self.particles.iter().enumerate() {
            let t = (p.age / p.life).clamp(0., 1.);
            let radius = if p.cloud() {
                p.size * (1. + t * (if p.kind == Kind::Mist { 2.9 } else { 3.2 }))
            } else {
                p.size
            };
            let length = match p.kind {
                Kind::Rain => (p.v.length() * 0.023).clamp(0.085, 0.20),
                Kind::Spray => 0.035 + p.v.length() * 0.011,
                Kind::Splash => 0.025 + p.v.length() * 0.004,
                Kind::Flake => radius * 1.4,
                Kind::Gravel => radius * 1.2,
                _ => radius,
            };
            let rel = p.p - view.eye;
            let d = rel.length_squared();
            if d > 75. * 75.
                || !frustum.sphere(p.p, radius.max(length) * 1.8)
                || rel.dot(view.dir) < 0.14
            {
                continue;
            }
            let fade = if p.weather() {
                smooth(p.age / 0.12) * (1. - smooth((t - 0.82) / 0.18))
            } else {
                smooth(p.age / 0.055) * (1. - smooth(t)).powf(0.85)
            };
            let near = smooth((d.sqrt() - 0.32) / 0.7);
            let op = p.strength * fade * near;
            if op < 0.003 {
                continue;
            }
            kinds[p.kind as usize] += 1;
            visible.push((
                rel.dot(view.dir),
                i,
                ParticleInstance {
                    center: p.p.extend(radius).to_array(),
                    axis: p
                        .v
                        .extend(if p.cloud() { p.floor } else { length })
                        .to_array(),
                    pigment: p.color.extend(op).to_array(),
                    info: [
                        p.kind as u8 as f32,
                        p.seed,
                        t,
                        if p.kind == Kind::Dust {
                            0.74
                        } else if p.kind == Kind::Mist {
                            0.68
                        } else {
                            1.
                        },
                    ],
                },
            ));
        }
        // Actual view depth, not world distance. Tie break deterministic.
        visible.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut params = Params::new(Family::Particles);
        params.mat("vp", view.vp);
        params.mat("light", plan.light.light);
        let right = view.dir.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(view.dir).normalize_or_zero();
        params.vec("eye", view.eye.extend(view.clock));
        params.vec("camRight", right.extend(0.));
        params.vec("camUp", up.extend(0.));
        params.vec("sun", plan.light.sun.extend(plan.light.city_light.x));
        params.vec("weather", plan.light.city_light);
        ParticleFrame {
            instances: visible.into_iter().map(|(_, _, v)| v).collect(),
            params,
            kinds,
        }
    }
}
pub(super) struct ParticleFrame {
    pub instances: Vec<ParticleInstance>,
    pub params: Params,
    pub kinds: [usize; KINDS],
}
#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec2;
    #[test]
    fn activation_matches_surface_and_friction() {
        let dry = Surface::legacy(0.);
        assert_eq!(activation(dry, 0., 30., 0.2, 0., 1.), [0.; 4]);
        assert_eq!(activation(dry, 0., 0., 0., 0., 1.), [0.; 4]);
        assert!(activation(dry, 0., 18., 14., 0.85, 1.)[1] > 0.3);
        assert_eq!(activation(dry, 0., 18., 14., 0.85, 0.), [0.; 4]);
        let dirt = Surface::soil(
            1.,
            0.,
            crate::terrain::Relief {
                loose: 0.8,
                moisture: 0.6,
                pool: 0.9,
                ..Default::default()
            },
            false,
        );
        let dry_fx = activation(dirt, 0., 18., 7., 0.85, 1.);
        assert!(dry_fx[0] > 0.3 && dry_fx[1..] == [0.; 3]);
        let wet_fx = activation(dirt, 1., 18., 7., 0.85, 1.);
        assert!(wet_fx[2] > 0. && wet_fx[0] == 0. && wet_fx[1] == 0.);
        assert!(activation(dry, 1., 18., 0.2, 0., 1.)[2] > 0.);
        let ice = Surface::winter(0., 0., 1., 1., false);
        assert_eq!(activation(ice, 0., 25., 9., 1., 1.), [0.; 4]);
    }
    #[test]
    fn swept_rain_hits_actual_vehicle_envelope() {
        let c = Car::new(vec2(20., -3.), 0.);
        let a = vec3(20., 2.5, -3.);
        let b = vec3(20., 0.3, -3.);
        assert!(hit_shell(a, b, &c).is_some());
        assert!(hit_shell(a + Vec3::X * 2., b + Vec3::X * 2., &c).is_none());
        let mut suv = Car::new_model(vec2(20., -3.), 0., crate::physics::Vehicle::X6);
        suv.vel = vec2(8., 0.);
        let (p, n) = hit_shell(a, b, &suv).unwrap();
        assert!(p.y > 1.5 && n.y > 0.);
    }
    #[test]
    fn local_weather_stops_and_does_not_create_parked_tire_spray() {
        let mut w = World::flat_test_track(true);
        let mut c = Car::on_surface(&w, Vec2::ZERO, 0.);
        let mut sys = System::default();
        for _ in 0..420 {
            c.step(&w, Default::default());
            sys.tick(&w, &c, Climate::default());
        }
        assert!(sys.counters.born[Kind::Rain as usize] > 100);
        assert_eq!(sys.counters.born[Kind::Mist as usize], 0);
        assert_eq!(sys.counters.born[Kind::Spray as usize], 0);
        assert!(sys.counters.ground_hits > 0);
        w.wet = false;
        for _ in 0..240 {
            sys.tick(&w, &c, Climate::default());
        }
        assert_eq!(sys.live(), [0; KINDS]);
        c.pos += Vec2::splat(120.);
        sys.tick(&w, &c, Climate::default());
        assert_eq!(sys.live(), [0; KINDS]);
    }
    #[test]
    fn deterministic_replay_has_a_bounded_finite_particle_stream() {
        let w = World::flat_test_track(true);
        let mut c = Car::on_surface(&w, Vec2::ZERO, 0.);
        let (mut a, mut b) = (System::default(), System::default());
        for i in 0..650 {
            let input = crate::physics::Input {
                gas: if i < 500 { 1. } else { 0. },
                ..Default::default()
            };
            c.step(&w, input);
            a.tick(&w, &c, Climate::default());
            b.tick(&w, &c, Climate::default());
        }
        assert_eq!(a.live(), b.live());
        assert_eq!(a.counters.born, b.counters.born);
        assert_eq!(a.counters.born[Kind::Dust as usize], 0);
        assert!(a.counters.born[Kind::Spray as usize] > 0);
        assert!(a.counters.max_live <= MAX_PARTICLES + MAX_WEATHER);
        assert!(a.particles.iter().zip(&b.particles).all(|(x, y)| x.p == y.p
            && x.v == y.v
            && x.age == y.age
            && x.kind == y.kind
            && x.p.is_finite()
            && x.v.is_finite()));
    }
    #[test]
    fn parked_rolling_and_skid_states_use_real_physics() {
        let w = World::flat_test_track(false);
        let mut c = Car::on_surface(&w, Vec2::ZERO, 0.);
        let mut sys = System::default();
        for _ in 0..200 {
            c.step(&w, Default::default());
            sys.tick(&w, &c, Climate::default());
        }
        assert_eq!(sys.live(), [0; KINDS]);
        let mut peak = 0;
        for i in 0..600 {
            let input = crate::physics::Input {
                gas: if i < 420 { 1. } else { 0. },
                steer: if (250..420).contains(&i) { 0.8 } else { 0. },
                hand: (300..365).contains(&i),
                drift: true,
                ..Default::default()
            };
            c.step(&w, input);
            sys.tick(&w, &c, Climate::default());
            peak = peak.max(sys.live()[Kind::Smoke as usize]);
        }
        assert!(peak > 0, "real driven skid must generate smoke");
        assert_eq!(sys.counters.born[Kind::Dust as usize], 0);
        assert_eq!(sys.counters.born[Kind::Spray as usize], 0);
        assert!(sys.counters.max_live <= MAX_PARTICLES + MAX_WEATHER);
    }
}
