//! Instructions: run with `cargo test --manifest-path backend/Cargo.toml
//! --test admin_dashboard_cors_network_integration`. The test launches the
//! real Loco binary against an isolated SQLite database and verifies the CORS
//! contract needed by the Tauri admin dashboard.

use std::{
    fs,
    net::TcpListener,
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

use reqwest::{Client, Method, StatusCode};
use sea_orm::Database;
use sea_orm_migration::{MigratorTrait, SchemaManager};
use system_drive_migration::Migrator;
use tempfile::TempDir;
use tokio::time::sleep;

const JWT_SECRET: &str = "test-jwt-secret-with-at-least-thirty-two-characters";
const CHAT_KEY: &str = "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE";
const DASHBOARD_ORIGIN: &str = "http://127.0.0.1:1421";

/// Proves that the real server accepts dashboard preflight and exposes the
/// CORS origin on the subsequent authenticated-surface request.
#[tokio::test]
async fn admin_dashboard_origin_can_complete_cors_preflight_and_login_request() {
    let server = IsolatedCorsTestServer::start().await;
    let url = format!("{}/api/v1/auth/login", server.base_url);

    let preflight = server
        .client
        .request(Method::OPTIONS, &url)
        .header("Origin", DASHBOARD_ORIGIN)
        .header("Access-Control-Request-Method", "POST")
        .header("Access-Control-Request-Headers", "content-type")
        .send()
        .await
        .expect("preflight request");
    assert!(preflight.status().is_success());
    assert_eq!(
        preflight.headers()["access-control-allow-origin"],
        DASHBOARD_ORIGIN
    );
    assert!(preflight.headers()["access-control-allow-methods"]
        .to_str()
        .unwrap()
        .contains("POST"));
    assert!(preflight.headers()["access-control-allow-headers"]
        .to_str()
        .unwrap()
        .contains("content-type"));

    let login = server
        .client
        .post(url)
        .header("Origin", DASHBOARD_ORIGIN)
        .json(&serde_json::json!({ "identifier": "missing@example.com", "password": "invalid" }))
        .send()
        .await
        .expect("login request");
    assert_eq!(login.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        login.headers()["access-control-allow-origin"],
        DASHBOARD_ORIGIN
    );
}

/// Owns a real backend child process and temporary SQLite database for one
/// network-level CORS assertion.
struct IsolatedCorsTestServer {
    _temp: TempDir,
    child: Child,
    client: Client,
    base_url: String,
}

impl IsolatedCorsTestServer {
    /// Creates configuration, migrates isolated storage, and waits for health.
    async fn start() -> Self {
        let temp = tempfile::tempdir().expect("tempdir");
        let database_uri = sqlite_uri(&temp.path().join("server.sqlite"));
        write_config(temp.path(), &database_uri);
        let database = Database::connect(&database_uri).await.expect("database");
        let manager = SchemaManager::new(&database);
        for migration in Migrator::migrations() {
            migration.up(&manager).await.expect("migration");
        }

        let port = next_port();
        let log_path = temp.path().join("server.stderr.log");
        let mut child = Command::new(env!("CARGO_BIN_EXE_system-drive-backend"))
            .args([
                "start",
                "--no-banner",
                "--binding",
                "127.0.0.1",
                "--port",
                &port.to_string(),
            ])
            .current_dir(temp.path())
            .env("JWT_SECRET", JWT_SECRET)
            .env("CHAT_ENCRYPTION_KEY", CHAT_KEY)
            .stdout(Stdio::null())
            .stderr(Stdio::from(fs::File::create(&log_path).expect("log")))
            .spawn()
            .expect("start server");
        let base_url = format!("http://127.0.0.1:{port}");
        wait_until_ready(&base_url, &mut child, &log_path).await;
        Self {
            _temp: temp,
            child,
            client: Client::builder()
                .timeout(Duration::from_secs(2))
                .build()
                .expect("client"),
            base_url,
        }
    }
}

impl Drop for IsolatedCorsTestServer {
    /// Stops the isolated process even when an assertion fails.
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Writes the minimum Loco configuration and the explicit desktop origins.
fn write_config(root: &Path, database_uri: &str) {
    let config = root.join("config");
    fs::create_dir_all(&config).expect("config dir");
    fs::write(
        config.join("development.yaml"),
        format!(
            "database:\n  uri: \"{database_uri}\"\n  enable_logging: false\n  min_connections: 1\n  max_connections: 2\n  connect_timeout: 5000\n  idle_timeout: 30000\n  auto_migrate: false\n  dangerously_truncate: false\n  dangerously_recreate: false\nlogger:\n  enable: false\n  level: \"info\"\n  format: \"compact\"\nserver:\n  port: 3000\n  host: \"http://127.0.0.1\"\n  middlewares:\n    cors:\n      enable: true\n      allow_origins: [\"{DASHBOARD_ORIGIN}\"]\n      allow_methods: [\"GET\", \"POST\", \"OPTIONS\"]\n      allow_headers: [\"accept\", \"authorization\", \"content-type\"]\n      allow_credentials: false\n"
        ),
    )
    .expect("config");
}

/// Returns an unused localhost port without depending on a fixed developer port.
fn next_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("port")
        .local_addr()
        .expect("addr")
        .port()
}

/// Converts a Windows path into the SQLite URI form accepted by SeaORM.
fn sqlite_uri(path: &Path) -> String {
    format!(
        "sqlite://{}?mode=rwc",
        path.to_string_lossy().replace('\\', "/")
    )
}

/// Waits for the real readiness endpoint and reports early process exits.
async fn wait_until_ready(base_url: &str, child: &mut Child, log_path: &Path) {
    let client = Client::builder()
        .timeout(Duration::from_millis(250))
        .build()
        .expect("health client");
    for _ in 0..80 {
        if let Some(status) = child.try_wait().expect("status") {
            panic!(
                "server exited {status}: {}",
                fs::read_to_string(log_path).unwrap_or_default()
            );
        }
        if let Ok(response) = client.get(format!("{base_url}/health/ready")).send().await {
            if response.status() == StatusCode::OK {
                return;
            }
        }
        sleep(Duration::from_millis(100)).await;
    }
    panic!(
        "server did not become ready: {}",
        fs::read_to_string(log_path).unwrap_or_default()
    );
}
