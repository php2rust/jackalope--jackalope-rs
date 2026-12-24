//! Scenarios as PHP 8.4.27 answers them (`tests/data/jackalope.json`,
//! `oracle/recorders/jackalope.php`), with the same in-memory transport.
//!
//! Upstream: none

use std::any::Any;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::stream::temp_stream;
use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_jackalope_jackalope::query::RawColumn;
use php2rs_jackalope_jackalope::transport::TransportInterface;
use php2rs_jackalope_jackalope::{Factory, Repository, RepositoryOptions, Session};
use php2rs_phpcr_phpcr::{
    CredentialsInterface, PropertyType, RepositoryInterface, SimpleCredentials,
};
use php2rs_phpcr_phpcr_utils::ValueConverter;
use serde_json::Value as Json;

use crate::memory_transport::{EventData, MemoryTransport};
use crate::scenario_support::{Answer, Argument, Arguments, Object, Show, call};

static DATA: LazyLock<Json> =
    LazyLock::new(|| serde_json::from_str(include_str!("data/jackalope.json")).unwrap());

struct Scenario {
    name: String,
    transport: Arc<MemoryTransport>,
    repository: Arc<Repository>,
    variables: HashMap<String, Object>,
    ids: Vec<String>,
    /// The file that the scenario imports.
    file: PathBuf,
}

fn nothing() -> Answer {
    Answer {
        text: "null".to_owned(),
        object: None,
    }
}

fn text(json: &Json) -> String {
    json.as_str().unwrap().to_owned()
}

fn texts(json: &Json) -> Vec<String> {
    json.as_array().unwrap().iter().map(text).collect()
}

/// A value of JSON that has no objects.
fn plain(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(value) => Value::from(*value),
        Json::Number(number) => number
            .as_i64()
            .map_or_else(|| Value::from(number.as_f64().unwrap()), Value::from),
        Json::String(value) => Value::from(value.as_str()),
        Json::Array(_) | Json::Object(_) => panic!("{json} is not a plain value"),
    }
}

impl Scenario {
    fn new(name: &str, options: &Json) -> Self {
        let option = |name: &str| options[name].as_bool().unwrap_or(true);
        let transport = Arc::new(MemoryTransport::new());
        let repository = Repository::new(
            Some(Factory::new()),
            Arc::clone(&transport) as _,
            RepositoryOptions {
                transactions: option("transactions"),
                stream_wrapper: true,
                auto_last_modified: option("jackalope.auto_lastmodified"),
            },
        );
        let file = format!("import-{}.xml", name.replace(' ', "-"));
        let mut scenario = Self {
            name: name.to_owned(),
            transport,
            variables: HashMap::from([(
                "repository".to_owned(),
                Object::Repository(Arc::clone(&repository)),
            )]),
            repository,
            ids: Vec::new(),
            file: PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(file),
        };
        scenario.login("session", "admin", None).unwrap();
        scenario
    }

    fn login(&mut self, name: &str, user: &str, workspace: Option<&str>) -> Result<(), Thrown> {
        let mut credentials = SimpleCredentials::new(user, "password");
        credentials.set_attribute("color", Value::from("blue"))?;
        let credentials: Arc<dyn CredentialsInterface> = Arc::new(credentials);
        let session = self.repository.login(Some(&credentials), workspace)?;
        let workspace = session.get_workspace()?;
        let session = (session as Arc<dyn Any + Send + Sync>)
            .downcast::<Session>()
            .unwrap();
        self.variables
            .insert(name.to_owned(), Object::Session(session));
        self.variables
            .insert("workspace".to_owned(), Object::Workspace(workspace));
        Ok(())
    }

