use super::super::super::backends::envdir::write_envdir;
use crate::test_support::TempDirGuard;

#[test]
fn envdir_writer_rejects_a_non_directory_service_anchor() {
    let root = TempDirGuard::new("envdir-anchor");
    let service = root.write("unixnotis-daemon", "not a directory");

    let error = write_envdir(&service, &root.path().join("env"))
        .expect_err("non-directory service must be rejected");

    assert!(error.to_string().contains("regular service directory"));
}
