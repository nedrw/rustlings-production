//! What `plug/1.6-hot-reload` has to be true about.

use plug::registry::{Manifest, Registry, RegistryError};

const CALC_V1: &str = r#"
    (module
        (func (export "add") (param i32 i32) (result i32)
            local.get 0
            local.get 1
            i32.add))
"#;

const CALC_V2: &str = r#"
    (module
        (func (export "add") (param i32 i32) (result i32)
            local.get 0
            local.get 1
            i32.add
            i32.const 1
            i32.add))
"#;

const COUNTER: &str = r#"
    (module
        (global $counter (mut i32) (i32.const 0))
        (func (export "next") (result i32)
            (global.set $counter (i32.add (global.get $counter) (i32.const 1)))
            (global.get $counter)))
"#;

const TRAP: &str = r#"
    (module
        (func (export "boom")
            unreachable))
"#;

const IMPORTS: &str = r#"
    (module
        (import "env" "x" (func $x))
        (func (export "run")
            (call $x)))
"#;

fn manifest(name: &str, abi: u32) -> Manifest {
    Manifest {
        name: name.to_owned(),
        abi,
    }
}

#[test]
fn calling_before_load_is_not_loaded() {
    let mut registry = Registry::new(1);
    assert_eq!(registry.active(), None);
    assert_eq!(registry.call("add", &[1, 2]), Err(RegistryError::NotLoaded));
}

#[test]
fn load_and_call_the_active_plugin() {
    let mut registry = Registry::new(1);
    registry.load(manifest("calc", 1), CALC_V1).expect("load");
    assert_eq!(registry.active(), Some(&manifest("calc", 1)));
    assert_eq!(registry.call("add", &[2, 3]), Ok(vec![5]));
}

#[test]
fn reload_swaps_to_the_new_behaviour() {
    let mut registry = Registry::new(1);
    registry.load(manifest("calc", 1), CALC_V1).expect("load");
    registry
        .reload(manifest("calc", 1), CALC_V2)
        .expect("reload");
    assert_eq!(registry.call("add", &[2, 3]), Ok(vec![6]));
    assert_eq!(registry.active(), Some(&manifest("calc", 1)));
}

#[test]
fn reload_starts_a_fresh_guest_state() {
    let mut registry = Registry::new(1);
    registry
        .load(manifest("counter", 1), COUNTER)
        .expect("load");
    assert_eq!(registry.call("next", &[]), Ok(vec![1]));
    assert_eq!(registry.call("next", &[]), Ok(vec![2]));
    registry
        .reload(manifest("counter", 1), COUNTER)
        .expect("reload");
    assert_eq!(registry.call("next", &[]), Ok(vec![1]));
}

#[test]
fn an_abi_mismatch_is_rejected_and_keeps_the_old_plugin() {
    let mut registry = Registry::new(1);
    registry.load(manifest("calc", 1), CALC_V1).expect("load");
    assert_eq!(
        registry
            .reload(manifest("calc", 2), CALC_V2)
            .expect_err("abi mismatch"),
        RegistryError::IncompatibleAbi {
            expected: 1,
            found: 2,
        }
    );
    assert_eq!(registry.call("add", &[2, 3]), Ok(vec![5]));
    assert_eq!(registry.active(), Some(&manifest("calc", 1)));
}

#[test]
fn a_broken_reload_keeps_the_old_plugin() {
    let mut registry = Registry::new(1);
    registry.load(manifest("calc", 1), CALC_V1).expect("load");
    assert!(matches!(
        registry.reload(manifest("calc", 1), "not wasm"),
        Err(RegistryError::Compile(_))
    ));
    assert_eq!(registry.call("add", &[2, 3]), Ok(vec![5]));
    assert!(matches!(
        registry.reload(manifest("calc", 1), IMPORTS),
        Err(RegistryError::Instantiate(_))
    ));
    assert_eq!(registry.call("add", &[2, 3]), Ok(vec![5]));
}

#[test]
fn a_bad_manifest_on_load_is_rejected_and_a_trap_is_typed() {
    let mut registry = Registry::new(1);
    assert_eq!(
        registry
            .load(manifest("calc", 0), CALC_V1)
            .expect_err("abi"),
        RegistryError::IncompatibleAbi {
            expected: 1,
            found: 0,
        }
    );
    assert_eq!(registry.active(), None);

    registry.load(manifest("trap", 1), TRAP).expect("load");
    assert!(matches!(
        registry.call("boom", &[]),
        Err(RegistryError::Trap(_))
    ));
    assert!(matches!(
        registry.call("boom", &[]),
        Err(RegistryError::Trap(_))
    ));
}
