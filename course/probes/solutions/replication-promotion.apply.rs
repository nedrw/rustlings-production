//! probe = "replication/promotion@apply"
//! title = "Promote the highest LSN, bump the epoch, and fence every older epoch out"
//! hint = "Pick the highest LSN with the lowest index on a tie; epoch + 1; loss is primary_lsn - lsn saturating at zero; admit an epoch >= the highest admitted, refuse older ones as Stale."
//!
//! Step `repl/1.5-promotion` decides who becomes primary after a failure and what stops the old
//! primary: promotion picks the most advanced replica and bumps the epoch, and the storage fence
//! refuses every write carrying an older epoch.
//!
//! ## What you write
//!
//! * [`promote`] — answer `None` for no candidates; otherwise `epoch + 1`, the highest LSN
//!   (lowest index on a tie), `primary_lsn - lsn` saturating at zero, and the source index;
//! * [`Fence::admit`] — admit `epoch >= current`, remember the highest, and refuse an older
//!   epoch with `FenceError::Stale { offered, current }` without moving backwards.
//!
//! ## What the tests ask
//!
//! No candidate promotes nothing; the highest LSN wins and the epoch moves; ties pick the lowest
//! index; loss saturates; the fence remembers the highest epoch and refuses older ones; and the
//! new epoch is admitted while the old primary is fenced out.

/// What a promotion decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Promotion {
    /// The new epoch the promoted primary writes under.
    pub epoch: u64,
    /// The LSN the promoted replica had applied.
    pub lsn: u64,
    /// Records the old primary had that no replica applied.
    pub lost: u64,
    /// The promoted candidate's index (lowest on an LSN tie).
    pub source: usize,
}

/// Promote the most advanced candidate (`lsns` are the replicas' applied LSNs).
///
/// `primary_lsn` is the failed primary's last LSN; `epoch` is the epoch before the failover.
#[must_use]
pub fn promote(lsns: &[u64], primary_lsn: u64, epoch: u64) -> Option<Promotion> {
    let mut best: Option<(usize, u64)> = None;
    for (index, lsn) in lsns.iter().copied().enumerate() {
        if best.is_none_or(|(_, best_lsn)| lsn > best_lsn) {
            best = Some((index, lsn));
        }
    }
    let (source, lsn) = best?;
    Some(Promotion {
        epoch: epoch.saturating_add(1),
        lsn,
        lost: primary_lsn.saturating_sub(lsn),
        source,
    })
}

/// Why the epoch fence refused a write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FenceError {
    /// A write carried an older epoch than the fence has already admitted.
    Stale {
        /// The epoch the refused write carried.
        offered: u64,
        /// The highest epoch the fence admitted.
        current: u64,
    },
}

/// The storage-side epoch fence.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fence {
    epoch: u64,
}

impl Fence {
    /// A fence that has admitted no epoch yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The highest epoch admitted so far.
    #[must_use]
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Admit a write carrying `epoch`, or refuse it when it is older than the fence.
    ///
    /// # Errors
    ///
    /// [`FenceError::Stale`] when `epoch` is below the highest admitted epoch.
    pub fn admit(&mut self, epoch: u64) -> Result<(), FenceError> {
        if epoch < self.epoch {
            return Err(FenceError::Stale {
                offered: epoch,
                current: self.epoch,
            });
        }
        self.epoch = epoch;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_candidate_promotes_nothing() {
        assert_eq!(promote(&[], 3, 1), None);
    }

    #[test]
    fn the_highest_lsn_wins_and_the_epoch_moves() {
        assert_eq!(
            promote(&[1, 3, 2], 4, 1),
            Some(Promotion {
                epoch: 2,
                lsn: 3,
                lost: 1,
                source: 1,
            })
        );
    }

    #[test]
    fn ties_pick_the_lowest_index() {
        assert_eq!(
            promote(&[2, 2], 2, 0),
            Some(Promotion {
                epoch: 1,
                lsn: 2,
                lost: 0,
                source: 0,
            })
        );
    }

    #[test]
    fn loss_saturates_at_zero() {
        let promotion = promote(&[5], 3, 1).expect("promote");
        assert_eq!(promotion.lsn, 5);
        assert_eq!(promotion.lost, 0);
        assert_eq!(promotion.epoch, 2);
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
        let mut fence = Fence::new();
        fence.admit(1).expect("old epoch was admitted");
        let promotion = promote(&[1], 1, 1).expect("promote");
        assert_eq!(promotion.epoch, 2);
        fence.admit(promotion.epoch).expect("new epoch admitted");
        assert_eq!(
            fence.admit(1),
            Err(FenceError::Stale {
                offered: 1,
                current: 2,
            })
        );
        assert_eq!(fence.admit(2), Ok(()));
    }
}
