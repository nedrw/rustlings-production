//! probe = "replication/read-your-writes@apply"
//! title = "A read token refuses a replica behind its LSN and advances on every read"
//! hint = "Refuse a replica whose LSN is below the token with Stale { needed, found } and leave the token alone; on a fresh replica read the value and move the token to the replica's LSN."
//!
//! Step `repl/1.4-read-your-writes` gives a client a position instead of a hope: a `ReadToken`
//! carries the smallest LSN the next read must observe, a lagging replica is refused rather than
//! answering stale data, and a successful read advances the token so switch replicas cannot go
//! backwards.
//!
//! ## What you write
//!
//! [`read`] — if `replica.lsn < token.lsn()`, return `Err(ReadError::Stale { needed, found })`
//! and do not change the token; otherwise return the replica's value (`Some` or `None` for an
//! absent key) and set the token's LSN to `replica.lsn`.
//!
//! ## What the tests ask
//!
//! A zero token reads an empty replica as `None`; a token at the committed LSN reads the value;
//! a replica behind the token is refused until it catches up; reads advance the token so it
//! never goes backwards; a delete is visible at the same token; and a refused read leaves the
//! token unchanged.

/// A replica reduced to its LSN and the one key's value as of that LSN.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replica {
    /// The LSN the replica has applied.
    pub lsn: u64,
    /// The key's value at that LSN (`None` when the key is absent).
    pub value: Option<String>,
}

impl Replica {
    /// A replica at `lsn` holding `value` for the key.
    #[must_use]
    pub fn new(lsn: u64, value: Option<&str>) -> Self {
        Self {
            lsn,
            value: value.map(str::to_owned),
        }
    }
}

/// A client's freshness token: the smallest LSN its next read must observe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReadToken {
    lsn: u64,
}

impl ReadToken {
    /// A token requiring `lsn`.
    #[must_use]
    pub fn new(lsn: u64) -> Self {
        Self { lsn }
    }

    /// The LSN the next read must observe.
    #[must_use]
    pub fn lsn(&self) -> u64 {
        self.lsn
    }
}

/// Why a replica read was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    /// The replica has not applied enough of the log to satisfy the token.
    Stale {
        /// The LSN the token requires.
        needed: u64,
        /// The LSN the replica has applied.
        found: u64,
    },
}

/// Read the replica's key; require the token, then advance it to the replica's LSN.
///
/// # Errors
///
/// [`ReadError::Stale`] when the replica's LSN is below the token's; the token is unchanged.
pub fn read(replica: &Replica, token: &mut ReadToken) -> Result<Option<String>, ReadError> {
    if replica.lsn < token.lsn {
        return Err(ReadError::Stale {
            needed: token.lsn,
            found: replica.lsn,
        });
    }
    token.lsn = replica.lsn;
    Ok(replica.value.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zero_token_reads_an_empty_replica_as_none() {
        let replica = Replica::new(0, None);
        let mut token = ReadToken::new(0);
        assert_eq!(read(&replica, &mut token), Ok(None));
        assert_eq!(token.lsn(), 0);
    }

    #[test]
    fn a_token_at_the_committed_lsn_reads_the_value() {
        let replica = Replica::new(1, Some("1"));
        let mut token = ReadToken::new(1);
        assert_eq!(read(&replica, &mut token), Ok(Some("1".to_owned())));
        assert_eq!(token.lsn(), 1);
    }

    #[test]
    fn a_replica_behind_the_token_is_refused_until_it_catches_up() {
        let stale = Replica::new(1, Some("old"));
        let mut token = ReadToken::new(2);
        assert_eq!(
            read(&stale, &mut token),
            Err(ReadError::Stale {
                needed: 2,
                found: 1,
            })
        );
        assert_eq!(token.lsn(), 2);
        let fresh = Replica::new(2, Some("new"));
        assert_eq!(read(&fresh, &mut token), Ok(Some("new".to_owned())));
        assert_eq!(token.lsn(), 2);
    }

    #[test]
    fn reads_advance_the_token_so_it_never_goes_backwards() {
        let ahead = Replica::new(3, Some("3"));
        let behind = Replica::new(2, Some("2"));
        let mut token = ReadToken::new(0);
        assert_eq!(read(&ahead, &mut token), Ok(Some("3".to_owned())));
        assert_eq!(token.lsn(), 3);
        assert_eq!(
            read(&behind, &mut token),
            Err(ReadError::Stale {
                needed: 3,
                found: 2,
            })
        );
        assert_eq!(token.lsn(), 3);
    }

    #[test]
    fn a_delete_is_visible_at_the_same_token() {
        let replica = Replica::new(2, None);
        let mut token = ReadToken::new(2);
        assert_eq!(read(&replica, &mut token), Ok(None));
        assert_eq!(token.lsn(), 2);
    }

    #[test]
    fn a_refused_read_leaves_the_token_unchanged() {
        let replica = Replica::new(1, Some("1"));
        let mut token = ReadToken::new(2);
        assert!(read(&replica, &mut token).is_err());
        assert_eq!(token.lsn(), 2);
        let mut fresh = ReadToken::new(0);
        assert_eq!(read(&replica, &mut fresh), Ok(Some("1".to_owned())));
        assert_eq!(fresh.lsn(), 1);
    }
}
