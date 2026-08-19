//! End-to-end trip creation + dispatch contract tests (contracts.md §8.1–§8.3).
//!
//! Runs the real server binary against an isolated SQLite database and asserts
//! the durable state machine (trips, dispatch_offers, drivers, queue markers),
//! the exact contract error codes, idempotent replays, and WebSocket delivery
//! to authorized recipients only — including decline demotion, worker-driven
//! offer timeout continuation, the no-driver auto-cancel broadcast, and the
//! worker sweep that recovers a stuck `matching` trip left without an offer.

use std::{
    fs,
    net::TcpListener,
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

use chrono::Utc;
use futures_util::StreamExt;
use h3o::{LatLng, Resolution};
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
const DRIVER_1_USER_ID: &str = "d1-user";
const DRIVER_2_USER_ID: &str = "d2-user";
const PICKUP_LAT: f64 = 32.8872;
const PICKUP_LNG: f64 = 13.1913;

#[tokio::test]
async fn trip_dispatch_lifecycle_holds_on_a_real_server() {
    let server = TestServer::start().await;
    let customer = access_token(CUSTOMER_ID, "customer");
    let d1 = access_token(DRIVER_1_USER_ID, "driver");
    let d2 = access_token(DRIVER_2_USER_ID, "driver");
    let estimate_id = estimate(&server, &customer).await;
    let trip_cell = trip_cell();

    let mut customer_ws = websocket(&server.ws_url(), &customer).await;
    let mut d1_ws = websocket(&server.ws_url(), &d1).await;
    let mut d2_ws = websocket(&server.ws_url(), &d2).await;

    let created = create_trip(&server, &customer, estimate_id.as_str(), "request-1").await;
    assert_eq!(created.status(), StatusCode::OK);
    let created_json = created
        .json::<serde_json::Value>()
        .await
        .expect("trip json");
    let trip_id = created_json["data"]["id"]
        .as_str()
        .expect("trip id")
        .to_owned();
    assert_eq!(created_json["data"]["trip_state"], "matching");
    assert_eq!(created_json["data"]["pickup_h3_cell_8"], trip_cell);

    let ride_request = await_event(&mut d1_ws, "dispatch.ride_request").await;
    assert_eq!(ride_request["payload"]["trip_id"], trip_id);
    let offer_id = ride_request["payload"]["offer_id"]
        .as_str()
        .expect("offer id")
        .to_owned();
    assert!(
        timeout(Duration::from_millis(300), d2_ws.next())
            .await
            .is_err(),
        "only the single most senior driver receives the ride request"
    );

    let offer_row = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT driver_id AS driver_id, ring AS ring, status AS status, expires_at AS expires_at FROM dispatch_offers WHERE id = '".to_owned() + &offer_id + "'",
        ))
        .await
        .expect("offer query")
        .expect("offer row");
    assert_eq!(
        offer_row
            .try_get::<String>("", "driver_id")
            .expect("driver"),
        "d1"
    );
    assert_eq!(offer_row.try_get::<i64>("", "ring").expect("ring"), 0);
    assert_eq!(
        offer_row.try_get::<String>("", "status").expect("status"),
        "pending"
    );
    let expires = offer_row
        .try_get::<String>("", "expires_at")
        .expect("expires");
    assert!(chrono::DateTime::parse_from_rfc3339(&expires).expect("rfc") > Utc::now());

    let accepted = server
        .post(
            &format!("/api/v1/driver/dispatch-offers/{offer_id}/accept"),
            &d1,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(accepted.status(), StatusCode::OK);
    let accepted_json = accepted
        .json::<serde_json::Value>()
        .await
        .expect("accept json");
    assert_eq!(accepted_json["data"]["trip_state"], "driver_assigned");
    assert_eq!(accepted_json["data"]["driver_id"], "d1");

    await_event(&mut customer_ws, "dispatch.trip_assigned").await;
    await_event(&mut d1_ws, "dispatch.trip_assigned").await;
    let customer_status = await_event(&mut customer_ws, "trip.status_changed").await;
    assert_eq!(customer_status["payload"]["trip_state"], "driver_assigned");
    await_event(&mut d1_ws, "trip.status_changed").await;

    let durable_trip = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT trip_state AS state, driver_id AS driver_id, assigned_at AS assigned_at FROM trips WHERE id = '".to_owned() + &trip_id + "'",
        ))
        .await
        .expect("trip query")
        .expect("trip row");
    assert_eq!(
        durable_trip.try_get::<String>("", "state").expect("state"),
        "driver_assigned"
    );
    assert_eq!(
        durable_trip
            .try_get::<String>("", "driver_id")
            .expect("driver"),
        "d1"
    );
    assert!(durable_trip
        .try_get::<Option<String>>("", "assigned_at")
        .expect("assigned")
        .is_some());

    let d1_state = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT driver_state AS state, last_assigned_at AS assigned FROM drivers WHERE id = 'd1'",
        ))
        .await
        .expect("driver query")
        .expect("driver row");
    assert_eq!(
        d1_state.try_get::<String>("", "state").expect("state"),
        "assigned"
    );
    assert!(d1_state
        .try_get::<Option<String>>("", "assigned")
        .expect("assigned")
        .is_some());

    let marker = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT reason AS reason, queue_joined_at AS joined FROM driver_queue_markers WHERE driver_id = 'd1' AND reason = 'assigned'",
        ))
        .await
        .expect("marker query")
        .expect("marker row");
    assert_eq!(
        marker.try_get::<String>("", "reason").expect("reason"),
        "assigned"
    );
    assert!(!marker
        .try_get::<String>("", "joined")
        .expect("joined")
        .is_empty());

    let replay = server
        .post(
            &format!("/api/v1/driver/dispatch-offers/{offer_id}/accept"),
            &d1,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(replay.status(), StatusCode::OK);
    assert!(
        timeout(Duration::from_millis(300), d1_ws.next())
            .await
            .is_err(),
        "idempotent re-accept must not rebroadcast events"
    );

    let wrong_driver = server
        .post(
            &format!("/api/v1/driver/dispatch-offers/{offer_id}/accept"),
            &d2,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(wrong_driver.status(), StatusCode::CONFLICT);
    assert_eq!(error_code(wrong_driver).await, "ERR_DISPATCH_CONFLICT");
}

#[tokio::test]
async fn decline_demotes_and_continues_to_the_next_driver() {
    let server = TestServer::start().await;
    let customer = access_token(CUSTOMER_ID, "customer");
    let d1 = access_token(DRIVER_1_USER_ID, "driver");
    let d2 = access_token(DRIVER_2_USER_ID, "driver");
    let estimate_id = estimate(&server, &customer).await;

    let mut d1_ws = websocket(&server.ws_url(), &d1).await;
    let mut d2_ws = websocket(&server.ws_url(), &d2).await;
    let created = create_trip(&server, &customer, estimate_id.as_str(), "request-decline").await;
    let trip_id = created
        .json::<serde_json::Value>()
        .await
        .expect("trip json")["data"]["id"]
        .as_str()
        .expect("trip id")
        .to_owned();

    let d1_offer = await_event(&mut d1_ws, "dispatch.ride_request").await;
    let d1_offer_id = d1_offer["payload"]["offer_id"]
        .as_str()
        .expect("offer")
        .to_owned();
    let declined = server
        .post(
            &format!("/api/v1/driver/dispatch-offers/{d1_offer_id}/decline"),
            &d1,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(declined.status(), StatusCode::OK);

    let d1_durable = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT driver_state AS state FROM drivers WHERE id = 'd1'",
        ))
        .await
        .expect("d1 query")
        .expect("d1 row");
    assert_eq!(
        d1_durable.try_get::<String>("", "state").expect("state"),
        "online_idle"
    );
    let decline_marker = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT reason AS reason FROM driver_queue_markers WHERE driver_id = 'd1' ORDER BY created_at DESC LIMIT 1",
        ))
        .await
        .expect("marker query")
        .expect("marker row");
    assert_eq!(
        decline_marker
            .try_get::<String>("", "reason")
            .expect("reason"),
        "driver_decline"
    );
    let d1_offer_state = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT status AS status FROM dispatch_offers WHERE id = '".to_owned()
                + &d1_offer_id
                + "'",
        ))
        .await
        .expect("offer query")
        .expect("offer row");
    assert_eq!(
        d1_offer_state
            .try_get::<String>("", "status")
            .expect("status"),
        "declined"
    );

    let d2_offer = await_event(&mut d2_ws, "dispatch.ride_request").await;
    assert_eq!(d2_offer["payload"]["trip_id"], trip_id);
    let d2_offer_id = d2_offer["payload"]["offer_id"]
        .as_str()
        .expect("offer")
        .to_owned();

    let d1_repeat = server
        .post(
            &format!("/api/v1/driver/dispatch-offers/{d1_offer_id}/decline"),
            &d1,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(d1_repeat.status(), StatusCode::CONFLICT);
    assert_eq!(error_code(d1_repeat).await, "ERR_DISPATCH_CONFLICT");

    let accepted = server
        .post(
            &format!("/api/v1/driver/dispatch-offers/{d2_offer_id}/accept"),
            &d2,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(accepted.status(), StatusCode::OK);
    assert_eq!(
        accepted
            .json::<serde_json::Value>()
            .await
            .expect("accept json")["data"]["driver_id"],
        "d2"
    );
}

#[tokio::test]
async fn offer_timeout_restores_the_driver_and_continues_matching() {
    let server = TestServer::start().await;
    let customer = access_token(CUSTOMER_ID, "customer");
    let d2 = access_token(DRIVER_2_USER_ID, "driver");
    let estimate_id = estimate(&server, &customer).await;

    let mut d2_ws = websocket(&server.ws_url(), &d2).await;
    let created = create_trip(&server, &customer, estimate_id.as_str(), "request-timeout").await;
    let trip_id = created
        .json::<serde_json::Value>()
        .await
        .expect("trip json")["data"]["id"]
        .as_str()
        .expect("trip id")
        .to_owned();

    wait_for_pending_offer(&server, &trip_id, "d1").await;
    execute(
        &server.database,
        &format!(
            "UPDATE dispatch_offers SET expires_at = '{}' WHERE status = 'pending'",
            (Utc::now() - chrono::Duration::seconds(1)).to_rfc3339()
        ),
    )
    .await;

    let d2_offer = await_event(&mut d2_ws, "dispatch.ride_request").await;
    assert_eq!(d2_offer["payload"]["trip_id"], trip_id);

    let d1_durable = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT driver_state AS state FROM drivers WHERE id = 'd1'",
        ))
        .await
        .expect("d1 query")
        .expect("d1 row");
    assert_eq!(
        d1_durable.try_get::<String>("", "state").expect("state"),
        "online_idle"
    );
    let timeout_marker = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT reason AS reason FROM driver_queue_markers WHERE driver_id = 'd1' AND reason = 'driver_timeout'",
        ))
        .await
        .expect("marker query")
        .expect("marker row");
    assert_eq!(
        timeout_marker
            .try_get::<String>("", "reason")
            .expect("reason"),
        "driver_timeout"
    );
    let expired_offer = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT status AS status, timeout_at AS timeout_at FROM dispatch_offers WHERE trip_id = '".to_owned() + &trip_id + "' AND driver_id = 'd1'",
        ))
        .await
        .expect("offer query")
        .expect("offer row");
    assert_eq!(
        expired_offer
            .try_get::<String>("", "status")
            .expect("status"),
        "expired"
    );
    assert!(expired_offer
        .try_get::<Option<String>>("", "timeout_at")
        .expect("timeout_at")
        .is_some());
}

