//! Upstream: jackalope/jackalope src/Jackalope/Transport/Logging/LoggerChain.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;

use crate::transport::logging::LoggerInterface;

/// Gives each call to many loggers.
#[derive(Debug, Default)]
pub struct LoggerChain {
    loggers: Vec<Arc<dyn LoggerInterface>>,
}

impl LoggerChain {
    /// Adds a logger at the end of the chain.
    pub fn add_logger(&mut self, logger: Arc<dyn LoggerInterface>) {
        self.loggers.push(logger);
    }
}

impl LoggerInterface for LoggerChain {
    fn start_call(&self, method: &str, params: Option<PhpArray>, env: Option<PhpArray>) {
        for logger in &self.loggers {
            logger.start_call(method, params.clone(), env.clone());
        }
    }

    fn stop_call(&self) {
        for logger in &self.loggers {
            logger.stop_call();
        }
    }
}