    fn argument(&self, json: &Json) -> Argument {
        match json {
            Json::String(name) if name.starts_with('$') => {
                Argument::Object(self.variables[&name[1..]].clone())
            }
            Json::Array(list) => {
                Argument::List(list.iter().map(|json| self.argument(json)).collect())
            }
            Json::Object(object) => {
                let (kind, content) = object.iter().next().unwrap();
                let content = text(content);
                match kind.as_str() {
                    "date" => {
                        let date = ValueConverter
                            .convert_type(
                                &Value::from(content),
                                PropertyType::DATE,
                                PropertyType::UNDEFINED,
                            )
                            .unwrap();
                        Argument::Value(date)
                    }
                    "stream" => Argument::Object(Object::Stream(temp_stream(content.as_bytes()))),
                    "file" => {
                        fs::write(&self.file, content).unwrap();
                        Argument::Value(Value::from(self.file.to_str().unwrap()))
                    }
                    _ => panic!("unknown argument {kind}"),
                }
            }
            json => Argument::Value(plain(json)),
        }
    }

    fn call(&mut self, target: &str, method: &str, json: &[Json]) -> Result<Answer, Thrown> {
        match (target, method) {
            ("new", "session") => {
                self.login(&text(&json[0]), &text(&json[1]), json[2].as_str())?;
            }
            ("new", "stream") => {
                let Argument::Object(stream) = self.argument(&json[0]) else {
                    panic!("not a stream");
                };
                return Ok(Answer {
                    text: stream.show(),
                    object: Some(stream),
                });
            }
            ("transport", "rows") => {
                let column = |column: &Json| RawColumn {
                    name: text(&column[0]),
                    value: plain(&column[1]),
                    selector_name: column[2].as_str().map(str::to_owned),
                };
                let rows = json[0].as_array().unwrap().iter();
                self.transport.set_rows(
                    rows.map(|row| row.as_array().unwrap().iter().map(column).collect())
                        .collect(),
                );
            }
            ("transport", "events") => {
                let events = json[0].as_array().unwrap().iter();
                let events = events.map(|event| EventData {
                    r#type: event["type"].as_i64().unwrap(),
                    path: text(&event["path"]),
                    at: event["at"].as_i64().unwrap(),
                    user: text(&event["user"]),
                    identifier: event["identifier"].as_str().map(str::to_owned),
                    user_data: event["userData"].as_str().map(str::to_owned),
                    info: event["info"].as_object().map_or_else(Vec::new, |info| {
                        let info = info.iter();
                        info.map(|(key, value)| (key.clone(), text(value)))
                            .collect()
                    }),
                    mixins: event["mixins"]
                        .as_array()
                        .map_or_else(Vec::new, |_| texts(&event["mixins"])),
                });
                self.transport.set_events(events.collect());
            }
            ("transport", "permissions") => self.transport.set_permissions(texts(&json[0])),
            ("transport", "fetchDepth") => {
                self.transport.set_fetch_depth(json[0].as_i64().unwrap());
            }
            ("transport", "dump") => {
                return Ok(Answer {
                    text: self.transport.dump().show(),
                    object: None,
                });
            }
            _ => {
                let arguments = json.iter().map(|json| self.argument(json)).collect();
                let object = self.variables[target].clone();
                return call(&object, method, &Arguments(arguments));
            }
        }
        Ok(nothing())
    }

    /// The same text for each run.
    fn normal(&mut self, text: &str) -> String {
        static PATTERNS: LazyLock<[Pcre; 3]> = LazyLock::new(|| {
            [
                r"/20(2[4-9]|[3-9]\d)-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?([+-]\d\d:\d\d|Z)/",
                r"/\b(my:hint|my:|jcr:)\d+/",
                "/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/",
            ]
            .map(|pattern| Pcre::new(pattern.as_bytes()).unwrap())
        });
        let [date, random, uuid] = &*PATTERNS;
        let text = date.replace(text.as_bytes(), b"NOW").unwrap();
        let text = random.replace(&text, b"$1RANDOM").unwrap();
        let text = String::from_utf8(text).unwrap();
        let file = self.file.to_str().unwrap();
        let text = text
            .replace(&file.show().replace('"', ""), "FILE")
            .replace(file, "FILE");
        let text = uuid
            .replace_callback(text.as_bytes(), |groups| {
                let id = String::from_utf8(groups[0].unwrap().to_vec()).unwrap();
                let index = self.ids.iter().position(|known| *known == id);
                let index = index.unwrap_or_else(|| {
                    self.ids.push(id);
                    self.ids.len() - 1
                });
                format!("uuid{}", index + 1).into_bytes()
            })
            .unwrap();
        String::from_utf8(text).unwrap()
    }