#[tokio::test]
async fn no_eligible_driver_cancels_the_trip_and_broadcasts() {
    let server = TestServer::start().await;
    let customer = access_token(CUSTOMER_ID, "customer");
    let estimate_id = estimate(&server, &customer).await;
    execute(&server.database, "DELETE FROM driver_subscriptions; DELETE FROM dispatch_offers; DELETE FROM driver_queue_markers; DELETE FROM drivers").await;

    let mut customer_ws = websocket(&server.ws_url(), &customer).await;
    let created = create_trip(&server, &customer, estimate_id.as_str(), "request-nodriver").await;
    assert_eq!(created.status(), StatusCode::OK);
    let created_json = created
        .json::<serde_json::Value>()
        .await
        .expect("trip json");
    let trip_id = created_json["data"]["id"]
        .as_str()
        .expect("trip id")
        .to_owned();
    assert_eq!(created_json["data"]["trip_state"], "cancelled");
    assert!(created_json["data"]["cancelled_at"].is_string());

    let cancelled = await_event(&mut customer_ws, "trip.cancelled").await;
    assert_eq!(
        cancelled["payload"]["cancel_reason_code"],
        "no_driver_available"
    );

    let durable = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT cancel_reason_code AS reason, cancelled_by_user_id AS cancelled_by FROM trips WHERE id = '".to_owned() + &trip_id + "'",
        ))
        .await
        .expect("trip query")
        .expect("trip row");
    assert_eq!(
        durable.try_get::<String>("", "reason").expect("reason"),
        "no_driver_available"
    );
    assert_eq!(
        durable
            .try_get::<String>("", "cancelled_by")
            .expect("cancelled_by"),
        CUSTOMER_ID
    );
}

