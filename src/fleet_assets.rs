use crate::{mesh::Mesh,vehicle::VehicleId};
pub fn available(id:VehicleId)->bool{match id{
    VehicleId::BlackPanther=>true,
    VehicleId::M5Competition=>cfg!(fleet_bmw),
    VehicleId::S5004Matic=>cfg!(fleet_mercedes),
    VehicleId::LandCruiser200=>cfg!(fleet_toyota),
}}
pub struct VehicleMeshes{pub body:Mesh,pub front:Mesh,pub rear:Mesh,pub calipers:Option<[Mesh;2]>}
#[allow(unused)]
macro_rules! model{
    ($dir:literal)=>{
        VehicleMeshes{
            body:crate::huracan::decode(include_bytes!(concat!("../assets/vehicles/",$dir,"/body.vymx.zlib"))).expect("validated exterior"),
            front:crate::huracan::decode(include_bytes!(concat!("../assets/vehicles/",$dir,"/front_wheel.vymx.zlib"))).expect("validated front wheel"),
            rear:crate::huracan::decode(include_bytes!(concat!("../assets/vehicles/",$dir,"/rear_wheel.vymx.zlib"))).expect("validated rear wheel"),
            calipers:None,
        }
    }
}
#[allow(unreachable_patterns)]
pub fn load(id:VehicleId)->Option<VehicleMeshes>{
    match id {
        #[cfg(fleet_bmw)] VehicleId::M5Competition=>{let mut a=model!("bmw_f90");a.calipers=Some([crate::huracan::decode(include_bytes!("../assets/vehicles/bmw_f90/front_caliper.vymx.zlib")).unwrap(),crate::huracan::decode(include_bytes!("../assets/vehicles/bmw_f90/rear_caliper.vymx.zlib")).unwrap()]);Some(a)},
        #[cfg(fleet_mercedes)] VehicleId::S5004Matic=>{let mut a=model!("mercedes_w223");a.calipers=Some([crate::huracan::decode(include_bytes!("../assets/vehicles/mercedes_w223/front_caliper.vymx.zlib")).unwrap(),crate::huracan::decode(include_bytes!("../assets/vehicles/mercedes_w223/rear_caliper.vymx.zlib")).unwrap()]);Some(a)},
        #[cfg(fleet_toyota)] VehicleId::LandCruiser200=>Some(model!("landcruiser_200")),
        _=>None
    }
}
pub fn enabled()->bool{VehicleId::ALL.into_iter().skip(1).any(available)}
#[test]
fn enabled_models_have_nonempty_bounded_geometry(){
    for id in VehicleId::ALL.into_iter().skip(1){
        if available(id){
            let m=load(id).unwrap();
            assert!(m.body.0.len()>3000&&m.body.0.len()<420000);
            assert!(m.front.0.len()>300&&m.rear.0.len()>300);
            for v in m.body.0.iter().chain(&m.front.0).chain(&m.rear.0){
                assert!(v.p.iter().all(|x|x.is_finite()));
                assert!(v.n[..3].iter().any(|&n|n!=0));
            }
        }else{assert!(load(id).is_none());}
    }
}
