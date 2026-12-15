//! What `repl/1.2-log-shipping` has to be true about.

use repl::replica::Replica;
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

fn log() -> Wal {
    let mut wal = Wal::new();
    wal.append(put("a", "1"));
    wal.append(put("b", "2"));
    wal.append(put("a", "3"));
    wal.append(delete("b"));
    wal
}

#[test]
fn a_fresh_replica_is_at_zero_and_behind_the_whole_log() {
    let wal = log();
    let replica = Replica::new();
    assert_eq!(replica.lsn(), 0);
    assert!(replica.state().is_empty());
    assert_eq!(replica.get("a"), None);
    assert_eq!(replica.lag(&wal), 4);
}

#[test]
fn apply_through_stops_at_the_target() {
    let wal = log();
    let mut replica = Replica::new();
    assert_eq!(replica.apply_through(&wal, 2), 2);
    assert_eq!(replica.lsn(), 2);
    assert_eq!(replica.get("a"), Some("1"));
    assert_eq!(replica.get("b"), Some("2"));
    assert_eq!(replica.lag(&wal), 2);
}

#[test]
fn applying_past_the_end_clamps_to_the_last_lsn() {
    let wal = log();
    let mut replica = Replica::new();
    assert_eq!(replica.apply_through(&wal, 99), 4);
    assert_eq!(replica.lsn(), 4);
    assert_eq!(replica.get("a"), Some("3"));
    assert_eq!(replica.get("b"), None);
    assert_eq!(replica.lag(&wal), 0);
}

#[test]
fn applying_the_same_or_an_older_target_is_a_no_op() {
    let wal = log();
    let mut replica = Replica::new();
    assert_eq!(replica.apply_through(&wal, 3), 3);
    let state = replica.state().clone();
    assert_eq!(replica.apply_through(&wal, 3), 3);
    assert_eq!(replica.apply_through(&wal, 1), 3);
    assert_eq!(replica.state(), &state);
}

#[test]
fn incremental_apply_equals_one_shot_and_replay() {
    let wal = log();
    let mut replica = Replica::new();
    assert_eq!(replica.apply_through(&wal, 1), 1);
    assert_eq!(replica.get("a"), Some("1"));
    assert_eq!(replica.apply_through(&wal, 4), 4);
    assert_eq!(replica.lsn(), 4);
    assert_eq!(replica.state(), &wal.replay_through(4));
}

#[test]
fn a_restored_replica_starts_from_the_snapshot_and_applies_the_tail() {
    let wal = log();
    let snapshot = wal.replay_through(2);
    let mut replica = Replica::restore(2, snapshot.clone());
    assert_eq!(replica.lsn(), 2);
    assert_eq!(replica.state(), &snapshot);
    assert_eq!(replica.apply_through(&wal, 2), 2);
    assert_eq!(replica.apply_through(&wal, 4), 4);
    assert_eq!(replica.lsn(), 4);
    assert_eq!(replica.state(), &wal.replay_through(4));
}
