use std::{
    fs,
    net::TcpListener,
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

use chrono::{Duration as ChronoDuration, Utc};
use futures_util::{SinkExt, StreamExt};
use reqwest::{Client, StatusCode};
use sea_orm::{ConnectionTrait, Database, DatabaseBackend, DatabaseConnection, Statement};
use sea_orm_migration::{MigratorTrait, SchemaManager};
use system_drive_migration::Migrator;
use system_drive_shared_runtime::{issue_access_token, JwtConfig};
use tempfile::TempDir;
use tokio::{
    net::TcpStream,
    time::{sleep, timeout},
};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{
        client::IntoClientRequest,
        http::{header::AUTHORIZATION, HeaderValue},
        Message,
    },
    MaybeTlsStream, WebSocketStream,
};

const JWT_SECRET: &str = "test-jwt-secret-with-at-least-thirty-two-characters";
const CHAT_KEY: &str = "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE";
const CUSTOMER_ID: &str = "customer-user";
const DRIVER_ID: &str = "driver-user";

#[tokio::test]
async fn trip_conversation_rest_and_websocket_contracts_hold_on_a_real_server() {
    let mut server = TestServer::start().await;
    let customer_token = access_token(CUSTOMER_ID, "customer");
    let driver_token = access_token(DRIVER_ID, "driver");
    let outsider_token = access_token("outsider-user", "customer");

    let unavailable = server
        .get(
            "/api/v1/customer/trips/trip-1/conversation",
            &customer_token,
        )
        .await;
    assert_eq!(unavailable.status(), StatusCode::CONFLICT);
    assert_eq!(
        error_code(unavailable).await,
        "ERR_CONVERSATION_NOT_AVAILABLE"
    );
    execute(
        &server.database,
        "UPDATE trips SET trip_state = 'driver_assigned' WHERE id = 'trip-1'",
    )
    .await;

    let opened = server
        .get(
            "/api/v1/customer/trips/trip-1/conversation",
            &customer_token,
        )
        .await;
    assert_eq!(opened.status(), StatusCode::OK);
    assert_eq!(
        opened.json::<serde_json::Value>().await.expect("json")["data"]["conversation"]["state"],
        "active"
    );

    let mut customer_ws = websocket(&server.ws_url(), &customer_token).await;
    let mut driver_ws = websocket(&server.ws_url(), &driver_token).await;
    let first = server
        .post(
            "/api/v1/customer/trips/trip-1/conversation/messages",
            &customer_token,
            serde_json::json!({"body":"private message","client_message_id":"first"}),
        )
        .await;
    assert_eq!(first.status(), StatusCode::OK);
    let first_json = first.json::<serde_json::Value>().await.expect("json");
    assert_eq!(first_json["data"]["sequence_number"], 1);
    let first_id = first_json["data"]["message_id"]
        .as_str()
        .expect("message id")
        .to_owned();
    assert_event_body(&mut customer_ws, "private message").await;
    assert_event_body(&mut driver_ws, "private message").await;

    let duplicate = server
        .post(
            "/api/v1/customer/trips/trip-1/conversation/messages",
            &customer_token,
            serde_json::json!({"body":"private message","client_message_id":"first"}),
        )
        .await;
    assert_eq!(duplicate.status(), StatusCode::OK);
    assert_eq!(
        duplicate.json::<serde_json::Value>().await.expect("json")["data"]["message_id"],
        first_id
    );
    assert!(
        timeout(Duration::from_millis(250), customer_ws.next())
            .await
            .is_err(),
        "duplicate request must not rebroadcast"
    );

    let valid_reply = server.post("/api/v1/driver/trips/trip-1/conversation/messages", &driver_token, serde_json::json!({"body":"reply","client_message_id":"reply","parent_message_id":first_id})).await;
    assert_eq!(valid_reply.status(), StatusCode::OK);
    assert_event_body(&mut customer_ws, "reply").await;
    assert_event_body(&mut driver_ws, "reply").await;
    let invalid_parent = server.post("/api/v1/customer/trips/trip-1/conversation/messages", &customer_token, serde_json::json!({"body":"bad","client_message_id":"bad-parent","parent_message_id":"missing"})).await;
    assert_eq!(invalid_parent.status(), StatusCode::BAD_REQUEST);
    assert_eq!(error_code(invalid_parent).await, "ERR_VALIDATION_FAILED");

    let (left, right) = tokio::join!(
        server.post("/api/v1/customer/trips/trip-1/conversation/messages", &customer_token, serde_json::json!({"body":"concurrent customer","client_message_id":"concurrent-customer"})),
        server.post("/api/v1/driver/trips/trip-1/conversation/messages", &driver_token, serde_json::json!({"body":"concurrent driver","client_message_id":"concurrent-driver"})),
    );
    assert_eq!(left.status(), StatusCode::OK);
    assert_eq!(right.status(), StatusCode::OK);
    let mut sequences = [
        left.json::<serde_json::Value>().await.expect("json")["data"]["sequence_number"]
            .as_i64()
            .expect("sequence"),
        right.json::<serde_json::Value>().await.expect("json")["data"]["sequence_number"]
            .as_i64()
            .expect("sequence"),
    ];
    sequences.sort();
    assert_eq!(sequences, [3, 4]);

    let forbidden = server
        .get(
            "/api/v1/customer/trips/trip-1/conversation",
            &outsider_token,
        )
        .await;
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);
    assert_eq!(error_code(forbidden).await, "ERR_CONVERSATION_FORBIDDEN");
    execute(
        &server.database,
        "UPDATE trips SET trip_state = 'completed' WHERE id = 'trip-1'",
    )
    .await;
    let frozen = server
        .post(
            "/api/v1/customer/trips/trip-1/conversation/messages",
            &customer_token,
            serde_json::json!({"body":"after completion","client_message_id":"frozen"}),
        )
        .await;
    assert_eq!(frozen.status(), StatusCode::CONFLICT);
    assert_eq!(error_code(frozen).await, "ERR_MESSAGE_INVALID_STATE");

    let stored = server.database.query_one(Statement::from_string(DatabaseBackend::Sqlite, "SELECT body_ciphertext, state FROM trip_messages JOIN trip_conversations ON trip_messages.conversation_id = trip_conversations.id LIMIT 1".to_owned())).await.expect("query").expect("row");
    assert!(!stored
        .try_get::<String>("", "body_ciphertext")
        .expect("ciphertext")
        .contains("private message"));
    assert_eq!(
        stored.try_get::<String>("", "state").expect("state"),
        "frozen"
    );

    let mut invalid_ws = websocket(&server.ws_url(), &customer_token).await;
    invalid_ws.send(Message::Text(r#"{"type":"bad.event","event_id":"bad","sent_at":"2026-07-11T00:00:00Z","payload":{}}"#.into())).await.expect("send");
    let invalid_reply = next_text(&mut invalid_ws).await;
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&invalid_reply).expect("json")["payload"]["code"],
        "ERR_WS_INVALID_PAYLOAD"
    );
    let mut rate_limited_ws = websocket(&server.ws_url(), &customer_token).await;
    for index in 0..90 {
        rate_limited_ws
            .send(Message::Text(invalid_event(index).into()))
            .await
            .expect("send invalid event below rate limit");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&next_text(&mut rate_limited_ws).await)
                .expect("json")["payload"]["code"],
            "ERR_WS_INVALID_PAYLOAD"
        );
    }
    rate_limited_ws
        .send(Message::Text(invalid_event(91).into()))
        .await
        .expect("send rate-limited event");
    let close = timeout(Duration::from_secs(2), rate_limited_ws.next())
        .await
        .expect("close timeout")
        .expect("socket open")
        .expect("close frame");
    match close {
        Message::Close(Some(frame)) => assert_eq!(u16::from(frame.code), 4004),
        other => panic!("expected rate-limit close frame, got {other:?}"),
    }
    assert!(
        connect_async(format!("{}?protocol_version=2", server.ws_url()))
            .await
            .is_err(),
        "unsupported protocol must be rejected"
    );
    server.stop();
}

