//! CPU-only preparation. Workers never touch the window, GL or mutable game
//! state. A queued job is weakly referenced, so a teleport cancels it for free.
use super::SectorUpload;
use std::{
    collections::VecDeque,
    sync::{mpsc, Arc, OnceLock, Weak},
    thread,
};

type Key = (usize, u8);
type Mesh = Arc<SectorUpload>;
type Task = OnceLock<Mesh>;
type Job = (Key, Weak<Task>);

const MAX_PENDING: usize = 5;
const READY_BYTES: usize = 8 * 1024 * 1024;
const RECENT_BYTES: usize = 6 * 1024 * 1024;

#[derive(Default)]
struct Cache {
    entries: VecDeque<(Key, Mesh)>,
    bytes: usize,
}

impl Cache {
    fn has(&self, key: Key) -> bool {
        self.entries.iter().any(|&(k, _)| k == key)
    }

    fn fits(&self,key:Key,max_bytes:usize)->bool{
        self.entries.iter().any(|(k,m)|*k==key&&m.bytes()<=max_bytes)
    }
    fn take(&mut self, key: Key) -> Option<Mesh> {
        let i = self.entries.iter().position(|&(k, _)| k == key)?;
        let (_, mesh) = self.entries.remove(i)?;
        self.bytes -= mesh.bytes();
        Some(mesh)
    }

    fn insert(&mut self, key: Key, mesh: Mesh, budget: usize, count: usize) {
        let size = mesh.bytes();
        if size > budget { return; }
        self.take(key);
        while self.entries.len() >= count || self.bytes + size > budget {
            let (_, old) = self.entries.pop_front().unwrap();
            self.bytes -= old.bytes();
        }
        self.bytes += size;
        self.entries.push_back((key, mesh));
    }
}

pub(in crate::meridian) struct Prefetch {
    senders: Vec<mpsc::SyncSender<Job>>,
    cursor: usize,
    pending: Vec<(Key, Arc<Task>)>,
    ready: Cache,
    recent: Cache,
}

impl Prefetch {
    pub(in crate::meridian) fn new() -> Self {
        let mut senders = Vec::new();
        let threads = if thread::available_parallelism().map_or(1, |n| n.get()) >= 4 { 2 } else { 1 };
        for i in 0..threads {
            let (tx, jobs) = mpsc::sync_channel::<Job>(MAX_PENDING);
            let started = thread::Builder::new().name(format!("veyra-city-{i}")).spawn(move || {
                while let Ok(((id, lod), slot)) = jobs.recv() {
                    if let Some(task) = slot.upgrade() {
                        task.get_or_init(|| SectorUpload::build(id, lod));
                    }
                }
            });
            if started.is_ok() { senders.push(tx); }
        }
        Self {
            senders, cursor: 0, pending: Vec::with_capacity(MAX_PENDING),
            ready: Cache::default(), recent: Cache::default(),
        }
    }

    pub(in crate::meridian) fn room(&self) -> bool {
        !self.senders.is_empty() && self.pending.len() < MAX_PENDING
    }

    pub(in crate::meridian) fn warm_room(&self) -> bool {
        self.room() && self.ready.bytes < READY_BYTES * 3 / 4 && self.ready.entries.len() < 96
    }

    pub(in crate::meridian) fn poll(&mut self) {
        self.pending.retain(|(key, task)| {
            if let Some(mesh) = task.get() {
                self.ready.insert(*key, mesh.clone(), READY_BYTES, 128);
                false
            } else { true }
        });
    }

    pub(in crate::meridian) fn request(&mut self, id: usize, lod: u8) {
        let key = (id, lod);
        if !self.room() || self.pending.iter().any(|&(k, _)| k == key)
            || self.ready.has(key) || self.recent.has(key) { return; }
        let task = Arc::new(Task::new());
        for _ in 0..self.senders.len() {
            let tx = &self.senders[self.cursor];
            self.cursor = (self.cursor + 1) % self.senders.len();
            if tx.try_send((key, Arc::downgrade(&task))).is_ok() {
                self.pending.push((key, task));
                return;
            }
        }
    }

