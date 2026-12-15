//! probe = "wasm/embedding@apply"
//! title = "Look up the export, check the all-i32 signature, call it, and map a trap"
//! hint = "Unknown export is MissingExport(name); wrong arity is BadSignature(name); a body returning Err is Trap(message); a good call collects its i32 results."
//!
//! Step `plug/1.1-embedding` wraps the interpreter in a small Plugin type: load compiles and
//! instantiates a module, call finds an exported function, checks that its signature is
//! all-i32 and matches the arguments, calls it, and collects its results. This probe strips the
//! interpreter to a table of exports so the exercise is the typed call boundary.
//!
//! ## What you write
//!
//! [`call`] — find `export` in `module.exports`:
//!
//! * unknown name → `Err(CallError::MissingExport(name))`;
//! * `args.len() != export.arity` → `Err(CallError::BadSignature(name))`;
//! * otherwise invoke the body: `Ok(results)` when it succeeds, or `Err(CallError::Trap(message))`
//!   when it reports a trap.
//!
//! ## What the tests ask
//!
//! A matching export returns its results; state inside a closure persists across calls; a
//! missing export is named; wrong arity is a bad signature; a trap is typed and a later call
//! still works; and a function may return several i32 results.

/// What went wrong at the host boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallError {
    /// The module has no function with this export name.
    MissingExport(String),
    /// The arguments do not match the export's arity.
    BadSignature(String),
    /// The guest trapped.
    Trap(String),
}

/// One exported function: its name, arity, and body.
pub struct Export {
    /// The export name.
    pub name: String,
    /// How many i32 arguments the function takes.
    pub arity: usize,
    /// The guest body: `Ok(results)` or `Err(trap message)`.
    pub body: Box<dyn FnMut(&[i32]) -> Result<Vec<i32>, String>>,
}

/// A loaded module's exports.
pub struct Module {
    /// The exported functions.
    pub exports: Vec<Export>,
}

/// Call `export` in `module` with `args`.
///
/// # Errors
///
/// [`CallError::MissingExport`] when the name is absent, [`CallError::BadSignature`] when the
/// arity differs, and [`CallError::Trap`] when the body traps.
pub fn call(module: &mut Module, export: &str, args: &[i32]) -> Result<Vec<i32>, CallError> {
    let Some(function) = module
        .exports
        .iter_mut()
        .find(|candidate| candidate.name == export)
    else {
        return Err(CallError::MissingExport(export.to_owned()));
    };
    if function.arity != args.len() {
        return Err(CallError::BadSignature(export.to_owned()));
    }
    (function.body)(args).map_err(CallError::Trap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn export(
        name: &str,
        arity: usize,
        body: impl FnMut(&[i32]) -> Result<Vec<i32>, String> + 'static,
    ) -> Export {
        Export {
            name: name.to_owned(),
            arity,
            body: Box::new(body),
        }
    }

    fn calculator() -> Module {
        Module {
            exports: vec![
                export("add", 2, |args| Ok(vec![args[0] + args[1]])),
                export("answer", 0, |_| Ok(vec![42])),
                export("pair", 0, |_| Ok(vec![1, 2])),
                export("boom", 0, |_| Err("unreachable".to_owned())),
            ],
        }
    }

    #[test]
    fn a_matching_export_returns_its_results() {
        let mut module = calculator();
        assert_eq!(call(&mut module, "add", &[2, 3]), Ok(vec![5]));
        assert_eq!(call(&mut module, "answer", &[]), Ok(vec![42]));
        assert_eq!(call(&mut module, "pair", &[]), Ok(vec![1, 2]));
    }

    #[test]
    fn state_inside_the_plugin_persists_across_calls() {
        let counter = Cell::new(0);
        let mut module = Module {
            exports: vec![export("next", 0, move |_| {
                counter.set(counter.get() + 1);
                Ok(vec![counter.get()])
            })],
        };
        assert_eq!(call(&mut module, "next", &[]), Ok(vec![1]));
        assert_eq!(call(&mut module, "next", &[]), Ok(vec![2]));
    }

    #[test]
    fn a_missing_export_is_named() {
        let mut module = calculator();
        assert_eq!(
            call(&mut module, "nope", &[]),
            Err(CallError::MissingExport("nope".to_owned()))
        );
    }

    #[test]
    fn a_wrong_arity_is_a_bad_signature() {
        let mut module = calculator();
        assert_eq!(
            call(&mut module, "add", &[1]),
            Err(CallError::BadSignature("add".to_owned()))
        );
        assert_eq!(
            call(&mut module, "add", &[1, 2, 3]),
            Err(CallError::BadSignature("add".to_owned()))
        );
    }

    #[test]
    fn a_trap_is_typed_and_later_calls_still_work() {
        let mut module = calculator();
        assert_eq!(
            call(&mut module, "boom", &[]),
            Err(CallError::Trap("unreachable".to_owned()))
        );
        assert_eq!(call(&mut module, "add", &[1, 2]), Ok(vec![3]));
    }
}
