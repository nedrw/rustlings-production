//! probe = "coordination/ownership-lease@apply"
//! title = "One owner at a time, and the epoch only moves on a takeover"
//! hint = "A live lease is busy for everybody else and idle for its own owner; the expiry second is already expired, and a takeover bumps the epoch."
//!
//! Step `meshkv/5.24-ownership-lease` builds ownership out of `5.23`'s conditional bucket: a
//! record `owner|epoch|expires_at` and one rule for who may take it. This probe keeps the bucket
//! tiny — one map — and asks only for [`acquire`], the half that decides who owns the key.
//!
//! ## What you write
//!
//! [`acquire`] — take the lease in `key` for `owner` at clock `now`, for `ttl` seconds:
//!
//! * no record: `create` the lease `owner|1|now+ttl` and answer `Owned`;
//! * a live record (`now < expires_at`) held by someone else: answer `Busy` with the owner and
//!   the deadline, and write nothing;
//! * a live record held by this owner: answer the same lease — asking twice does not earn a new
//!   epoch;
//! * an expired record (`now >= expires_at`): `swap` it at its version for
//!   `owner|epoch+1|now+ttl` and answer `Owned`;
//! * a malformed record or a refused conditional write: answer `Err`.
//!
//! ## What the tests ask
//!
//! A free key is acquired at epoch 1; a live lease is busy for another owner and untouched; the
//! owner asking again gets the same lease; the expiry second is exclusive; each takeover bumps the
//! epoch; a corrupt record is refused; and a refused swap is an error rather than a silent answer.

use std::collections::BTreeMap;

/// One record: the stored value and the version that wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// What was written.
    pub value: String,
    /// 1 on create; one more on every accepted swap.
    pub version: u64,
}

/// The lease record as a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lease {
    /// The node that holds it.
    pub owner: String,
    /// Grows every time the lease changes hands.
    pub epoch: u64,
    /// The first second at which it is no longer valid.
    pub expires_at: u64,
}

/// What came of asking for the lease.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Acquired {
    /// The caller now holds the lease.
    Owned(Lease),
    /// Another owner holds it and it has not expired.
    Busy {
        /// The current owner.
        owner: String,
        /// When its lease expires.
        expires_at: u64,
    },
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

