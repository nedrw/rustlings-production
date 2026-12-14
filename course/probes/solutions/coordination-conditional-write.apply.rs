//! probe = "coordination/conditional-write@apply"
//! title = "A store that keeps its word refuses what it promised to refuse"
//! hint = "A create that overwrites and a swap that skips the version check both look fine until the contract asks for refusal."
//!
//! Step `meshkv/5.23-conditional-write` is the rule a write must satisfy before a shared bucket
//! may accept it: a create that only creates, and a swap that only replaces the version the caller
//! expected. This probe keeps the bucket tiny — one map and two writes — and asks for the storage
//! contract a node runs before it serves.
//!
//! ## What you write
//!
//! [`verify_storage`] — four conditional writes against a [`Store`], exactly two of which must be
//! refused:
//!
//! 1. `create(scratch, "first")` must succeed;
//! 2. `create(scratch, "second")` must fail — a store that overwrites gives two owners;
//! 3. `swap(scratch, wrong_version, "third")` must fail — a swap that does not compare is a put;
//! 4. `swap(scratch, first_version, "fourth")` must succeed, and reading the key back must answer
//!    `fourth` at a new version.
//!
//! ## What the tests ask
//!
//! A working store passes and is left holding `fourth`; a store whose create overwrites is refused
//! at write 2; one whose swap never compares is refused at write 3; one that cannot create is
//! refused at write 1; a store that forgets its own write is refused after write 4; and every
//! refusal names the write it broke.

use std::collections::BTreeMap;

/// One record: the value and the version that wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// What was written.
    pub value: String,
    /// Starts at 1 on create; one more on every accepted swap.
    pub version: u64,
}

/// The conditional writes a store promises.
pub trait Store {
    /// The current record for `key`, if any.
    fn read(&self, key: &str) -> Option<Record>;
    /// Write only when the key is absent.
    fn create(&mut self, key: &str, value: &str) -> Result<u64, ()>;
    /// Write only when the key still holds `expected`.
    fn swap(&mut self, key: &str, expected: u64, value: &str) -> Result<u64, ()>;
}

/// A store that keeps its word. The tests build the bad ones themselves.
pub struct MemoryStore {
    records: BTreeMap<String, Record>,
}

impl MemoryStore {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self {
            records: BTreeMap::new(),
        }
    }
}

impl Store for MemoryStore {
    fn read(&self, key: &str) -> Option<Record> {
        self.records.get(key).cloned()
    }

    fn create(&mut self, key: &str, value: &str) -> Result<u64, ()> {
        if self.records.contains_key(key) {
            return Err(());
        }
        self.records.insert(
            key.to_owned(),
            Record {
                value: value.to_owned(),
                version: 1,
            },
        );
        Ok(1)
    }

    fn swap(&mut self, key: &str, expected: u64, value: &str) -> Result<u64, ()> {
        let Some(current) = self.records.get_mut(key) else {
            return Err(());
        };
        if current.version != expected {
            return Err(());
        }
        current.version += 1;
        current.value = value.to_owned();
        Ok(current.version)
    }
}

