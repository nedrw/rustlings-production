//! What `meshkv/5.25-fencing` has to be true about.
//!
//! The step's subject is the gate the storage keeps: an epoch older than the highest one accepted
//! is refused, the same epoch may write again, and the design page says the four sections the
//! lease-versus-Raft argument is made of.

use meshkv::fencing::Fence;

const PAGE: &str = "docs/lease.md";

/// The headings the page must have, in this order.
const HEADINGS: [&str; 4] = [
    "## The lease",
    "## Fencing",
    "## Lease or Raft",
    "## When it is not enough",
];

/// The words the comparison relies on: without them the page is not making the argument.
const TERMS: [&str; 6] = [
    "conditional write",
    "compare-and-swap",
    "fencing token",
    "split brain",
    "Raft",
    "epoch",
];

fn page() -> String {
    std::fs::read_to_string(PAGE)
        .expect("docs/lease.md ships with the step — it is the design page")
}

#[test]
fn a_fence_accepts_growing_epochs_and_refuses_older_ones() {
    let mut fence = Fence::new();
    assert_eq!(fence.highest(), 0);
    fence.accept(1).expect("the first epoch");
    assert_eq!(fence.highest(), 1);
    fence
        .accept(1)
        .expect("the same owner writing twice in one lease");
    fence.accept(3).expect("a newer lease");
    assert_eq!(fence.highest(), 3);
    let error = fence.accept(2).expect_err("an older epoch is stale");
    let message = error.to_string();
    assert!(
        message.contains('2') && message.contains('3'),
        "a refusal names the epoch offered and the one already held: {message}"
    );
    assert_eq!(fence.highest(), 3, "a refused write changes nothing");
}

#[test]
fn epoch_zero_has_no_lease_behind_it() {
    let mut fence = Fence::new();
    let error = fence.accept(0).expect_err("epoch 0 is not a lease");
    assert!(error.to_string().contains("epoch 0"), "{error}");
    assert_eq!(fence.highest(), 0);
}

#[test]
fn an_accepted_epoch_is_remembered_in_order() {
    let mut fence = Fence::new();
    for epoch in 1..=5 {
        fence.accept(epoch).expect("a growing epoch");
        assert_eq!(fence.highest(), epoch);
    }
    for stale in 1..5 {
        assert!(
            fence.accept(stale).is_err(),
            "epoch {stale} is older than 5"
        );
    }
    assert_eq!(fence.highest(), 5);
}

// Pins given code: the scaffold ships `docs/lease.md`; the step is `Fence`, which the other tests fail on.
#[test]
fn the_design_page_names_the_sections_in_order() {
    let text = page();
    let mut last = 0;
    for heading in HEADINGS {
        let Some(found) = text.find(heading) else {
            panic!("the design page does not have `{heading}`");
        };
        assert!(
            found >= last,
            "`{heading}` is out of order in the design page"
        );
        last = found;
    }
}

// Pins given code: the scaffold ships `docs/lease.md`; the step is `Fence`, which the other tests fail on.
#[test]
fn the_design_page_carries_the_terms_the_argument_needs() {
    let text = page();
    for term in TERMS {
        assert!(
            text.contains(term),
            "the design page does not mention `{term}` — the comparison is incomplete without it"
        );
    }
}

// Pins given code: the scaffold ships `docs/lease.md`; the step is `Fence`, which the other tests fail on.
#[test]
fn the_design_page_names_both_coordination_sides() {
    let text = page();
    assert!(text.contains("## Lease or Raft"));
    assert!(
        text.contains("Neither is a universal answer"),
        "the page has to say what the lease is *not* better at"
    );
}
