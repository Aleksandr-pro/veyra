//! CPU-only bounded preparation of exact original city sectors. The render
//! thread never waits for this worker: an urgently visible sector still uses
//! the exact synchronous generator if its prefetch is not ready.
use super::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
pub(super) type Key = (usize, u8);
pub(super) type RawData = (Geometry, Vec<Candidate>, Vec<Candidate>, crate::visibility::Bounds, Vec<[Vec3;4]>);
pub(super) struct Data {
    pub raw:RawData,
    #[cfg(feature="software-hiz")] pub faces:Vec<crate::engine2::hiz::Face>,
    #[cfg(feature="software-meshlets")]
    pub meshlets:Option<Arc<[crate::engine2::meshlets::Meshlet]>>,
}
pub(super) fn prepare_data(id:usize,tier:u8)->Data{
    let raw=crate::meridian::engine2_prepare_city_sector(id,tier);
    #[cfg(feature="software-meshlets")]
    let meshlets=if crate::engine2::meshlets::active(){
        let end=raw.1.last().map_or(0,|r|(r.first_index+r.index_count) as usize);
        crate::engine2::meshlets::build(&raw.0,end)
    }else{None};
    #[cfg(feature="software-hiz")] let faces=if crate::engine2::hiz::active(){crate::engine2::hiz::faces(&raw.0,raw.1.last().map_or(0,|r|(r.first_index+r.index_count)as usize),true)}else{vec![]};
    Data{raw,#[cfg(feature="software-meshlets")]meshlets,#[cfg(feature="software-hiz")]faces}
}
const REQUESTS: usize = 6;
const READY_BYTES: usize = 24 * 1024 * 1024;
const READY_COUNT: usize = 12;
fn bytes(data: &Data) -> usize {
    let d=&data.raw;
    let bytes=d.0.vertices.capacity() * size_of::<Vertex>()
        + d.0.indices.capacity() * size_of::<u32>()
        + (d.1.capacity() + d.2.capacity()) * size_of::<Candidate>()
        + d.4.capacity()*size_of::<[Vec3;4]>();
    #[cfg(feature="software-meshlets")]
    let bytes=bytes+data.meshlets.as_ref().map_or(0,|b|b.len()*size_of::<crate::engine2::meshlets::Meshlet>());
    #[cfg(feature="software-hiz")] let bytes=bytes+data.faces.capacity()*size_of::<crate::engine2::hiz::Face>();
    bytes
}
pub(super) struct CityPrefetch {
    tx: mpsc::SyncSender<Key>,
    rx: mpsc::Receiver<(Key, Data)>,
    stop: Arc<AtomicBool>,
    pending: BTreeSet<Key>,
    ready: BTreeMap<Key, Data>,
    order: VecDeque<Key>,
    pub ready_bytes: usize,
    pub requested: u64,
}
impl CityPrefetch {
    pub fn new() -> Option<Self> {
        let (tx, work) = mpsc::sync_channel::<Key>(REQUESTS);
        let (results, rx) = mpsc::sync_channel::<(Key, Data)>(4);
        let stop = Arc::new(AtomicBool::new(false));
        let quit = stop.clone();
        std::thread::Builder::new()
            .name("veyra-city-prefetch".into())
            .spawn(move || {
                while let Ok(key) = work.recv() {
                    if quit.load(Ordering::Relaxed) {
                        break;
                    }
                    let data = prepare_data(key.0,key.1);
                    if quit.load(Ordering::Relaxed) || results.send((key, data)).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            tx,
            rx,
            stop,
            pending: BTreeSet::new(),
            ready: BTreeMap::new(),
            order: VecDeque::new(),
            ready_bytes: 0,
            requested: 0,
        })
    }
    pub fn request(&mut self, key: Key) {
        if self.pending.len() >= REQUESTS
            || self.pending.contains(&key)
            || self.ready.contains_key(&key)
        {
            return;
        }
        if self.tx.try_send(key).is_ok() {
            self.pending.insert(key);
            self.requested += 1;
        }
    }
    fn remove(&mut self, key: Key) -> Option<Data> {
        let data = self.ready.remove(&key)?;
        self.ready_bytes -= bytes(&data);
        self.order.retain(|x| *x != key);
        Some(data)
    }
    pub fn take(&mut self, key: Key) -> Option<Data> {
        self.remove(key)
    }
    #[cfg(target_os = "linux")]
    pub fn has_ready(&self, key: Key) -> bool {
        self.ready.contains_key(&key)
    }
    pub fn poll(&mut self, already_resident: impl Fn(Key) -> bool) {
        while let Ok((key, data)) = self.rx.try_recv() {
            self.pending.remove(&key);
            if already_resident(key) || self.ready.contains_key(&key) {
                continue;
            }
            let size = bytes(&data);
            if size > READY_BYTES {
                continue;
            }
            while self.ready.len() >= READY_COUNT || self.ready_bytes + size > READY_BYTES {
                let Some(old) = self.order.pop_front() else {
                    break;
                };
                if let Some(data) = self.ready.remove(&old) {
                    self.ready_bytes -= bytes(&data);
                }
            }
            self.ready_bytes += size;
            self.order.push_back(key);
            self.ready.insert(key, data);
        }
    }
}
impl Drop for CityPrefetch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
#[test]
fn cpu_prefetch_equals_the_source_generator_byte_for_byte() {
    let mut p = CityPrefetch::new().unwrap();
    let key = (196, 2);
    p.request(key);
    p.request(key);
    assert_eq!(p.requested, 1);
    let start = std::time::Instant::now();
    let data = loop {
        p.poll(|_| false);
        if let Some(data) = p.take(key) {
            break data;
        }
        assert!(start.elapsed().as_secs() < 5, "CPU worker did not respond");
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let expected = crate::meridian::engine2_prepare_city_sector(key.0, key.1);
    let data=data.raw;
    assert_eq!(
        vertex_bytes(&data.0.vertices),
        vertex_bytes(&expected.0.vertices)
    );
    assert_eq!(data.0.indices, expected.0.indices);
    assert_eq!(data.1, expected.1);
    assert_eq!(data.2, expected.2);
    assert_eq!(data.3.lo,expected.3.lo);
    assert_eq!(data.3.hi,expected.3.hi);
    assert_eq!(data.4,expected.4);
    assert_eq!(p.ready_bytes, 0);
}
