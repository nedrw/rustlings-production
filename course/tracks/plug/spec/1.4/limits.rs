//! What `plug/1.4-limits` has to be true about.

use plug::limits::{LimitError, LimitedPlugin};

const GROW: &str = r#"
    (module
        (memory (export "memory") 1)
        (func (export "grow") (param i32) (result i32)
            (memory.grow (local.get 0)))
        (func (export "size") (result i32)
            (memory.size)))
"#;

const TRAP: &str = r#"
    (module
        (func (export "boom")
            unreachable))
"#;

#[test]
fn growth_past_the_cap_returns_minus_one_and_the_size_stays() {
    let mut plugin = LimitedPlugin::load(GROW, 2 * 65_536).expect("load");
    assert_eq!(plugin.call("size", &[]), Ok(vec![1]));
    assert_eq!(plugin.call("grow", &[1]), Ok(vec![1]));
    assert_eq!(plugin.call("size", &[]), Ok(vec![2]));
    assert_eq!(plugin.call("grow", &[1]), Ok(vec![-1]));
    assert_eq!(plugin.call("size", &[]), Ok(vec![2]));
}

#[test]
fn growth_within_the_cap_succeeds() {
    let mut plugin = LimitedPlugin::load(GROW, 3 * 65_536).expect("load");
    assert_eq!(plugin.call("grow", &[1]), Ok(vec![1]));
    assert_eq!(plugin.call("grow", &[1]), Ok(vec![2]));
    assert_eq!(plugin.call("size", &[]), Ok(vec![3]));
    assert_eq!(plugin.call("grow", &[1]), Ok(vec![-1]));
}

#[test]
fn a_module_whose_initial_memory_exceeds_the_cap_cannot_instantiate() {
    let error = LimitedPlugin::load(GROW, 32_768).expect_err("initial memory is too large");
    assert!(matches!(error, LimitError::Instantiate(_)), "{error:?}");
}

#[test]
fn missing_export_and_bad_signature_are_typed() {
    let mut plugin = LimitedPlugin::load(GROW, 65_536).expect("load");
    assert_eq!(
        plugin.call("nope", &[]),
        Err(LimitError::MissingExport("nope".to_owned()))
    );
    assert_eq!(
        plugin.call("grow", &[]),
        Err(LimitError::BadSignature("grow".to_owned()))
    );
}

#[test]
fn a_trapping_call_is_a_typed_trap() {
    let mut plugin = LimitedPlugin::load(TRAP, 65_536).expect("load");
    let error = plugin.call("boom", &[]).expect_err("traps");
    assert!(matches!(error, LimitError::Trap(_)), "{error:?}");
}

#[test]
fn invalid_module_text_is_a_compile_error() {
    let error = LimitedPlugin::load("not wasm", 65_536).expect_err("bad text");
    assert!(matches!(error, LimitError::Compile(_)), "{error:?}");
}
