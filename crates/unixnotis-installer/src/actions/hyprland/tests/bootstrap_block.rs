use super::super::block::{
    strip_hyprland_bootstrap_block, HYPR_BOOTSTRAP_END, HYPR_BOOTSTRAP_START,
};

#[test]
fn strip_hyprland_bootstrap_block_handles_malformed_block() {
    let contents = format!("{HYPR_BOOTSTRAP_START}\nexec-once = foo\n");
    assert!(strip_hyprland_bootstrap_block(&contents).is_none());
}

#[test]
fn strip_hyprland_bootstrap_block_removes_managed_block() {
    let contents =
        format!("line-a\n{HYPR_BOOTSTRAP_START}\nexec-once = foo\n{HYPR_BOOTSTRAP_END}\nline-b\n");
    let result = strip_hyprland_bootstrap_block(&contents).expect("balanced markers");
    assert_eq!(result.stripped, "line-a\nline-b\n");
    assert!(result.block_found);
}

#[test]
fn strip_hyprland_bootstrap_block_removes_all_blocks() {
    let contents = format!(
        "line-a\n{HYPR_BOOTSTRAP_START}\nexec-once = foo\n{HYPR_BOOTSTRAP_END}\nline-b\n{HYPR_BOOTSTRAP_START}\nexec-once = bar\n{HYPR_BOOTSTRAP_END}\nline-c\n"
    );
    let result = strip_hyprland_bootstrap_block(&contents).expect("balanced markers");
    assert_eq!(result.stripped, "line-a\nline-b\nline-c\n");
    assert!(result.block_found);
}

#[test]
fn strip_hyprland_bootstrap_block_removes_comment_prefixes_without_residue() {
    let contents = format!(
        "-- retained\n-- {HYPR_BOOTSTRAP_START}\n-- managed\n-- {HYPR_BOOTSTRAP_END}\n-- after\n"
    );

    let result = strip_hyprland_bootstrap_block(&contents).expect("balanced markers");

    assert_eq!(result.stripped, "-- retained\n-- after\n");
    assert!(result.block_found);
}

#[test]
fn strip_hyprland_bootstrap_block_matches_exact_hyprlang_marker_comments() {
    let contents = format!(
        "# retained\n# {HYPR_BOOTSTRAP_START}\nexec-once = managed\n# {HYPR_BOOTSTRAP_END}\n# after\n"
    );

    let result = strip_hyprland_bootstrap_block(&contents).expect("balanced markers");

    assert_eq!(result.stripped, "# retained\n# after\n");
    assert!(result.block_found);
}

#[test]
fn strip_hyprland_bootstrap_block_ignores_marker_text_inside_lua_strings() {
    let contents = format!(
        "local start = \"{HYPR_BOOTSTRAP_START}\"\nlocal finish = \"{HYPR_BOOTSTRAP_END}\"\n"
    );

    let result = strip_hyprland_bootstrap_block(&contents).expect("balanced markers");

    assert_eq!(result.stripped, contents);
    assert!(!result.block_found);
}

#[test]
fn ambiguous_markers_preserve_the_whole_config() {
    let start = format!("# {HYPR_BOOTSTRAP_START}\n");
    let end = format!("# {HYPR_BOOTSTRAP_END}\n");
    for contents in [
        format!("{start}user command\n{start}{end}"),
        format!("{end}user command\n{start}{end}"),
        format!("{start}{end}user command\n{end}"),
        format!("{start}{end}user command\n{start}"),
    ] {
        assert!(
            strip_hyprland_bootstrap_block(&contents).is_none(),
            "{contents:?}"
        );
    }
}
