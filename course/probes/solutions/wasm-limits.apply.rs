//! probe = "wasm/limits@apply"
//! title = "A memory cap refuses growth past it and refuses an initial memory over it"
//! hint = "new fails with InitialTooLarge when initial > cap; grow adds with checked_add, returns the previous pages when pages + delta <= cap, otherwise -1 and leaves pages unchanged."
//!
//! Step `plug/1.4-limits` caps a store's linear memory: `memory.grow` past the cap returns `-1`
//! and leaves the size alone, and a module whose initial memory already exceeds the cap cannot
//! instantiate. This probe models the memory in pages so the exercise is the boundary check.
//!
//! ## What you write
//!
//! * [`Memory::new`] — create a memory with `initial` pages under a cap of `cap` pages; when
//!   `initial > cap` answer `InitialTooLarge { initial, cap }`;
//! * [`Memory::grow`] — add `delta` pages if `pages + delta <= cap` (`checked_add`) and answer
//!   the previous page count; otherwise answer `-1` and change nothing;
//! * [`Memory::pages`] — the current page count.
//!
//! ## What the tests ask
//!
//! Growth within the cap succeeds; growth past the cap returns `-1` and the size stays; a zero
//! delta returns the current size without changing it; an initial memory over the cap is
//! refused; and a huge delta does not overflow.

/// Why a memory could not be created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LimitError {
    /// The initial memory is larger than the cap.
    InitialTooLarge {
        /// The requested initial pages.
        initial: u32,
        /// The cap in pages.
        cap: u32,
    },
}

/// A linear memory reduced to a page count and a cap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Memory {
    pages: u32,
    cap: u32,
}

impl Memory {
    /// Create a memory with `initial` pages under a cap of `cap` pages.
    ///
    /// # Errors
    ///
    /// [`LimitError::InitialTooLarge`] when `initial > cap`.
    pub fn new(initial: u32, cap: u32) -> Result<Self, LimitError> {
        if initial > cap {
            return Err(LimitError::InitialTooLarge { initial, cap });
        }
        Ok(Self {
            pages: initial,
            cap,
        })
    }

    /// How many pages the memory currently has.
    #[must_use]
    pub fn pages(&self) -> u32 {
        self.pages
    }

    /// Grow by `delta` pages: previous pages on success, `-1` when the cap refuses it.
    pub fn grow(&mut self, delta: u32) -> i32 {
        let Some(target) = self.pages.checked_add(delta) else {
            return -1;
        };
        if target > self.cap {
            return -1;
        }
        let previous = self.pages;
        self.pages = target;
        i32::try_from(previous).unwrap_or(i32::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn growth_within_the_cap_succeeds() {
        let mut memory = Memory::new(1, 2).expect("fits");
        assert_eq!(memory.pages(), 1);
        assert_eq!(memory.grow(1), 1);
        assert_eq!(memory.pages(), 2);
    }

    #[test]
    fn growth_past_the_cap_returns_minus_one_and_keeps_the_size() {
        let mut memory = Memory::new(1, 2).expect("fits");
        assert_eq!(memory.grow(1), 1);
        assert_eq!(memory.grow(1), -1);
        assert_eq!(memory.pages(), 2);
    }

    #[test]
    fn a_zero_delta_returns_the_current_size() {
        let mut memory = Memory::new(1, 1).expect("fits");
        assert_eq!(memory.grow(0), 1);
        assert_eq!(memory.pages(), 1);
    }

    #[test]
    fn an_initial_memory_over_the_cap_is_refused() {
        assert_eq!(
            Memory::new(3, 2).expect_err("too large"),
            LimitError::InitialTooLarge { initial: 3, cap: 2 }
        );
        let memory = Memory::new(2, 2).expect("exactly at the cap");
        assert_eq!(memory.pages(), 2);
    }

    #[test]
    fn a_huge_delta_does_not_overflow() {
        let mut memory = Memory::new(1, 4).expect("fits");
        assert_eq!(memory.grow(u32::MAX), -1);
        assert_eq!(memory.pages(), 1);
    }
}
