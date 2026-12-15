//! probe = "wasm/capability-deny@apply"
//! title = "The host links only imports that are known, in env, and on the allow-list"
//! hint = "For each import check namespace == env, the name is in the host catalog (log, version), and it is in allowed; deny with the module and name; answer the registered names in catalog order."
//!
//! Step `plug/1.5-capability-deny` makes the host a whitelist: every import is inspected before
//! instantiation and must be in the `env` namespace, implemented by the host, and allowed by the
//! operator. Only the allowed host functions are linked.
//!
//! ## What you write
//!
//! [`link`] — for `imports` (namespace, name) in order:
//! * if the namespace is not `env`, or the name is not in the host catalog
//!   (`log`, `version`), or the name is not in `allowed`, answer
//!   `Err(CapabilityError::Denied { module, name })`;
//! * otherwise, after every import checks out, answer the host functions registered in the
//!   linker: the catalog entries that appear in `allowed`, in catalog order.
//!
//! ## What the tests ask
//!
//! An allowed known import links; an unlisted import is denied with its module and name; an
//! unknown import is denied even when the allow-list names it; another namespace is denied; and
//! the registered list is in catalog order and ignores names outside the catalog.

/// Why an import was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CapabilityError {
    /// The import is outside the allow-list or unknown to the host.
    Denied {
        /// The import's namespace.
        module: String,
        /// The import's name.
        name: String,
    },
}

/// The host functions this host implements, in registration order.
pub const HOST_CATALOG: [&str; 2] = ["log", "version"];

/// Check `imports` against `allowed` and answer the registered host functions.
///
/// # Errors
///
/// [`CapabilityError::Denied`] for the first import that is not in `env`, not in the host
/// catalog, or not allowed.
pub fn link(
    imports: &[(&str, &str)],
    allowed: &[&str],
) -> Result<Vec<&'static str>, CapabilityError> {
    for (module, name) in imports {
        if *module != "env" || !HOST_CATALOG.contains(name) || !allowed.contains(name) {
            return Err(CapabilityError::Denied {
                module: (*module).to_owned(),
                name: (*name).to_owned(),
            });
        }
    }
    Ok(HOST_CATALOG
        .iter()
        .copied()
        .filter(|name| allowed.contains(name))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_allowed_known_import_links() {
        assert_eq!(link(&[("env", "log")], &["log"]), Ok(vec!["log"]));
        assert_eq!(
            link(&[("env", "version")], &["version"]),
            Ok(vec!["version"])
        );
    }

    #[test]
    fn an_unlisted_import_is_denied_with_module_and_name() {
        assert_eq!(
            link(&[("env", "log")], &[]),
            Err(CapabilityError::Denied {
                module: "env".to_owned(),
                name: "log".to_owned(),
            })
        );
    }

    #[test]
    fn an_unknown_import_is_denied_even_if_the_allow_list_names_it() {
        assert_eq!(
            link(&[("env", "secret")], &["secret"]),
            Err(CapabilityError::Denied {
                module: "env".to_owned(),
                name: "secret".to_owned(),
            })
        );
    }

    #[test]
    fn another_namespace_is_denied() {
        assert_eq!(
            link(&[("other", "log")], &["log"]),
            Err(CapabilityError::Denied {
                module: "other".to_owned(),
                name: "log".to_owned(),
            })
        );
    }

    #[test]
    fn the_registered_list_is_in_catalog_order_and_ignores_unknown_allowed_names() {
        let imports = [("env", "version"), ("env", "log")];
        let allowed = ["version", "secret", "log"];
        assert_eq!(link(&imports, &allowed), Ok(vec!["log", "version"]));
        assert_eq!(link(&[], &["log", "version"]), Ok(vec!["log", "version"]));
        assert_eq!(link(&[], &["log", "secret"]), Ok(vec!["log"]));
    }
}
