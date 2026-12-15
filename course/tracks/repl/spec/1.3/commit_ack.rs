//! What `repl/1.3-commit-ack` has to be true about.

use repl::commit::{CommitError, Mode, commit};
use repl::replica::Replica;
use repl::{Op, Wal};

fn put(key: &str, value: &str) -> Op {
    Op::Put {
        key: key.to_owned(),
        value: value.to_owned(),
    }
}

#[test]
fn async_commit_acknowledges_without_waiting_for_a_replica() {
    let mut wal = Wal::new();
    let mut replicas = [Replica::new()];
    let lsn = commit(&mut wal, &mut replicas, put("a", "1"), Mode::Async).expect("async commit");
    assert_eq!(lsn, 1);
    assert_eq!(replicas[0].lsn(), 0);
    assert_eq!(replicas[0].lag(&wal), 1);
    assert_eq!(
        wal.replay_through(1).get("a").map(String::as_str),
        Some("1")
    );
}

#[test]
fn sync_commit_waits_until_every_replica_has_applied() {
    let mut wal = Wal::new();
    let mut replicas = [Replica::new(), Replica::new()];
    let lsn = commit(&mut wal, &mut replicas, put("a", "1"), Mode::Sync).expect("sync commit");
    assert_eq!(lsn, 1);
    for replica in &replicas {
        assert_eq!(replica.lsn(), 1);
        assert_eq!(replica.get("a"), Some("1"));
        assert_eq!(replica.lag(&wal), 0);
    }
}

#[test]
fn sync_commit_with_no_replica_is_refused_and_the_record_stays_in_the_log() {
    let mut wal = Wal::new();
    let mut replicas: Vec<Replica> = Vec::new();
    let error = commit(&mut wal, &mut replicas, put("a", "1"), Mode::Sync).expect_err("no replica");
    assert_eq!(error, CommitError::NoReplica { lsn: 1 });
    assert_eq!(wal.last_lsn(), 1);
    assert_eq!(
        wal.replay_through(1).get("a").map(String::as_str),
        Some("1")
    );
}

#[test]
fn a_sync_commit_catches_a_lagging_replica_up_with_the_whole_prefix() {
    let mut wal = Wal::new();
    let mut replicas = [Replica::new()];
    commit(&mut wal, &mut replicas, put("a", "1"), Mode::Async).expect("async");
    commit(&mut wal, &mut replicas, put("b", "2"), Mode::Sync).expect("sync");
    assert_eq!(replicas[0].lsn(), 2);
    assert_eq!(replicas[0].get("a"), Some("1"));
    assert_eq!(replicas[0].get("b"), Some("2"));
}

#[test]
fn async_commits_leave_a_tail_the_replica_does_not_have() {
    let mut wal = Wal::new();
    let mut replicas = [Replica::new()];
    commit(&mut wal, &mut replicas, put("a", "1"), Mode::Async).expect("async");
    commit(&mut wal, &mut replicas, put("b", "2"), Mode::Async).expect("async");
    commit(&mut wal, &mut replicas, put("c", "3"), Mode::Async).expect("async");
    assert_eq!(replicas[0].lsn(), 0);
    assert_eq!(replicas[0].lag(&wal), 3);
    let lsn = commit(&mut wal, &mut replicas, put("d", "4"), Mode::Sync).expect("sync");
    assert_eq!(lsn, 4);
    assert_eq!(replicas[0].lsn(), 4);
    assert_eq!(replicas[0].get("a"), Some("1"));
    assert_eq!(replicas[0].get("d"), Some("4"));
}

#[test]
fn a_second_sync_commit_advances_from_the_first() {
    let mut wal = Wal::new();
    let mut replicas = [Replica::new()];
    let first = commit(&mut wal, &mut replicas, put("a", "1"), Mode::Sync).expect("first");
    let second = commit(&mut wal, &mut replicas, put("b", "2"), Mode::Sync).expect("second");
    assert_eq!((first, second), (1, 2));
    assert_eq!(replicas[0].lsn(), 2);
    assert_eq!(replicas[0].get("a"), Some("1"));
    assert_eq!(replicas[0].get("b"), Some("2"));
}