#[tokio::test]
async fn vehicle_catalog_pricing_and_estimate_hold_on_a_real_server() {
    let server = TestServer::start().await;
    let customer = access_token(CUSTOMER_ID, "customer");
    let admin = access_token("admin-user", "admin");

    let forbidden = server.get("/api/v1/admin/vehicle-types", &customer).await;
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

    let created = server.post("/api/v1/admin/vehicle-types", &admin, serde_json::json!({
        "code": "family", "title": "Family", "sort_order": 2, "reason": "launch catalog", "generate_default_plans": true,
        "pricing_cards": [{"gender":"female","base_fare":"2.000","per_km":"1.250","per_minute":"0.100","min_fare":"3.000","waiting_grace_minutes":3,"waiting_per_minute_fare":"0.200","currency":"LYD"}]
    })).await;
    assert_eq!(created.status(), StatusCode::OK);
    let vehicle_id = created.json::<serde_json::Value>().await.expect("json")["data"]["id"]
        .as_str()
        .expect("id")
        .to_owned();
    let plans = server.database.query_one(Statement::from_string(DatabaseBackend::Sqlite, format!("SELECT COUNT(*) AS count FROM subscription_plans WHERE vehicle_type_id = '{vehicle_id}'"))).await.expect("plan query").expect("plan result");
    assert_eq!(plans.try_get::<i64>("", "count").expect("count"), 3);

    let estimate = server.post("/api/v1/customer/trips/estimate", &customer, serde_json::json!({
        "pickup":{"lat":32.8872,"lng":13.1913,"text":"center"}, "dropoff":{"lat":32.8133,"lng":13.1655,"text":"airport"}, "vehicle_type_id": vehicle_id
    })).await;
    assert_eq!(estimate.status(), StatusCode::OK);
    let quote = estimate
        .json::<serde_json::Value>()
        .await
        .expect("estimate json")["data"]
        .clone();
    assert_eq!(quote["routing_source"], "fallback_geodesic");
    assert_eq!(quote["routing_confidence"], "low");
    assert_eq!(quote["quoted_currency"], "LYD");
    assert!(
        quote["quoted_total_fare"]
            .as_str()
            .expect("fare")
            .parse::<f64>()
            .expect("decimal")
            >= 3.0
    );

    let invalid_promotion = server.post("/api/v1/admin/promotions", &admin, serde_json::json!({
        "code":"BAD", "title":"Bad", "starts_at":"2026-01-02T00:00:00Z", "ends_at":"2026-01-01T00:00:00Z", "discount_type":"percentage", "discount_value":"10", "reason":"test"
    })).await;
    assert_eq!(invalid_promotion.status(), StatusCode::BAD_REQUEST);
    assert_eq!(error_code(invalid_promotion).await, "ERR_VALIDATION_FAILED");
}

