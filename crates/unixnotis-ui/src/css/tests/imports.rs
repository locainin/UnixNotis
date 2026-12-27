use std::fs;

use super::*;

#[test]
fn dependency_walk_stops_at_cycles_and_skips_nonlocal_imports() {
    let dir = std::env::temp_dir().join(format!("unixnotis-css-cycle-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("create theme");
    let base = dir.join("base.css");
    let child = dir.join("child.css");
    fs::write(
        &base,
        "@import 'child.css'; @import 'https://example.invalid/dark.css';",
    )
    .expect("write base");
    fs::write(&child, "@import url(./base.css); @import 'missing.css'; .icon { background-image: url('assets/user%20pic.png'); }").expect("write child");

    assert_eq!(
        stylesheet_paths(std::slice::from_ref(&base)),
        HashSet::from([
            base.clone(),
            child,
            dir.join("missing.css"),
            dir.join("assets/user pic.png")
        ])
    );
    fs::remove_dir_all(dir).expect("remove theme");
}

#[test]
fn shared_stylesheets_keep_import_and_asset_budgets_separate() {
    let dir = std::env::temp_dir().join(format!("unixnotis-css-budget-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("create theme");
    let sheet = dir.join("theme.css");
    let mut css = String::new();
    for index in 0..=MAX_IMPORT_FILES {
        use std::fmt::Write;
        writeln!(css, "@import url(part-{index}.css);").expect("append import");
    }
    css.push_str(".badge { background-image: url(images/badge.png); }");
    fs::write(&sheet, css).expect("write theme");
    // Two layers can share one root without increasing its import allowance
    let paths = stylesheet_paths(&[sheet.clone(), sheet]);
    assert!(paths.contains(&dir.join("images/badge.png")));
    assert!(paths.contains(&dir.join(format!("part-{}.css", MAX_IMPORT_FILES - 1))));
    assert!(!paths.contains(&dir.join(format!("part-{MAX_IMPORT_FILES}.css"))));
    fs::remove_dir_all(dir).expect("remove theme");
}
