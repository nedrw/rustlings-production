//! What `plug/1.1-embedding` has to be true about.

use plug::{Plugin, PluginError};

const CALC: &str = r#"
    (module
        (global $counter (mut i32) (i32.const 0))
        (func (export "add") (param i32 i32) (result i32)
            local.get 0
            local.get 1
            i32.add)
        (func (export "answer") (result i32)
            i32.const 42)
        (func (export "next") (result i32)
            (global.set $counter (i32.add (global.get $counter) (i32.const 1)))
            (global.get $counter))
        (func (export "boom")
            unreachable)
        (func (export "wide") (param i64) (result i32)
            i32.const 0))
"#;

const IMPORTS: &str = r#"
    (module
        (import "env" "missing" (func $missing))
        (func (export "run")
            (call $missing)))
"#;

#[test]
fn a_module_loads_and_its_i32_exports_are_called() {
    let mut plugin = Plugin::load(CALC).expect("load");
    assert_eq!(plugin.call("add", &[2, 3]), Ok(vec![5]));
    assert_eq!(plugin.call("answer", &[]), Ok(vec![42]));
}

#[test]
fn state_persists_between_calls() {
    let mut plugin = Plugin::load(CALC).expect("load");
    assert_eq!(plugin.call("next", &[]), Ok(vec![1]));
    assert_eq!(plugin.call("next", &[]), Ok(vec![2]));
}

#[test]
fn a_missing_export_is_a_typed_error() {
    let mut plugin = Plugin::load(CALC).expect("load");
    assert_eq!(
        plugin.call("nope", &[]),
        Err(PluginError::MissingExport("nope".to_owned()))
    );
}

#[test]
fn a_wrong_arity_or_non_i32_signature_is_a_bad_signature() {
    let mut plugin = Plugin::load(CALC).expect("load");
    assert_eq!(
        plugin.call("add", &[1]),
        Err(PluginError::BadSignature("add".to_owned()))
    );
    assert_eq!(
        plugin.call("add", &[1, 2, 3]),
        Err(PluginError::BadSignature("add".to_owned()))
    );
    assert_eq!(
        plugin.call("wide", &[1]),
        Err(PluginError::BadSignature("wide".to_owned()))
    );
}

#[test]
fn invalid_module_text_is_a_compile_error() {
    let error = Plugin::load("not a wasm module").expect_err("bad text");
    assert!(matches!(error, PluginError::Compile(_)), "{error:?}");
}

#[test]
fn an_unresolved_import_is_an_instantiate_error() {
    let error = Plugin::load(IMPORTS).expect_err("import cannot be resolved");
    assert!(matches!(error, PluginError::Instantiate(_)), "{error:?}");
}

#[test]
fn a_trap_ends_the_call_and_not_the_plugin() {
    let mut plugin = Plugin::load(CALC).expect("load");
    let error = plugin.call("boom", &[]).expect_err("traps");
    assert!(matches!(error, PluginError::Trap(_)), "{error:?}");
    assert_eq!(plugin.call("add", &[1, 2]), Ok(vec![3]));
}
