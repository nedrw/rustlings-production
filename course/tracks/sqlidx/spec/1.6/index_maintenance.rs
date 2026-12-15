//! What `sqlidx/1.6-index-maintenance` has to be true about.
//!
//! The step's subject is the index that stopped matching the table: an audit that names missing and
//! dangling keys, a rebuild that clears both, and a plan drift that says the access path changed.

use sqlidx::maintenance::{audit, plan_drift, rebuild};
use sqlidx::planner::{Plan, Predicate, plan};
use sqlidx::stats::analyze;
use sqlidx::{Heap, Row};

fn row(id: u64) -> Row {
    Row {
        id,
        name: Some(format!("row-{id}")),
        age: Some(20),
    }
}

fn heap() -> Heap {
    let mut heap = Heap::new();
    for id in 1..=5 {
        heap.insert(row(id));
    }
    heap
}

#[test]
fn a_rebuilt_index_audits_clean() {
    let heap = heap();
    let index = rebuild(&heap);
    let report = audit(&heap, &index);
    assert!(report.is_clean(), "{report:?}");
    assert!(report.missing.is_empty());
    assert!(report.dangling.is_empty());
    assert_eq!(index.len(), 5);
}

#[test]
fn a_missing_entry_is_reported_in_order() {
    let heap = heap();
    let mut index = rebuild(&heap);
    index.remove(3);
    index.remove(1);
    let report = audit(&heap, &index);
    assert_eq!(report.missing, vec![1, 3]);
    assert!(report.dangling.is_empty());
    assert!(!report.is_clean());
}

#[test]
fn a_dangling_key_is_reported_and_rebuild_removes_it() {
    let heap = heap();
    let mut index = rebuild(&heap);
    index.insert(99, 99);
    let report = audit(&heap, &index);
    assert_eq!(report.dangling, vec![99]);
    assert!(report.missing.is_empty());

    let fresh = rebuild(&heap);
    assert!(audit(&heap, &fresh).is_clean());
    assert_eq!(fresh.get(99), None);
    assert_eq!(fresh.get(3), Some(3));
}

#[test]
fn a_plan_drift_is_a_change_of_plan_kind() {
    let stats = analyze(&[Some(20); 5], 2);
    let before = plan(&Predicate::IdEquals(7), &stats, true);
    let after = plan(&Predicate::IdEquals(7), &stats, false);
    assert!(
        plan_drift(&before, &after),
        "IndexScan to SeqScan is a drift"
    );
    assert!(plan_drift(&after, &before));
    assert!(!plan_drift(&before, &before));
    let scan_a = Plan::SeqScan { estimated_rows: 5 };
    let scan_b = Plan::SeqScan { estimated_rows: 9 };
    assert!(
        !plan_drift(&scan_a, &scan_b),
        "the same plan kind with a new estimate is not a drift"
    );
}

// Pins given code: the scaffold ships `docs/maintenance.md`; the step is `Maintenance`, which the other tests fail on.
#[test]
fn the_runbook_page_names_the_audit_and_its_signals() {
    let text = std::fs::read_to_string("docs/maintenance.md")
        .expect("docs/maintenance.md ships with the step — it is the runbook");
    for heading in ["## The audit", "## The runbook", "## What to watch"] {
        assert!(text.contains(heading), "the runbook has no `{heading}`");
    }
    for term in ["rebuild", "stale", "plan drift", "dangling"] {
        assert!(text.contains(term), "the runbook does not mention `{term}`");
    }
}