    /// Does one step and gives the differences from the answers of PHP.
    fn step(&mut self, step: &Json) -> Option<String> {
        let command = step["step"].as_str().unwrap();
        let (variable, called) = command
            .split_once(" = ")
            .map_or((None, command), |(variable, called)| {
                (Some(variable), called)
            });
        let (target, method) = called.split_once('.').unwrap();
        let answer = self.call(target, method, step["arguments"].as_array().unwrap());
        let answer = match answer {
            Ok(answer) => {
                if let (Some(variable), Some(object)) = (variable, answer.object) {
                    self.variables.insert(variable.to_owned(), object);
                }
                answer.text
            }
            Err(thrown) => {
                format!(
                    "throws {}: {}",
                    thrown.class,
                    thrown.message.to_string_lossy()
                )
            }
        };
        let answer = self.normal(&answer);
        let log: Vec<_> = self
            .transport
            .take_log()
            .iter()
            .map(|line| self.normal(line))
            .collect();
        let expected = step["answer"].as_str().unwrap();
        let expected_log = texts(&step["log"]);
        let mut differences = Vec::new();
        let limit = LIMITS.contains(&(self.name.as_str(), command, answer.as_str()));
        if answer != expected && !limit {
            differences.push(format!("  answer {answer}\n  PHP    {expected}"));
        }
        if log != expected_log {
            differences.push(format!("  log {log:#?}\n  PHP {expected_log:#?}"));
        }
        (!differences.is_empty()).then(|| {
            format!(
                "{command} {}\n{}",
                step["arguments"],
                differences.join("\n")
            )
        })
    }
}

/// The steps with another answer than PHP, for a reason that `docs/port.md`
/// gives: the scenario, the step, and the answer of the port.
const LIMITS: &[(&str, &str, &str)] = &[
    ("observation", "f.setNoLocal", "Object"),
    (
        "properties",
        "x.getDate",
        "throws Unsupported: date text not supported by this port: a",
    ),
];

/// Does the steps of a scenario.
#[track_caller]
fn check(name: &str) {
    let recorded = &DATA[name];
    let mut scenario = Scenario::new(name, &recorded["options"]);
    let steps = recorded["steps"].as_array().unwrap().iter();
    let differences: Vec<_> = steps.filter_map(|step| scenario.step(step)).collect();
    assert!(
        differences.is_empty(),
        "{name}:\n{}",
        differences.join("\n")
    );
}

macro_rules! scenarios {
    ($($test:ident: $name:literal,)*) => {
        const NAMES: &[&str] = &[$($name),*];

        $(#[test]
        fn $test() {
            check($name);
        })*
    };
}

scenarios! {
    repository: "repository",
    session: "session",
    reading: "reading",
    node: "node",
    adding_nodes: "adding nodes",
    unknown_namespace: "unknown namespace",
    missing_child: "missing child",
    properties: "properties",
    references: "references",
    mixins: "mixins",
    ordering: "ordering",
    moving: "moving",
    removing: "removing",
    refreshing: "refreshing",
    workspace: "workspace",
    node_types: "node types",
    versions: "versions",
    not_versionable: "not versionable",
    locks: "locks",
    transactions: "transactions",
    no_transactions: "no transactions",
    queries: "queries",
    observation: "observation",
    export: "export",
    import_system_view: "import system view",
    import_document_view: "import document view",
    import_document_view_without_texts: "import document view without texts",
    import_new_ids: "import new ids",
    import_remove_existing: "import remove existing",
    import_replace_existing: "import replace existing",
    import_throw: "import throw",
}

#[test]
fn each_scenario_has_a_test() {
    let recorded = DATA.as_object().unwrap().keys();
    let missing: Vec<_> = recorded
        .filter(|name| !NAMES.contains(&name.as_str()))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}
