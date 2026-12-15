//! probe = "wasm/hot-reload@apply"
//! title = "Reload checks the ABI first, builds the replacement first, and keeps the old plugin on failure"
//! hint = "Mismatched ABI is IncompatibleAbi before looking at the candidate; an Err candidate with a matching ABI is LoadFailed and keeps the old plugin; an Ok candidate swaps in."
//!
//! Step `plug/1.6-hot-reload` puts a lifecycle around plugins: the manifest carries an ABI
//! version, the registry checks it, and a reload swaps in the new plugin only when loading
//! succeeded — a failed reload leaves the old plugin serving.
//!
//! ## What you write
//!
//! * [`Registry::load`] and [`Registry::reload`] — check `manifest.abi == host abi` first,
//!   answering `IncompatibleAbi { expected, found }` otherwise; then accept the candidate:
//!   `Err(message)` answers `LoadFailed(message)` and leaves the active plugin untouched, `Ok`
//!   replaces the active plugin and its manifest;
//! * [`Registry::call`] — the active plugin's answer, or `NotLoaded`;
//! * [`Registry::active`] — the active manifest, if any.
//!
//! ## What the tests ask
//!
//! Calling before load is `NotLoaded`; load activates a plugin; reload swaps its answer; an ABI
//! mismatch is rejected before the candidate is examined and keeps the old plugin; a failed load
//! keeps the old plugin; and a bad manifest on first load leaves the registry empty.

/// What a plugin declares about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// The plugin's name.
    pub name: String,
    /// The host ABI version the plugin was built for.
    pub abi: u32,
}

/// A built plugin, reduced to the answer it gives to the host's call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plugin {
    /// The answer this plugin returns.
    pub answer: i32,
}

/// What went wrong in the registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    /// The manifest's ABI version does not match the host's.
    IncompatibleAbi {
        /// The host's ABI version.
        expected: u32,
        /// The manifest's ABI version.
        found: u32,
    },
    /// Building the candidate failed; the old plugin is still active.
    LoadFailed(String),
    /// A call arrived before any plugin was loaded.
    NotLoaded,
}

/// One active plugin at a time.
#[derive(Debug)]
pub struct Registry {
    abi: u32,
    active: Option<(Manifest, Plugin)>,
}

impl Registry {
    /// A registry for host ABI `abi` with no active plugin.
    #[must_use]
    pub fn new(abi: u32) -> Self {
        Self { abi, active: None }
    }

    /// Load the first plugin (or replace the active one).
    ///
    /// # Errors
    ///
    /// [`RegistryError::IncompatibleAbi`] before the candidate is examined, or
    /// [`RegistryError::LoadFailed`] when the candidate is `Err`.
    pub fn load(
        &mut self,
        manifest: Manifest,
        candidate: Result<Plugin, String>,
    ) -> Result<(), RegistryError> {
        if manifest.abi != self.abi {
            return Err(RegistryError::IncompatibleAbi {
                expected: self.abi,
                found: manifest.abi,
            });
        }
        let plugin = candidate.map_err(RegistryError::LoadFailed)?;
        self.active = Some((manifest, plugin));
        Ok(())
    }

    /// Reload the active plugin with the same swap-after-load rule.
    ///
    /// # Errors
    ///
    /// The same as [`Registry::load`]; the old plugin stays active on any error.
    pub fn reload(
        &mut self,
        manifest: Manifest,
        candidate: Result<Plugin, String>,
    ) -> Result<(), RegistryError> {
        if manifest.abi != self.abi {
            return Err(RegistryError::IncompatibleAbi {
                expected: self.abi,
                found: manifest.abi,
            });
        }
        let plugin = candidate.map_err(RegistryError::LoadFailed)?;
        self.active = Some((manifest, plugin));
        Ok(())
    }

    /// The active plugin's answer.
    ///
    /// # Errors
    ///
    /// [`RegistryError::NotLoaded`] when there is no active plugin.
    pub fn call(&self) -> Result<i32, RegistryError> {
        self.active
            .as_ref()
            .map(|(_, plugin)| plugin.answer)
            .ok_or(RegistryError::NotLoaded)
    }

    /// The active plugin's manifest, if any.
    #[must_use]
    pub fn active(&self) -> Option<&Manifest> {
        self.active.as_ref().map(|(manifest, _)| manifest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(name: &str, abi: u32) -> Manifest {
        Manifest {
            name: name.to_owned(),
            abi,
        }
    }

    #[test]
    fn calling_before_load_is_not_loaded() {
        let registry = Registry::new(1);
        assert_eq!(registry.call(), Err(RegistryError::NotLoaded));
        assert_eq!(registry.active(), None);
    }

    #[test]
    fn load_activates_a_plugin() {
        let mut registry = Registry::new(1);
        registry
            .load(manifest("calc", 1), Ok(Plugin { answer: 5 }))
            .expect("load");
        assert_eq!(registry.call(), Ok(5));
        assert_eq!(registry.active(), Some(&manifest("calc", 1)));
    }

    #[test]
    fn reload_swaps_the_answer() {
        let mut registry = Registry::new(1);
        registry
            .load(manifest("calc", 1), Ok(Plugin { answer: 5 }))
            .expect("load");
        registry
            .reload(manifest("calc", 1), Ok(Plugin { answer: 6 }))
            .expect("reload");
        assert_eq!(registry.call(), Ok(6));
    }

    #[test]
    fn an_abi_mismatch_is_rejected_before_the_candidate_and_keeps_the_old_plugin() {
        let mut registry = Registry::new(1);
        registry
            .load(manifest("calc", 1), Ok(Plugin { answer: 5 }))
            .expect("load");
        assert_eq!(
            registry
                .reload(manifest("calc", 2), Ok(Plugin { answer: 6 }))
                .expect_err("abi"),
            RegistryError::IncompatibleAbi {
                expected: 1,
                found: 2,
            }
        );
        assert_eq!(registry.call(), Ok(5));
        assert_eq!(registry.active(), Some(&manifest("calc", 1)));
        assert_eq!(
            registry
                .reload(manifest("calc", 2), Err("broken".to_owned()))
                .expect_err("abi first"),
            RegistryError::IncompatibleAbi {
                expected: 1,
                found: 2,
            }
        );
    }

    #[test]
    fn a_failed_load_keeps_the_old_plugin() {
        let mut registry = Registry::new(1);
        registry
            .load(manifest("calc", 1), Ok(Plugin { answer: 5 }))
            .expect("load");
        assert_eq!(
            registry
                .reload(manifest("calc", 1), Err("compile error".to_owned()))
                .expect_err("failed"),
            RegistryError::LoadFailed("compile error".to_owned())
        );
        assert_eq!(registry.call(), Ok(5));
        assert_eq!(registry.active(), Some(&manifest("calc", 1)));
    }

    #[test]
    fn a_bad_manifest_on_first_load_leaves_the_registry_empty() {
        let mut registry = Registry::new(1);
        assert_eq!(
            registry
                .load(manifest("calc", 0), Ok(Plugin { answer: 5 }))
                .expect_err("abi"),
            RegistryError::IncompatibleAbi {
                expected: 1,
                found: 0,
            }
        );
        assert_eq!(registry.active(), None);
        assert_eq!(registry.call(), Err(RegistryError::NotLoaded));
    }
}