/// Take the lease in `key` for `owner` at `now`, for `ttl` seconds.
///
/// # Errors
///
/// A `String` when the stored record is not a lease or a conditional write is refused.
pub fn acquire<S: Store>(
    store: &mut S,
    key: &str,
    owner: &str,
    now: u64,
    ttl: u64,
) -> Result<Acquired, String> {
    let Some(record) = store.read(key) else {
        let lease = Lease {
            owner: owner.to_owned(),
            epoch: 1,
            expires_at: now.saturating_add(ttl),
        };
        let value = format!("{}|{}|{}", lease.owner, lease.epoch, lease.expires_at);
        store
            .create(key, &value)
            .map_err(|()| "the create for a free lease was refused".to_owned())?;
        return Ok(Acquired::Owned(lease));
    };
    let parts: Vec<&str> = record.value.split('|').collect();
    let [stored_owner, epoch, expires_at] = parts.as_slice() else {
        return Err(format!("`{}` is not a lease", record.value));
    };
    let stored_owner = (*stored_owner).to_owned();
    let epoch: u64 = epoch
        .parse()
        .map_err(|_| format!("`{}` has no epoch", record.value))?;
    let expires_at: u64 = expires_at
        .parse()
        .map_err(|_| format!("`{}` has no expiry", record.value))?;
    if epoch == 0 {
        return Err(format!("`{}` has epoch 0", record.value));
    }
    if now < expires_at {
        if stored_owner == owner {
            return Ok(Acquired::Owned(Lease {
                owner: stored_owner,
                epoch,
                expires_at,
            }));
        }
        return Ok(Acquired::Busy {
            owner: stored_owner,
            expires_at,
        });
    }
    let next = Lease {
        owner: owner.to_owned(),
        epoch: epoch.saturating_add(1),
        expires_at: now.saturating_add(ttl),
    };
    let value = format!("{}|{}|{}", next.owner, next.epoch, next.expires_at);
    store
        .swap(key, record.version, &value)
        .map_err(|()| "the swap for an expired lease was refused".to_owned())?;
    Ok(Acquired::Owned(next))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_free_key_is_acquired_at_epoch_one() {
        let mut store = MemoryStore::new();
        let answer = acquire(&mut store, "lease", "n1", 100, 30).expect("acquire");
        assert_eq!(
            answer,
            Acquired::Owned(Lease {
                owner: "n1".to_owned(),
                epoch: 1,
                expires_at: 130,
            })
        );
        let record = store.read("lease").expect("the lease is stored");
        assert_eq!(record.value, "n1|1|130");
    }

    #[test]
    fn a_live_lease_is_busy_for_another_owner_and_untouched() {
        let mut store = MemoryStore::new();
        acquire(&mut store, "lease", "n1", 100, 30).expect("acquire");
        let before = store.read("lease");
        let answer = acquire(&mut store, "lease", "n2", 120, 30).expect("ask");
        assert_eq!(
            answer,
            Acquired::Busy {
                owner: "n1".to_owned(),
                expires_at: 130,
            }
        );
        assert_eq!(store.read("lease"), before, "a busy answer must not write");
    }

    #[test]
    fn the_owner_asking_again_gets_the_same_lease() {
        let mut store = MemoryStore::new();
        let first = acquire(&mut store, "lease", "n1", 100, 30).expect("acquire");
        let second = acquire(&mut store, "lease", "n1", 125, 30).expect("re-acquire");
        assert_eq!(
            second, first,
            "asking twice must not bump the epoch or the deadline"
        );
    }

    #[test]
    fn the_expiry_second_is_exclusive() {
        let mut store = MemoryStore::new();
        acquire(&mut store, "lease", "n1", 0, 10).expect("acquire");
        let answer = acquire(&mut store, "lease", "n2", 10, 10).expect("takeover");
        assert_eq!(
            answer,
            Acquired::Owned(Lease {
                owner: "n2".to_owned(),
                epoch: 2,
                expires_at: 20,
            }),
            "at now == expires_at the lease is already over"
        );
    }

    #[test]
    fn every_takeover_bumps_the_epoch() {
        let mut store = MemoryStore::new();
        let one = acquire(&mut store, "lease", "n1", 0, 5).expect("acquire");
        let two = acquire(&mut store, "lease", "n2", 5, 5).expect("takeover");
        let three = acquire(&mut store, "lease", "n1", 10, 5).expect("takeover");
        let epochs: Vec<u64> = [one, two, three]
            .iter()
            .map(|answer| match answer {
                Acquired::Owned(lease) => lease.epoch,
                other => panic!("expected ownership, got {other:?}"),
            })
            .collect();
        assert_eq!(epochs, [1, 2, 3]);
    }

    #[test]
    fn a_corrupt_record_is_an_error_not_a_lease() {
        let mut store = MemoryStore::new();
        store.create("lease", "junk").expect("create");
        let error = acquire(&mut store, "lease", "n2", 100, 10).expect_err("junk is not a lease");
        assert!(error.contains("junk"), "{error}");
    }

    #[test]
    fn a_refused_swap_is_an_error_not_a_silent_answer() {
        struct Racing(MemoryStore);
        impl Store for Racing {
            fn read(&self, key: &str) -> Option<Record> {
                self.0.read(key)
            }
            fn create(&mut self, key: &str, value: &str) -> Result<u64, ()> {
                self.0.create(key, value)
            }
            fn swap(&mut self, _key: &str, _expected: u64, _value: &str) -> Result<u64, ()> {
                Err(())
            }
        }
        let mut store = Racing(MemoryStore::new());
        acquire(&mut store, "lease", "n1", 0, 5).expect("acquire");
        let error = acquire(&mut store, "lease", "n2", 5, 5).expect_err("the swap was refused");
        assert!(error.contains("swap"), "{error}");
    }
}
