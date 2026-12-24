//! Upstream: jackalope/jackalope src/Jackalope/Transport/Logging/DebugStack.php

use std::backtrace::Backtrace;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_phpcr_phpcr::poison::IgnorePoison;

use crate::transport::logging::LoggerInterface;

/// Keeps the calls in memory, for example for the profiler of Symfony.
#[derive(Debug)]
pub struct DebugStack(Mutex<State>);

#[expect(
    clippy::struct_excessive_bools,
    reason = "the two settings of upstream"
)]
#[derive(Debug)]
struct State {
    calls: Vec<Call>,
    enabled: bool,
    backtrace: bool,
    start: Option<Instant>,
}

/// One call of a [`DebugStack`].
#[derive(Debug, Clone)]
pub struct Call {
    /// The name of the method in PHP.
    pub method: String,
    /// The arguments.
    pub params: Option<PhpArray>,
    /// Information about the transport.
    pub env: Option<PhpArray>,
    /// How long the call took; zero while it runs.
    pub execution_time: Duration,
    /// The functions that led to the call, one for each line, if the stack
    /// collects them.
    pub caller: Option<Vec<String>>,
}

impl Default for DebugStack {
    fn default() -> Self {
        Self(Mutex::new(State {
            calls: Vec::new(),
            enabled: true,
            backtrace: false,
            start: None,
        }))
    }
}

impl DebugStack {
    /// Also keeps the caller of each call from now on.
    pub fn enable_backtrace(&self) {
        self.0.lock().ignore_poison().backtrace = true;
    }

    /// Sets whether the stack keeps calls.
    pub fn set_enabled(&self, enabled: bool) {
        self.0.lock().ignore_poison().enabled = enabled;
    }

    /// The calls until now.
    #[must_use]
    pub fn calls(&self) -> Vec<Call> {
        self.0.lock().ignore_poison().calls.clone()
    }

    /// The number of the last call; the first call is 1.
    #[must_use]
    pub fn current_query(&self) -> usize {
        self.0.lock().ignore_poison().calls.len()
    }
}

impl LoggerInterface for DebugStack {
    fn start_call(&self, method: &str, params: Option<PhpArray>, env: Option<PhpArray>) {
        let mut state = self.0.lock().ignore_poison();
        if !state.enabled {
            return;
        }
        let caller = state.backtrace.then(backtrace);
        state.calls.push(Call {
            method: method.to_owned(),
            params,
            env,
            execution_time: Duration::ZERO,
            caller,
        });
        state.start = Some(Instant::now());
    }

    fn stop_call(&self) {
        let mut state = self.0.lock().ignore_poison();
        if !state.enabled {
            return;
        }
        let time = state.start.map_or_default(|start| start.elapsed());
        if let Some(call) = state.calls.last_mut() {
            call.execution_time = time;
        }
    }
}

/// The functions on the stack, without the ones of the logger.
fn backtrace() -> Vec<String> {
    Backtrace::force_capture()
        .to_string()
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("at "))
        .map(|line| {
            line.split_once(": ")
                .map_or(line, |(_, function)| function)
                .to_owned()
        })
        .collect()
}
