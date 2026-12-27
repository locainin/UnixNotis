use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::App;
use crate::model::{ActionMode, ResetAction};
use crate::paths::format_with_home;

use super::header::draw_header;

pub(super) fn draw_confirm(frame: &mut Frame<'_>, app: &App, mode: ActionMode) {
    // Confirmation screen keeps the user on one page before running actions
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(3),
        ])
        .split(frame.area());

    draw_header(frame, layout[0]);

    // Content lines are built first, then rendered as a wrapped paragraph
    let mut lines = Vec::new();
    lines.push(Line::from(vec![Span::styled(
        format!("Confirm {}", app.action_label(mode)),
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    )]));
    lines.push(Line::from(""));

    lines.push(Line::from(vec![
        Span::styled(
            "Current owner: ",
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Span::raw(crate::actions::summarize_owner(
            app.detection.owner.as_ref(),
        )),
    ]));

    // Blocked state is rendered inline so it is visible before execution
    if let Err(reason) = app.checks.ready_for(mode) {
        lines.push(Line::from(""));
        lines.push(Line::from(vec![
            Span::styled(
                "Blocked: ",
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            ),
            Span::raw(reason),
        ]));
    }
    if matches!(mode, ActionMode::Install | ActionMode::Uninstall) {
        // Describe the same target for the service warning and the binary destination
        let paths =
            crate::paths::InstallPaths::discover_with_service_manager(app.service_manager).ok();
        if matches!(mode, ActionMode::Install)
            && app
                .install_state
                .as_ref()
                .is_some_and(crate::actions::InstallState::is_fully_installed)
        {
            let label = paths
                .as_ref()
                .map_or("service artifact", |paths| paths.service.artifact_label());
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                format!("Reinstall will overwrite binaries and the {label}."),
                Style::default().fg(Color::Yellow),
            )));
        }
        lines.push(Line::from(""));
        let bin_dir = paths.as_ref().map_or_else(
            || "$HOME/.local/bin".to_string(),
            |paths| format_with_home(&paths.bin_dir),
        );
        if matches!(mode, ActionMode::Install) {
            let source = if app.checks.release_archive {
                "Install uses the bundled binaries"
            } else {
                "Install builds UnixNotis from source"
            };
            lines.push(Line::from(Span::styled(
                format!("{source} and installs the commands in {bin_dir}. The installer updates shell startup files to include this path."),
                Style::default().fg(Color::Yellow),
            )));
        } else {
            lines.push(Line::from(Span::styled(
                format!(
                    "Uninstall stops UnixNotis, removes managed startup entries, and removes every managed binary from {bin_dir}; config files are kept"
                ),
                Style::default().fg(Color::Yellow),
            )));
        }
    }
    if matches!(mode, ActionMode::Reset) {
        lines.push(Line::from(""));
        for warning in reset_warnings(&app.reset_action) {
            lines.push(Line::from(Span::styled(
                warning,
                Style::default().fg(Color::Yellow),
            )));
        }
    }

    let block = Block::default().title("Confirmation").borders(Borders::ALL);
    frame.render_widget(
        Paragraph::new(Text::from(lines))
            .block(block)
            .wrap(Wrap { trim: true }),
        layout[1],
    );

    render_confirmation_footer(frame, layout[2]);
}

fn reset_warnings(action: &ResetAction) -> [String; 2] {
    // Restore only replaces files present in the backup and does not retain a new snapshot
    match action {
            ResetAction::ResetDefaults => [
                "Reset overwrites config.toml, theme CSS and bundled scripts with defaults.".to_string(),
                "Backup retention follows installer.toml. Setting keep = 0 disables backups.".to_string(),
            ],
            ResetAction::RestoreBackup { path } => [
                format!("Restoring from backup: {}", format_with_home(path)),
                "Matching config, theme and script files will be overwritten without creating a new backup.".to_string(),
            ],
        }
}

fn render_confirmation_footer(frame: &mut Frame<'_>, area: ratatui::layout::Rect) {
    let footer = Paragraph::new(Text::from(Line::from(vec![
        Span::styled("Enter", Style::default().add_modifier(Modifier::BOLD)),
        Span::raw(" = proceed  "),
        Span::styled("Esc", Style::default().add_modifier(Modifier::BOLD)),
        Span::raw(" = cancel"),
    ])))
    .alignment(ratatui::layout::Alignment::Center)
    .block(Block::default().borders(Borders::TOP));
    frame.render_widget(footer, area);
}