/// Run the storage contract: four writes, two of which must be refused.
///
/// The error names the write that broke the contract (`write 1`..`write 4`).
///
/// # Errors
///
/// A `String` naming the write and what the store did instead.
pub fn verify_storage<S: Store>(store: &mut S, scratch: &str) -> Result<(), String> {
    let first = store
        .create(scratch, "first")
        .map_err(|()| "write 1 (create) was refused for a fresh key".to_owned())?;
    if store.create(scratch, "second").is_ok() {
        return Err(
            "write 2 (create again) was accepted: create overwrote a key it already held"
                .to_owned(),
        );
    }
    let wrong = first.saturating_add(1000);
    if store.swap(scratch, wrong, "third").is_ok() {
        return Err(format!(
            "write 3 (swap at version {wrong}) was accepted: swap did not compare the version"
        ));
    }
    let next = store
        .swap(scratch, first, "fourth")
        .map_err(|()| "write 4 (swap at the current version) was refused".to_owned())?;
    let record = store
        .read(scratch)
        .ok_or_else(|| "after write 4 the key it wrote is gone".to_owned())?;
    if record.value != "fourth" || record.version != next || next == first {
        return Err(format!(
            "write 4 left `{}` at version {}, not `fourth` at a new version",
            record.value, record.version
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conditional_store_passes_the_contract() {
        let mut store = MemoryStore::new();
        verify_storage(&mut store, "scratch").expect("the honest store keeps its word");
        let record = store
            .read("scratch")
            .expect("the scratch key is left behind");
        assert_eq!(record.value, "fourth");
        assert_eq!(record.version, 2);
    }

    #[test]
    fn a_create_that_overwrites_is_refused_at_write_2() {
        struct Overwriting;
        impl Store for Overwriting {
            fn read(&self, _key: &str) -> Option<Record> {
                None
            }
            fn create(&mut self, _key: &str, _value: &str) -> Result<u64, ()> {
                Ok(1)
            }
            fn swap(&mut self, _key: &str, expected: u64, _value: &str) -> Result<u64, ()> {
                Ok(expected + 1)
            }
        }
        let error = verify_storage(&mut Overwriting, "scratch")
            .expect_err("an unconditional create is refused");
        assert!(error.contains("write 2"), "{error}");
    }

    #[test]
    fn a_swap_that_never_compares_is_refused_at_write_3() {
        struct Blind {
            created: bool,
        }
        impl Store for Blind {
            fn read(&self, _key: &str) -> Option<Record> {
                None
            }
            fn create(&mut self, _key: &str, _value: &str) -> Result<u64, ()> {
                if self.created {
                    return Err(());
                }
                self.created = true;
                Ok(1)
            }
            fn swap(&mut self, _key: &str, expected: u64, _value: &str) -> Result<u64, ()> {
                Ok(expected + 1)
            }
        }
        let error = verify_storage(&mut Blind { created: false }, "scratch")
            .expect_err("a swap without a compare is refused");
        assert!(error.contains("write 3"), "{error}");
    }

    #[test]
    fn a_store_that_cannot_create_is_refused_at_write_1() {
        struct Empty;
        impl Store for Empty {
            fn read(&self, _key: &str) -> Option<Record> {
                None
            }
            fn create(&mut self, _key: &str, _value: &str) -> Result<u64, ()> {
                Err(())
            }
            fn swap(&mut self, _key: &str, _expected: u64, _value: &str) -> Result<u64, ()> {
                Err(())
            }
        }
        let error = verify_storage(&mut Empty, "scratch")
            .expect_err("a store that cannot write is refused");
        assert!(error.contains("write 1"), "{error}");
    }

    #[test]
    fn a_store_that_forgets_its_write_is_refused_after_write_4() {
        struct Forgetful(MemoryStore);
        impl Store for Forgetful {
            fn read(&self, _key: &str) -> Option<Record> {
                None
            }
            fn create(&mut self, key: &str, value: &str) -> Result<u64, ()> {
                self.0.create(key, value)
            }
            fn swap(&mut self, key: &str, expected: u64, value: &str) -> Result<u64, ()> {
                self.0.swap(key, expected, value)
            }
        }
        let error = verify_storage(&mut Forgetful(MemoryStore::new()), "scratch")
            .expect_err("a store that cannot read its own write is refused");
        assert!(
            error.contains("write 4") || error.contains("after write 4"),
            "{error}"
        );
    }

    #[test]
    fn the_contract_writes_the_scratch_key_twice_and_leaves_it_readable() {
        let mut store = MemoryStore::new();
        verify_storage(&mut store, "probe").expect("the honest store passes");
        let record = store.read("probe").expect("written");
        assert_eq!(
            record.value, "fourth",
            "the last accepted write is the value"
        );
        assert_eq!(record.version, 2, "create is 1 and one swap is one more");
    }
}
