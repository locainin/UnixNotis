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
