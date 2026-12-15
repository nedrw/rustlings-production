//! What `repl/1.5-promotion` has to be true about.

use repl::commit::{Mode, commit};
use repl::promote::{Fence, FenceError, Promotion, promote};
use repl::replica::Replica;
use repl::{Op, Wal};

fn put(key: &str, value: &str) -> Op {
    Op::Put {
        key: key.to_owned(),
        value: value.to_owned(),
    }
}

fn replica_at(wal: &Wal, lsn: u64) -> Replica {
    let mut replica = Replica::new();
    replica.apply_through(wal, lsn);
    replica
}

#[test]
fn promoting_with_no_replica_answers_none() {
    assert_eq!(promote(&[], 3, 1), None);
}

#[test]
fn promotion_picks_the_highest_lsn_and_bumps_the_epoch() {
    let mut wal = Wal::new();
    wal.append(put("a", "1"));
    wal.append(put("b", "2"));
    wal.append(put("c", "3"));
    let replicas = [
        replica_at(&wal, 1),
        replica_at(&wal, 3),
        replica_at(&wal, 2),
    ];
    let promotion = promote(&replicas, 4, 1).expect("promote");
    assert_eq!(
        promotion,
        Promotion {
            epoch: 2,
            lsn: 3,
            lost: 1,
            source: 1,
        }
    );
}

#[test]
fn an_lsn_tie_picks_the_lowest_index() {
    let mut wal = Wal::new();
    wal.append(put("a", "1"));
    wal.append(put("b", "2"));
    let replicas = [replica_at(&wal, 2), replica_at(&wal, 2)];
    let promotion = promote(&replicas, 2, 0).expect("promote");
    assert_eq!(promotion.source, 0);
    assert_eq!(promotion.epoch, 1);
    assert_eq!(promotion.lost, 0);
}

#[test]
fn a_failover_keeps_sync_acked_writes_and_reports_the_async_tail() {
    let mut wal = Wal::new();
    let mut replicas = [Replica::new()];
    commit(&mut wal, &mut replicas, put("a", "1"), Mode::Sync).expect("sync");
    commit(&mut wal, &mut replicas, put("b", "2"), Mode::Sync).expect("sync");
    commit(&mut wal, &mut replicas, put("c", "3"), Mode::Async).expect("async");
    let promotion = promote(&replicas, wal.last_lsn(), 1).expect("promote");
    assert_eq!(promotion.lsn, 2);
    assert_eq!(promotion.lost, 1);
    assert_eq!(promotion.epoch, 2);
    assert_eq!(replicas[0].get("b"), Some("2"));
}

#[test]
fn loss_saturates_when_a_replica_is_ahead_of_the_given_primary_lsn() {
    let mut wal = Wal::new();
    for key in ["a", "b", "c", "d"] {
        wal.append(put(key, "v"));
    }
    let replicas = [replica_at(&wal, 4)];
    let promotion = promote(&replicas, 3, 1).expect("promote");
    assert_eq!(promotion.lsn, 4);
    assert_eq!(promotion.lost, 0);
}

#[test]
fn the_fence_remembers_the_highest_epoch_and_refuses_older_ones() {
    let mut fence = Fence::new();
    assert_eq!(fence.epoch(), 0);
    assert_eq!(fence.admit(1), Ok(()));
    assert_eq!(fence.admit(1), Ok(()));
    assert_eq!(fence.epoch(), 1);
    assert_eq!(
        fence.admit(0),
        Err(FenceError::Stale {
            offered: 0,
            current: 1,
        })
    );
    assert_eq!(fence.epoch(), 1);
    assert_eq!(fence.admit(2), Ok(()));
    assert_eq!(fence.epoch(), 2);
    assert_eq!(
        fence.admit(1),
        Err(FenceError::Stale {
            offered: 1,
            current: 2,
        })
    );
}

#[test]
fn the_new_epoch_is_admitted_and_the_old_primary_is_fenced_out() {
    let mut wal = Wal::new();
    wal.append(put("a", "1"));
    let replicas = [replica_at(&wal, 1)];
    let mut fence = Fence::new();
    fence.admit(1).expect("the old epoch was admitted");
    let promotion = promote(&replicas, 1, 1).expect("promote");
    assert_eq!(promotion.epoch, 2);
    fence
        .admit(promotion.epoch)
        .expect("the new primary is admitted");
    assert_eq!(
        fence.admit(1),
        Err(FenceError::Stale {
            offered: 1,
            current: 2,
        })
    );
    assert_eq!(fence.admit(2), Ok(()));
}
