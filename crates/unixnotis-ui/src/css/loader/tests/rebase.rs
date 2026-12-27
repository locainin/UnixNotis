//! CSS URL rebasing tests

use std::path::Path;

use super::*;

#[test]
fn rebase_relative_css_asset_urls_rewrites_quoted_relative_path() {
    let css = ".card { background-image: url(\"../assets/example-image.png\"); }";
    let css_path = Path::new("/tmp/unixnotis/themes/widgets.css");

    let rebased = rebase_relative_css_asset_urls(css, css_path);

    // Relative assets are anchored to the stylesheet directory before GTK loads merged CSS bytes
    assert!(rebased.contains("file:///tmp/unixnotis/assets/example-image.png"));
    assert!(rebased.contains("url(\"file:///tmp/unixnotis/assets/example-image.png\")"));
}

#[test]
fn rebase_relative_css_asset_urls_rewrites_quoted_imports_and_skips_inactive_text() {
    let css = concat!(
        "/* @import \"comment.css\"; */\n",
        "@import \"partials/base.css\";\n",
        ".card { content: \"@import 'string.css';\"; background: url(icons/card.png); }",
    );
    let css_path = Path::new("/tmp/unixnotis/themes/showcase.css");

    let rebased = rebase_relative_css_asset_urls(css, css_path);

    assert!(rebased.contains("@import \"file:///tmp/unixnotis/themes/partials/base.css\";"));
    assert!(rebased.contains("/* @import \"comment.css\"; */"));
    assert!(rebased.contains("@import 'string.css';"));
    assert!(rebased.contains("url(file:///tmp/unixnotis/themes/icons/card.png)"));
}

#[test]
fn rebase_relative_css_asset_urls_orders_quoted_imports_with_url_references() {
    let css = concat!(
        "@import \"first.css\";\n",
        ".a { background: url(first.png); }\n",
        "@import \"second.css\";\n",
        ".b { background: url(second.png); }",
    );
    let css_path = Path::new("/tmp/unixnotis/themes/showcase.css");

    let rebased = rebase_relative_css_asset_urls(css, css_path);

    assert_eq!(
        rebased,
        concat!(
            "@import \"file:///tmp/unixnotis/themes/first.css\";\n",
            ".a { background: url(file:///tmp/unixnotis/themes/first.png); }\n",
            "@import \"file:///tmp/unixnotis/themes/second.css\";\n",
            ".b { background: url(file:///tmp/unixnotis/themes/second.png); }",
        )
    );
}

#[test]
fn rebase_relative_css_asset_urls_preserves_quoted_import_percent_encoding_once() {
    let css = "@import \"partials/theme%20dark.css\";";
    let css_path = Path::new("/tmp/unixnotis/themes/showcase.css");

    let rebased = rebase_relative_css_asset_urls(css, css_path);

    assert_eq!(
        rebased,
        "@import \"file:///tmp/unixnotis/themes/partials/theme%20dark.css\";"
    );
    assert!(!rebased.contains("%2520"));
}

