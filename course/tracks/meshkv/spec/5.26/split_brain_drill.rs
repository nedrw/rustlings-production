//! What `meshkv/5.26-split-brain-drill` has to be true about.
//!
//! The step's subject is the pause the lease cannot see coming: the lease expires while the owner
//! is stopped, another node takes over with a higher epoch, and the old owner's delayed write is
//! refused by the fence. The cases replay that script and the runbook page that names it.

use meshkv::cluster::NodeId;
use meshkv::lease_drill::{Move, replay};

fn node(text: &str) -> NodeId {
    NodeId::parse(text).expect("a valid name")
}

fn acquire(actor: &str, now: u64, ttl: u64) -> Move {
    Move::Acquire {
        actor: node(actor),
        now,
        ttl,
    }
}

fn renew(actor: &str, now: u64, ttl: u64) -> Move {
    Move::Renew {
        actor: node(actor),
        now,
        ttl,
    }
}

fn write(actor: &str, epoch: u64, value: &str) -> Move {
    Move::Write {
        actor: node(actor),
        epoch,
        key: "data".to_owned(),
        value: value.to_owned(),
    }
}

#[test]
fn a_paused_owner_wakes_after_a_takeover_and_is_refused() {
    let script = vec![
        acquire("n1", 0, 10),    // epoch 1 until 10
        write("n1", 1, "one"),   // accepted
        write("n1", 1, "one-b"), // accepted: same epoch, same owner
        acquire("n2", 10, 10),   // n1 paused; lease expired at 10, n2 owns epoch 2
        write("n2", 2, "two"),   // accepted, and raises the store's fence to 2
        write("n1", 1, "stale"), // n1 wakes with the old epoch: refused
    ];
    let report = replay(&script).expect("a replay");
    assert_eq!(report.accepted, 3);
    assert_eq!(report.refused, 1);
    assert!(report.caught_stale());
    let accepted = report.lines.get(4).expect("one line per move");
    assert!(
        accepted.contains("epoch 2") && accepted.contains("accepted"),
        "{accepted}"
    );
    let stale = report.lines.get(5).expect("one line per move");
    assert!(
        stale.contains("epoch 1") && stale.contains("refused") && stale.contains("stale"),
        "{stale}"
    );
}

#[test]
fn a_stale_write_seen_before_any_newer_one_has_nothing_to_compare_against() {
    // The fence remembers epochs it has *accepted*: an old owner's delayed write that reaches the
    // store before the new owner has written once is accepted. That is why the new owner writes
    // (or bumps the fence) before serving — the trap in the brief.
    let script = vec![
        acquire("n1", 0, 5),
        acquire("n2", 6, 5), // takeover: epoch 2, but the store has not heard of it yet
        write("n1", 1, "late"),
    ];
    let report = replay(&script).expect("a replay");
    assert_eq!(report.accepted, 1);
    assert_eq!(report.refused, 0);
}

#[test]
fn the_same_script_is_the_same_report() {
    let script = vec![
        acquire("n1", 0, 5),
        acquire("n2", 6, 5),
        write("n1", 1, "x"),
        write("n2", 2, "y"),
    ];
    assert_eq!(
        replay(&script).expect("a replay"),
        replay(&script).expect("a replay")
    );
}

#[test]
fn a_busy_lease_refuses_a_second_owner_and_names_the_first() {
    let script = vec![acquire("n1", 0, 10), acquire("n2", 5, 10)];
    let report = replay(&script).expect("a replay");
    assert_eq!(report.accepted, 0);
    assert_eq!(report.refused, 0);
    let line = report.lines.get(1).expect("one line per move");
    assert!(
        line.contains("n2") && line.contains("n1") && line.contains("refused"),
        "{line}"
    );
}

#[test]
fn a_renewal_keeps_the_epoch_and_a_late_renewal_loses_it() {
    let script = vec![
        acquire("n1", 0, 5),
        renew("n1", 4, 5),   // renewed until 9, epoch still 1
        acquire("n2", 9, 5), // at 9 the lease is expired; n2 takes epoch 2
        renew("n1", 10, 5),  // n1 wakes and tries to renew: it is not the owner
    ];
    let report = replay(&script).expect("a replay");
    let renewed = report.lines.get(1).expect("line");
    assert!(renewed.contains("renewed epoch 1 until 9"), "{renewed}");
    let lost = report.lines.get(3).expect("line");
    assert!(
        lost.contains("n1") && lost.contains("lost the lease") && lost.contains("n2"),
        "{lost}"
    );
}

#[test]
fn an_empty_script_reports_nothing() {
    let report = replay(&[]).expect("a replay");
    assert_eq!((report.accepted, report.refused), (0, 0));
    assert!(report.lines.is_empty());
    assert!(!report.caught_stale());
}

// Pins given code: the scaffold ships `docs/lease-drill.md`; the step is `replay`, which the other tests fail on.
#[test]
fn the_runbook_page_names_the_scenario_and_its_signals() {
    let text = std::fs::read_to_string("docs/lease-drill.md")
        .expect("docs/lease-drill.md ships with the step — it is the runbook");
    for needle in [
        "## The scenario",
        "## The runbook",
        "## What the report tells you",
    ] {
        assert!(
            text.contains(needle),
            "the runbook does not have `{needle}`"
        );
    }
    for term in ["epoch", "fencing token", "stale", "lease"] {
        assert!(text.contains(term), "the runbook does not mention `{term}`");
    }
}
