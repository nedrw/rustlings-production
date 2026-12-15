//! What `repl/1.6-resync` has to be true about.

use std::collections::BTreeMap;

use repl::replica::Replica;
use repl::resync::{Resync, Snapshot, resync};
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
fn an_up_to_date_replica_needs_nothing() {
    let wal = log();
    let mut replica = Replica::new();
    replica.apply_through(&wal, 4);
    let snapshot = Snapshot {
        lsn: 4,
        state: wal.replay_through(4),
    };
    assert_eq!(resync(&mut replica, &wal, 1, &snapshot), Resync::UpToDate);
    assert_eq!(replica.lsn(), 4);
    assert_eq!(replica.state(), &wal.replay_through(4));
}

#[test]
fn a_replica_at_the_horizon_catches_up_from_the_log() {
    let wal = log();
    let mut replica = Replica::new();
    replica.apply_through(&wal, 1);
    let snapshot = Snapshot {
        lsn: 1,
        state: wal.replay_through(1),
    };
    assert_eq!(
        resync(&mut replica, &wal, 1, &snapshot),
        Resync::CatchUp {
            from_lsn: 1,
            to_lsn: 4,
        }
    );
    assert_eq!(replica.lsn(), 4);
    assert_eq!(replica.state(), &wal.replay_through(4));
}

#[test]
fn a_replica_below_the_horizon_is_restored_from_a_snapshot_then_catches_up() {
    let wal = log();
    let mut replica = Replica::new();
    replica.apply_through(&wal, 1);
    let snapshot = Snapshot {
        lsn: 2,
        state: wal.replay_through(2),
    };
    assert_eq!(
        resync(&mut replica, &wal, 3, &snapshot),
        Resync::Restored {
            snapshot_lsn: 2,
            previous_lsn: 1,
        }
    );
    assert_eq!(replica.lsn(), 4);
    assert_eq!(replica.state(), &wal.replay_through(4));
}

#[test]
fn a_diverged_replica_is_refused_and_left_untouched() {
    let wal = log();
    let mut old_wal = log();
    old_wal.append(put("a", "unacked"));
    let old_state = old_wal.replay_through(5);
    let mut old_primary = Replica::restore(5, old_state.clone());
    let snapshot = Snapshot {
        lsn: 4,
        state: wal.replay_through(4),
    };
    assert_eq!(
        resync(&mut old_primary, &wal, 2, &snapshot),
        Resync::Diverged {
            replica_lsn: 5,
            primary_lsn: 4,
        }
    );
    assert_eq!(old_primary.lsn(), 5);
    assert_eq!(old_primary.state(), &old_state);
    assert_eq!(old_primary.get("a"), Some("unacked"));
}

#[test]
fn a_diverged_replica_can_be_reset_from_a_snapshot_and_caught_up() {
    let wal = log();
    let snapshot = Snapshot {
        lsn: 2,
        state: wal.replay_through(2),
    };
    let mut old_primary =
        Replica::restore(9, BTreeMap::from([("a".to_owned(), "gone".to_owned())]));
    let first = resync(&mut old_primary, &wal, 2, &snapshot);
    assert!(matches!(first, Resync::Diverged { .. }));
    assert_eq!(old_primary.lsn(), 9);

    let mut reset = Replica::restore(snapshot.lsn, snapshot.state.clone());
    assert_eq!(
        resync(&mut reset, &wal, 2, &snapshot),
        Resync::CatchUp {
            from_lsn: 2,
            to_lsn: 4,
        }
    );
    assert_eq!(reset.state(), &wal.replay_through(4));
}
