pub mod broker;

pub fn configure_command_test_root() -> std::path::PathBuf {
    // The command root outlives individual UI fixtures and their temporary files
    let root = std::env::temp_dir();
    assert!(crate::ui::set_command_config_dir(&root));
    root
}