#[test]
fn rebase_relative_css_asset_urls_decodes_escaped_function_names() {
    let css = r#".card { background-image: u\72l("../assets/example-image.png"); }"#;
    let css_path = Path::new("/tmp/unixnotis/themes/widgets.css");

    let rebased = rebase_relative_css_asset_urls(css, css_path);

    assert!(rebased.contains("file:///tmp/unixnotis/assets/example-image.png"));
    assert!(rebased.contains(r#"u\72l("file:///tmp/unixnotis/assets/example-image.png")"#));
}

#[test]
fn rebase_relative_css_asset_urls_rewrites_single_quoted_and_unquoted_paths() {
    let css = ".a { background: url('../a one.png'); }\n.b { mask-image: URL(icons/b.svg); }";
    let css_path = Path::new("/tmp/unixnotis/themes/widgets.css");

    let rebased = rebase_relative_css_asset_urls(css, css_path);

    // Both common authoring styles need the same file URI treatment
    assert!(rebased.contains("file:///tmp/unixnotis/a%20one.png"));
    assert!(rebased.contains("file:///tmp/unixnotis/themes/icons/b.svg"));
}

#[test]
fn rebase_relative_css_asset_urls_preserves_unicode_path() {
    let css = ".card { background-image: url(\"icons/café.png\"); }";
    let css_path = Path::new("/tmp/unixnotis/themes/widgets.css");

    let rebased = rebase_relative_css_asset_urls(css, css_path);

    // Non-ASCII asset names should survive parsing and then be percent-encoded in the URI
    assert!(rebased.contains("file:///tmp/unixnotis/themes/icons/caf%C3%A9.png"));
}

#[test]
fn rebase_relative_css_asset_urls_preserves_portable_percent_encoding_once() {
    let css = concat!(
        ".a { background: url(../assets/icon%20one.png); }\n",
        ".b { background: url(\"../assets/icon%23one.png\"); }\n",
        ".c { background: url('../assets/icon%25one.png'); }\n",
        ".d { background: url(../assets/icon%29one.png); }\n",
        ".e { background: url(\"../assets/icon%22one.png\"); }",
    );
    let css_path = Path::new("/tmp/unixnotis/themes/widgets.css");

    let rebased = rebase_relative_css_asset_urls(css, css_path);

    for encoded_name in [
        "icon%20one.png",
        "icon%23one.png",
        "icon%25one.png",
        "icon%29one.png",
        "icon%22one.png",
    ] {
        assert!(
            rebased.contains(&format!("file:///tmp/unixnotis/assets/{encoded_name}")),
            "missing encoded target {encoded_name}: {rebased}"
        );
    }
    assert!(!rebased.contains("%2520"));
    assert!(!rebased.contains("%2523"));
    assert!(!rebased.contains("%2525"));
    assert!(!rebased.contains("%2529"));
    assert!(!rebased.contains("%2522"));
}

#[test]
fn rebase_relative_css_asset_urls_keeps_other_absolute_uri_schemes_external() {
    let css = concat!(
        ".a { background-image: url(ftp://example.invalid/a.png); }\n",
        ".b { background-image: url(\"ipfs://example/a.png\"); }\n",
        ".c { background-image: url(custom:asset-name); }",
    );
    let css_path = Path::new("/tmp/unixnotis/widgets.css");

    let rebased = rebase_relative_css_asset_urls(css, css_path);

    assert_eq!(rebased, css);
}

#[test]
fn rebase_relative_css_asset_urls_keeps_absolute_remote_data_and_file_urls() {
    let css = concat!(
        ".a { background-image: url(\"file:///tmp/outside.png\"); }\n",
        ".b { background-image: url(\"https://example.com/test.png\"); }\n",
        ".c { background-image: url(\"data:image/png;base64,abcd\"); }\n",
        ".d { background-image: url(\"/usr/share/pixmaps/icon.png\"); }",
    );
    let css_path = Path::new("/tmp/unixnotis/widgets.css");

    let rebased = rebase_relative_css_asset_urls(css, css_path);

    // These targets are already explicit and must not be rewritten as config-relative files
    assert!(rebased.contains("file:///tmp/outside.png"));
    assert!(rebased.contains("https://example.com/test.png"));
    assert!(rebased.contains("data:image/png;base64,abcd"));
    assert!(rebased.contains("/usr/share/pixmaps/icon.png"));
}

#[test]
fn relative_theme_paths_rebase_percent_encoded_imports() {
    let css = "@import 'dark%20theme.css';";
    let rebased = rebase_relative_css_asset_urls(css, Path::new("themes/panel.css"));
    assert!(rebased.starts_with("@import 'file:///"), "{rebased}");
    assert!(rebased.ends_with("/themes/dark%20theme.css';"), "{rebased}");
}

#[test]
fn bare_stylesheet_names_anchor_imports_in_the_working_directory() {
    let rebased =
        rebase_relative_css_asset_urls("@import 'parts/dark.css';", Path::new("panel.css"));
    assert!(rebased.starts_with("@import 'file:///"), "{rebased}");
    assert!(rebased.ends_with("/parts/dark.css';"), "{rebased}");
}

#[test]
fn nonrelative_or_incomplete_references_are_preserved() {
    for css in [
        ".card { color: blue; }",
        "/* url(disabled.png) */",
        "url('file:///tmp/absolute.png')",
        "url(incomplete",
    ] {
        assert_eq!(
            rebase_relative_css_asset_urls(css, Path::new("panel.css")),
            css
        );
    }
}

#[test]
fn overlapping_import_and_url_preserve_the_stylesheet() {
    let css = r#".a { background: url(@import "foo.css";); }"#;
    assert_eq!(
        rebase_relative_css_asset_urls(css, Path::new("themes/popup.css")),
        css
    );
}