#[tokio::test]
async fn trip_creation_guards_and_idempotency_enforce_the_contract() {
    let server = TestServer::start().await;
    let customer = access_token(CUSTOMER_ID, "customer");
    let d1 = access_token(DRIVER_1_USER_ID, "driver");
    let estimate_id = estimate(&server, &customer).await;
    let mut d1_ws = websocket(&server.ws_url(), &d1).await;

    let driver_role = server
        .post(
            "/api/v1/customer/trips",
            &d1,
            create_body(estimate_id.as_str(), "driver-role"),
        )
        .await;
    assert_eq!(driver_role.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        error_code(driver_role).await,
        "ERR_INSUFFICIENT_PERMISSIONS"
    );

    let bad_payment = server
        .post(
            "/api/v1/customer/trips",
            &customer,
            serde_json::json!({
                "pickup":{"lat":PICKUP_LAT,"lng":PICKUP_LNG,"text":"here"},
                "dropoff":{"lat":32.8133,"lng":13.1655,"text":"there"},
                "vehicle_type_id":"vehicle",
                "payment_method":"crypto",
                "estimate_id":estimate_id,
                "client_request_id":"bad-payment"
            }),
        )
        .await;
    assert_eq!(bad_payment.status(), StatusCode::BAD_REQUEST);
    assert_eq!(error_code(bad_payment).await, "ERR_VALIDATION_FAILED");

    let first = create_trip(&server, &customer, estimate_id.as_str(), "dedupe").await;
    assert_eq!(first.status(), StatusCode::OK);
    let first_id = first.json::<serde_json::Value>().await.expect("trip json")["data"]["id"]
        .as_str()
        .expect("trip id")
        .to_owned();
    await_event(&mut d1_ws, "dispatch.ride_request").await;

    let duplicate = create_trip(&server, &customer, estimate_id.as_str(), "dedupe").await;
    assert_eq!(duplicate.status(), StatusCode::OK);
    let duplicate_json = duplicate
        .json::<serde_json::Value>()
        .await
        .expect("duplicate json");
    assert_eq!(duplicate_json["data"]["id"], first_id);
    assert!(
        timeout(Duration::from_millis(300), d1_ws.next())
            .await
            .is_err(),
        "duplicate client_request_id must not create a second offer"
    );
    let offer_count = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT COUNT(*) AS count FROM dispatch_offers WHERE trip_id = '".to_owned()
                + &first_id
                + "'",
        ))
        .await
        .expect("offer count query")
        .expect("offer count row");
    assert_eq!(offer_count.try_get::<i64>("", "count").expect("count"), 1);

    let second = create_trip(&server, &customer, estimate_id.as_str(), "active-conflict").await;
    assert_eq!(second.status(), StatusCode::CONFLICT);
    assert_eq!(error_code(second).await, "ERR_TRIP_ALREADY_ACTIVE");
}

