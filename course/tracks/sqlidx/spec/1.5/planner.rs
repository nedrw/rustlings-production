//! What `sqlidx/1.5-planner` has to be true about.
//!
//! The step's subject is the access path: an equality on the indexed id takes the index, a range on
//! an unindexed column takes the scan, the scan's estimate comes from the histogram, and EXPLAIN
//! says both.

use sqlidx::planner::{Plan, Predicate, estimate_age_at_least, explain, plan};
use sqlidx::stats::analyze;

fn ages() -> sqlidx::stats::ColumnStats {
    analyze(&[Some(10), Some(20), Some(30), Some(40)], 2)
}

#[test]
fn an_equality_on_the_indexed_column_takes_the_index() {
    let chosen = plan(&Predicate::IdEquals(7), &ages(), true);
    assert_eq!(
        chosen,
        Plan::IndexScan {
            key: 7,
            estimated_rows: 1
        }
    );
}

#[test]
fn the_same_equality_without_an_index_falls_back_to_a_scan() {
    let chosen = plan(&Predicate::IdEquals(7), &ages(), false);
    assert_eq!(chosen, Plan::SeqScan { estimated_rows: 4 });
}

#[test]
fn a_range_on_an_unindexed_column_is_a_scan_with_a_histogram_estimate() {
    let chosen = plan(&Predicate::AgeAtLeast(20), &ages(), true);
    assert_eq!(
        chosen,
        Plan::SeqScan { estimated_rows: 2 },
        "4 non-null rows × (40 − 20 + 1) / (40 − 10 + 1) = 2"
    );
    assert_eq!(
        plan(&Predicate::AgeAtLeast(0), &ages(), true),
        Plan::SeqScan { estimated_rows: 4 }
    );
    assert_eq!(
        plan(&Predicate::AgeAtLeast(41), &ages(), true),
        Plan::SeqScan { estimated_rows: 0 }
    );
}

#[test]
fn an_all_null_column_estimates_zero_rows() {
    let stats = analyze(&[None, None, None], 2);
    assert_eq!(estimate_age_at_least(&stats, 10), 0);
    let chosen = plan(&Predicate::AgeAtLeast(10), &stats, true);
    assert_eq!(chosen, Plan::SeqScan { estimated_rows: 0 });
}

#[test]
fn explain_names_the_plan_and_its_estimate() {
    let index = explain(&plan(&Predicate::IdEquals(7), &ages(), true));
    assert!(index.contains("IndexScan"), "{index}");
    assert!(index.contains("id = 7"), "{index}");
    assert!(index.contains("estimated rows=1"), "{index}");

    let scan = explain(&plan(&Predicate::AgeAtLeast(20), &ages(), true));
    assert!(scan.contains("SeqScan"), "{scan}");
    assert!(scan.contains("estimated rows=2"), "{scan}");
}

// Pins given code: the scaffold ships `docs/planner.md`; the step is `Planner`, which the other tests fail on.
#[test]
fn the_design_page_names_the_plan_and_its_limits() {
    let text = std::fs::read_to_string("docs/planner.md")
        .expect("docs/planner.md ships with the step — it is the design page");
    for heading in [
        "## The plan",
        "## Choosing an access path",
        "## What the estimate hides",
    ] {
        assert!(text.contains(heading), "the design page has no `{heading}`");
    }
    for term in [
        "SeqScan",
        "IndexScan",
        "estimated rows",
        "histogram",
        "stale",
        "cost model",
    ] {
        assert!(
            text.contains(term),
            "the design page does not mention `{term}`"
        );
    }
}
