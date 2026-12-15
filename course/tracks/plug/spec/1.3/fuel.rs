//! What `plug/1.3-fuel` has to be true about.

use plug::fuel::{FuelError, FuelReport, run};

const ADD: &str = r#"
    (module
        (func (export "add") (param i32 i32) (result i32)
            local.get 0
            local.get 1
            i32.add))
"#;

const SUM: &str = r#"
    (module
        (func (export "sum") (param $n i32) (result i32)
            (local $i i32)
            (local $acc i32)
            (block $done
                (loop $again
                    (br_if $done (i32.ge_s (local.get $i) (local.get $n)))
                    (local.set $acc (i32.add (local.get $acc) (local.get $i)))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (br $again)))
            (local.get $acc)))
"#;

const SPIN: &str = r#"
    (module
        (func (export "spin")
            (loop $again
                (br $again))))
"#;

const TRAP: &str = r#"
    (module
        (func (export "boom")
            unreachable))
"#;

#[test]
fn a_budgeted_call_returns_results_and_reports_fuel() {
    let report = run(ADD, "add", &[2, 3], 1_000).expect("call");
    assert_eq!(report.results, [5]);
    assert!(report.fuel_used > 0);
    assert!(report.fuel_left < 1_000);
    assert_eq!(report.fuel_used + report.fuel_left, 1_000);
}

#[test]
fn the_same_call_consumes_the_same_fuel() {
    let first = run(SUM, "sum", &[10], 10_000).expect("first");
    let second = run(SUM, "sum", &[10], 10_000).expect("second");
    assert_eq!(first, second);
    assert_eq!(first.results, [45]);
}

#[test]
fn a_finite_loop_needs_enough_fuel() {
    assert_eq!(
        run(SUM, "sum", &[10], 10_000).map(|report: FuelReport| report.results),
        Ok(vec![45])
    );
    assert_eq!(run(SUM, "sum", &[10], 5), Err(FuelError::OutOfFuel));
}

#[test]
fn an_infinite_loop_stops_with_out_of_fuel() {
    assert_eq!(run(SPIN, "spin", &[], 100), Err(FuelError::OutOfFuel));
}

#[test]
fn a_generic_trap_is_not_out_of_fuel() {
    let error = run(TRAP, "boom", &[], 1_000).expect_err("traps");
    assert!(matches!(error, FuelError::Trap(_)), "{error:?}");
    assert_ne!(error, FuelError::OutOfFuel);
}

#[test]
fn compile_missing_export_and_bad_signature_are_typed() {
    assert!(matches!(
        run("not wasm", "add", &[], 100),
        Err(FuelError::Compile(_))
    ));
    assert_eq!(
        run(ADD, "nope", &[], 100),
        Err(FuelError::MissingExport("nope".to_owned()))
    );
    assert_eq!(
        run(ADD, "add", &[1], 100),
        Err(FuelError::BadSignature("add".to_owned()))
    );
}
