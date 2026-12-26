//! Managed Hyprland bootstrap block rendering and stripping

use super::paths::HyprlandConfigSyntax;

pub(in crate::actions::hyprland) const HYPR_BOOTSTRAP_START: &str =
    "BEGIN UNIXNOTIS SESSION BOOTSTRAP";
pub(in crate::actions::hyprland) const HYPR_BOOTSTRAP_END: &str = "END UNIXNOTIS SESSION BOOTSTRAP";

pub(in crate::actions::hyprland) struct HyprlandStripResult {
    pub(in crate::actions::hyprland) stripped: String,
    pub(in crate::actions::hyprland) block_found: bool,
}

pub(in crate::actions::hyprland) fn render_hyprland_bootstrap_block(
    syntax: HyprlandConfigSyntax,
    lines: &[String],
) -> String {
    // Block markers let uninstall remove only installer-owned content
    let mut block = String::new();
    block.push_str(&comment_line(syntax, HYPR_BOOTSTRAP_START));
    block.push_str(&comment_line(syntax, "UnixNotis session bootstrap"));
    block.push_str(&comment_line(
        syntax,
        "Ensures the user service sees Wayland session variables",
    ));
    block.push_str(&comment_line(
        syntax,
        "Managed by unixnotis-installer; safe to remove with uninstall",
    ));
    if syntax == HyprlandConfigSyntax::Lua {
        // Lua configs need an event hook to match legacy exec-once timing
        block.push_str("hl.on(\"hyprland.start\", function()\n");
    }
    for line in lines {
        block.push_str(line);
        block.push('\n');
    }
    if syntax == HyprlandConfigSyntax::Lua {
        block.push_str("end)\n");
    }
    block.push_str(&comment_line(syntax, HYPR_BOOTSTRAP_END));
    block
}

pub(super) fn strip_hyprland_bootstrap_block(contents: &str) -> Option<HyprlandStripResult> {
    let mut stripped = String::with_capacity(contents.len());
    let mut inside = false;
    let mut block_found = false;

    // Require balanced, non-nested markers across the entire file before allowing a rewrite
    for line in contents.split_inclusive('\n') {
        let trimmed = line.trim();
        let marker = trimmed
            .strip_prefix("# ")
            .or_else(|| trimmed.strip_prefix("-- "))
            .unwrap_or(trimmed);
        match marker {
            HYPR_BOOTSTRAP_START if !inside => inside = true,
            HYPR_BOOTSTRAP_END if inside => {
                inside = false;
                block_found = true;
            }
            HYPR_BOOTSTRAP_START | HYPR_BOOTSTRAP_END => return None,
            // Preserve original line endings and whitespace outside managed blocks
            _ if !inside => stripped.push_str(line),
            _ => {}
        }
    }
    (!inside).then_some(HyprlandStripResult {
        stripped,
        block_found,
    })
}

fn comment_line(syntax: HyprlandConfigSyntax, text: &str) -> String {
    match syntax {
        HyprlandConfigSyntax::Lua => format!("-- {text}\n"),
        HyprlandConfigSyntax::Hyprlang => format!("# {text}\n"),
    }
}
