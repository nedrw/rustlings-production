//! What `plug/1.5-capability-deny` has to be true about.

use plug::capability::{CapabilityError, Sandbox};

const LOG: &str = r#"
    (module
        (import "env" "log" (func $log (param i32)))
        (func (export "record")
            (call $log (i32.const 5))))
"#;

const VERSION: &str = r#"
    (module
        (import "env" "version" (func $version (result i32)))
        (func (export "get") (result i32)
            (call $version)))
"#;

const BOTH: &str = r#"
    (module
        (import "env" "log" (func $log (param i32)))
        (import "env" "version" (func $version (result i32)))
        (func (export "both") (result i32)
            (call $log (i32.const 3))
            (call $version)))
"#;

const SECRET: &str = r#"
    (module
        (import "env" "secret" (func $secret (param i32)))
        (func (export "poke")
            (call $secret (i32.const 1))))
"#;

const OTHER_NAMESPACE: &str = r#"
    (module
        (import "other" "log" (func $log (param i32)))
        (func (export "poke")
            (call $log (i32.const 1))))
"#;

const ADD: &str = r#"
    (module
        (func (export "add") (param i32 i32) (result i32)
            local.get 0
            local.get 1
            i32.add))
"#;

#[test]
fn an_allowed_import_is_registered_and_called() {
    let mut sandbox = Sandbox::load(LOG, &["log"]).expect("load");
    assert_eq!(sandbox.call("record", &[]), Ok(vec![]));
    assert_eq!(sandbox.logs(), &[5]);
}

#[test]
fn an_unlisted_known_import_is_denied() {
    assert_eq!(
        Sandbox::load(LOG, &[]).expect_err("denied"),
        CapabilityError::Denied {
            module: "env".to_owned(),
            name: "log".to_owned(),
        }
    );
    assert_eq!(
        Sandbox::load(VERSION, &["log"]).expect_err("denied"),
        CapabilityError::Denied {
            module: "env".to_owned(),
            name: "version".to_owned(),
        }
    );
}

#[test]
fn an_unknown_import_is_denied_even_if_the_allow_list_names_it() {
    assert_eq!(
        Sandbox::load(SECRET, &["secret"]).expect_err("denied"),
        CapabilityError::Denied {
            module: "env".to_owned(),
            name: "secret".to_owned(),
        }
    );
}

#[test]
fn an_import_outside_the_env_namespace_is_denied() {
    assert_eq!(
        Sandbox::load(OTHER_NAMESPACE, &["log"]).expect_err("denied"),
        CapabilityError::Denied {
            module: "other".to_owned(),
            name: "log".to_owned(),
        }
    );
}

#[test]
fn only_the_allowed_functions_are_linked() {
    assert_eq!(
        Sandbox::load(BOTH, &["log"]).expect_err("version denied"),
        CapabilityError::Denied {
            module: "env".to_owned(),
            name: "version".to_owned(),
        }
    );
    let mut sandbox = Sandbox::load(BOTH, &["log", "version"]).expect("load");
    assert_eq!(sandbox.call("both", &[]), Ok(vec![7]));
    assert_eq!(sandbox.logs(), &[3]);
}

#[test]
fn a_module_with_no_imports_loads_under_any_list() {
    let mut sandbox = Sandbox::load(ADD, &[]).expect("load");
    assert_eq!(sandbox.call("add", &[2, 3]), Ok(vec![5]));
    assert_eq!(
        sandbox.call("nope", &[]),
        Err(CapabilityError::MissingExport("nope".to_owned()))
    );
}
