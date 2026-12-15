//! probe = "wasm/fuel@apply"
//! title = "A fuel budget bounds a program: OutOfFuel is a typed error, separate from a trap"
//! hint = "Before every step, if fuel is zero return OutOfFuel; otherwise charge one fuel and run the step; Done returns the report with fuel left, Trap returns Trap, not OutOfFuel."
//!
//! Step `plug/1.3-fuel` gives the host a deterministic budget for guest work: each instruction
//! costs fuel, a call that runs out traps with `OutOfFuel`, and the host reports fuel used and
//! left. This probe models a program as a sequence of `step()` calls so the exercise is the
//! budget loop and the two distinct error kinds.
//!
//! ## What you write
//!
//! [`run`] — loop:
//! * if `fuel` is zero, answer `Err(FuelError::OutOfFuel)` before calling `step`;
//! * otherwise subtract one, add one to `steps`, and call `program.step()`;
//! * `Step::Done(result)` answers `Ok(Report { result, steps, fuel_left })`;
//! * `Step::Trap(message)` answers `Err(FuelError::Trap(message))`;
//! * `Step::Continue` loops.
//!
//! ## What the tests ask
//!
//! A finite program reports its result, steps and fuel left; a tight budget is exact (budget 3
//! succeeds, budget 2 runs out); an infinite loop runs out; a trap is `Trap`, not `OutOfFuel`;
//! zero fuel runs out before the first step; and the same program and budget are deterministic.

/// One step's outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Keep going.
    Continue,
    /// Finish with this result.
    Done(i32),
    /// Trap with this message.
    Trap(String),
}

/// A program the budget loop steps through.
pub trait Program {
    /// Run one step.
    fn step(&mut self) -> Step;
}

/// What a completed program produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The program's final result.
    pub result: i32,
    /// How many steps ran.
    pub steps: u64,
    /// Fuel left in the budget.
    pub fuel_left: u64,
}

/// Why a program did not finish.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FuelError {
    /// The budget ran out before the program finished.
    OutOfFuel,
    /// The program trapped.
    Trap(String),
}

/// Run `program` under a budget of `budget` steps.
///
/// # Errors
///
/// [`FuelError::OutOfFuel`] when the budget reaches zero before `Done`, and
/// [`FuelError::Trap`] when the program traps.
pub fn run(program: &mut impl Program, budget: u64) -> Result<Report, FuelError> {
    let mut fuel = budget;
    let mut steps = 0u64;
    loop {
        if fuel == 0 {
            return Err(FuelError::OutOfFuel);
        }
        fuel -= 1;
        steps += 1;
        match program.step() {
            Step::Continue => {}
            Step::Done(result) => {
                return Ok(Report {
                    result,
                    steps,
                    fuel_left: fuel,
                });
            }
            Step::Trap(message) => return Err(FuelError::Trap(message)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Countdown {
        left: u64,
    }

    impl Program for Countdown {
        fn step(&mut self) -> Step {
            if self.left == 0 {
                Step::Done(42)
            } else {
                self.left -= 1;
                Step::Continue
            }
        }
    }

    struct Spinner;

    impl Program for Spinner {
        fn step(&mut self) -> Step {
            Step::Continue
        }
    }

    struct Trapper {
        left: u64,
    }

    impl Program for Trapper {
        fn step(&mut self) -> Step {
            if self.left == 0 {
                Step::Trap("unreachable".to_owned())
            } else {
                self.left -= 1;
                Step::Continue
            }
        }
    }

    #[test]
    fn a_finite_program_reports_result_steps_and_fuel_left() {
        let report = run(&mut Countdown { left: 2 }, 5).expect("finishes");
        assert_eq!(
            report,
            Report {
                result: 42,
                steps: 3,
                fuel_left: 2,
            }
        );
    }

    #[test]
    fn a_tight_budget_is_exact() {
        assert_eq!(
            run(&mut Countdown { left: 2 }, 3),
            Ok(Report {
                result: 42,
                steps: 3,
                fuel_left: 0,
            })
        );
        assert_eq!(
            run(&mut Countdown { left: 2 }, 2),
            Err(FuelError::OutOfFuel)
        );
    }

    #[test]
    fn an_infinite_loop_runs_out_of_fuel() {
        assert_eq!(run(&mut Spinner, 4), Err(FuelError::OutOfFuel));
    }

    #[test]
    fn a_trap_is_not_out_of_fuel() {
        let error = run(&mut Trapper { left: 1 }, 100).expect_err("traps");
        assert_eq!(error, FuelError::Trap("unreachable".to_owned()));
        assert_ne!(error, FuelError::OutOfFuel);
    }

    #[test]
    fn zero_fuel_runs_out_before_the_first_step() {
        assert_eq!(
            run(&mut Countdown { left: 0 }, 0),
            Err(FuelError::OutOfFuel)
        );
    }

    #[test]
    fn the_same_program_and_budget_are_deterministic() {
        let first = run(&mut Countdown { left: 5 }, 10).expect("first");
        let second = run(&mut Countdown { left: 5 }, 10).expect("second");
        assert_eq!(first, second);
    }
}