#[tokio::test]
async fn subscription_plan_catalog_is_scoped_audited_and_price_versioned() {
    let server = TestServer::start().await;
    let admin = access_token("admin-user", "admin");
    let customer = access_token(CUSTOMER_ID, "customer");
    let driver = access_token(DRIVER_ID, "driver");
    let active_from = (Utc::now() - ChronoDuration::minutes(1)).to_rfc3339();

    let forbidden = server
        .get("/api/v1/admin/subscription-plans", &customer)
        .await;
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

    let created = server
        .post(
            "/api/v1/admin/subscription-plans",
            &admin,
            serde_json::json!({
                "code":"sedan-female-monthly", "gender":"female", "vehicle_type_id":"vehicle",
                "duration":"monthly", "renewal_policy":"manual", "reason":"launch",
                "price":{"currency":"lyd", "amount":"12.500", "effective_from":active_from}
            }),
        )
        .await;
    assert_eq!(created.status(), StatusCode::OK);
    let plan_id = created
        .json::<serde_json::Value>()
        .await
        .expect("plan json")["data"]["id"]
        .as_str()
        .expect("plan id")
        .to_owned();

    let driver_plans = server
        .get("/api/v1/driver/subscriptions/plans", &driver)
        .await;
    assert_eq!(driver_plans.status(), StatusCode::OK);
    let plans = driver_plans
        .json::<serde_json::Value>()
        .await
        .expect("driver plans");
    assert_eq!(plans["data"].as_array().expect("plan list").len(), 1);
    assert_eq!(plans["data"][0]["price"]["amount"], "12.500");

    let next_from = (Utc::now() + ChronoDuration::hours(1)).to_rfc3339();
    let revised = server
        .patch(
            &format!("/api/v1/admin/subscription-plans/{plan_id}"),
            &admin,
            serde_json::json!({
                "code":"sedan-female-monthly", "gender":"female", "vehicle_type_id":"vehicle",
                "duration":"monthly", "renewal_policy":"automatic", "reason":"price revision",
                "price":{"currency":"LYD", "amount":"15.000", "effective_from":next_from}
            }),
        )
        .await;
    assert_eq!(revised.status(), StatusCode::OK);
    let prices = server.database.query_one(Statement::from_string(DatabaseBackend::Sqlite, format!("SELECT COUNT(*) AS count FROM subscription_plan_prices WHERE plan_id = '{plan_id}'"))).await.expect("price count").expect("price result");
    assert_eq!(prices.try_get::<i64>("", "count").expect("count"), 2);

    let disabled = server
        .post(
            &format!("/api/v1/admin/subscription-plans/{plan_id}/disable"),
            &admin,
            serde_json::json!({"reason":"retired"}),
        )
        .await;
    assert_eq!(disabled.status(), StatusCode::OK);
    let after_disable = server
        .get("/api/v1/driver/subscriptions/plans", &driver)
        .await
        .json::<serde_json::Value>()
        .await
        .expect("driver plans after disable");
    assert!(after_disable["data"]
        .as_array()
        .expect("plan list")
        .is_empty());
}

#[tokio::test]
async fn driver_registration_and_kyc_review_enforce_the_contract() {
    let server = TestServer::start().await;
    let registration = server.post("/api/v1/auth/register/driver", "", serde_json::json!({
        "full_name":"New Driver", "birth_date":"1995-01-01", "gender":"female",
        "primary_phone":"910", "primary_phone_network":"network", "secondary_phone":"911",
        "secondary_phone_network":"network", "vehicle_type_id":"vehicle", "vehicle_plate_number":"plate-2",
        "vehicle_brand":"brand", "vehicle_model":"model", "vehicle_color":"black",
        "email":"new-driver@example.com", "password":"correct-password", "password_confirm":"correct-password"
    })).await;
    assert_eq!(registration.status(), StatusCode::OK);
    let registration = registration
        .json::<serde_json::Value>()
        .await
        .expect("registration json");
    let driver_token = registration["data"]["access_token"]
        .as_str()
        .expect("access token")
        .to_owned();
    let user_id = registration["data"]["session"]["user_id"]
        .as_str()
        .expect("user id");
    let profile = server.get("/api/v1/driver/profile", &driver_token).await;
    assert_eq!(profile.status(), StatusCode::OK);
    assert_eq!(
        profile.json::<serde_json::Value>().await.expect("profile")["data"]["kyc_state"],
        "documents_pending"
    );
    let incomplete = server
        .post(
            "/api/v1/driver/kyc/submit",
            &driver_token,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(incomplete.status(), StatusCode::CONFLICT);
    assert_eq!(error_code(incomplete).await, "ERR_DRIVER_DOCS_PENDING");
    let document_types = [
        "national_id",
        "driver_license",
        "vehicle_registration",
        "vehicle_insurance",
        "vehicle_inspection",
        "criminal_record_certificate",
        "profile_photo",
        "vehicle_photo",
    ];
    for (index, document_type) in document_types.iter().enumerate() {
        let file_ref = format!("kyc-file-{index}");
        execute(&server.database, &format!("INSERT INTO file_objects (id,file_ref,owner_user_id,kind,context_type,storage_provider,bucket,object_key_ciphertext,mime_type,size_bytes,sha256,scan_state,retention_class,created_at,updated_at) VALUES ('file-{index}','{file_ref}','{user_id}','driver_kyc_document','driver','local_dev','bucket','cipher','image/jpeg',1,'hash','clean','kyc_7y','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z')")).await;
        let uploaded = server
            .post(
                "/api/v1/driver/documents",
                &driver_token,
                serde_json::json!({"document_type":document_type,"file_ref":file_ref}),
            )
            .await;
        assert_eq!(uploaded.status(), StatusCode::OK);
    }
    let submitted = server
        .post(
            "/api/v1/driver/kyc/submit",
            &driver_token,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(submitted.status(), StatusCode::OK);
    let admin = access_token("admin-user", "admin");
    let queue = server.get("/api/v1/admin/kyc/review-queue", &admin).await;
    assert_eq!(queue.status(), StatusCode::OK);
    let driver_id = queue.json::<serde_json::Value>().await.expect("queue")["data"][0]["id"]
        .as_str()
        .expect("driver id")
        .to_owned();
    let unverified = server
        .post(
            &format!("/api/v1/admin/drivers/{driver_id}/kyc/final-approval"),
            &admin,
            serde_json::json!({"reason":"reviewed"}),
        )
        .await;
    assert_eq!(unverified.status(), StatusCode::FORBIDDEN);
    assert_eq!(error_code(unverified).await, "ERR_DRIVER_NOT_APPROVED");
    execute(&server.database, &format!("INSERT INTO driver_background_checks (id,driver_id,provider_name,provider_ref,result,checked_at,notes,created_at) VALUES ('check-1','{driver_id}','manual','reference','passed','2026-01-01T00:00:00Z','','2026-01-01T00:00:00Z')")).await;
    let approved = server
        .post(
            &format!("/api/v1/admin/drivers/{driver_id}/kyc/final-approval"),
            &admin,
            serde_json::json!({"reason":"reviewed"}),
        )
        .await;
    assert_eq!(approved.status(), StatusCode::OK);
    assert_eq!(
        approved
            .json::<serde_json::Value>()
            .await
            .expect("approved")["data"]["kyc_state"],
        "approved"
    );
    let approved_documents = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            format!(
                "SELECT COUNT(*) AS count FROM driver_documents WHERE driver_id = '{driver_id}' AND status = 'approved'"
            ),
        ))
        .await
        .expect("approved documents query")
        .expect("approved documents result");
    assert_eq!(
        approved_documents
            .try_get::<i64>("", "count")
            .expect("approved document count"),
        8
    );
}

