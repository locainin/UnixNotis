//! Command execution, refresh backoff, and persistent watch lifecycles

pub(in crate::ui::widgets) mod backoff;
pub(in crate::ui::widgets) mod watch;
mod watch_reaper;

mod action;
mod capture;
mod command_parse;
mod exec;
mod plan;
mod queue;

pub(in crate::ui::widgets) use action::run_action_command_with_completion;
pub(in crate::ui::widgets) use capture::{
    run_command_capture_async, run_command_capture_status_async,
    run_command_capture_with_timeout_async,
};
pub(in crate::ui::widgets) use exec::kill_process_group;
pub(in crate::ui::widgets) use plan::{resolve_command_plan, CommandKind, CommandPlan};

pub use exec::set_command_config_dir;
