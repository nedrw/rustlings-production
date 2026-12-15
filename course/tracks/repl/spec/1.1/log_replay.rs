//! What `repl/1.1-log-replay` has to be true about.

use repl::{Op, Wal};

fn put(key: &str, value: &str) -> Op {
    Op::Put {
        key: key.to_owned(),
        value: value.to_owned(),
    }
}

fn delete(key: &str) -> Op {
    Op::Delete {
        key: key.to_owned(),
    }
}

#[test]
fn an_empty_log_has_no_records_and_replays_nothing() {
    let wal = Wal::new();
    assert_eq!(wal.last_lsn(), 0);
    assert!(wal.records().is_empty());
    assert!(wal.since(0).is_empty());
    assert!(wal.replay_through(0).is_empty());
    assert!(wal.replay_through(10).is_empty());
}

#[test]
fn append_assigns_consecutive_lsns_from_one() {
    let mut wal = Wal::new();
    assert_eq!(wal.append(put("a", "1")), 1);
    assert_eq!(wal.append(put("b", "2")), 2);
    assert_eq!(wal.append(delete("a")), 3);
    assert_eq!(wal.last_lsn(), 3);
    let lsns: Vec<u64> = wal.records().iter().map(|record| record.lsn).collect();
    assert_eq!(lsns, [1, 2, 3]);
    assert_eq!(wal.records()[0].op, put("a", "1"));
    assert_eq!(wal.records()[2].op, delete("a"));
}

#[test]
fn replay_applies_puts_and_deletes_in_order() {
    let mut wal = Wal::new();
    wal.append(put("a", "1"));
    wal.append(put("b", "2"));
    wal.append(put("a", "3"));
    wal.append(delete("b"));
    let state = wal.replay_through(4);
    assert_eq!(state.len(), 1);
    assert_eq!(state.get("a").map(String::as_str), Some("3"));
    assert!(!state.contains_key("b"));
}

#[test]
fn replay_through_is_a_prefix_in_lsn_order() {
    let mut wal = Wal::new();
    wal.append(put("a", "1"));
    wal.append(put("a", "2"));
    wal.append(put("b", "3"));
    assert!(wal.replay_through(0).is_empty());
    assert_eq!(
        wal.replay_through(1).get("a").map(String::as_str),
        Some("1")
    );
    assert_eq!(
        wal.replay_through(2).get("a").map(String::as_str),
        Some("2")
    );
    assert!(!wal.replay_through(2).contains_key("b"));
    let full = wal.replay_through(3);
    assert_eq!(full.get("a").map(String::as_str), Some("2"));
    assert_eq!(full.get("b").map(String::as_str), Some("3"));
    assert_eq!(wal.replay_through(99), full);
}

#[test]
fn since_returns_only_records_after_the_position() {
    let mut wal = Wal::new();
    wal.append(put("a", "1"));
    wal.append(put("b", "2"));
    wal.append(put("c", "3"));
    let all: Vec<u64> = wal.since(0).iter().map(|record| record.lsn).collect();
    assert_eq!(all, [1, 2, 3]);
    let tail: Vec<u64> = wal.since(1).iter().map(|record| record.lsn).collect();
    assert_eq!(tail, [2, 3]);
    assert!(wal.since(3).is_empty());
    assert!(wal.since(9).is_empty());
}

#[test]
fn deleting_a_missing_key_is_a_no_op() {
    let mut wal = Wal::new();
    wal.append(delete("ghost"));
    wal.append(put("a", "1"));
    wal.append(delete("ghost"));
    let state = wal.replay_through(3);
    assert_eq!(state.len(), 1);
    assert_eq!(state.get("a").map(String::as_str), Some("1"));
}
