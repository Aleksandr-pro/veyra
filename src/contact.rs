// Vehicle frame: x right, y forward. Positive yaw turns the nose to the right.
use super::*;
const HALF: Vec2 = Vec2::new(0.82, 1.925);
const ROUND: f32 = 0.32;
const NOSE: f32 = 0.12 + BODY_CG_SHIFT;
#[derive(Clone, Copy)]
struct Hit {
    n: Vec2,   // outward, in world coordinates
    arm: Vec2, // from centre of mass to contact
    depth: f32,
    kind: Material,
}

// Separating axes for a rounded rectangle against a capsule. The segment
// degenerates to a point for a tree. Endpoints supply the corner axes.
fn contact(pos: Vec2, f: Vec2, b: &Barrier,model:Vehicle) -> Option<Hit> {
    let (half,round,nose)=if model.is_x6(){(vec2(0.80,2.26),0.21,-0.104)}else{(HALF,ROUND,NOSE)};
    let r = right(f);
    let local = |v: Vec2| vec2(v.dot(r), v.dot(f) - nose);
    let global = |v: Vec2| r * v.x + f * v.y;
    let a = local(b.a - pos);
    let z = local(b.b - pos);
    let radius = round + b.radius;
    let lo = a.min(z);
    let hi = a.max(z);
    if lo.cmpgt(half + radius).any() || hi.cmplt(-half - radius).any() {
        return None;
    }
    let mut depth = f32::INFINITY;
    let mut n = Vec2::ZERO;
    let d = z - a;
    let axes = [
        Vec2::X,
        Vec2::Y,
        vec2(-d.y, d.x),
        a.clamp(-half, half) - a,
        z.clamp(-half, half) - z,
    ];
    for axis in axes {
        let sq = axis.length_squared();
        if sq < 1e-10 {
            continue;
        }
        let u = axis / sq.sqrt();
        let extent = half.dot(u.abs()) + radius;
        let (p, q) = (a.dot(u), z.dot(u));
        let neg = extent - p.min(q);
        let pos = extent + p.max(q);
        if neg.min(pos) <= 0. {
            return None;
        }
        if neg.min(pos) < depth {
            depth = neg.min(pos);
            n = if neg < pos { -u } else { u };
        }
    }
    // Use the contact patch, including parallel faces, not a fixed bumper lever.
    let closest = |l: f32, h: f32| 0f32.clamp(l, h);
    let mut point = -half * n.signum();
    if n.x.abs() < 0.0001 {
        point.x = closest(lo.x, hi.x).clamp(-half.x, half.x);
    }
    if n.y.abs() < 0.0001 {
        point.y = closest(lo.y, hi.y).clamp(-half.y, half.y);
    }
    let arm = global(point - n * round) + f * nose;
    Some(Hit {
        n: global(n),
        arm,
        depth,
        kind: b.kind,
    })
}
impl Car {
    // Impulses act on the velocity of the point being struck (including
    // rotation). Position correction never feeds velocity back into the car.
    fn impulse(&mut self, hit: Hit) {
        let (bounce, friction) = match hit.kind {
            Material::Rail => (0.095, 0.14),
            Material::Post => (0.12, 0.29),
            Material::Wood => (0.055, 0.44),
            Material::Masonry => (0.065, 0.38),
            Material::Rock => (0.035, 0.54),
        };
        let lever = hit.arm.perp();
        let closing = -(self.vel + lever * self.spin).dot(hit.n);
        if closing <= 0. {
            return;
        }
        let mass = self.mass;
        let iz = self.yaw_inertia();
        let effective = |axis: Vec2| 1. / (1. / mass + lever.dot(axis).powi(2) / iz);
        // Parking taps settle; at high impact speeds less energy returns as bounce.
        let e = bounce * smooth((closing - 0.55) / 2.5) / (1. + 0.023 * (closing - 8.).max(0.));
        let j = closing * (1. + e) * effective(hit.n);
        self.vel += hit.n * (j / self.mass);
        self.spin += lever.dot(hit.n) * j / self.yaw_inertia();
        let t = hit.n.perp();
        let slip = (self.vel + lever * self.spin).dot(t);
        let drag = (-slip * effective(t)).clamp(-j * friction, j * friction);
        self.vel += t * (drag / self.mass);
        self.spin = (self.spin + lever.dot(t) * drag / self.yaw_inertia()).clamp(-3.9, 3.9);
        let severity = ((j / self.mass - 0.38) / 14.).clamp(0., 1.);
        if severity > self.impact {
            self.impact = severity;
            self.hit_kind = hit.kind;
        }
        // Transfer a bounded pitch/roll kick to the suspension, never heave.
        let f = forward(self.yaw);
        self.ride.velocity.y += (hit.n.dot(f) * severity * 0.19).clamp(-0.19, 0.19);
        self.ride.velocity.z += hit.n.dot(right(f)) * severity * 0.27;
    }
    pub(super) fn integrate(&mut self, world: &World) {
        // Limit travel of the fastest corner to less than the bevel radius.
        let steps =
            (((self.speed() + 2.7 * self.spin.abs()) * DT / 0.22).ceil() as usize).clamp(1, 12);
        let dt = DT / steps as f32;
        for _ in 0..steps {
            self.yaw = wrap(self.yaw + self.spin * dt);
            self.pos += self.vel * dt;
            let f = forward(self.yaw);
            for _ in 0..4 {
                let mut worst = None;
                let mut depth = 0.;
                let upper=crate::meridian::upper(self.pos,self.ride.height).is_some();
                let parked=if self.garage_fleet{crate::garage::parked_barrier(self.model,self.pos)}else{None};
                for b in world.barriers(self.pos).iter().chain(&world.traffic.local).chain(crate::garage::gate_barrier(world.garage_open,self.pos).iter()).chain(parked.iter()) {
                    if b.upper!=upper{continue;}
                    if let Some(hit) = contact(self.pos, f, b,self.model) {
                        if hit.depth > depth {
                            depth = hit.depth;
                            worst = Some(hit);
                        }
                    }
                }
                let Some(hit) = worst else { break };
                self.pos += hit.n * (hit.depth + 0.0002).min(0.23);
                self.impulse(hit);
            }
        }
    }
    // A sheer hillside can reach the bumper before it reaches a wheel.
    // Stop the inward component there instead of winding up the springs.
    pub(super) fn bank(&mut self, world: &World, f: Vec2) {
        let r = right(f);
        for x in if self.model.is_x6(){[-1.,1.]}else{[-0.98,0.98]} {
            for y in if self.model.is_x6(){[-2.57,2.36]}else{[-2.04+BODY_CG_SHIFT,2.24+BODY_CG_SHIFT]} {
                let arm = r * x + f * y;
                let p = self.pos + arm;
                let h = world.ground(p);
                let deck = self.ride.height + x * self.ride.roll + y * self.ride.pitch;
                if h < deck + if self.model.is_x6(){0.32}else{0.26} {
                    continue;
                }
                let slope = |d: Vec2| world.ground(p + d) - world.ground(p - d);
                let g = vec2(slope(Vec2::X * 0.5), slope(Vec2::Y * 0.5));
                let grade = g.length();
                if grade < 0.51 || arm.dot(g) < 0. {
                    continue;
                }
                self.impulse(Hit {
                    n: -g / grade,
                    arm,
                    depth: 0.,
                    kind: Material::Rock,
                });
            }
        }
    }
}

#[test]
fn contact_does_not_add_planar_energy() {
    let mut car = Car::new(Vec2::ZERO, 0.);
    for kind in [
        Material::Rail,
        Material::Masonry,
        Material::Post,
        Material::Wood,
        Material::Rock,
    ] {
        for i in 0..720 {
            let a = i as f32 * 0.169;
            let n = forward(a);
            let arm = vec2(a.sin(), (a * 0.39).cos() * 2.3);
            car.spin = 3.6 * (a * 0.4).sin();
            car.vel = vec2(16., 41.) * a.cos();
            let energy = |c: &Car| MASS * c.vel.length_squared() + IZ * c.spin * c.spin;
            let before = energy(&car);
            car.impulse(Hit {
                n,
                arm,
                kind,
                depth: 0.01,
            });
            assert!(energy(&car) <= before * 1.000001);
            assert_eq!(car.ride.velocity.x, 0.);
        }
    }
}
