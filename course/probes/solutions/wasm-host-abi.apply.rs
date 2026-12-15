//! probe = "wasm/host-abi@apply"
//! title = "Every pointer and length is checked against linear memory before the host reads"
//! hint = "Reject negative ptr or len, use checked_add to compute ptr + len, compare with memory.len(), and copy only the valid slice."
//!
//! Step `plug/1.2-host-abi` crosses the host/guest boundary through linear memory: the host
//! copies input in at offset 0 and reads only ranges the guest hands back as `(ptr, len)`.
//! Every range is checked before it is read or written; a bad pointer is `OutOfBounds`, never a
//! panic.
//!
//! ## What you write
//!
//! * [`emit`] — read `len` bytes at `ptr` from the guest's memory: negative `ptr` or `len`, an
//!   overflowing range, or one past the end answer `OutOfBounds { ptr, len }`;
//! * [`copy_in`] — write `input` at offset 0 of the guest's memory: if `input` is larger than
//!   memory answer `InputTooLarge(input.len())`; otherwise write it and answer `Ok(())`.
//!
//! ## What the tests ask
//!
//! A valid range copies the exact bytes; an empty range is empty; negative pointers and lengths
//! are out of bounds; an overflowing or past-the-end range is out of bounds; `copy_in` fits or
//! refuses with the input length; and a copy-in followed by an emit round-trips.

/// What went wrong at the memory boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AbiError {
    /// The guest passed a pointer or length outside linear memory.
    OutOfBounds {
        /// The pointer the guest passed.
        ptr: i32,
        /// The length the guest passed.
        len: i32,
    },
    /// The host's input does not fit in the guest's memory.
    InputTooLarge(usize),
}

/// Read `len` bytes at `ptr` from linear memory.
///
/// # Errors
///
/// [`AbiError::OutOfBounds`] when the range does not lie inside `memory`.
pub fn emit(memory: &[u8], ptr: i32, len: i32) -> Result<Vec<u8>, AbiError> {
    if ptr < 0 || len < 0 {
        return Err(AbiError::OutOfBounds { ptr, len });
    }
    let start = ptr as usize;
    let count = len as usize;
    let Some(end) = start.checked_add(count) else {
        return Err(AbiError::OutOfBounds { ptr, len });
    };
    if end > memory.len() {
        return Err(AbiError::OutOfBounds { ptr, len });
    }
    Ok(memory[start..end].to_vec())
}

/// Write `input` at offset 0 of linear memory.
///
/// # Errors
///
/// [`AbiError::InputTooLarge`] with the input length when it does not fit.
pub fn copy_in(memory: &mut [u8], input: &[u8]) -> Result<(), AbiError> {
    if input.len() > memory.len() {
        return Err(AbiError::InputTooLarge(input.len()));
    }
    memory[..input.len()].copy_from_slice(input);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_valid_range_copies_the_exact_bytes() {
        let memory = b"0123456789abcdef";
        assert_eq!(emit(memory, 4, 4), Ok(b"4567".to_vec()));
        assert_eq!(emit(memory, 15, 1), Ok(b"f".to_vec()));
    }

    #[test]
    fn an_empty_range_is_empty() {
        let memory = b"abc";
        assert_eq!(emit(memory, 0, 0), Ok(Vec::new()));
        assert_eq!(emit(memory, 3, 0), Ok(Vec::new()));
    }

    #[test]
    fn negative_pointers_and_lengths_are_out_of_bounds() {
        let memory = b"abc";
        assert_eq!(
            emit(memory, -1, 1),
            Err(AbiError::OutOfBounds { ptr: -1, len: 1 })
        );
        assert_eq!(
            emit(memory, 0, -1),
            Err(AbiError::OutOfBounds { ptr: 0, len: -1 })
        );
    }

    #[test]
    fn overflowing_and_past_the_end_ranges_are_out_of_bounds() {
        let memory = b"01234567";
        assert_eq!(
            emit(memory, 12, 8),
            Err(AbiError::OutOfBounds { ptr: 12, len: 8 })
        );
        assert_eq!(
            emit(memory, i32::MAX, 1),
            Err(AbiError::OutOfBounds {
                ptr: i32::MAX,
                len: 1,
            })
        );
        assert_eq!(
            emit(memory, 0, i32::MAX),
            Err(AbiError::OutOfBounds {
                ptr: 0,
                len: i32::MAX,
            })
        );
    }

    #[test]
    fn copy_in_fits_or_refuses_with_the_input_length() {
        let mut memory = [0u8; 4];
        assert_eq!(copy_in(&mut memory, b"abc"), Ok(()));
        assert_eq!(&memory[..3], b"abc");
        assert_eq!(
            copy_in(&mut memory, b"12345"),
            Err(AbiError::InputTooLarge(5))
        );
        assert_eq!(&memory, b"abc\0");
    }

    #[test]
    fn an_input_round_trips_through_copy_in_and_emit() {
        let mut memory = [0u8; 8];
        copy_in(&mut memory, &[41]).expect("fits");
        assert_eq!(emit(&memory, 0, 1), Ok(vec![41]));
    }
}
