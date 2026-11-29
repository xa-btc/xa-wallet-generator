use serde_json::{json, Value};
use std::{
    io::{self, BufWriter, Write},
    path::Path,
};

/// FNV-1a fingerprints and linear probing mirror wf_matches in filter.cl.
/// Collisions only increase the number of candidates sent for exact verification.
pub struct DeviceIndex {
    table: Vec<u32>,
    used: usize,
    lengths: [bool; 45],
}
impl DeviceIndex {
    pub fn new() -> Self {
        Self {
            table: vec![0; 16],
            used: 0,
            lengths: [false; 45],
        }
    }
    fn place(table: &mut [u32], fingerprint: u32) -> bool {
        let mask = table.len() - 1;
        let mut slot = fingerprint as usize & mask;
        loop {
            match table[slot] {
                0 => {
                    table[slot] = fingerprint;
                    return true;
                }
                n if n == fingerprint => return false,
                _ => slot = (slot + 1) & mask,
            }
        }
    }
    pub fn add(&mut self, chain: &str, word: &str) {
        let payload = if chain == "btc" {
            word.strip_prefix("bc1q").unwrap_or(word)
        } else {
            word
        };
        if payload.is_empty()
            || payload.len() > 44
            || !payload.bytes().all(|c| c.is_ascii_alphanumeric())
        {
            return;
        }
        self.lengths[payload.len()] = true;
        let hash = payload
            .bytes()
            .fold(2166136261u32, |h, c| {
                (h ^ u32::from(if chain == "eth" {
                    c.to_ascii_lowercase()
                } else {
                    c
                }))
                .wrapping_mul(16777619)
            })
            .max(1);
        if Self::place(&mut self.table, hash) {
            self.used += 1;
            if self.used * 2 >= self.table.len() {
                let mut grown = vec![0; self.table.len() * 2];
                for &value in &self.table {
                    if value != 0 {
                        Self::place(&mut grown, value);
                    }
                }
                self.table = grown;
            }
        }
    }
    pub fn finish(self, dir: &Path) -> io::Result<Value> {
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        {
            let mut writer = BufWriter::with_capacity(256 * 1024, file.as_file_mut());
            for value in self.table {
                writer.write_all(&value.to_le_bytes())?;
            }
            writer.flush()?;
        }
        let (_, path) = file.keep()?;
        let lengths: Vec<_> = self
            .lengths
            .iter()
            .enumerate()
            .filter_map(|(n, &on)| on.then_some(n))
            .collect();
        Ok(json!({"exactLookupPath":path,"exactLengths":lengths}))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retained_fingerprints_survive_growth_and_network_normalization() {
        let mut index = DeviceIndex::new();
        for i in 0..50000 {
            index.add("sol", &format!("Wo{i}"));
        }
        let count = index.used;
        index.add("sol", "Wo100");
        assert_eq!(index.used, count);
        index.add("btc", "bc1q44");
        let count = index.used;
        index.add("btc", "44");
        assert_eq!(index.used, count);
        index.add("eth", "Fa");
        let count = index.used;
        index.add("eth", "fa");
        assert_eq!(index.used, count);
        let dir = tempfile::tempdir().unwrap();
        let data = index.finish(dir.path()).unwrap();
        let bytes = std::fs::read(data["exactLookupPath"].as_str().unwrap()).unwrap();
        let table: Vec<_> = bytes
            .chunks_exact(4)
            .map(|v| u32::from_le_bytes(v.try_into().unwrap()))
            .collect();
        for i in 0..50000 {
            let hash = format!("Wo{i}")
                .bytes()
                .fold(2166136261u32, |h, c| (h ^ c as u32).wrapping_mul(16777619))
                .max(1);
            let mut pos = hash as usize & (table.len() - 1);
            while table[pos] != hash {
                assert_ne!(table[pos], 0);
                pos = (pos + 1) & (table.len() - 1);
            }
        }
    }
}
