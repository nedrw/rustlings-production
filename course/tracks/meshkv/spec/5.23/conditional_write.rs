//! What `meshkv/5.23-conditional-write` has to be true about.
//!
//! The step's subject is the precondition: a create that only creates, a swap that only swaps, and
//! a storage contract that catches a bucket which does neither.

use meshkv::bucket::{Bucket, MemoryBucket, Record, Refusal, verify_storage};

#[test]
fn create_succeeds_once_and_then_refuses() {
    let mut bucket = MemoryBucket::new();
    assert!(bucket.is_empty());
    assert_eq!(bucket.create("k", "one").expect("a fresh key"), 1);
    assert_eq!(
        bucket.read("k"),
        Some(Record {
            value: "one".to_owned(),
            version: 1
        })
    );
    assert_eq!(bucket.create("k", "two"), Err(Refusal::Exists));
    assert_eq!(
        bucket.read("k").expect("still there").value,
        "one",
        "the refused create must not overwrite what was there"
    );
    assert_eq!(bucket.len(), 1);
}

#[test]
fn swap_checks_the_version_it_was_given() {
    let mut bucket = MemoryBucket::new();
    assert_eq!(bucket.swap("missing", 1, "x"), Err(Refusal::Missing));
    let first = bucket.create("k", "one").expect("a fresh key");
    assert_eq!(
        bucket.swap("k", first + 1, "bad"),
        Err(Refusal::Version {
            expected: first + 1,
            actual: first
        })
    );
    let next = bucket.swap("k", first, "two").expect("the current version");
    assert_eq!(next, first + 1);
    let record = bucket.read("k").expect("present");
    assert_eq!(record.value, "two");
    assert_eq!(record.version, next);
    assert_eq!(
        bucket.swap("k", first, "stale"),
        Err(Refusal::Version {
            expected: first,
            actual: next
        })
    );
}

#[test]
fn the_contract_passes_on_a_conditional_bucket() {
    let mut bucket = MemoryBucket::new();
    verify_storage(&mut bucket, "contract").expect("the in-memory bucket keeps its word");
    assert_eq!(bucket.read("contract").expect("written").value, "fourth");
}

#[test]
fn the_contract_refuses_a_bucket_that_overwrites_on_create() {
    // A store whose create is an unconditional put: the second create succeeds, so two nodes could
    // both believe they created the key.
    struct Overwriting;
    impl Bucket for Overwriting {
        fn read(&self, _key: &str) -> Option<Record> {
            None
        }
        fn create(&mut self, _key: &str, _value: &str) -> Result<u64, Refusal> {
            Ok(1)
        }
        fn swap(&mut self, _key: &str, _expected: u64, _value: &str) -> Result<u64, Refusal> {
            Ok(2)
        }
    }
    let error = verify_storage(&mut Overwriting, "contract")
        .expect_err("an unconditional create is refused");
    assert!(error.to_string().contains("write 2"), "{error}");
}

#[test]
fn the_contract_refuses_a_bucket_that_swaps_any_version() {
    // A swap that never compares: the third write reports success at a version that does not exist.
    struct Blind {
        created: bool,
    }
    impl Bucket for Blind {
        fn read(&self, _key: &str) -> Option<Record> {
            None
        }
        fn create(&mut self, _key: &str, _value: &str) -> Result<u64, Refusal> {
            if self.created {
                return Err(Refusal::Exists);
            }
            self.created = true;
            Ok(1)
        }
        fn swap(&mut self, _key: &str, expected: u64, _value: &str) -> Result<u64, Refusal> {
            Ok(expected + 1)
        }
    }
    let error = verify_storage(&mut Blind { created: false }, "contract")
        .expect_err("a swap without a compare is refused");
    assert!(error.to_string().contains("write 3"), "{error}");
}

#[test]
fn the_contract_refuses_a_bucket_that_cannot_write_at_all() {
    struct Empty;
    impl Bucket for Empty {
        fn read(&self, _key: &str) -> Option<Record> {
            None
        }
        fn create(&mut self, _key: &str, _value: &str) -> Result<u64, Refusal> {
            Err(Refusal::Missing)
        }
        fn swap(&mut self, _key: &str, _expected: u64, _value: &str) -> Result<u64, Refusal> {
            Err(Refusal::Missing)
        }
    }
    let error = verify_storage(&mut Empty, "contract")
        .expect_err("a bucket that cannot create a fresh key is refused");
    assert!(error.to_string().contains("write 1"), "{error}");
}
