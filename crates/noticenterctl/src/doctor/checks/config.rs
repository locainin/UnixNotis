//! Configuration path resolution and acceptance checks

use std::path::PathBuf;

use crate::config_path::{load_active_report, missing_explicit_file};
use unixnotis_core::ConfigLoadReport;

use super::super::report::{redact_home, safe_doctor_text};
use super::super::report::{DoctorCheck, DoctorSeverity};
pub(super) use crate::config_path::{resolve_config_path, ConfigPathSource};

pub(in crate::doctor) struct DoctorConfigResult {
    pub config_path: PathBuf,
    pub report: Option<ConfigLoadReport>,
    pub checks: Vec<DoctorCheck>,
}

pub(in crate::doctor) fn inspect_config(requested_path: Option<PathBuf>) -> DoctorConfigResult {
    let mut checks = Vec::new();
    // Resolve once so every later check describes the exact same file
    let (config_path, source) = match resolve_config_path(requested_path) {
        Ok(resolved) => resolved,
        Err(error) => {
            checks.push(
                DoctorCheck::new(
                    "environment.config-path",
                    "Environment",
                    DoctorSeverity::Error,
                    "Unable to resolve the doctor configuration path",
                )
                .details(safe_doctor_text(&error.to_string())),
            );
            return DoctorConfigResult {
                config_path: PathBuf::new(),
                report: None,
                checks,
            };
        }
    };
    let loaded = load_active_report(&config_path, source);
    let source = loaded.as_ref().map_or(source, |(_, selected)| *selected);
    // Reports should remain shareable without exposing the account home path
    let display_path = redact_home(&config_path);
    checks.push(
        DoctorCheck::new(
            "environment.config-path",
            "Environment",
            DoctorSeverity::Pass,
            "Doctor-resolved configuration path selected",
        )
        .details(display_path.clone())
        .data("path", display_path.clone())
        .data(
            "source",
            serde_json::to_value(source).expect("config path source must serialize"),
        ),
    );

    let report = match loaded {
        Ok((report, _)) => {
            if source == ConfigPathSource::Builtin {
                checks.push(DoctorCheck::new(
                    "config.default",
                    "Configuration",
                    DoctorSeverity::Note,
                    "No config.toml exists, so built-in defaults are active",
                ));
            }
            checks.push(DoctorCheck::new(
                "config.acceptance",
                "Configuration",
                DoctorSeverity::Pass,
                "Configuration was accepted",
            ));
            Some(report)
        }
        Err(error) => {
            let check = if missing_explicit_file(&config_path, source) {
                DoctorCheck::new(
                    "config.acceptance",
                    "Configuration",
                    DoctorSeverity::Error,
                    "Explicit configuration file does not exist",
                )
                .details(display_path)
            } else {
                DoctorCheck::new(
                    "config.acceptance",
                    "Configuration",
                    DoctorSeverity::Error,
                    "Configuration was rejected",
                )
                .details(error.shareable_summary())
                .hint("Correct config.toml, then run noticenterctl doctor again")
            };
            checks.push(check);
            None
        }
    };

    DoctorConfigResult {
        config_path,
        report,
        checks,
    }
}