#[tokio::test]
async fn server_refuses_an_invalid_chat_encryption_key_during_boot() {
    let temp = tempfile::tempdir().expect("temporary directory");
    let database_uri = sqlite_uri(&temp.path().join("server.sqlite"));
    write_config(temp.path(), &database_uri);
    let database = Database::connect(&database_uri).await.expect("database");
    let manager = SchemaManager::new(&database);
    for migration in Migrator::migrations() {
        migration.up(&manager).await.expect("migration");
    }
    drop(database);
    let log_path = temp.path().join("invalid-key.stderr.log");
    let status = Command::new(env!("CARGO_BIN_EXE_system-drive-backend"))
        .args([
            "start",
            "--no-banner",
            "--binding",
            "127.0.0.1",
            "--port",
            "3102",
        ])
        .current_dir(temp.path())
        .env("JWT_SECRET", JWT_SECRET)
        .env("CHAT_ENCRYPTION_KEY", "not-a-valid-key")
        .stdout(Stdio::null())
        .stderr(Stdio::from(
            fs::File::create(&log_path).expect("server log"),
        ))
        .status()
        .expect("start invalid-key server");
    assert!(!status.success());
    assert!(fs::read_to_string(log_path)
        .expect("server log")
        .contains("CHAT_ENCRYPTION_KEY must be base64url encoded"));
}

