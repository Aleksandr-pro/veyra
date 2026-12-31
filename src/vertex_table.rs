//! Deduplication for procedural meshes. A slot stores only a vertex index.
//! The output vertex array is also the key store, scoped to the current tile.
use crate::mesh::Vertex;

#[derive(Clone, Copy, Eq, PartialEq, Hash, Debug)]
pub(crate) struct Key([u32; 5]);

#[inline]
pub(crate) fn key(v: Vertex) -> Key {
    Key([
        v.p[0].to_bits(),
        v.p[1].to_bits(),
        v.p[2].to_bits(),
        u32::from_ne_bytes(v.n.map(|x| x as u8)),
        u32::from_ne_bytes(v.c),
    ])
}

impl Key {
    #[inline]
    fn hash(self) -> usize {
        // Generated vertices often share one coordinate, paint or normal.
        // Mix every word. All hits are still checked for full bit equality.
        let [x, y, z, n, c] = self.0;
        let a = (x as u64 | (y as u64) << 32).wrapping_mul(0x9e3779b185ebca87);
        let b = (z as u64 | (n as u64) << 32).wrapping_mul(0xc2b2ae3d27d4eb4f);
        let h = (a.rotate_left(21) ^ b.rotate_right(17) ^ c as u64)
            .wrapping_mul(0x165667b19e3779f9);
        (h ^ (h >> 32)) as usize
    }
}

const EMPTY: u32 = u32::MAX;

pub(crate) struct VertexTable {
    slots: Vec<u32>,
    used: usize,
}

impl VertexTable {
    pub(crate) fn new(expected: usize) -> Self {
        // Most tiles contain 30–55% unique vertices. Allow for less reuse
        // by growing at 75% occupancy, including on irregular fine meshes.
        let size = if expected == 0 { 0 } else { expected.max(16).next_power_of_two() };
        Self { slots: vec![EMPTY; size], used: 0 }
    }

    fn grow(&mut self, vertices: &[Vertex]) {
        let new_len = (self.slots.len() * 2).max(16);
        let mut next = vec![EMPTY; new_len];
        for &id in &self.slots {
            if id == EMPTY { continue; }
            let mut slot = key(vertices[id as usize]).hash() & (new_len - 1);
            while next[slot] != EMPTY {
                slot = (slot + 1) & (new_len - 1);
            }
            next[slot] = id;
        }
        self.slots = next;
    }

    #[inline]
    pub(crate) fn intern(&mut self, vertices: &mut Vec<Vertex>, vertex: Vertex) -> u32 {
        if self.used * 4 >= self.slots.len() * 3 {
            self.grow(vertices);
        }
        let k = key(vertex);
        let mask = self.slots.len() - 1;
        let mut slot = k.hash() & mask;
        loop {
            let id = self.slots[slot];
            if id == EMPTY {
                assert!(vertices.len() < EMPTY as usize);
                let id = vertices.len() as u32;
                vertices.push(vertex);
                self.slots[slot] = id;
                self.used += 1;
                return id;
            }
            if key(vertices[id as usize]) == k {
                return id;
            }
            slot = (slot + 1) & mask;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn growing_table_matches_reference_through_collisions_and_tile_resets() {
        let mut vertices = Vec::new();
        let mut expected = Vec::new();
        for seed in [0, 1, 19, 4097] {
            let mut table = VertexTable::new(seed);
            let mut reference = std::collections::HashMap::new();
            for i in 0..30_000u32 {
                let j = (i * 311) % 6151;
                let vertex = Vertex {
                    p: [f32::from_bits((j & 1) << 31), (j / 3) as f32, 2.0],
                    n: [0, 127, -65, (j % 3) as i8],
                    c: (j % 13).to_le_bytes(),
                };
                let id = *reference.entry(key(vertex)).or_insert_with(|| {
                    expected.push(key(vertex));
                    (expected.len() - 1) as u32
                });
                assert_eq!(table.intern(&mut vertices, vertex), id);
            }
        }
        assert!(expected.into_iter().eq(vertices.into_iter().map(key)));
    }

    #[test]
    fn signed_zero_normals_and_material_bits_are_preserved() {
        let mut table = VertexTable::new(0);
        let mut out = Vec::new();
        let v = Vertex { p: [0.; 3], n: [0; 4], c: [0; 4] };
        let mut modified = [v; 4];
        modified[1].p[0] = -0.;
        modified[2].n[3] = -1;
        modified[3].c[3] = 255;
        for _ in 0..2 {
            for (i, vertex) in modified.into_iter().enumerate() {
                assert_eq!(table.intern(&mut out, vertex) as usize, i);
            }
        }
    }
}
