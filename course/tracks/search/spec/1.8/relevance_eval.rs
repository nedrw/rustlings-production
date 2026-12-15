//! What `search/1.8-relevance-eval` has to be true about.

use std::collections::{BTreeMap, BTreeSet};

use search::eval::{evaluate, mrr, ndcg_at_k, precision_at_k};

fn relevant(docs: &[u64]) -> BTreeSet<u64> {
    docs.iter().copied().collect()
}

fn grades(pairs: &[(u64, u32)]) -> BTreeMap<u64, u32> {
    pairs.iter().copied().collect()
}

#[test]
fn precision_at_k_divides_hits_by_k() {
    let ranked = [1, 2, 3, 4];
    let relevant = relevant(&[2, 4]);
    assert!((precision_at_k(&ranked, &relevant, 1) - 0.0).abs() < f64::EPSILON);
    assert!((precision_at_k(&ranked, &relevant, 2) - 0.5).abs() < f64::EPSILON);
    assert!((precision_at_k(&ranked, &relevant, 4) - 0.5).abs() < f64::EPSILON);
    assert!((precision_at_k(&ranked, &relevant, 0) - 0.0).abs() < f64::EPSILON);
}

#[test]
fn mrr_is_one_over_the_first_relevant_rank() {
    let ranked = [1, 2, 3];
    assert!((mrr(&ranked, &relevant(&[2, 3])) - 0.5).abs() < f64::EPSILON);
    assert!((mrr(&ranked, &relevant(&[1])) - 1.0).abs() < f64::EPSILON);
    assert!((mrr(&ranked, &relevant(&[])) - 0.0).abs() < f64::EPSILON);
    assert!((mrr(&[], &relevant(&[1])) - 0.0).abs() < f64::EPSILON);
}

#[test]
fn ndcg_is_one_for_the_ideal_order_and_lower_otherwise() {
    let grades = grades(&[(1, 3), (2, 2), (3, 1)]);
    let perfect = ndcg_at_k(&[1, 2, 3], &grades, 3);
    assert!((perfect - 1.0).abs() < 1e-12, "{perfect}");

    let reversed = ndcg_at_k(&[3, 2, 1], &grades, 3);
    let dcg = 1.0 + 2.0 / 3.0_f64.log2() + 1.5;
    let ideal = 3.0 + 2.0 / 3.0_f64.log2() + 0.5;
    assert!((reversed - dcg / ideal).abs() < 1e-12, "{reversed}");
    assert!(reversed < 1.0);
}

#[test]
fn a_report_combines_the_three_metrics() {
    let grades = grades(&[(1, 3), (2, 2), (4, 1)]);
    let report = evaluate(&[1, 3, 4, 2], &grades, 2);
    assert!((report.precision - 0.5).abs() < f64::EPSILON);
    assert!((report.mrr - 1.0).abs() < f64::EPSILON);
    let expected_ndcg = 3.0 / (3.0 + 2.0 / 3.0_f64.log2());
    assert!(
        (report.ndcg - expected_ndcg).abs() < 1e-12,
        "{}",
        report.ndcg
    );
}

#[test]
fn empty_or_zero_k_evaluations_are_zero() {
    let grades = grades(&[(1, 2)]);
    let none = evaluate(&[], &grades, 3);
    assert_eq!(none.precision, 0.0);
    assert_eq!(none.mrr, 0.0);
    assert_eq!(none.ndcg, 0.0);
    let zero_k = evaluate(&[1], &grades, 0);
    assert_eq!(zero_k.precision, 0.0);
    assert_eq!(zero_k.ndcg, 0.0);
    let no_grades = evaluate(&[1], &BTreeMap::new(), 3);
    assert_eq!(no_grades.ndcg, 0.0);
}

#[test]
fn the_runbook_page_names_the_metrics_and_the_gate() {
    let text = std::fs::read_to_string("docs/relevance.md")
        .expect("docs/relevance.md ships with the step — it is the runbook");
    for heading in [
        "## The judgments",
        "## The metrics",
        "## The regression gate",
    ] {
        assert!(text.contains(heading), "the runbook has no `{heading}`");
    }
    for term in [
        "nDCG",
        "MRR",
        "precision",
        "judgment set",
        "relevance",
        "runbook",
    ] {
        assert!(text.contains(term), "the runbook does not mention `{term}`");
    }
}
