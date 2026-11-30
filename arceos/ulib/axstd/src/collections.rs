//! Heap-allocated collections.
pub use alloc::collections::*;

use alloc::vec::Vec;
use core::borrow::Borrow;
use core::hash::{Hash, Hasher};

/// A hash map using separate chaining and a deterministic FNV-1a hash.
pub struct HashMap<K, V> {
    buckets: Vec<Vec<(K, V)>>,
    len: usize,
}

struct FnvHasher(u64);

impl Hasher for FnvHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= byte as u64;
            self.0 = self.0.wrapping_mul(0x100000001b3);
        }
    }
}

fn bucket_index<Q: Hash + ?Sized>(key: &Q, count: usize) -> usize {
    let mut hasher = FnvHasher(0xcbf29ce484222325);
    key.hash(&mut hasher);
    (hasher.finish() as usize) % count
}

impl<K, V> HashMap<K, V> {
    pub const fn new() -> Self {
        Self { buckets: Vec::new(), len: 0 }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.buckets.iter().flat_map(|bucket| bucket.iter())
            .map(|(key, value)| (key, value))
    }

    pub fn clear(&mut self) {
        for bucket in &mut self.buckets {
            bucket.clear();
        }
        self.len = 0;
    }
}

impl<K: Eq + Hash, V> HashMap<K, V> {
    fn grow(&mut self) {
        let count = self.buckets.len().max(8)
            .checked_mul(2).expect("hash map capacity overflow");
        let mut buckets = Vec::with_capacity(count);
        buckets.resize_with(count, Vec::new);
        for bucket in core::mem::replace(&mut self.buckets, buckets) {
            for (key, value) in bucket {
                let index = bucket_index(&key, count);
                self.buckets[index].push((key, value));
            }
        }
    }

    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        if !self.buckets.is_empty() {
            let index = bucket_index(&key, self.buckets.len());
            for (stored_key, stored_value) in &mut self.buckets[index] {
                if stored_key == &key {
                    return Some(core::mem::replace(stored_value, value));
                }
            }
        }
        if self.len >= self.buckets.len() / 2 {
            self.grow();
        }
        let index = bucket_index(&key, self.buckets.len());
        self.buckets[index].push((key, value));
        self.len += 1;
        None
    }

    pub fn get<Q: Eq + Hash + ?Sized>(&self, key: &Q) -> Option<&V>
    where K: Borrow<Q> {
        if self.buckets.is_empty() {
            return None;
        }
        let index = bucket_index(key, self.buckets.len());
        self.buckets[index].iter()
            .find(|(stored, _)| <K as Borrow<Q>>::borrow(stored) == key)
            .map(|(_, value)| value)
    }

    pub fn contains_key<Q: Eq + Hash + ?Sized>(&self, key: &Q) -> bool
    where K: Borrow<Q> {
        self.get(key).is_some()
    }

    pub fn remove<Q: Eq + Hash + ?Sized>(&mut self, key: &Q) -> Option<V>
    where K: Borrow<Q> {
        if self.buckets.is_empty() {
            return None;
        }
        let index = bucket_index(key, self.buckets.len());
        let bucket = &mut self.buckets[index];
        let position = bucket.iter()
            .position(|(stored, _)| <K as Borrow<Q>>::borrow(stored) == key)?;
        self.len -= 1;
        Some(bucket.swap_remove(position).1)
    }
}

impl<K, V> Default for HashMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}
