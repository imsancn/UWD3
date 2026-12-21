pub mod diagnostics;
pub mod dynlib;
pub mod http;
pub mod i18n;
pub mod instance;
pub mod monitor;
pub mod patcher;
pub mod pe;
pub mod registry;
pub mod resolver;
pub mod specs;
pub mod startup;
pub mod status;
pub mod task;
pub mod winutil;

pub use monitor::{MonitorCommand, MonitorEvent, MonitorHandle};
pub use status::{StatusKind, StatusReport};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
