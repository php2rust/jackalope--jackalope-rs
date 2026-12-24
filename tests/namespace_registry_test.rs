//! Upstream: jackalope/jackalope tests/Jackalope/NamespaceRegistryTest.php

use std::sync::Arc;
use std::thread;

use php2rs_jackalope_jackalope::NamespaceRegistry;
use php2rs_phpcr_phpcr::{NamespaceException, NamespaceRegistryInterface};

use crate::support::{StubTransport, throws};

const BEASTIE: (&str, &str) = ("beastie", "http://beastie.lo/beastie/1.0");

/// The prefixes that each registry has.
const DEFAULT_PREFIXES: [&str; 6] = ["jcr", "sv", "nt", "mix", "xml", ""];

/// The registry with its transport. `Drop` makes the check of
/// `$this->once()`.
struct Fixture {
    registry: NamespaceRegistry,
    transport: Arc<StubTransport>,
    must_ask_once: bool,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if self.must_ask_once && !thread::panicking() {
            assert_eq!(self.transport.calls("getNamespaces").len(), 1);
        }
    }
}

/// `getNamespaceRegistry()`.
fn registry(namespaces: &[(&str, &str)], must_ask_once: bool) -> Fixture {
    let transport = Arc::new(StubTransport {
        namespaces: namespaces
            .iter()
            .map(|&(prefix, uri)| (prefix.to_owned(), uri.to_owned()))
            .collect(),
        ..StubTransport::default()
    });
    Fixture {
        registry: NamespaceRegistry::new(Arc::clone(&transport) as _),
        transport,
        must_ask_once,
    }
}

/// Upstream reads the private field `userNamespaces`. The registry gives the
/// same namespaces after the default ones.
#[test]
fn testConstruct() {
    let own_xml = [("xml", "http://beastie.lo/xml/1.0")];
    for (expected, namespaces) in [
        // prefix not in default namespaces
        (vec![BEASTIE], &[BEASTIE]),
        // prefix in default namespaces
        (vec![], &own_xml),
    ] {
        let registry = registry(namespaces, false);
        let all = registry.registry.get_namespaces().unwrap();
        let user: Vec<_> = all
            .iter()
            .map(|(prefix, uri)| (prefix.as_str(), uri.as_str()))
            .skip(DEFAULT_PREFIXES.len())
            .collect();
        assert_eq!(user, expected);
        assert_eq!(registry.transport.calls("getNamespaces").len(), 1);
    }
}

#[test]
fn testGetPrefixes() {
    let registry = registry(&[BEASTIE], true);
    let expected = [&DEFAULT_PREFIXES[..], &["beastie"]].concat();
    assert_eq!(registry.registry.get_prefixes().unwrap(), expected);
}

#[test]
fn testGetPrefixFromDefaultNamespace() {
    let registry = registry(&[], false);
    let prefix = registry
        .registry
        .get_prefix("http://www.w3.org/XML/1998/namespace");
    assert_eq!(prefix.unwrap(), "xml");
}

#[test]
fn testGetPrefixFromUserNamespace() {
    let registry = registry(&[BEASTIE], true);
    let prefix = registry.registry.get_prefix(BEASTIE.1);
    assert_eq!(prefix.unwrap(), "beastie");
}

#[test]
fn testGetPrefixExpectingNamespaceException() {
    let registry = registry(&[BEASTIE], true);
    throws::<NamespaceException>(registry.registry.get_prefix("InvalidURI"));
}

#[test]
fn testGetUris() {
    let registry = registry(&[BEASTIE], true);
    assert_eq!(
        registry.registry.get_uris().unwrap(),
        [
            "http://www.jcp.org/jcr/1.0",
            "http://www.jcp.org/jcr/sv/1.0",
            "http://www.jcp.org/jcr/nt/1.0",
            "http://www.jcp.org/jcr/mix/1.0",
            "http://www.w3.org/XML/1998/namespace",
            "",
            BEASTIE.1,
        ]
    );
}

#[test]
fn testGetUriFromDefaultNamespace() {
    let registry = registry(&[], true);
    assert_eq!(
        registry.registry.get_uri("xml").unwrap(),
        "http://www.w3.org/XML/1998/namespace"
    );
}

#[test]
fn testGetUriFromUserNamespace() {
    let registry = registry(&[BEASTIE], true);
    assert_eq!(registry.registry.get_uri("beastie").unwrap(), BEASTIE.1);
}

#[test]
fn testGetUriExpectingNamespaceException() {
    let registry = registry(&[], true);
    throws::<NamespaceException>(registry.registry.get_uri("beastie"));
}

#[test]
fn testCheckPrefix() {
    let registry = registry(&[], false);
    registry.registry.check_prefix("beastie").unwrap();
}

#[test]
fn testCheckPrefixExpexctingNamespaceException() {
    for prefix in [
        // XML as prefix
        "xml", // prefix in list of default namespaces
        "jcr", // empty prefix
        "",
    ] {
        let registry = registry(&[], false);
        throws::<NamespaceException>(registry.registry.check_prefix(prefix));
    }
}
