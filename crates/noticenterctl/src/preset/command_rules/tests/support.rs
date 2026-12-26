pub(super) fn validate_command_paths_in_config_bytes(
    config_dir: &std::path::Path,
    config_bytes: &[u8],
    mode_label: &str,
) -> anyhow::Result<()> {
    let config = unixnotis_core::Config::parse(std::str::from_utf8(config_bytes)?)?;
    super::super::validate_config_command_paths_stay_in_root(config_dir, &config, mode_label)
}
