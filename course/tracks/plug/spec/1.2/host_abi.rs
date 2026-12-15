//! What `plug/1.2-host-abi` has to be true about.

use plug::abi::{AbiError, run};

const ECHO: &str = r#"
    (module
        (import "env" "emit" (func $emit (param i32 i32)))
        (memory (export "memory") 1)
        (func (export "transform") (param $ptr i32) (param $len i32) (result i32)
            (i32.store8
                (i32.const 32)
                (i32.add (i32.load8_u (local.get $ptr)) (i32.const 1)))
            (call $emit (i32.const 32) (i32.const 1))
            (i32.const 1)))
"#;

const GREET: &str = r#"
    (module
        (import "env" "emit" (func $emit (param i32 i32)))
        (memory (export "memory") 1)
        (data (i32.const 16) "hello")
        (func (export "transform") (param i32 i32) (result i32)
            (call $emit (i32.const 16) (i32.const 5))
            (i32.const 5)))
"#;

const TWO_EMITS: &str = r#"
    (module
        (import "env" "emit" (func $emit (param i32 i32)))
        (memory (export "memory") 1)
        (data (i32.const 16) "ab")
        (data (i32.const 24) "cd")
        (func (export "transform") (param i32 i32) (result i32)
            (call $emit (i32.const 16) (i32.const 2))
            (call $emit (i32.const 24) (i32.const 2))
            (i32.const 4)))
"#;

const OUT_OF_BOUNDS: &str = r#"
    (module
        (import "env" "emit" (func $emit (param i32 i32)))
        (memory (export "memory") 1)
        (func (export "transform") (param i32 i32) (result i32)
            (call $emit (i32.const 70000) (i32.const 1))
            (i32.const 0)))
"#;

const NEGATIVE_PTR: &str = r#"
    (module
        (import "env" "emit" (func $emit (param i32 i32)))
        (memory (export "memory") 1)
        (func (export "transform") (param i32 i32) (result i32)
            (call $emit (i32.const -1) (i32.const 1))
            (i32.const 0)))
"#;

const NO_MEMORY: &str = r#"
    (module
        (import "env" "emit" (func $emit (param i32 i32)))
        (func (export "transform") (param i32 i32) (result i32)
            (i32.const 0)))
"#;

const NO_TRANSFORM: &str = r#"
    (module
        (memory (export "memory") 1))
"#;

const BAD_SIGNATURE: &str = r#"
    (module
        (import "env" "emit" (func $emit (param i32 i32)))
        (memory (export "memory") 1)
        (func (export "transform") (param i64 i64) (result i32)
            (i32.const 0)))
"#;

const TRAPS: &str = r#"
    (module
        (import "env" "emit" (func $emit (param i32 i32)))
        (memory (export "memory") 1)
        (func (export "transform") (param i32 i32) (result i32)
            unreachable))
"#;

#[test]
fn the_host_writes_input_and_reads_what_the_guest_emits() {
    assert_eq!(run(ECHO, &[41]), Ok(vec![42]));
}

#[test]
fn emitted_bytes_are_collected_in_order() {
    assert_eq!(run(GREET, &[]), Ok(b"hello".to_vec()));
}

#[test]
fn multiple_emits_append_to_the_output() {
    assert_eq!(run(TWO_EMITS, &[]), Ok(b"abcd".to_vec()));
}

#[test]
fn an_emit_past_the_end_of_memory_is_out_of_bounds() {
    assert_eq!(
        run(OUT_OF_BOUNDS, &[]),
        Err(AbiError::OutOfBounds {
            ptr: 70_000,
            len: 1,
        })
    );
}

#[test]
fn a_negative_pointer_is_out_of_bounds() {
    assert_eq!(
        run(NEGATIVE_PTR, &[]),
        Err(AbiError::OutOfBounds { ptr: -1, len: 1 })
    );
}

#[test]
fn a_missing_export_and_a_bad_signature_are_typed() {
    assert_eq!(
        run(NO_MEMORY, &[]),
        Err(AbiError::MissingExport("memory".to_owned()))
    );
    assert_eq!(
        run(NO_TRANSFORM, &[]),
        Err(AbiError::MissingExport("transform".to_owned()))
    );
    assert_eq!(
        run(BAD_SIGNATURE, &[]),
        Err(AbiError::BadSignature("transform".to_owned()))
    );
}

#[test]
fn input_larger_than_memory_and_guest_traps_and_bad_text_are_typed() {
    let huge = vec![0u8; 70_000];
    assert_eq!(run(ECHO, &huge), Err(AbiError::InputTooLarge(70_000)));
    assert!(matches!(run(TRAPS, &[]), Err(AbiError::Trap(_))));
    assert!(matches!(run("not wasm", &[]), Err(AbiError::Compile(_))));
}
