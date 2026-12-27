mod apply;
mod commit;
mod plan;
mod prepare;
mod prepare_css;
mod prepare_exec;

pub(super) use crate::preset::import::tests::*;

// Partial bundles assume a local theme. Individual tests remove the files they supply
fn profile_with_theme(label: &str) -> TempDirGuard {
    let root = TempDirGuard::new(label);
    let theme = unixnotis_core::Config::default().resolve_theme_paths_from(&root.path);
    for (path, css) in theme.into_layers() {
        fs::write(path, css).expect("seed existing stylesheet");
    }
    root
}
