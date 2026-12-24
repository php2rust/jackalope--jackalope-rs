//! The loggers and the logging transports, with a session on top. Upstream
//! has no tests for them; the expected calls follow its source.
//!
//! Upstream: none

use std::fmt::Write as _;
use std::iter;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_jackalope_jackalope::transport::logging::{
    DebugStack, LoggerChain, LoggerInterface, Psr3Logger,
};
use php2rs_jackalope_jackalope::transport::{
    AbstractReadLoggingWrapper, AbstractReadWriteLoggingWrapper, OptionalInterfaces,
    TransportInterface, WritingInterface,
};
use php2rs_jackalope_jackalope::{Factory, Repository, RepositoryOptions};
use php2rs_phpcr_phpcr::{CredentialsInterface, RepositoryInterface as _, SimpleCredentials};
use psr_log::{Context, ContextValue, LogLevel};

use crate::memory_transport::MemoryTransport;
use crate::scenario_support::Show;

/// A transport that logs, as the ones of the backends.
#[derive(Debug)]
struct LoggingTransport {
    transport: Arc<dyn TransportInterface>,
    logger: Arc<dyn LoggerInterface>,
}

impl OptionalInterfaces for LoggingTransport {
    fn as_writing(&self) -> Option<&dyn WritingInterface> {
        Some(self)
    }
}

impl AbstractReadLoggingWrapper for LoggingTransport {
    fn transport(&self) -> &Arc<dyn TransportInterface> {
        &self.transport
    }

    fn logger(&self) -> &Arc<dyn LoggerInterface> {
        &self.logger
    }
}

impl AbstractReadWriteLoggingWrapper for LoggingTransport {}

/// A PSR-3 logger that keeps a line for each message.
#[derive(Default)]
struct Lines(Mutex<String>);

impl psr_log::LoggerInterface for Lines {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        let mut lines = self.0.lock().unwrap();
        write!(lines, "{}: {message}", level.as_str()).unwrap();
        for (name, value) in context {
            let ContextValue::Value(value) = value else {
                panic!("{name} is not a value");
            };
            write!(lines, " {name}={}", value.show()).unwrap();
        }
        lines.push('\n');
    }
}

fn arguments(values: &[&str]) -> PhpArray {
    PhpArray::list(values.iter().copied().map(Value::from))
}

#[test]
fn a_transport_logs_what_it_reads() {
    let stack = Arc::new(DebugStack::default());
    let memory = Arc::new(MemoryTransport::new());
    let transport = Arc::new(LoggingTransport {
        transport: Arc::clone(&memory) as _,
        logger: Arc::clone(&stack) as _,
    });
    let repository = Repository::new(
        Some(Factory::new()),
        transport,
        RepositoryOptions::default(),
    );
    let credentials: Arc<dyn CredentialsInterface> =
        Arc::new(SimpleCredentials::new("admin", "password"));
    let session = repository.login(Some(&credentials), None).unwrap();
    let root = session.get_root_node().unwrap();
    root.add_node("a", None).unwrap();
    session.save().unwrap();
    session.get_nodes(&["/b".to_owned()]).unwrap().count();

    let calls: Vec<_> = stack
        .calls()
        .into_iter()
        .filter(|call| call.method != "getNodeTypes")
        .map(|call| format!("{} {} {}", call.method, call.params.show(), call.env.show()))
        .collect();
    assert_eq!(
        calls,
        [
            r#"getNode ["/"] {fetchDepth: 0}"#,
            r#"getNodes [["/b"]] {fetchDepth: 0}"#,
        ]
    );
    // The calls that write go to the transport, but not to the logger.
    let log = memory.take_log();
    assert!(log.iter().any(|line| line.starts_with("storeNode(")));
}

#[test]
fn a_debug_stack_can_stop_and_keep_the_caller() {
    let stack = DebugStack::default();
    stack.start_call("one", Some(arguments(&["x"])), None);
    assert_eq!(stack.calls()[0].execution_time, Duration::ZERO);
    stack.stop_call();
    assert!(stack.calls()[0].caller.is_none());

    stack.enable_backtrace();
    stack.start_call("two", None, None);
    stack.stop_call();
    assert!(stack.calls()[1].caller.is_some());

    stack.set_enabled(false);
    stack.start_call("three", None, None);
    stack.stop_call();
    assert_eq!(stack.current_query(), 2);
}

#[test]
fn a_chain_gives_each_call_to_a_psr3_logger() {
    let lines = Arc::new(Lines::default());
    let mut chain = LoggerChain::default();
    chain.add_logger(Arc::new(Psr3Logger::new(None)));
    chain.add_logger(Arc::new(Psr3Logger::new(Some(Arc::clone(&lines) as _))));
    chain.start_call(
        "getNode",
        Some(arguments(&[
            "/cms",
            "12345678901234567890123456789012",
            "123456789012345678901234567890123",
            "ééééééééééééééééééééééééééééééééé",
            "/*-",
        ])),
        Some(iter::once(("fetchDepth", Value::from(2))).collect()),
    );
    chain.stop_call();
    chain.start_call("logout", None, None);
    assert_eq!(
        *lines.0.lock().unwrap(),
        concat!(
            r#"info: getNode params=["/cms", "12345678901234567890123456789012", "#,
            r#""12345678901234567890123456 [...]", "éééééééééééééééééééééééééé [...]", "#,
            r#""(binary value)"] env={fetchDepth: 2}"#,
            "\n",
            "info: logout params=null env=null\n",
        )
    );
}