#[tokio::test]
async fn worker_sweep_recovers_a_stuck_matching_trip_without_an_offer() {
    let server = TestServer::start().await;
    let d1 = access_token(DRIVER_1_USER_ID, "driver");
    let cell = trip_cell();
    let stale = (Utc::now() - chrono::Duration::minutes(1)).to_rfc3339();

    let mut d1_ws = websocket(&server.ws_url(), &d1).await;
    execute(
        &server.database,
        &format!(
            "INSERT INTO trips (id, estimate_id, client_request_id, customer_id, vehicle_type_id, gender, trip_state, settlement_method, pickup_lat, pickup_lng, pickup_h3_cell_8, dropoff_lat, dropoff_lng, pickup_text, dropoff_text, estimated_distance_km, estimated_duration_min, quoted_currency, quoted_total_fare, quoted_base_fare, dispatch_ring, created_at) VALUES \
             ('stuck-trip','est','req-stuck','{CUSTOMER_ID}','vehicle','female','matching','cash','{PICKUP_LAT}','{PICKUP_LNG}','{cell}','32.8133','13.1655','center','airport','4.800','12','LYD','12.500','10.000',0,'{stale}')"
        ),
    )
    .await;

    let ride_request = await_event(&mut d1_ws, "dispatch.ride_request").await;
    assert_eq!(ride_request["payload"]["trip_id"], "stuck-trip");

    let offer = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            "SELECT status AS status, driver_id AS driver_id FROM dispatch_offers WHERE trip_id = 'stuck-trip'",
        ))
        .await
        .expect("offer query")
        .expect("offer row");
    assert_eq!(
        offer.try_get::<String>("", "status").expect("status"),
        "pending"
    );
    assert_eq!(
        offer.try_get::<String>("", "driver_id").expect("driver"),
        "d1"
    );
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
    async fn post(&self, path: &str, token: &str, body: serde_json::Value) -> reqwest::Response {
        http_client()
            .post(format!("{}{}", self.base_url, path))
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

async fn estimate(server: &TestServer, token: &str) -> String {
    let response = server
        .post(
            "/api/v1/customer/trips/estimate",
            token,
            serde_json::json!({
                "pickup":{"lat":PICKUP_LAT,"lng":PICKUP_LNG,"text":"center"},
                "dropoff":{"lat":32.8133,"lng":13.1655,"text":"airport"},
                "vehicle_type_id":"vehicle"
            }),
        )
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    response
        .json::<serde_json::Value>()
        .await
        .expect("estimate json")["data"]["estimate_id"]
        .as_str()
        .expect("estimate id")
        .to_owned()
}

async fn create_trip(
    server: &TestServer,
    token: &str,
    estimate_id: &str,
    client_request_id: &str,
) -> reqwest::Response {
    server
        .post(
            "/api/v1/customer/trips",
            token,
            create_body(estimate_id, client_request_id),
        )
        .await
}

fn create_body(estimate_id: &str, client_request_id: &str) -> serde_json::Value {
    serde_json::json!({
        "pickup":{"lat":PICKUP_LAT,"lng":PICKUP_LNG,"text":"center"},
        "dropoff":{"lat":32.8133,"lng":13.1655,"text":"airport"},
        "vehicle_type_id":"vehicle",
        "payment_method":"cash",
        "estimate_id":estimate_id,
        "client_request_id":client_request_id
    })
}

fn trip_cell() -> String {
    LatLng::new(PICKUP_LAT, PICKUP_LNG)
        .expect("pickup coordinates")
        .to_cell(Resolution::Eight)
        .to_string()
}

async fn wait_for_pending_offer(server: &TestServer, trip_id: &str, driver_id: &str) {
    let database = &server.database;
    for _ in 0..50 {
        let row = database
            .query_one(Statement::from_string(
                DatabaseBackend::Sqlite,
                "SELECT status AS status FROM dispatch_offers WHERE trip_id = '".to_owned()
                    + trip_id
                    + "' AND driver_id = '"
                    + driver_id
                    + "'",
            ))
            .await
            .expect("offer query");
        if row.is_some_and(|row| row.try_get::<String>("", "status").expect("status") == "pending")
        {
            return;
        }
        sleep(Duration::from_millis(100)).await;
    }
    panic!("pending offer for driver {driver_id} was never created");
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

async fn await_event(
    socket: &mut WebSocketStream<MaybeTlsStream<TcpStream>>,
    event_type: &str,
) -> serde_json::Value {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let frame = timeout(
            deadline.saturating_duration_since(tokio::time::Instant::now()),
            socket.next(),
        )
        .await
        .expect("event timeout")
        .expect("socket open")
        .expect("event");
        if let Message::Text(text) = frame {
            let value = serde_json::from_str::<serde_json::Value>(&text).expect("json");
            if value["type"].as_str() == Some(event_type) {
                return value;
            }
        }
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
    fs::write(
        config.join("development.yaml"),
        format!("database:\n  uri: \"{database_uri}\"\n  enable_logging: false\n  min_connections: 1\n  max_connections: 5\n  connect_timeout: 5000\n  idle_timeout: 30000\n  auto_migrate: false\n  dangerously_truncate: false\n  dangerously_recreate: false\nlogger:\n  enable: false\n  level: \"info\"\n  format: \"compact\"\nserver:\n  port: 3000\n  host: \"http://127.0.0.1\"\n"),
    )
    .expect("config file");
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
    let now = Utc::now();
    let ts = now.format("%Y-%m-%d %H:%M:%S").to_string();
    let joined_30 = (now - chrono::Duration::minutes(30))
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    let joined_20 = (now - chrono::Duration::minutes(20))
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    let joined_10 = (now - chrono::Duration::minutes(10))
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    let now_rfc = now.to_rfc3339();
    let future = (now + chrono::Duration::days(30)).to_rfc3339();
    let cell = trip_cell();

    execute(
        database,
        &format!(
            "INSERT INTO users (id, role, permissions_mask, gender, full_name, email, phone, phone_network, password_hash, token_version, status, created_at, updated_at) VALUES \
             ('{CUSTOMER_ID}','customer',0,'female','','customer@example.com','100','','hash',0,'active','{ts}','{ts}'), \
             ('d1-user','driver',0,'female','','d1@example.com','201','','hash',0,'active','{ts}','{ts}'), \
             ('d2-user','driver',0,'female','','d2@example.com','202','','hash',0,'active','{ts}','{ts}'), \
             ('d3-user','driver',0,'female','','d3@example.com','203','','hash',0,'active','{ts}','{ts}')"
        ),
    )
    .await;
    execute(
        database,
        "INSERT INTO vehicle_types (id, code, title, status, sort_order, created_at, updated_at) VALUES ('vehicle','sedan','Sedan','active',0,'2026-01-01T00:00:00','2026-01-01T00:00:00')",
    )
    .await;
    execute(
        database,
        "INSERT INTO vehicle_type_pricing_cards (id,vehicle_type_id,gender,base_fare,per_km,per_minute,min_fare,waiting_grace_minutes,waiting_per_minute_fare,currency,status,valid_from,valid_to,created_by_admin_id,reason) VALUES ('card-1','vehicle','female','2.000','1.250','0.100','3.000',3,'0.200','LYD','active','2026-01-01T00:00:00Z',NULL,NULL,'test')",
    )
    .await;
    execute(
        database,
        "INSERT INTO subscription_plans (id, code, gender, vehicle_type_id, duration, status, renewal_policy, created_at, updated_at) VALUES ('plan-1','sedan-female','female','vehicle','monthly','active','manual','2026-01-01T00:00:00','2026-01-01T00:00:00')",
    )
    .await;
    execute(
        database,
        &format!(
            "INSERT INTO drivers (id,user_id,gender,birth_date,secondary_phone,secondary_phone_network,vehicle_type_id,vehicle_plate_number,vehicle_brand,vehicle_model,vehicle_color,driver_state,kyc_state,is_suspended,active_h3_cell_8,queue_joined_at,last_cell_changed_at,last_assigned_at,break_state,heartbeat_at,created_at,updated_at) VALUES \
             ('d1','d1-user','female','1990-01-01','211','','vehicle','plate-1','brand','model','white','online_idle','approved',0,'{cell}','{joined_30}','{joined_30}',NULL,'none','{now_rfc}','{ts}','{ts}'), \
             ('d2','d2-user','female','1990-01-01','212','','vehicle','plate-2','brand','model','white','online_idle','approved',0,'{cell}','{joined_20}','{joined_20}',NULL,'none','{now_rfc}','{ts}','{ts}'), \
             ('d3','d3-user','female','1990-01-01','213','','vehicle','plate-3','brand','model','white','online_idle','approved',0,'{cell}','{joined_10}','{joined_10}',NULL,'none','{now_rfc}','{ts}','{ts}')"
        ),
    )
    .await;
    execute(
        database,
        &format!(
            "INSERT INTO driver_subscriptions (id, driver_id, plan_id, subscription_state, starts_at, ends_at, checkout_currency, checkout_amount, created_at, updated_at) VALUES \
             ('s1','d1','plan-1','active','{ts}','{future}','LYD','0','{ts}','{ts}'), \
             ('s2','d2','plan-1','active','{ts}','{future}','LYD','0','{ts}','{ts}'), \
             ('s3','d3','plan-1','active','{ts}','{future}','LYD','0','{ts}','{ts}')"
        ),
    )
    .await;
}
