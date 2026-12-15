//! A WebAssembly plugin host: embedding, the memory ABI, fuel, limits, a default-deny capability
//! list, hot reload, and the plugin drill.
//!
//! The guest runs in an interpreter (`wasmi`); the host exposes only the imports on its allow-list
//! and every failure is a typed error.

/// The version of the service.
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

// The region later scaffolds are allowed to write into (authoring.md §5). A scaffold may
// only *insert* lines inside it, and only *remove* nothing.
// kiln:scaffold:begin
// kiln:scaffold:end

/// What went wrong while compiling, instantiating, or calling a plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginError {
    /// The module text or binary did not compile.
    Compile(String),
    /// Instantiation failed (an unresolved import, a failing start function, ...).
    Instantiate(String),
    /// The requested export is not an exported function.
    MissingExport(String),
    /// The export's signature is not all-i32 or its arity does not match the arguments.
    BadSignature(String),
    /// The call trapped (unreachable, out of bounds, division by zero, ...).
    Trap(String),
}

/// A loaded plugin: a `wasmi` store and the instance running inside it.
#[derive(Debug)]
pub struct Plugin;

impl Plugin {
    /// Compile and instantiate a WAT module that imports nothing.
    ///
    /// # Errors
    ///
    /// [`PluginError::Compile`] for a module that does not parse or validate,
    /// [`PluginError::Instantiate`] for an unresolved import or a failing start function.
    pub fn load(wat: &str) -> Result<Self, PluginError> {
        let _ = wat;
        todo!("compile the module, create a Store and Linker, instantiate it, and keep both")
    }

    /// Call an exported function whose parameters and results are all i32.
    ///
    /// # Errors
    ///
    /// [`PluginError::MissingExport`] when the export is absent,
    /// [`PluginError::BadSignature`] when it is not an all-i32 function of this arity, and
    /// [`PluginError::Trap`] when the call traps.
    pub fn call(&mut self, export: &str, args: &[i32]) -> Result<Vec<i32>, PluginError> {
        let _ = (export, args);
        todo!("look up the export, check its signature, call it, and collect i32 results")
    }
}