struct TestServer {
    _temp: TempDir,
    child: Child,
    database: DatabaseConnection,
    base_url: String,
}
impl TestServer {
    async fn start() -> Self {
        let temp = tempfile::tempdir().expect("temporary directory");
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
            .stderr(Stdio::from(
                fs::File::create(&log_path).expect("server log"),
            ))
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
    async fn get(&self, path: &str, token: &str) -> reqwest::Response {
        http_client()
            .get(format!("{}{}", self.base_url, path))
            .bearer_auth(token)
            .send()
            .await
            .expect("request")
    }
    async fn post(&self, path: &str, token: &str, body: serde_json::Value) -> reqwest::Response {
        http_client()
            .post(format!("{}{}", self.base_url, path))
            .bearer_auth(token)
            .json(&body)
            .send()
            .await
            .expect("request")
    }
    async fn patch(&self, path: &str, token: &str, body: serde_json::Value) -> reqwest::Response {
        http_client()
            .patch(format!("{}{}", self.base_url, path))
            .bearer_auth(token)
            .json(&body)
            .send()
            .await
            .expect("request")
    }
    fn ws_url(&self) -> String {
        self.base_url.replacen("http", "ws", 1) + "/api/v1/ws?protocol_version=1"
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

async fn websocket(url: &str, token: &str) -> WebSocketStream<MaybeTlsStream<TcpStream>> {
    let mut request = url.into_client_request().expect("websocket request");
    request.headers_mut().insert(
        AUTHORIZATION,
        HeaderValue::from_str(&format!("Bearer {token}")).expect("header"),
    );
    timeout(Duration::from_secs(2), connect_async(request))
        .await
        .expect("websocket connection timeout")
        .expect("websocket connection")
        .0
}
async fn assert_event_body(socket: &mut WebSocketStream<MaybeTlsStream<TcpStream>>, body: &str) {
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&next_text(socket).await).expect("json")
            ["payload"]["message"]["body"],
        body
    );
}
async fn next_text(socket: &mut WebSocketStream<MaybeTlsStream<TcpStream>>) -> String {
    timeout(Duration::from_secs(2), socket.next())
        .await
        .expect("event timeout")
        .expect("socket open")
        .expect("event")
        .into_text()
        .expect("text")
        .to_string()
}
fn invalid_event(index: usize) -> String {
    format!("{{\"type\":\"bad.event\",\"event_id\":\"bad-{index}\",\"sent_at\":\"2026-07-11T00:00:00Z\",\"payload\":{{}}}}")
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
async fn execute(database: &DatabaseConnection, sql: &str) {
    database
        .execute(Statement::from_string(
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
    let listener = TcpListener::bind("127.0.0.1:0").expect("port");
    listener.local_addr().expect("address").port()
}
fn sqlite_uri(path: &Path) -> String {
    format!(
        "sqlite://{}?mode=rwc",
        path.to_string_lossy().replace('\\', "/")
    )
}
fn write_config(root: &Path, database_uri: &str) {
    let config = root.join("config");
    fs::create_dir_all(&config).expect("config directory");
    fs::write(config.join("development.yaml"), format!("database:\n  uri: \"{database_uri}\"\n  enable_logging: false\n  min_connections: 1\n  max_connections: 5\n  connect_timeout: 5000\n  idle_timeout: 30000\n  auto_migrate: false\n  dangerously_truncate: false\n  dangerously_recreate: false\nlogger:\n  enable: false\n  level: \"info\"\n  format: \"compact\"\nserver:\n  port: 3000\n  host: \"http://127.0.0.1\"\n")).expect("config file");
}
fn http_client() -> Client {
    Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .expect("http client")
}

async fn wait_until_ready(base_url: &str, child: &mut Child, log_path: &Path) {
    let client = http_client();
    for _ in 0..50 {
        if let Some(status) = child.try_wait().expect("server status") {
            panic!(
                "server exited with {status}: {}",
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
async fn seed(database: &DatabaseConnection) {
    execute(database, "INSERT INTO users (id, role, permissions_mask, gender, full_name, email, phone, phone_network, password_hash, token_version, status, created_at, updated_at) VALUES ('customer-user','customer',0,'female','','customer@example.com','100','','hash',0,'active','2026-01-01T00:00:00','2026-01-01T00:00:00'), ('driver-user','driver',0,'female','','driver@example.com','200','','hash',0,'active','2026-01-01T00:00:00','2026-01-01T00:00:00'), ('outsider-user','customer',0,'female','','outsider@example.com','300','','hash',0,'active','2026-01-01T00:00:00','2026-01-01T00:00:00'), ('admin-user','admin',4496,'female','','admin@example.com','400','','hash',0,'active','2026-01-01T00:00:00','2026-01-01T00:00:00'), ('super-user','super_admin',32767,'female','','super@example.com','500','','hash',0,'active','2026-01-01T00:00:00','2026-01-01T00:00:00')").await;
    execute(database, "INSERT INTO vehicle_types (id, code, title, status, sort_order, created_at, updated_at) VALUES ('vehicle','sedan','Sedan','active',0,'2026-01-01T00:00:00','2026-01-01T00:00:00'), ('vehicle-2','moto','Moto','active',1,'2026-01-01T00:00:00','2026-01-01T00:00:00')").await;
    execute(database, "INSERT INTO drivers (id, user_id, gender, birth_date, secondary_phone, secondary_phone_network, vehicle_type_id, vehicle_plate_number, vehicle_brand, vehicle_model, vehicle_color, driver_state, kyc_state, is_suspended, break_state, created_at, updated_at) VALUES ('driver-record','driver-user','female','1990-01-01','201','','vehicle','plate','brand','model','white','assigned','approved',0,'none','2026-01-01T00:00:00','2026-01-01T00:00:00')").await;
    execute(database, "INSERT INTO trips (id, estimate_id, client_request_id, customer_id, driver_id, vehicle_type_id, gender, trip_state, settlement_method, pickup_lat, pickup_lng, pickup_h3_cell_8, dropoff_lat, dropoff_lng, pickup_text, dropoff_text, estimated_distance_km, estimated_duration_min, quoted_currency, quoted_total_fare, quoted_base_fare, created_at) VALUES ('trip-1','estimate','request','customer-user','driver-record','vehicle','female','matching','cash','1','1','cell','2','2','pickup','dropoff','1','1','LYD','10','10','2026-01-01T00:00:00')").await;
}

#[tokio::test]
async fn subscription_day_credits_and_active_read_enforce_the_contract() {
    let server = TestServer::start().await;
    let customer = access_token(CUSTOMER_ID, "customer");
    let driver = access_token(DRIVER_ID, "driver");
    let super_admin = access_token("super-user", "super_admin");

    // Permission guard: a customer cannot grant day credits.
    let forbidden = server
        .post(
            "/api/v1/admin/drivers/driver-record/subscription-day-credits",
            &customer,
            serde_json::json!({"days_credited": 3, "reason": "blocked"}),
        )
        .await;
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

    // Without a subscription or active exemption, the driver gets 404.
    let no_subscription = server
        .get("/api/v1/driver/subscriptions/active", &driver)
        .await;
    assert_eq!(no_subscription.status(), StatusCode::NOT_FOUND);

    // A trip_id without a dispute ticket is rejected with the canonical code.
    let no_dispute = server
        .post(
            "/api/v1/admin/drivers/driver-record/subscription-day-credits",
            &super_admin,
            serde_json::json!({"trip_id": "trip-1", "days_credited": 3, "reason": "unresolved trip"}),
        )
        .await;
    assert_eq!(no_dispute.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        error_code(no_dispute).await,
        "ERR_DAY_CREDIT_REQUIRES_DISPUTED_TRIP"
    );

    // Zero/negative days are invalid.
    let invalid_days = server
        .post(
            "/api/v1/admin/drivers/driver-record/subscription-day-credits",
            &super_admin,
            serde_json::json!({"days_credited": 0, "reason": "invalid"}),
        )
        .await;
    assert_eq!(invalid_days.status(), StatusCode::BAD_REQUEST);

    // Without a subscription row, credits stay pending (no applied_at).
    let granted = server
        .post(
            "/api/v1/admin/drivers/driver-record/subscription-day-credits",
            &super_admin,
            serde_json::json!({"days_credited": 10, "reason": "promo compensation"}),
        )
        .await;
    assert_eq!(granted.status(), StatusCode::OK);
    let granted_json = granted
        .json::<serde_json::Value>()
        .await
        .expect("grant json");
    assert_eq!(granted_json["data"]["days_credited"], 10);
    assert!(granted_json["data"]["applied_at"].is_null());

    // Attach an active subscription; a later credit extends its ends_at.
    let future_end = (Utc::now() + ChronoDuration::days(15)).to_rfc3339();
    execute(&server.database, "INSERT INTO subscription_plans (id, code, gender, vehicle_type_id, duration, status, renewal_policy, created_at, updated_at) VALUES ('plan-1','plan-female-1','female','vehicle','monthly','active','manual','2026-01-01T00:00:00','2026-01-01T00:00:00')").await;
    execute(&server.database, &format!(
        "INSERT INTO driver_subscriptions (id, driver_id, plan_id, subscription_state, starts_at, ends_at, checkout_currency, checkout_amount, created_at, updated_at) VALUES ('sub-1','driver-record','plan-1','active','2026-01-01T00:00:00','{future_end}','LYD','12.000','2026-01-01T00:00:00','2026-01-01T00:00:00')"
    )).await;
    let active = server
        .get("/api/v1/driver/subscriptions/active", &driver)
        .await;
    assert_eq!(active.status(), StatusCode::OK);
    assert_eq!(
        active
            .json::<serde_json::Value>()
            .await
            .expect("active json")["data"]["subscription_state"],
        "active"
    );

    let applied = server
        .post(
            "/api/v1/admin/drivers/driver-record/subscription-day-credits",
            &super_admin,
            serde_json::json!({"days_credited": 5, "reason": "dispute compensation"}),
        )
        .await;
    assert_eq!(applied.status(), StatusCode::OK);
    let applied_json = applied
        .json::<serde_json::Value>()
        .await
        .expect("applied json");
    assert!(applied_json["data"]["applied_at"].is_string());
    assert_eq!(applied_json["data"]["applied_subscription_id"], "sub-1");

    // FIFO (§4.2): the older pending 10-day credit is drained onto sub-1 first,
    // so the durable row moved ends_at forward by 10 + 5 = 15 days.
    let after = server
        .get("/api/v1/driver/subscriptions/active", &driver)
        .await
        .json::<serde_json::Value>()
        .await
        .expect("after json");
    let extended_end = after["data"]["ends_at"].as_str().expect("ends_at");
    let before = chrono::DateTime::parse_from_rfc3339(&future_end).expect("before");
    let after_time = chrono::DateTime::parse_from_rfc3339(extended_end).expect("after");
    assert_eq!(after_time.signed_duration_since(before).num_days(), 15);

    // Financial audit recorded both grants.
    let financial = server.database.query_one(Statement::from_string(DatabaseBackend::Sqlite,
        "SELECT COUNT(*) AS count FROM financial_audit WHERE event_type = 'subscription_day_credit_granted'".to_string()))
        .await.expect("financial audit query").expect("financial audit row");
    assert!(financial.try_get::<i64>("", "count").expect("count") >= 2);

    // The older pending credit is now marked applied against sub-1.
    let drained = server.database.query_one(Statement::from_string(DatabaseBackend::Sqlite,
        "SELECT applied_subscription_id AS sub_id FROM subscription_day_credits WHERE reason = 'promo compensation'".to_string()))
        .await.expect("drained query").expect("drained row");
    assert_eq!(
        drained
            .try_get::<String>("", "sub_id")
            .expect("drained sub"),
        "sub-1"
    );

    // Exemption on a driver without a subscription row renders derived exempted.
    execute(
        &server.database,
        "DELETE FROM subscription_day_credits WHERE driver_id = 'driver-record'",
    )
    .await;
    execute(
        &server.database,
        "DELETE FROM driver_subscriptions WHERE id = 'sub-1'",
    )
    .await;
    let grant_exemption = server
        .post(
            "/api/v1/admin/driver-exemptions",
            &super_admin,
            serde_json::json!({"driver_id":"driver-record", "reason":"system promo", "starts_at": Utc::now().to_rfc3339()}),
        )
        .await;
    assert_eq!(grant_exemption.status(), StatusCode::OK);
    let exempted = server
        .get("/api/v1/driver/subscriptions/active", &driver)
        .await;
    assert_eq!(exempted.status(), StatusCode::OK);
    let exempted_json = exempted
        .json::<serde_json::Value>()
        .await
        .expect("exempted json");
    assert_eq!(exempted_json["data"]["subscription_state"], "exempted");
    assert!(exempted_json["data"]["id"].is_null());
}

#[tokio::test]
async fn subscription_exemptions_discounts_and_vehicle_change_requests_enforce_the_contract() {
    let server = TestServer::start().await;
    let customer = access_token(CUSTOMER_ID, "customer");
    let driver = access_token(DRIVER_ID, "driver");
    let super_admin = access_token("super-user", "super_admin");
    let future = (Utc::now() + ChronoDuration::days(30)).to_rfc3339();
    let sooner = (Utc::now() + ChronoDuration::days(7)).to_rfc3339();

    // Permission guards: a customer cannot use the admin surfaces.
    let forbidden = server
        .get("/api/v1/admin/driver-exemptions", &customer)
        .await;
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

    // Exemption grant — happy path, then overlap guard fires with the canonical code.
    let granted = server
        .post(
            "/api/v1/admin/driver-exemptions",
            &super_admin,
            serde_json::json!({"driver_id":"driver-record", "reason":"promo campaign", "starts_at": Utc::now().to_rfc3339(), "expires_at": future}),
        )
        .await;
    assert_eq!(granted.status(), StatusCode::OK);
    let exemption_id = granted
        .json::<serde_json::Value>()
        .await
        .expect("exemption json")["data"]["id"]
        .as_str()
        .expect("exemption id")
        .to_owned();
    let overlap = server
        .post(
            "/api/v1/admin/driver-exemptions",
            &super_admin,
            serde_json::json!({"driver_id":"driver-record", "reason":"overlapping", "starts_at": Utc::now().to_rfc3339(), "expires_at": sooner}),
        )
        .await;
    assert_eq!(overlap.status(), StatusCode::CONFLICT);
    assert_eq!(error_code(overlap).await, "ERR_EXEMPTION_ALREADY_ACTIVE");

    // Unapproved drivers cannot receive exemptions (FSM §8.6 gating).
    execute(
        &server.database,
        "UPDATE drivers SET kyc_state = 'under_review' WHERE id = 'driver-record'",
    )
    .await;
    let unapproved = server
        .post(
            "/api/v1/admin/driver-exemptions",
            &super_admin,
            serde_json::json!({"driver_id":"driver-record", "reason":"blocked", "starts_at": Utc::now().to_rfc3339(), "expires_at": future}),
        )
        .await;
    assert_eq!(unapproved.status(), StatusCode::FORBIDDEN);
    assert_eq!(error_code(unapproved).await, "ERR_DRIVER_NOT_APPROVED");
    execute(
        &server.database,
        "UPDATE drivers SET kyc_state = 'approved' WHERE id = 'driver-record'",
    )
    .await;

    // Discount against a disabled/inexistent plan is not applicable.
    let bad_plan = server
        .post(
            "/api/v1/admin/subscription-discounts",
            &super_admin,
            serde_json::json!({"plan_id":"missing-plan", "discount_type":"percentage", "discount_value":"20", "reason":"campaign", "starts_at": Utc::now().to_rfc3339()}),
        )
        .await;
    assert_eq!(bad_plan.status(), StatusCode::CONFLICT);
    assert_eq!(error_code(bad_plan).await, "ERR_DISCOUNT_NOT_APPLICABLE");

    let grant = server
        .post(
            "/api/v1/admin/subscription-discounts",
            &super_admin,
            serde_json::json!({"driver_id":"driver-record", "discount_type":"fixed_amount", "discount_value":"5.000", "reason":"loyalty", "starts_at": Utc::now().to_rfc3339(), "expires_at": future}),
        )
        .await;
    assert_eq!(grant.status(), StatusCode::OK);
    let discount_id = grant.json::<serde_json::Value>().await.expect("grant json")["data"]["id"]
        .as_str()
        .expect("discount id")
        .to_owned();
    let expired = server
        .post(
            &format!("/api/v1/admin/subscription-discounts/{discount_id}/expire"),
            &super_admin,
            serde_json::json!({"reason":"campaign ended"}),
        )
        .await;
    assert_eq!(expired.status(), StatusCode::OK);
    let already_expired = server
        .post(
            &format!("/api/v1/admin/subscription-discounts/{discount_id}/expire"),
            &super_admin,
            serde_json::json!({"reason":"campaign ended"}),
        )
        .await;
    assert_eq!(already_expired.status(), StatusCode::CONFLICT);

    // Configured percentage upper bound (0, 100] is enforced by the domain policy.
    let out_of_range = server
        .post(
            "/api/v1/admin/subscription-discounts",
            &super_admin,
            serde_json::json!({"driver_id":"driver-record", "discount_type":"percentage", "discount_value":"150", "reason":"invalid", "starts_at": Utc::now().to_rfc3339()}),
        )
        .await;
    assert_eq!(out_of_range.status(), StatusCode::BAD_REQUEST);

    // Driver-facing vehicle change create + the pending-only uniqueness guard.
    let change = server
        .post(
            "/api/v1/driver/vehicle-change-requests",
            &driver,
            serde_json::json!({"requested_vehicle_type_id":"vehicle-2", "reason":"vehicle upgrade"}),
        )
        .await;
    assert_eq!(change.status(), StatusCode::OK);
    let change_id = change
        .json::<serde_json::Value>()
        .await
        .expect("change json")["data"]["id"]
        .as_str()
        .expect("request id")
        .to_owned();
    let duplicate = server
        .post(
            "/api/v1/driver/vehicle-change-requests",
            &driver,
            serde_json::json!({"requested_vehicle_type_id":"vehicle-2", "reason":"duplicate"}),
        )
        .await;
    assert_eq!(duplicate.status(), StatusCode::BAD_REQUEST);

    // Admin review approves, writes append-only vehicle history, and is terminal.
    let review = server
        .post(
            &format!("/api/v1/admin/vehicle-kyc-reset-requests/{change_id}/review"),
            &super_admin,
            serde_json::json!({"status":"approved", "reason":"documents in order", "review_notes":"verified"}),
        )
        .await;
    assert_eq!(review.status(), StatusCode::OK);
    let second_review = server
        .post(
            &format!("/api/v1/admin/vehicle-kyc-reset-requests/{change_id}/review"),
            &super_admin,
            serde_json::json!({"status":"approved", "reason":"duplicate review"}),
        )
        .await;
    assert_eq!(second_review.status(), StatusCode::CONFLICT);

    let history = server
        .get(
            "/api/v1/admin/driver-vehicle-history/driver-record",
            &super_admin,
        )
        .await;
    assert_eq!(history.status(), StatusCode::OK);
    let history_rows = history
        .json::<serde_json::Value>()
        .await
        .expect("history json");
    assert_eq!(
        history_rows["data"].as_array().expect("history list").len(),
        1
    );
    assert_eq!(history_rows["data"][0]["old_vehicle_type_id"], "vehicle");
    assert_eq!(history_rows["data"][0]["new_vehicle_type_id"], "vehicle-2");

    // FSM §8.6: an admin exemption granted over a live `active` subscription
    // flips it to `exempted`; revoking restores `pending_payment` within the
    // same transaction (lines 634/637/642). A `pending_payment` row is not
    // flipped by an admin exemption (that requires a promo/system grant, 641).
    let clear_exemption = server
        .post(
            &format!("/api/v1/admin/driver-exemptions/{exemption_id}/revoke"),
            &super_admin,
            serde_json::json!({"reason":"making room for fsm coverage"}),
        )
        .await;
    assert_eq!(clear_exemption.status(), StatusCode::OK);
    execute(&server.database, "INSERT INTO subscription_plans (id, code, gender, vehicle_type_id, duration, status, renewal_policy, created_at, updated_at) VALUES ('plan-2','plan-female-2','female','vehicle','monthly','active','manual','2026-01-01T00:00:00','2026-01-01T00:00:00')").await;
    execute(&server.database, &format!(
        "INSERT INTO driver_subscriptions (id, driver_id, plan_id, subscription_state, starts_at, ends_at, checkout_currency, checkout_amount, created_at, updated_at) VALUES ('sub-2','driver-record','plan-2','active','2026-01-01T00:00:00','{future}','LYD','12.000','2026-01-01T00:00:00','2026-01-01T00:00:00')"
    )).await;
    // A future-dated exemption must not rewrite today's subscription state.
    let future_start = (Utc::now() + ChronoDuration::days(2)).to_rfc3339();
    let future_grant = server
        .post(
            "/api/v1/admin/driver-exemptions",
            &super_admin,
            serde_json::json!({"driver_id":"driver-record", "reason":"future fsm", "starts_at": future_start}),
        )
        .await;
    assert_eq!(future_grant.status(), StatusCode::OK);
    let future_exemption_id = future_grant
        .json::<serde_json::Value>()
        .await
        .expect("future grant json")["data"]["id"]
        .as_str()
        .expect("future exemption id")
        .to_owned();
    let future_sub = server
        .get("/api/v1/driver/subscriptions/active", &driver)
        .await
        .json::<serde_json::Value>()
        .await
        .expect("future sub json");
    assert_eq!(future_sub["data"]["subscription_state"], "active");
    assert_eq!(future_sub["data"]["id"], "sub-2");
    // Clear the future-dated exemption so the live grant below does not trip
    // the overlap guard.
    let clear_future = server
        .post(
            &format!("/api/v1/admin/driver-exemptions/{future_exemption_id}/revoke"),
            &super_admin,
            serde_json::json!({"reason":"clearing future fsm"}),
        )
        .await;
    assert_eq!(clear_future.status(), StatusCode::OK);
    let fsm_grant = server
        .post(
            "/api/v1/admin/driver-exemptions",
            &super_admin,
            serde_json::json!({"driver_id":"driver-record", "reason":"fsm coverage", "starts_at": Utc::now().to_rfc3339()}),
        )
        .await;
    assert_eq!(fsm_grant.status(), StatusCode::OK);
    let fsm_exemption_id = fsm_grant
        .json::<serde_json::Value>()
        .await
        .expect("fsm grant json")["data"]["id"]
        .as_str()
        .expect("fsm exemption id")
        .to_owned();
    let fsm_active = server
        .get("/api/v1/driver/subscriptions/active", &driver)
        .await
        .json::<serde_json::Value>()
        .await
        .expect("fsm active json");
    assert_eq!(fsm_active["data"]["subscription_state"], "exempted");
    assert_eq!(fsm_active["data"]["id"], "sub-2");
    let fsm_revoke = server
        .post(
            &format!("/api/v1/admin/driver-exemptions/{fsm_exemption_id}/revoke"),
            &super_admin,
            serde_json::json!({"reason":"fsm coverage done"}),
        )
        .await;
    assert_eq!(fsm_revoke.status(), StatusCode::OK);
    // `pending_payment` is not a live subscription: the endpoint now reports 404.
    let restored = server
        .get("/api/v1/driver/subscriptions/active", &driver)
        .await;
    assert_eq!(restored.status(), StatusCode::NOT_FOUND);
    let sub_state = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT subscription_state AS state FROM driver_subscriptions WHERE id = 'sub-2'"
                .to_string(),
        ))
        .await
        .expect("state query")
        .expect("state row");
    assert_eq!(
        sub_state
            .try_get::<String>("", "state")
            .expect("state value"),
        "pending_payment"
    );

    let audit = server.database.query_one(Statement::from_string(DatabaseBackend::Sqlite,
        "SELECT COUNT(*) AS count FROM auth_audit_log WHERE action IN ('driver_exemption_granted','subscription_discount_expired','vehicle_change_request_approved')".to_string()))
        .await.expect("audit query").expect("audit row");
    assert!(audit.try_get::<i64>("", "count").expect("audit count") >= 3);
}
