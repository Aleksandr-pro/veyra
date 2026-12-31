#[cfg(feature="asset-baker")]
fn main(){
    let p=std::env::args_os().nth(1).expect("usage: bake_city <output>");
    veyra::meridian::bake_city_cache(std::path::Path::new(&p)).expect("bake city cache");
}
#[cfg(not(feature="asset-baker"))]
fn main(){}