    // Render-thread lookahead may only consume completed jobs. It never waits
    // on OnceLock or starts procedural mesh generation while rendering.
    pub(in crate::meridian) fn try_take(&mut self, id: usize, lod: u8, max_bytes:usize) -> Option<Mesh> {
        let key = (id, lod);
        if self.ready.fits(key,max_bytes){self.ready.take(key)}else if self.recent.fits(key,max_bytes){self.recent.take(key)}else{None}
    }

    pub(in crate::meridian) fn take(&mut self, id: usize, lod: u8) -> Mesh {
        let key = (id, lod);
        if let Some(mesh) = self.ready.take(key).or_else(|| self.recent.take(key)) {
            return mesh;
        }
        if let Some(i) = self.pending.iter().position(|&(k, _)| k == key) {
            // Never wait for the worker queue. Claim a job still in line or
            // reuse the in-flight result for this exact sector and tier.
            let (_, task) = self.pending.swap_remove(i);
            return task.get_or_init(|| SectorUpload::build(id, lod)).clone();
        }
        SectorUpload::build(id, lod)
    }

    pub(in crate::meridian) fn recycle(&mut self, id: usize, lod: u8, mesh: Mesh) {
        if lod != 0 { self.recent.insert((id, lod), mesh, RECENT_BYTES, 24); }
    }

    pub(in crate::meridian) fn clear(&mut self) {
        self.pending.clear();
        self.ready = Cache::default();
        self.recent = Cache::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::indexed::Elements;

    fn indices(v: &Elements) -> Vec<u32> {
        match v {
            Elements::Short(a) => a.iter().map(|&x| x as u32).collect(),
            Elements::Wide(a) => a.clone(),
        }
    }

    #[test]
    fn worker_prepares_exact_mesh_and_reuses_cached_entries() {
        let mut worker = Prefetch::new();
        worker.request(98, 2);
        let start = std::time::Instant::now();
        while worker.ready.entries.is_empty() && start.elapsed().as_secs() < 4 {
            thread::sleep(std::time::Duration::from_millis(2));
            worker.poll();
        }
        assert_eq!(worker.ready.entries.len(), 1);
        let cached = worker.take(98, 2);
        let reference = super::super::prepare(98, 2);
        for (data, original) in [(&cached.opaque, &reference.opaque), (&cached.glass, &reference.glass)] {
            assert_eq!(indices(&data.elements), original.indices);
            assert_eq!(data.vertices.len(), original.vertices.len());
            for (a, b) in data.vertices.iter().zip(&original.vertices) {
                assert_eq!((a.p.map(f32::to_bits),a.n,a.c), (b.p.map(f32::to_bits),b.n,b.c));
            }
        }
        assert_eq!(worker.ready.bytes, 0);
        worker.recycle(98, 2, cached.clone());
        assert!(Arc::ptr_eq(&worker.take(98, 2), &cached));
        assert_eq!(worker.recent.bytes, 0);
        for id in 0..40 { worker.recycle(id, 2, SectorUpload::build(id, 2)); }
        assert!(worker.recent.bytes <= RECENT_BYTES && worker.recent.entries.len() <= 24);
        assert_eq!(worker.recent.bytes, worker.recent.entries.iter().map(|(_,m)| m.bytes()).sum());
    }

    #[test]
    fn pending_claim_is_unique_and_abandoned_jobs_cannot_repopulate_cache() {
        let mut worker = Prefetch::new();
        worker.request(52, 2);
        worker.request(52, 2);
        assert_eq!(worker.pending.len(), 1);
        let task = worker.pending[0].1.clone();
        let taken = worker.take(52, 2);
        assert!(Arc::ptr_eq(task.get().unwrap(), &taken));
        for i in 0..40 { worker.request(i, 0); }
        assert!(worker.pending.len() <= MAX_PENDING);
        worker.clear();
        worker.poll();
        assert!(worker.ready.entries.is_empty() && worker.pending.is_empty());
        worker.senders.clear();
        worker.request(0, 0);
        assert!(worker.pending.is_empty());
        assert!(!worker.take(0, 0).opaque.is_empty());
    }
}
