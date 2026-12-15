//! What `repl/1.4-read-your-writes` has to be true about.

use repl::commit::{Mode, commit};
use repl::read::{ReadError, ReadToken, read};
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

#[test]
fn a_zero_token_reads_an_empty_replica_as_none() {
    let replica = Replica::new();
    let mut token = ReadToken::new(0);
    assert_eq!(read(&replica, "a", &mut token), Ok(None));
    assert_eq!(token.lsn(), 0);
}

#[test]
fn a_token_at_the_committed_lsn_reads_the_written_value() {
    let mut wal = Wal::new();
    let mut replicas = [Replica::new()];
    let lsn = commit(&mut wal, &mut replicas, put("a", "1"), Mode::Sync).expect("commit");
    let mut token = ReadToken::new(lsn);
    assert_eq!(
        read(&replicas[0], "a", &mut token),
        Ok(Some("1".to_owned()))
    );
    assert_eq!(token.lsn(), 1);
}

#[test]
fn a_replica_behind_the_token_is_refused_until_it_catches_up() {
    let mut wal = Wal::new();
    let mut replicas = [Replica::new()];
    commit(&mut wal, &mut replicas, put("a", "1"), Mode::Sync).expect("sync");
    commit(&mut wal, &mut replicas, put("b", "2"), Mode::Async).expect("async");
    let mut token = ReadToken::new(2);
    assert_eq!(
        read(&replicas[0], "b", &mut token),
        Err(ReadError::Stale {
            needed: 2,
            found: 1,
        })
    );
    assert_eq!(token.lsn(), 2, "a refused read must not advance the token");
    replicas[0].apply_through(&wal, 2);
    assert_eq!(
        read(&replicas[0], "b", &mut token),
        Ok(Some("2".to_owned()))
    );
    assert_eq!(token.lsn(), 2);
}

#[test]
fn reads_advance_the_token_so_it_never_goes_backwards() {
    let mut wal = Wal::new();
    wal.append(put("a", "1"));
    wal.append(put("b", "2"));
    wal.append(put("c", "3"));
    let mut ahead = Replica::new();
    ahead.apply_through(&wal, 3);
    let mut behind = Replica::new();
    behind.apply_through(&wal, 2);

    let mut token = ReadToken::new(0);
    assert_eq!(read(&ahead, "c", &mut token), Ok(Some("3".to_owned())));
    assert_eq!(token.lsn(), 3);
    assert_eq!(
        read(&behind, "b", &mut token),
        Err(ReadError::Stale {
            needed: 3,
            found: 2,
        })
    );
    assert_eq!(token.lsn(), 3);
}

#[test]
fn a_delete_is_visible_at_the_same_token() {
    let mut wal = Wal::new();
    let mut replicas = [Replica::new()];
    commit(&mut wal, &mut replicas, put("a", "1"), Mode::Sync).expect("put");
    let lsn = commit(&mut wal, &mut replicas, delete("a"), Mode::Sync).expect("delete");
    let mut token = ReadToken::new(lsn);
    assert_eq!(read(&replicas[0], "a", &mut token), Ok(None));
    assert_eq!(token.lsn(), 2);
}

#[test]
fn a_refused_read_leaves_the_token_where_it_was() {
    let mut wal = Wal::new();
    wal.append(put("a", "1"));
    wal.append(put("a", "2"));
    let mut replica = Replica::new();
    replica.apply_through(&wal, 1);
    let mut token = ReadToken::new(2);
    let error = read(&replica, "a", &mut token).expect_err("stale");
    assert_eq!(
        error,
        ReadError::Stale {
            needed: 2,
            found: 1,
        }
    );
    assert_eq!(token.lsn(), 2);

    let mut fresh = ReadToken::new(0);
    assert_eq!(read(&replica, "a", &mut fresh), Ok(Some("1".to_owned())));
    assert_eq!(fresh.lsn(), 1);
}
