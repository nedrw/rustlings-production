//! What `repl/1.7-failover-drill` has to be true about.

use repl::commit::{Mode, commit};
use repl::drill::run;
use repl::promote::{Fence, FenceError, Promotion};
use repl::replica::Replica;
use repl::{Op, Wal};

fn put(key: &str, value: &str) -> Op {
    Op::Put {
        key: key.to_owned(),
        value: value.to_owned(),
    }
}

#[test]
fn a_sync_acked_write_survives_and_the_async_tail_is_lost() {
    let mut wal = Wal::new();
    let mut replicas = [Replica::new()];
    commit(&mut wal, &mut replicas, put("a", "1"), Mode::Sync).expect("sync");
    commit(&mut wal, &mut replicas, put("b", "2"), Mode::Sync).expect("sync");
    commit(&mut wal, &mut replicas, put("c", "3"), Mode::Async).expect("async");
    let mut fence = Fence::new();
    fence.admit(1).expect("the old epoch was admitted");

    let report = run(&wal, &replicas, 1, &mut fence).expect("there is a replica to promote");
    assert_eq!(
        report.promotion,
        Promotion {
            epoch: 2,
            lsn: 2,
            lost: 1,
            source: 0,
        }
    );
    assert_eq!(report.kept, 2);
    assert_eq!(report.lost, 1);
    assert!(report.stale_write_refused);
    assert!(report.diverged);
    assert_eq!(report.resynced_lsn, 2);
    assert_eq!(fence.epoch(), 2);
    assert_eq!(
        fence.admit(1),
        Err(FenceError::Stale {
            offered: 1,
            current: 2,
        })
    );
    assert_eq!(fence.admit(2), Ok(()));
}

#[test]
fn a_fully_replicated_primary_loses_nothing_and_the_old_primary_is_up_to_date() {
    let mut wal = Wal::new();
    let mut replicas = [Replica::new()];
    commit(&mut wal, &mut replicas, put("a", "1"), Mode::Sync).expect("sync");
    commit(&mut wal, &mut replicas, put("b", "2"), Mode::Sync).expect("sync");
    let mut fence = Fence::new();

    let report = run(&wal, &replicas, 4, &mut fence).expect("there is a replica to promote");
    assert_eq!(report.promotion.epoch, 5);
    assert_eq!(report.promotion.lsn, 2);
    assert_eq!(report.kept, 2);
    assert_eq!(report.lost, 0);
    assert!(report.stale_write_refused);
    assert!(!report.diverged);
    assert_eq!(report.resynced_lsn, 2);
}

#[test]
fn the_most_advanced_replica_is_promoted() {
    let mut wal = Wal::new();
    wal.append(put("a", "1"));
    wal.append(put("b", "2"));
    wal.append(put("c", "3"));
    let mut lagging = Replica::new();
    lagging.apply_through(&wal, 1);
    let mut advanced = Replica::new();
    advanced.apply_through(&wal, 3);
    let mut middle = Replica::new();
    middle.apply_through(&wal, 2);
    let mut fence = Fence::new();

    let report =
        run(&wal, &[lagging, advanced, middle], 1, &mut fence).expect("there is a replica");
    assert_eq!(report.promotion.source, 1);
    assert_eq!(report.promotion.lsn, 3);
    assert_eq!(report.kept, 3);
    assert_eq!(report.lost, 0);
    assert!(!report.diverged);
    assert_eq!(report.resynced_lsn, 3);
}

#[test]
fn an_empty_replica_set_cannot_promote() {
    let mut wal = Wal::new();
    wal.append(put("a", "1"));
    let mut fence = Fence::new();
    assert_eq!(run(&wal, &[], 1, &mut fence), None);
    assert_eq!(fence.epoch(), 0);
}

#[test]
fn the_design_page_names_the_durability_window_and_the_fence() {
    let text = std::fs::read_to_string("docs/failover.md")
        .expect("docs/failover.md ships with the step — it is the design page");
    for heading in [
        "## The durability window",
        "## Choosing a candidate",
        "## Fencing the old primary",
        "## What the drill proves",
    ] {
        assert!(text.contains(heading), "the design page has no `{heading}`");
    }
    for term in [
        "synchronous",
        "asynchronous",
        "RPO",
        "RTO",
        "epoch",
        "fencing token",
        "split brain",
        "data loss",
    ] {
        assert!(
            text.contains(term),
            "the design page does not mention `{term}`"
        );
    }
}

#[test]
fn the_runbook_page_names_the_drill_and_the_checks() {
    let text = std::fs::read_to_string("docs/runbook.md")
        .expect("docs/runbook.md ships with the step — it is the runbook");
    for heading in ["## The drill", "## What to check", "## When not to promote"] {
        assert!(text.contains(heading), "the runbook has no `{heading}`");
    }
    for term in [
        "failover",
        "promotion",
        "resync",
        "runbook",
        "sync",
        "async",
        "epoch",
    ] {
        assert!(text.contains(term), "the runbook does not mention `{term}`");
    }
}
