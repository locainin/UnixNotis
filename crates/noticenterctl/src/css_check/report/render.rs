use std::collections::BTreeMap;
use unixnotis_core::util;

use super::model::{CssCheckDiagnostic, CssCheckReport, CssCheckSeverity};
use super::style::ReportStyle;

pub(in super::super) fn render_css_check_report_for_stdout(report: &CssCheckReport) -> String {
    // This path picks color at the last moment so the report model stays plain
    render_css_check_report_with_style(report, ReportStyle::for_stdout())
}

pub(in super::super) fn render_css_check_report_with_style(
    report: &CssCheckReport,
    style: ReportStyle,
) -> String {
    let mut lines = Vec::new();
    let errors = report.error_count();
    let warnings = report.warning_count();

    // The summary stays first no matter how noisy the report gets
    lines.push(style.bold("css-check summary"));
    lines.push(format!(
        "  root: {}",
        safe_report_text(&report.display_root)
    ));
    lines.push(format!("  checked: {} files", report.checked_files));
    lines.push(format!("  errors: {errors}"));
    lines.push(format!("  warnings: {warnings}"));

    if !report.diagnostics.is_empty() {
        // Declaration order defines both the summary and per-file category order
        let mut counts = BTreeMap::new();
        for diagnostic in &report.diagnostics {
            *counts.entry(diagnostic.category).or_insert(0usize) += 1;
        }
        lines.push(String::new());
        lines.push(style.categories_title("diagnostic categories"));
        for (category, count) in counts {
            lines.push(format!("  {}: {count}", category.label()));
        }
        if report.diagnostics.len() > 3 {
            lines.push(String::new());
            lines.push(style.bold("top problem files"));
            for (display_path, count) in top_problem_files(&report.diagnostics) {
                lines.push(format!(
                    "  {}: {count} issue(s)",
                    style.bold(safe_report_text(display_path))
                ));
            }
        }
    }

    if !report.active_files.is_empty() && !report.is_clean() {
        // Active theme files matter most once something needs attention
        lines.push(String::new());
        lines.push(style.bold("active theme files"));
        let slot_width = report
            .active_files
            .iter()
            .map(|file| file.slot_name.len())
            .max()
            .unwrap_or(0);
        for active_file in &report.active_files {
            lines.push(format!(
                "  {slot:<width$} -> {path}",
                slot = active_file.slot_name,
                path = style.bold(safe_report_text(&active_file.display_path)),
                width = slot_width
            ));
        }
    }

    if !report.notes.is_empty() {
        // Notes hold extra context that should not drown out real diagnostics
        lines.push(String::new());
        lines.push(style.notes_title("notes"));
        for note in &report.notes {
            lines.push(format!("  {}", safe_report_text(note)));
        }
    }

    append_diagnostic_section(
        &mut lines,
        style.errors_title("errors"),
        &collect_grouped_diagnostics(&report.diagnostics, CssCheckSeverity::Error),
        style,
    );
    append_diagnostic_section(
        &mut lines,
        style.warnings_title("warnings"),
        &collect_grouped_diagnostics(&report.diagnostics, CssCheckSeverity::Warning),
        style,
    );

    lines.push(String::new());
    // One final verdict line makes shell use and quick scans easier
    let result_text = if errors > 0 {
        "failed"
    } else if warnings > 0 {
        "warnings found"
    } else {
        "clean"
    };
    lines.push(format!(
        "css-check result: {}",
        style.result(result_text, errors, warnings)
    ));

    lines.join("\n")
}

fn top_problem_files(diagnostics: &[CssCheckDiagnostic]) -> Vec<(&str, usize)> {
    // File totals make big reports easier to skim before reading each section
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for diagnostic in diagnostics {
        *counts.entry(&diagnostic.display_path).or_insert(0) += 1;
    }

    let mut items = counts.into_iter().collect::<Vec<_>>();
    // Most noisy files should rise to the top, with path order breaking ties
    items.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(right.0)));
    items.truncate(5);
    items
}

fn collect_grouped_diagnostics(
    diagnostics: &[CssCheckDiagnostic],
    severity: CssCheckSeverity,
) -> BTreeMap<&str, Vec<&CssCheckDiagnostic>> {
    // Borrow the original report and sort only within each displayed file
    let mut grouped = BTreeMap::<&str, Vec<_>>::new();
    for item in diagnostics.iter().filter(|item| item.severity == severity) {
        grouped.entry(&item.display_path).or_default().push(item);
    }
    for items in grouped.values_mut() {
        items.sort_by_key(|item| (item.category, item.line, item.column, &item.message));
    }
    grouped
}

fn append_diagnostic_section(
    lines: &mut Vec<String>,
    title: String,
    grouped: &BTreeMap<&str, Vec<&CssCheckDiagnostic>>,
    style: ReportStyle,
) {
    if grouped.is_empty() {
        return;
    }

    lines.push(String::new());
    lines.push(title);
    for (display_path, diagnostics) in grouped {
        // File counts help large reports read faster
        lines.push(String::new());
        lines.push(format!(
            "  {} ({})",
            style.bold(safe_report_text(display_path)),
            diagnostics.len()
        ));
        for diagnostic in diagnostics {
            // Line and column only show when the source path has a real parser location
            let location = match (diagnostic.line, diagnostic.column) {
                (Some(line), Some(column)) => format!(" line {line}, col {column}:"),
                (Some(line), None) => format!(" line {line}:"),
                _ => String::new(),
            };
            lines.push(format!(
                "    {}{} {}",
                style.diagnostic_code(format!("{}:", diagnostic.category.label())),
                location,
                safe_report_text(&diagnostic.message)
            ));
            if let Some(hint) = diagnostic.hint.as_ref() {
                // Hints stay on their own line so the main warning text stays short
                lines.push(format!("      hint: {}", safe_report_text(hint)));
            }
        }
    }
}

fn safe_report_text(value: &str) -> String {
    // CSS and paths are user-controlled, so every terminal field stays single-line and bounded
    util::sanitize_log_value(value, util::diagnostic_log_limit())
}
