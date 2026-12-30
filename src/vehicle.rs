// Data-driven vehicle calibration. The old Huracan remains bit-for-bit the
// default reference. Other profiles are independent simulations, not
// claims that the corresponding meshes are already licensed or embedded.
use glam::{vec2,Vec2};

#[derive(Clone,Copy,Debug,PartialEq,Eq,Default)]
#[repr(u8)]
pub enum VehicleId{
    #[default] BlackPanther=0,
    M5Competition=1,
    S5004Matic=2,
    LandCruiser200=3,
}
#[derive(Clone,Copy,Debug)]
pub struct VehicleSpec{
    pub id:VehicleId, pub name:&'static str, pub brand:&'static str,
    pub power_kw:f32, pub peak_torque:f32, pub mass:f32, pub length:f32,pub width:f32,pub height:f32,
    pub front:f32,pub rear:f32,pub track_front:f32,pub track_rear:f32,
    pub axles:[(f32,f32);4], pub rolling_radius:[f32;4], pub visual_radius:[f32;4],
    pub cg_shift:f32,pub cg_height:f32,pub yaw_inertia:f32,pub pitch_inertia:f32,pub roll_inertia:f32,
    pub spring:[f32;2], pub rebound:f32,pub compression:f32,pub bump:f32,pub droop:f32,pub bump_stop:f32,
    pub antiroll:[f32;2],pub downforce:f32,
    pub torque_rpm:[f32;10],pub torque_nm:[f32;10],
    pub gears:[f32;9],pub gear_count:usize,pub reverse_ratio:f32,pub final_drive:f32,pub efficiency:f32,
    pub idle:f32,pub redline:f32,pub launch_rpm:f32,pub shift_time:f32,pub turbo_tau:f32,pub limited_speed:f32,
    pub nominal_front:f32,pub min_front:f32,pub max_front:f32,pub drift_front:f32,pub coupling:f32,
    pub tire_mu:f32,pub rolling_factor:f32,pub soil_grip:f32,pub wheel_inertia:[f32;2],pub brake_nm:[f32;2],
    pub aero_drag:f32,pub steer_lock:f32,pub steer_rate:f32,pub shape_half:Vec2,pub shape_round:f32,pub shape_center:f32,
    pub gate_clearance:f32,
}
const fn axles(front:f32,rear:f32,tf:f32,tr:f32)->[(f32,f32);4]{[(-tf*0.5,front),(tf*0.5,front),(-tr*0.5,-rear),(tr*0.5,-rear)]}
const fn wheels(f:f32,r:f32)->[f32;4]{[f,f,r,r]}
pub const BLACK_PANTHER:VehicleSpec=VehicleSpec{
    id:VehicleId::BlackPanther,name:"BLACK PANTHER",brand:"LAMBORGHINI",power_kw:736.2,peak_torque:1000.,mass:1660.,
    length:4.49,width:2.28,height:1.15,front:1.58,rear:1.14,track_front:1.666,track_rear:1.688,
    axles:[(-0.833,1.58),(0.833,1.58),(-0.844,-1.14),(0.844,-1.14)],rolling_radius:wheels(0.3275,0.3455),visual_radius:[0.353;4],
    cg_shift:0.10,cg_height:0.46,yaw_inertia:2710.,pitch_inertia:2540.,roll_inertia:700.,
    spring:[44000.,53000.],rebound:4650.,compression:3350.,bump:0.075,droop:0.107,bump_stop:155000.,
    antiroll:[7300.,4700.],downforce:0.34,
    torque_rpm:[1000.,1500.,2500.,3500.,4500.,5500.,6500.,7500.,8250.,8500.],
    torque_nm:[300.,390.,500.,650.,870.,980.,1000.,925.,852.2,800.],
    gears:[15.3057,10.2046,7.7224,6.0636,4.7922,3.8612,2.95,0.,0.],gear_count:7,reverse_ratio:11.9,final_drive:1.,efficiency:0.84,
    idle:930.,redline:8500.,launch_rpm:3100.,shift_time:0.09,turbo_tau:0.43,limited_speed:0.,
    nominal_front:0.30,min_front:0.15,max_front:0.50,drift_front:0.12,coupling:29.,
    tire_mu:1.22,rolling_factor:1.,soil_grip:1.,wheel_inertia:[1.58,2.55],brake_nm:[2690.,1530.],aero_drag:0.455,
    steer_lock:0.59,steer_rate:1.,shape_half:vec2(0.82,1.925),shape_round:0.32,shape_center:0.22,gate_clearance:1.82,
};
// 2019 BMW M5 Competition, EU mass incl. driver, US specified distribution.
// Source: https://www.press.bmwgroup.com/global/article/attachment/T0295532EN/430426
// https://newsroom.bmwgroup.com/americas/the-all-new-2019-bmw-m5-competition-sedan
pub const BMW:VehicleSpec=VehicleSpec{
    id:VehicleId::M5Competition,name:"M5 F90 COMPETITION",brand:"BMW",power_kw:460.,peak_torque:750.,mass:1940.,
    length:4.966,width:1.903,height:1.469,front:1.350846,rear:1.631154,track_front:1.625,track_rear:1.594,
    axles:axles(1.350846,1.631154,1.625,1.594),rolling_radius:wheels(0.339,0.343),visual_radius:wheels(0.35025,0.35375),
    cg_shift:-0.140154,cg_height:0.56,yaw_inertia:3650.,pitch_inertia:3450.,roll_inertia:990.,
    spring:[54000.,53500.],rebound:5000.,compression:3550.,bump:0.092,droop:0.127,bump_stop:160000.,
    antiroll:[8000.,6450.],downforce:0.05,
    torque_rpm:[1000.,1500.,1800.,3000.,4500.,5860.,6000.,6500.,7000.,7200.],
    torque_nm:[350.,580.,750.,750.,750.,750.,732.,675.,610.,575.],
    gears:[5.,3.2,2.143,1.72,1.313,1.,0.823,0.64,0.],gear_count:8,reverse_ratio:3.478,final_drive:3.154,efficiency:0.87,
    idle:790.,redline:7200.,launch_rpm:2450.,shift_time:0.14,turbo_tau:0.30,limited_speed:250./3.6,
    nominal_front:0.30,min_front:0.12,max_front:0.56,drift_front:0.07,coupling:34.,
    tire_mu:1.16,rolling_factor:1.03,soil_grip:1.,wheel_inertia:[2.05,2.45],brake_nm:[3500.,2180.],aero_drag:0.464,
    steer_lock:0.59,steer_rate:0.98,shape_half:vec2(0.7115,2.243),shape_round:0.24,shape_center:-0.261154,gate_clearance:1.82,
};
// 2021 short-wheelbase W223 S 500 4MATIC: EU body dimensions and power;
// NA 9G ratios. 2045 kg estimated curb +75 kg driver, calibrated approximation.
// https://media.mbusa.com/news/2021-mercedes-benz-s-500-4matic-sedan-specifications
// https://media.mercedes-benz.com/en/article/92eb97a3-3477-4ca1-acf1-32ee0e07d646
pub const MERCEDES:VehicleSpec=VehicleSpec{
    id:VehicleId::S5004Matic,name:"S 500 4MATIC",brand:"MERCEDES-BENZ",power_kw:320.,peak_torque:520.,mass:2120.,
    length:5.179,width:1.954,height:1.503,front:1.49088,rear:1.61512,track_front:1.660,track_rear:1.688,
    axles:axles(1.49088,1.61512,1.660,1.688),rolling_radius:wheels(0.345,0.345),visual_radius:wheels(0.3561,0.3561),
    cg_shift:-0.06212,cg_height:0.60,yaw_inertia:4250.,pitch_inertia:4200.,roll_inertia:1240.,
    spring:[35500.,37500.],rebound:3950.,compression:2820.,bump:0.110,droop:0.145,bump_stop:128000.,
    antiroll:[4900.,4100.],downforce:0.,
    torque_rpm:[800.,1200.,1800.,3000.,4500.,5500.,5900.,6100.,6500.,6800.],
    torque_nm:[230.,370.,520.,520.,520.,520.,518.,501.,445.,405.],
    gears:[5.35,3.24,2.25,1.64,1.21,1.,0.87,0.72,0.60],gear_count:9,reverse_ratio:4.79,final_drive:2.82,efficiency:0.88,
    idle:710.,redline:6800.,launch_rpm:2100.,shift_time:0.20,turbo_tau:0.24,limited_speed:250./3.6,
    nominal_front:0.45,min_front:0.30,max_front:0.57,drift_front:0.30,coupling:18.,
    tire_mu:1.05,rolling_factor:0.99,soil_grip:1.03,wheel_inertia:[2.3,2.3],brake_nm:[3450.,2180.],aero_drag:0.343,
    steer_lock:0.56,steer_rate:0.88,shape_half:vec2(0.737,2.3495),shape_round:0.24,shape_center:-0.22162,gate_clearance:1.82,
};
// 2015+ AU VX 4.5 V8 twin turbo diesel, 2740kg curb + driver. Manufacturer
// public release and press brochure. CG, tire stiffness, damping estimates.
// https://pressroom.toyota.com.au/PressRelease?pr-code=7e5f0fae-b444-475d-bd1c-72126ef41f70
// https://media.toyota.co.uk/wp-content/uploads/sites/5/pdf/Landcruiser_fulltxt_UK.pdf
pub const TOYOTA:VehicleSpec=VehicleSpec{
    id:VehicleId::LandCruiser200,name:"LAND CRUISER 200",brand:"TOYOTA",power_kw:200.,peak_torque:650.,mass:2815.,
    length:4.990,width:1.980,height:1.945,front:1.3395,rear:1.5105,track_front:1.650,track_rear:1.645,
    axles:axles(1.3395,1.5105,1.650,1.645),rolling_radius:wheels(0.387,0.387),visual_radius:wheels(0.3996,0.3996),
    cg_shift:-0.0855,cg_height:0.82,yaw_inertia:5050.,pitch_inertia:4650.,roll_inertia:1940.,
    spring:[39800.,43500.],rebound:4750.,compression:3380.,bump:0.145,droop:0.194,bump_stop:136000.,
    antiroll:[2600.,1600.],downforce:0.,
    torque_rpm:[700.,1000.,1300.,1600.,2300.,2600.,3000.,3600.,4000.,4300.],
    torque_nm:[260.,340.,515.,650.,650.,650.,607.,530.5,440.,330.],
    gears:[3.333,1.960,1.353,1.,0.728,0.588,0.,0.,0.],gear_count:6,reverse_ratio:3.061,final_drive:3.909,efficiency:0.83,
    idle:690.,redline:4300.,launch_rpm:1450.,shift_time:0.26,turbo_tau:0.40,limited_speed:210./3.6,
    nominal_front:0.40,min_front:0.30,max_front:0.60,drift_front:0.38,coupling:26.,
    tire_mu:0.91,rolling_factor:1.15,soil_grip:0.74,wheel_inertia:[3.8,3.95],brake_nm:[3800.,2700.],aero_drag:0.69,
    steer_lock:0.56,steer_rate:0.80,shape_half:vec2(0.78,2.285),shape_round:0.21,shape_center:-0.16,gate_clearance:2.12,
};
impl VehicleId{
    pub const fn spec(self)->&'static VehicleSpec{match self{Self::BlackPanther=>&BLACK_PANTHER,Self::M5Competition=>&BMW,Self::S5004Matic=>&MERCEDES,Self::LandCruiser200=>&TOYOTA}}
    pub const ALL:[Self;4]=[Self::BlackPanther,Self::M5Competition,Self::S5004Matic,Self::LandCruiser200];
}
impl VehicleSpec{
    pub fn wheelbase(&self)->f32{self.front+self.rear}
    pub fn total_ratio(&self,gear:usize)->f32{self.gears[gear.min(self.gear_count-1)]*self.final_drive}
    pub fn torque_at(&self,rpm:f32)->f32{
        let j=self.torque_rpm.partition_point(|&x|x<rpm).clamp(1,9);
        let f=((rpm-self.torque_rpm[j-1])/(self.torque_rpm[j]-self.torque_rpm[j-1])).clamp(0.,1.);
        let t=self.torque_nm[j-1]+(self.torque_nm[j]-self.torque_nm[j-1])*f;
        if self.id==VehicleId::BlackPanther{t}else{t.min(self.power_kw*9549.3/rpm.max(1.))}
    }
    pub fn front_weight(&self)->f32{self.rear/self.wheelbase()}
}
#[test]
fn vehicle_profiles_have_distinct_real_dimensions_and_torque_limits(){
    for id in VehicleId::ALL{let s=id.spec();
        assert!(s.mass>1500.&&s.length>4.4&&s.width>1.8&&s.height>1.1);
        assert!(s.gears[..s.gear_count].windows(2).all(|x|x[0]>x[1]));
        assert!((s.axles[0].1-s.axles[2].1-s.wheelbase()).abs()<0.0001);
        assert!((s.axles[1].0*2.-s.track_front).abs()<0.002);
        assert!(s.gate_clearance>=s.height+0.1);
        if id!=VehicleId::BlackPanther{
            for rpm in (900..=s.redline as u32).step_by(100){assert!(s.torque_at(rpm as f32)*rpm as f32/9549.3<=s.power_kw+0.01);}
        }
    }
}
