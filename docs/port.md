# Jackalope

A port of `jackalope/jackalope` 2.0.1 (`6b1d94cb`): the PHPCR implementation
that works on a transport. MIT; Jackalope source and tests copyright Liip
and others. Unofficial, not affiliated with or endorsed by the Jackalope
project.

A transport keeps the data; `jackalope/jackalope-doctrine-dbal` has one for
databases. A program gives it to a `Repository`, and works with the
interfaces of `php2rs-phpcr-phpcr` from there:

```rust
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_jackalope_jackalope::transport::TransportInterface;
use php2rs_jackalope_jackalope::{Repository, RepositoryOptions};
use php2rs_phpcr_phpcr::{
    CredentialsInterface, NodeInterface, RepositoryInterface, SessionInterface, SimpleCredentials,
};

fn example(transport: Arc<dyn TransportInterface>) -> Result<(), Thrown> {
    let repository = Repository::new(None, transport, RepositoryOptions::default());
    let credentials: Arc<dyn CredentialsInterface> =
        Arc::new(SimpleCredentials::new("admin", "admin"));
    let session = repository.login(Some(&credentials), Some("default"))?;
    let news = session.get_root_node()?.add_node("news", None)?;
    news.set_property("title", &Value::from("Hello"), None)?;
    session.save()
}
```

| Contract | Source | Evidence |
|---|---|---|
| `Repository`, `Session`, `Workspace`, `NamespaceRegistry` | `src/Jackalope/` | their tests; recorded scenarios |
| `Node`, `Property`, `Item`: read, change, move, order, copy and remove; the states of an item | `Node.php`, `Property.php`, `Item.php` | their tests; recorded scenarios |
| `ObjectManager`: the items in memory, the order of the operations of `save()`, transactions | `ObjectManager.php` | `ObjectManagerTest`; the recorded calls of the transport |
| `node_type`: the manager, the definitions and templates, the XML reader, `NodeProcessor` | `NodeType/` | their tests; recorded scenarios |
| `import_export`: the system view and the document view, in both directions | `ImportExport/` | `ImportExportTest`; recorded texts |
| `query`: the query manager, the results, SQL1, SQL2, XPath and `qom` | `Query/` | their tests; recorded scenarios |
| `version`, `lock`, `transaction`, `observation` | `Version/`, `Lock/`, `Transaction/`, `Observation/` | the tests of the event filter and journal; recorded scenarios |
| `transport`: the interfaces for a transport, the operations, `BaseTransport`, the standard node types, the loggers and the logging wrappers | `Transport/` | the scenarios use all interfaces; tests of the loggers |
| `validation`: the path validators | `Validation/` | their tests |

The recorded scenarios (`tests/data/jackalope.json`) are 1,131 steps in 31
scenarios. PHP and the port do them with the same in-memory transport, and
the tests compare each answer and each call of the transport.

What PHP does in another way:

- The program keeps the session alive with its `Arc`. The items have a weak
  reference: a call on an item after the session is gone is a
  `LogicException`. The list of the open sessions is weak too.
- `instanceof` for the optional interfaces of a transport is the trait
  `OptionalInterfaces`.
- The factory cannot make an object from the name of any class, so
  `FactoryInterface` has a method for each class that a program can replace.
  A program registers its own classes by name. The other classes of this
  package do not go through the factory.
- `Node` is one type for `Node`, `Version` and `VersionHistory`;
  `NodeClass` says which one an object is.
- The options of `Repository` are `RepositoryOptions`. The first repository
  of a program decides if the `jackalope` streams exist.
- `getConstraints()` of the constraints is the function
  `query::qom::get_constraints()`.
- `register_node_type()` gives the new node type; PHP gives the definition
  that it got.
- `Node::set_property()` with null gives the removed property.
- The node type that declares an item of a template is `None`; PHP has an
  error, because the template has no node type.
- The caller in a `DebugStack` is the names of the functions in Rust.

Kept as upstream has it:

- The methods that throw "not implemented" upstream do so here, for example
  the merge of versions, shared nodes and life cycles.
- The error for an abstract child node has no second quotation mark.

Not reproduced, and so not claimed:

- `EventFilter::set_no_local()` cannot give an error in Rust. The
  `NotImplementedException` comes when the filter is used.
- Dates are those that `php_date` reads. Another text is an exception of the
  class `Unsupported`.
- The import reads the XML file at once. XML that the parser does not
  support (for example UTF-16) is an exception of the class `Unsupported`.
- `NodeIterator` and the prefetch of nodes ignore a row without a path. An
  ordering that is missing gives an empty text.
- An event journal keeps the events that it read, so that it can rewind.
- The warnings of PHP.
