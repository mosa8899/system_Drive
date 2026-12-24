use std::{
    fs,
    net::TcpListener,
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

use reqwest::{Client, StatusCode};
use sea_orm::{ConnectionTrait, Database, DatabaseBackend, Statement};
use sea_orm_migration::{MigratorTrait, SchemaManager};
use system_drive_migration::Migrator;
use system_drive_shared_runtime::{issue_access_token, JwtConfig};
use tempfile::TempDir;
use tokio::time::sleep;

const JWT_SECRET: &str = "test-jwt-secret-with-at-least-thirty-two-characters";
const CHAT_KEY: &str = "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE";

/// Verifies file-object intent, complete, and signed-access lifecycle (§5.6, §9.8, §10).
#[tokio::test]
async fn file_upload_intent_complete_and_signed_access_hold_on_a_real_server() {
    let mut server = TestServer::start().await;
    let customer = access_token("customer-user", "customer");
    let driver = access_token("driver-user", "driver");
    let outsider = access_token("outsider-user", "customer");
    let admin = access_token("admin-user", "admin");

    // Happy path: customer creates payment-proof intent.
    let sha = "a".repeat(64);
    let intent = server
        .post(
            "/api/v1/files/uploads",
            &customer,
            serde_json::json!({
                "kind": "payment_proof_image",
                "mime_type": "image/jpeg",
                "size_bytes": 1234,
                "sha256": sha,
                "context_type": "trip",
                "context_id": "trip-1"
            }),
        )
        .await;
    assert_eq!(intent.status(), StatusCode::OK);
    let body = intent
        .json::<serde_json::Value>()
        .await
        .expect("intent json");
    let file_ref = body["data"]["file"]["file_ref"]
        .as_str()
        .expect("file_ref")
        .to_owned();
    assert_eq!(body["data"]["file"]["scan_state"], "pending");
    assert_eq!(body["data"]["file"]["retention_class"], "payment_proof_1y");
    assert!(body["data"]["upload_url"]
        .as_str()
        .expect("upload_url")
        .contains(&file_ref));
    assert!(body["data"]["upload_expires_at"].is_string());

    // Invalid kind is rejected with ERR_FILE_UPLOAD_INVALID.
    let bad_kind = server
        .post(
            "/api/v1/files/uploads",
            &customer,
            serde_json::json!({"kind":"unknown","mime_type":"image/jpeg","size_bytes":100,"sha256":sha,"context_type":"trip"}),
        )
        .await;
    assert_eq!(bad_kind.status(), StatusCode::BAD_REQUEST);
    assert_eq!(error_code(bad_kind).await, "ERR_FILE_UPLOAD_INVALID");

    // Invalid sha256 is rejected.
    let bad_sha = server
        .post(
            "/api/v1/files/uploads",
            &customer,
            serde_json::json!({"kind":"payment_proof_image","mime_type":"image/jpeg","size_bytes":100,"sha256":"short","context_type":"trip"}),
        )
        .await;
    assert_eq!(bad_sha.status(), StatusCode::BAD_REQUEST);
    assert_eq!(error_code(bad_sha).await, "ERR_FILE_UPLOAD_INVALID");

    // Oversized file is rejected.
    let big = server
        .post(
            "/api/v1/files/uploads",
            &customer,
            serde_json::json!({"kind":"payment_proof_image","mime_type":"image/jpeg","size_bytes": 20 * 1024 * 1024,"sha256":sha,"context_type":"trip"}),
        )
        .await;
    assert_eq!(big.status(), StatusCode::BAD_REQUEST);
    assert_eq!(error_code(big).await, "ERR_FILE_UPLOAD_INVALID");

    // Unauthenticated request is rejected.
    let unauth = server
        .post(
            "/api/v1/files/uploads",
            "",
            serde_json::json!({"kind":"payment_proof_image","mime_type":"image/jpeg","size_bytes":100,"sha256":sha,"context_type":"trip"}),
        )
        .await;
    assert!(
        unauth.status() == StatusCode::UNAUTHORIZED
            || unauth.status() == StatusCode::FORBIDDEN
            || unauth.status() == StatusCode::BAD_REQUEST
    );

    // Complete: outsider cannot complete someone else's file.
    let forbidden_complete = server
        .post(
            &format!("/api/v1/files/{file_ref}/complete"),
            &outsider,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(forbidden_complete.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        error_code(forbidden_complete).await,
        "ERR_FILE_ACCESS_FORBIDDEN"
    );

    // Owner completes successfully; second complete is idempotent.
    let completed = server
        .post(
            &format!("/api/v1/files/{file_ref}/complete"),
            &customer,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(completed.status(), StatusCode::OK);
    assert_eq!(
        completed
            .json::<serde_json::Value>()
            .await
            .expect("completed")["data"]["scan_state"],
        "clean"
    );
    let again = server
        .post(
            &format!("/api/v1/files/{file_ref}/complete"),
            &customer,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(again.status(), StatusCode::OK);

    // Signed access: owner can obtain a short-lived URL.
    let signed = server
        .post(
            &format!("/api/v1/files/{file_ref}/signed-access"),
            &customer,
            serde_json::json!({"purpose":"dispute evidence"}),
        )
        .await;
    assert_eq!(signed.status(), StatusCode::OK);
    let signed_body = signed.json::<serde_json::Value>().await.expect("signed");
    assert_eq!(signed_body["data"]["file_ref"], file_ref);
    assert!(signed_body["data"]["signed_url"]
        .as_str()
        .expect("signed_url")
        .contains(&file_ref));
    assert!(signed_body["data"]["expires_at"].is_string());

    // Outsider cannot sign-access a private proof (trip participant guard).
    let forbidden_access = server
        .post(
            &format!("/api/v1/files/{file_ref}/signed-access"),
            &outsider,
            serde_json::json!({"purpose":"view"}),
        )
        .await;
    assert_eq!(forbidden_access.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        error_code(forbidden_access).await,
        "ERR_FILE_ACCESS_FORBIDDEN"
    );

    // Admin can access KYC-type file even without ownership.
    let driver_sha = "b".repeat(64);
    let driver_intent = server
        .post(
            "/api/v1/files/uploads",
            &driver,
            serde_json::json!({"kind":"driver_kyc_document","mime_type":"image/jpeg","size_bytes":500,"sha256":driver_sha,"context_type":"driver"}),
        )
        .await;
    assert_eq!(driver_intent.status(), StatusCode::OK);
    let driver_file_ref = driver_intent
        .json::<serde_json::Value>()
        .await
        .expect("driver intent")["data"]["file"]["file_ref"]
        .as_str()
        .expect("file_ref")
        .to_owned();
    server
        .post(
            &format!("/api/v1/files/{driver_file_ref}/complete"),
            &driver,
            serde_json::json!({}),
        )
        .await;
    let admin_access = server
        .post(
            &format!("/api/v1/files/{driver_file_ref}/signed-access"),
            &admin,
            serde_json::json!({"purpose":"kyc review"}),
        )
        .await;
    assert_eq!(admin_access.status(), StatusCode::OK);

    // Pending file cannot be signed-accessed.
    let pending_intent = server
        .post(
            "/api/v1/files/uploads",
            &customer,
            serde_json::json!({"kind":"payment_proof_image","mime_type":"image/jpeg","size_bytes":100,"sha256":sha,"context_type":"trip"}),
        )
        .await;
    let pending_ref = pending_intent
        .json::<serde_json::Value>()
        .await
        .expect("pending")["data"]["file"]["file_ref"]
        .as_str()
        .expect("ref")
        .to_owned();
    let pending_access = server
        .post(
            &format!("/api/v1/files/{pending_ref}/signed-access"),
            &customer,
            serde_json::json!({"purpose":"early"}),
        )
        .await;
    assert_eq!(pending_access.status(), StatusCode::BAD_REQUEST);
    assert_eq!(error_code(pending_access).await, "ERR_FILE_UPLOAD_INVALID");

    // Audit: at least one file_access_audit row was written.
    let audit = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT COUNT(*) AS count FROM file_access_audit WHERE file_ref = '".to_owned()
                + &file_ref
                + "'",
        ))
        .await
        .expect("audit query")
        .expect("audit row");
    assert!(audit.try_get::<i64>("", "count").expect("count") >= 1);

    // Durable: file_objects scan_state is clean after complete.
    let stored = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT scan_state FROM file_objects WHERE file_ref = '".to_owned() + &file_ref + "'",
        ))
        .await
        .expect("stored query")
        .expect("stored row");
    assert_eq!(
        stored
            .try_get::<String>("", "scan_state")
            .expect("scan_state"),
        "clean"
    );

    server.stop();
}

