use unixnotis_core::{CONTROL_API_VERSION, CONTROL_OBJECT_PATH};
use zbus::Connection;

use super::super::connection::owner_proxy;

struct Version(u32);

#[zbus::interface(name = "com.unixnotis.Control")]
impl Version {
    fn get_api_version(&self) -> u32 {
        self.0
    }
}

async fn version_service(version: u32) -> Connection {
    // Use only unique names so the test never claims the daemon's service name
    zbus::connection::Builder::session()
        .expect("session bus")
        .serve_at(CONTROL_OBJECT_PATH, Version(version))
        .expect("version interface")
        .build()
        .await
        .expect("version service")
}

#[tokio::test]
async fn each_owner_must_pass_its_own_version_check() {
    let client = Connection::session().await.expect("client connection");
    let first = version_service(CONTROL_API_VERSION).await;
    let second = version_service(CONTROL_API_VERSION + 1).await;
    let owner = first.unique_name().expect("first owner").as_str();
    let replacement = second.unique_name().expect("replacement owner").as_str();
    let proxy = owner_proxy(&client, owner)
        .await
        .expect("compatible daemon");
    assert_eq!(proxy.inner().destination().as_str(), owner);
    assert!(owner_proxy(&client, replacement).await.is_err());
}
