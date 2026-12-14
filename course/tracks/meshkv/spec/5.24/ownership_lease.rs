//! What `meshkv/5.24-ownership-lease` has to be true about.
//!
//! The step's subject is one owner at a time: an acquire creates epoch 1 or takes over an expired
//! lease with the next epoch, a live lease is busy for everybody else, and a renewal belongs to the
//! owner and to the window before expiry.

use meshkv::bucket::{Bucket, MemoryBucket};
use meshkv::cluster::NodeId;
use meshkv::lease::{Acquired, Lease, Lost, Renewal, acquire, current, renew};

const KEY: &str = "meshkv/test-lease";

fn node(text: &str) -> NodeId {
    NodeId::parse(text).expect("a valid name")
}

#[test]
fn a_lease_renders_and_parses() {
    let lease = Lease::new(node("n1"), 3, 15);
    assert_eq!(lease.render(), "n1|3|15");
    assert_eq!(Lease::parse("n1|3|15").expect("a lease"), lease);
    for bad in [
        "",
        "n1|3",
        "n1|3|15|x",
        "n1|x|15",
        "n1|3|x",
        "n1|0|15",
        "n 1|1|2",
    ] {
        assert!(Lease::parse(bad).is_err(), "`{bad}` is not a lease");
    }
}

#[test]
fn the_first_acquire_creates_epoch_one() {
    let mut bucket = MemoryBucket::new();
    let answer = acquire(&mut bucket, KEY, &node("n1"), 100, 30).expect("an acquire");
    let Acquired::Owned(lease) = answer else {
        panic!("a free key must be acquired, got {answer:?}");
    };
    assert_eq!(lease.owner, node("n1"));
    assert_eq!(lease.epoch, 1);
    assert_eq!(lease.expires_at, 130);
    assert_eq!(current(&bucket, KEY).expect("parse").as_ref(), Some(&lease));
}

#[test]
fn a_live_lease_is_busy_for_another_owner_and_idempotent_for_its_own() {
    let mut bucket = MemoryBucket::new();
    acquire(&mut bucket, KEY, &node("n1"), 100, 30).expect("acquire");
    let answer = acquire(&mut bucket, KEY, &node("n2"), 120, 30).expect("the ask is not an error");
    assert_eq!(
        answer,
        Acquired::Busy {
            owner: node("n1"),
            expires_at: 130
        }
    );

    // The owner asking again still owns the same epoch and the same deadline: it did not earn a
    // new epoch by asking twice.
    let answer = acquire(&mut bucket, KEY, &node("n1"), 125, 30).expect("re-acquire");
    let Acquired::Owned(lease) = answer else {
        panic!("the owner must still own the lease, got {answer:?}");
    };
    assert_eq!(lease.epoch, 1);
    assert_eq!(lease.expires_at, 130);
}

#[test]
fn an_expired_lease_is_taken_over_at_the_next_epoch() {
    let mut bucket = MemoryBucket::new();
    acquire(&mut bucket, KEY, &node("n1"), 0, 10).expect("acquire");
    // The expiry second is exclusive: at now == expires_at the lease is no longer valid.
    let answer = acquire(&mut bucket, KEY, &node("n2"), 10, 10).expect("a takeover");
    let Acquired::Owned(lease) = answer else {
        panic!("the lease expired at 10 and must be takeable, got {answer:?}");
    };
    assert_eq!(lease.owner, node("n2"));
    assert_eq!(lease.epoch, 2);
    assert_eq!(lease.expires_at, 20);
}

#[test]
fn only_the_owner_and_only_before_expiry_can_renew() {
    let mut bucket = MemoryBucket::new();
    assert_eq!(
        renew(&mut bucket, KEY, &node("n1"), 0, 10).expect("renew"),
        Renewal::Lost(Lost::Missing)
    );
    acquire(&mut bucket, KEY, &node("n1"), 0, 10).expect("acquire");

    let answer = renew(&mut bucket, KEY, &node("n2"), 5, 10).expect("renew");
    assert_eq!(answer, Renewal::Lost(Lost::NotOwner { owner: node("n1") }));

    let answer = renew(&mut bucket, KEY, &node("n1"), 5, 10).expect("renew");
    let Renewal::Renewed(lease) = answer else {
        panic!("the owner must be able to renew, got {answer:?}");
    };
    assert_eq!(lease.epoch, 1, "a renewal keeps the epoch");
    assert_eq!(lease.expires_at, 15);

    let answer = renew(&mut bucket, KEY, &node("n1"), 15, 10).expect("renew");
    assert_eq!(answer, Renewal::Lost(Lost::Expired { expires_at: 15 }));
}

#[test]
fn a_paused_owner_cannot_renew_after_another_took_over() {
    let mut bucket = MemoryBucket::new();
    acquire(&mut bucket, KEY, &node("n1"), 0, 10).expect("acquire");
    acquire(&mut bucket, KEY, &node("n2"), 10, 10).expect("takeover");
    let answer = renew(&mut bucket, KEY, &node("n1"), 11, 10).expect("renew");
    assert_eq!(answer, Renewal::Lost(Lost::NotOwner { owner: node("n2") }));
}

#[test]
fn a_corrupt_record_is_an_error_not_a_lease() {
    let mut bucket = MemoryBucket::new();
    bucket.create(KEY, "not a lease").expect("create");
    assert!(current(&bucket, KEY).is_err());
    assert!(acquire(&mut bucket, KEY, &node("n2"), 100, 10).is_err());
}