// --- harness (duplicated from conversation test for isolation) ---

struct TestServer {
    _temp: TempDir,
    child: Child,
    database: sea_orm::DatabaseConnection,
    base_url: String,
}
impl TestServer {
    async fn start() -> Self {
        let temp = tempfile::tempdir().expect("tempdir");
        let port = next_port();
        let database_uri = sqlite_uri(&temp.path().join("server.sqlite"));
        write_config(temp.path(), &database_uri);
        let database = Database::connect(&database_uri).await.expect("database");
        let manager = SchemaManager::new(&database);
        for migration in Migrator::migrations() {
            migration.up(&manager).await.expect("migration");
        }
        seed(&database).await;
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
            database,
            base_url,
        }
    }
    async fn post(&self, path: &str, token: &str, body: serde_json::Value) -> reqwest::Response {
        let mut req = http_client()
            .post(format!("{}{}", self.base_url, path))
            .json(&body);
        if !token.is_empty() {
            req = req.bearer_auth(token);
        }
        req.send().await.expect("request")
    }
    fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Drop for TestServer {
    fn drop(&mut self) {
        self.stop();
    }
}

async fn error_code(response: reqwest::Response) -> String {
    response
        .json::<serde_json::Value>()
        .await
        .expect("error json")["error"]["code"]
        .as_str()
        .expect("code")
        .to_owned()
}
async fn execute(db: &sea_orm::DatabaseConnection, sql: &str) {
    use sea_orm::ConnectionTrait;
    db.execute(Statement::from_string(
        DatabaseBackend::Sqlite,
        sql.to_owned(),
    ))
    .await
    .expect("statement");
}
fn access_token(user_id: &str, role: &str) -> String {
    issue_access_token(
        JWT_SECRET,
        user_id,
        role,
        "female",
        0,
        &JwtConfig::default(),
    )
    .expect("token")
}
fn next_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("port")
        .local_addr()
        .expect("addr")
        .port()
}
fn sqlite_uri(path: &Path) -> String {
    format!(
        "sqlite://{}?mode=rwc",
        path.to_string_lossy().replace('\\', "/")
    )
}
fn write_config(root: &Path, database_uri: &str) {
    let config = root.join("config");
    fs::create_dir_all(&config).expect("config dir");
    fs::write(config.join("development.yaml"), format!("database:\n  uri: \"{database_uri}\"\n  enable_logging: false\n  min_connections: 1\n  max_connections: 5\n  connect_timeout: 5000\n  idle_timeout: 30000\n  auto_migrate: false\n  dangerously_truncate: false\n  dangerously_recreate: false\nlogger:\n  enable: false\n  level: \"info\"\n  format: \"compact\"\nserver:\n  port: 3000\n  host: \"http://127.0.0.1\"\n")).expect("config");
}
fn http_client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .expect("client")
}
async fn wait_until_ready(base_url: &str, child: &mut Child, log_path: &Path) {
    let client = http_client();
    for _ in 0..50 {
        if let Some(status) = child.try_wait().expect("status") {
            panic!(
                "server exited {status}: {}",
                fs::read_to_string(log_path).unwrap_or_default()
            );
        }
        if let Ok(resp) = client.get(format!("{base_url}/health/ready")).send().await {
            if resp.status() == StatusCode::OK {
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
async fn seed(database: &sea_orm::DatabaseConnection) {
    execute(database, "INSERT INTO users (id, role, permissions_mask, gender, full_name, email, phone, phone_network, password_hash, token_version, status, created_at, updated_at) VALUES ('customer-user','customer',0,'female','','customer@example.com','100','','hash',0,'active','2026-01-01T00:00:00','2026-01-01T00:00:00'), ('driver-user','driver',0,'female','','driver@example.com','200','','hash',0,'active','2026-01-01T00:00:00','2026-01-01T00:00:00'), ('outsider-user','customer',0,'female','','outsider@example.com','300','','hash',0,'active','2026-01-01T00:00:00','2026-01-01T00:00:00'), ('admin-user','admin',4496,'female','','admin@example.com','400','','hash',0,'active','2026-01-01T00:00:00','2026-01-01T00:00:00')").await;
    execute(database, "INSERT INTO vehicle_types (id, code, title, status, sort_order, created_at, updated_at) VALUES ('vehicle','sedan','Sedan','active',0,'2026-01-01T00:00:00','2026-01-01T00:00:00')").await;
    execute(database, "INSERT INTO drivers (id, user_id, gender, birth_date, secondary_phone, secondary_phone_network, vehicle_type_id, vehicle_plate_number, vehicle_brand, vehicle_model, vehicle_color, driver_state, kyc_state, is_suspended, break_state, created_at, updated_at) VALUES ('driver-record','driver-user','female','1990-01-01','201','','vehicle','plate','brand','model','white','assigned','approved',0,'none','2026-01-01T00:00:00','2026-01-01T00:00:00')").await;
    execute(database, "INSERT INTO trips (id, estimate_id, client_request_id, customer_id, driver_id, vehicle_type_id, gender, trip_state, settlement_method, pickup_lat, pickup_lng, pickup_h3_cell_8, dropoff_lat, dropoff_lng, pickup_text, dropoff_text, estimated_distance_km, estimated_duration_min, quoted_currency, quoted_total_fare, quoted_base_fare, created_at) VALUES ('trip-1','estimate','request','customer-user','driver-record','vehicle','female','matching','cash','1','1','cell','2','2','pickup','dropoff','1','1','LYD','10','10','2026-01-01T00:00:00')").await;
}
