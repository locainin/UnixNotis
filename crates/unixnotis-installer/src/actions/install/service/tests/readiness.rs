use std::time::Duration;

use anyhow::anyhow;

use super::{stable_user_bus_address, wait_until_ready_with_probe};

#[tokio::test]
async fn readiness_timeout_names_the_last_failed_probe() {
    let error = wait_until_ready_with_probe(Duration::from_millis(15), || {
        std::future::ready(Err(anyhow!("both required names have no owner")))
    })
    .await
    .expect_err("missing bus names must prevent readiness");

    assert!(error.to_string().contains("readiness timed out"));
    assert!(error.to_string().contains("both required names"));
}

#[tokio::test]
async fn readiness_gate_returns_after_the_first_complete_probe() {
    let mut probes = 0;

    wait_until_ready_with_probe(Duration::from_secs(1), || {
        probes += 1;
        std::future::ready(Ok(()))
    })
    .await
    .expect("complete readiness should pass");

    assert_eq!(probes, 1);
}

#[test]
fn stable_bus_address_uses_the_current_numeric_uid() {
    assert_eq!(
        stable_user_bus_address(),
        format!(
            "unix:path=/run/user/{}/bus",
            rustix::process::getuid().as_raw()
        )
    );
}

#[tokio::test]
async fn readiness_rejects_a_probe_that_outlives_the_deadline() {
    // A stalled D-Bus method must not turn into a successful install after the deadline
    let error = wait_until_ready_with_probe(Duration::from_millis(10), || async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        Ok(())
    })
    .await
    .expect_err("late readiness must fail");
    assert!(error.to_string().contains("readiness timed out"));
}

#[tokio::test]
async fn readiness_never_starts_another_probe_at_the_deadline() {
    let mut probes = 0;
    let error = wait_until_ready_with_probe(Duration::from_millis(10), || {
        probes += 1;
        std::future::ready(Err(anyhow!("no owner")))
    })
    .await
    .expect_err("readiness should expire before the next attempt");
    assert_eq!(probes, 1);
    assert!(error.to_string().contains("no owner"));
}
