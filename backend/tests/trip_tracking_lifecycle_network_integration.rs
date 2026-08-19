//! End-to-end trip tracking contract tests (contracts.md §8.1, §8.3, §8.4,
//! §8.5, §11) — Phase 12.
//!
//! Runs the real server binary against an isolated SQLite database. Covers the
//! full arrive/start/complete lifecycle (payment handshake opening to
//! `pending_customer`, conversation freeze, authorized broadcasts, idempotent
//! replays), the cancellation FSM with queue re-entry policy, driver presence
//! guards (KYC + subscription + break policy), heartbeat/status/location over
//! REST and WebSocket (dedicated location bucket, privacy guard, H3 cell
//! debounce), and paged trip history reads for both roles.

use std::{
    fs,
    net::TcpListener,
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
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
const DROPOFF_LAT: f64 = 32.8133;
const DROPOFF_LNG: f64 = 13.1655;

/// Full lifecycle: accept → arrived → started → completed. Completion must
/// open the payment handshake to `pending_customer`, freeze the conversation,
/// broadcast `payment.awaiting_customer_answer` + `trip.status_changed`, and
/// stay idempotent on replay. History and active-trip reads follow §5.2/§5.3.
#[tokio::test]
async fn full_trip_lifecycle_opens_payment_handshake_and_freezes_conversation() {
    let server = TestServer::start().await;
    let customer = access_token(CUSTOMER_ID, "customer");
    let d1 = access_token(DRIVER_1_USER_ID, "driver");

    let mut customer_ws = websocket(&server.ws_url(), &customer).await;
    let mut d1_ws = websocket(&server.ws_url(), &d1).await;

    let trip_id =
        create_and_accept(&server, &customer, "d1", &d1, &mut customer_ws, &mut d1_ws).await;

    // The customer active-trip read exposes the driver contact block (§4.1).
    let active = server.get("/api/v1/customer/trips/active", &customer).await;
    assert_eq!(active.status(), StatusCode::OK);
    let active_json = active
        .json::<serde_json::Value>()
        .await
        .expect("active json");
    assert_eq!(active_json["data"]["id"], trip_id);
    assert_eq!(active_json["data"]["trip_state"], "driver_assigned");
    assert_eq!(active_json["data"]["driver"]["driver_id"], "d1");
    assert_eq!(active_json["data"]["driver"]["phone"], "201");

    // Driver active-trip read (§4.1 DriverActiveTripDTO).
    let driver_active = server.get("/api/v1/driver/trips/active", &d1).await;
    let driver_active_json = driver_active
        .json::<serde_json::Value>()
        .await
        .expect("driver active json");
    assert_eq!(driver_active_json["data"]["trip_id"], trip_id);
    assert_eq!(driver_active_json["data"]["driver_id"], "d1");
    assert_eq!(driver_active_json["data"]["customer_id"], CUSTOMER_ID);
    assert!(driver_active_json["data"]["dispatch_offer_id"].is_string());

    // arrived
    let arrived = server
        .post(
            &format!("/api/v1/driver/trips/{trip_id}/arrived"),
            &d1,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(arrived.status(), StatusCode::OK);
    let arrived_json = arrived
        .json::<serde_json::Value>()
        .await
        .expect("arrived json");
    assert_eq!(arrived_json["data"]["trip_state"], "arrived");
    sleep(Duration::from_millis(200)).await;
    await_event(&mut customer_ws, "driver.arrived").await;
    let arrived_status = await_event(&mut customer_ws, "trip.status_changed").await;
    assert_eq!(arrived_status["payload"]["trip_state"], "arrived");
    await_event(&mut d1_ws, "trip.status_changed").await;

    // Replay of `arrived` is idempotent.
    let replayed = server
        .post(
            &format!("/api/v1/driver/trips/{trip_id}/arrived"),
            &d1,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(replayed.status(), StatusCode::OK);
    let replayed_json = replayed
        .json::<serde_json::Value>()
        .await
        .expect("replay json");
    assert_eq!(replayed_json["data"]["trip_state"], "arrived");

    // Wrong-stage action: `complete` from `arrived` must fail with the FSM code.
    let too_early = server
        .post(
            &format!("/api/v1/driver/trips/{trip_id}/complete"),
            &d1,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(too_early.status(), StatusCode::CONFLICT);
    assert_eq!(error_code(too_early).await, "ERR_TRIP_INVALID_STATE");

    // Lazily materialize the conversation so completion can freeze it (§8.4).
    let conversation = server
        .get(
            &format!("/api/v1/customer/trips/{trip_id}/conversation"),
            &customer,
        )
        .await;
    assert_eq!(conversation.status(), StatusCode::OK);

    // start
    let started = server
        .post(
            &format!("/api/v1/driver/trips/{trip_id}/start"),
            &d1,
            serde_json::json!({}),
        )
        .await;
    let started_json = started
        .json::<serde_json::Value>()
        .await
        .expect("start json");
    assert_eq!(started_json["data"]["trip_state"], "in_progress");
    assert_eq!(
        query_str(
            &server.database,
            "SELECT driver_state AS v FROM drivers WHERE id = 'd1'",
            "v"
        )
        .await,
        "on_trip"
    );
    await_event(&mut customer_ws, "trip.status_changed").await;
    await_event(&mut d1_ws, "trip.status_changed").await;

    // Cancel of an in-progress trip is rejected by the FSM (§8.1).
    let rejected_cancel = server
        .post(
            &format!("/api/v1/customer/trips/{trip_id}/cancel"),
            &customer,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(rejected_cancel.status(), StatusCode::CONFLICT);
    assert_eq!(error_code(rejected_cancel).await, "ERR_TRIP_INVALID_STATE");

    // complete → payment handshake `pending_customer` + conversation frozen.
    let completed = server
        .post(
            &format!("/api/v1/driver/trips/{trip_id}/complete"),
            &d1,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(completed.status(), StatusCode::OK);
    let completed_json = completed
        .json::<serde_json::Value>()
        .await
        .expect("complete json");
    assert_eq!(completed_json["data"]["trip_state"], "completed");
    assert!(completed_json["data"]["completed_at"].is_string());
    assert_eq!(
        query_str(
            &server.database,
            "SELECT driver_state AS v FROM drivers WHERE id = 'd1'",
            "v"
        )
        .await,
        "online_idle"
    );

    let completed_status = await_event(&mut customer_ws, "trip.status_changed").await;
    assert_eq!(completed_status["payload"]["trip_state"], "completed");
    let payment_event = await_event(&mut customer_ws, "payment.awaiting_customer_answer").await;
    assert_eq!(payment_event["payload"]["trip_id"], trip_id);
    assert_eq!(payment_event["payload"]["settlement_method"], "cash");
    await_event(&mut customer_ws, "trip.conversation_frozen").await;
    await_event(&mut d1_ws, "trip.status_changed").await;
    await_event(&mut d1_ws, "payment.awaiting_customer_answer").await;
    await_event(&mut d1_ws, "trip.conversation_frozen").await;

    let payment_row = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            format!(
                "SELECT payment_state AS state, settlement_method AS settlement, commission_rate AS commission FROM payments WHERE trip_id = '{trip_id}'"
            ),
        ))
        .await
        .expect("payment query")
        .expect("payment row");
    assert_eq!(
        payment_row.try_get::<String>("", "state").expect("state"),
        "pending_customer"
    );
    assert_eq!(
        payment_row
            .try_get::<String>("", "settlement")
            .expect("settlement"),
        "cash"
    );
    assert_eq!(
        payment_row
            .try_get::<String>("", "commission")
            .expect("commission"),
        "0"
    );

    let conversation_row = server
        .database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            format!(
                "SELECT state AS state, frozen_at AS frozen_at, retention_until AS retention_until FROM trip_conversations WHERE trip_id = '{trip_id}'"
            ),
        ))
        .await
        .expect("conversation query")
        .expect("conversation row");
    assert_eq!(
        conversation_row
            .try_get::<String>("", "state")
            .expect("state"),
        "frozen"
    );
    assert!(conversation_row
        .try_get::<Option<String>>("", "frozen_at")
        .expect("frozen_at")
        .is_some());
    assert!(conversation_row
        .try_get::<Option<String>>("", "retention_until")
        .expect("retention")
        .is_some());

    // Idempotent replay of `complete`.
    let replayed_complete = server
        .post(
            &format!("/api/v1/driver/trips/{trip_id}/complete"),
            &d1,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(replayed_complete.status(), StatusCode::OK);
    let replayed_complete_json = replayed_complete
        .json::<serde_json::Value>()
        .await
        .expect("replay complete json");
    assert_eq!(replayed_complete_json["data"]["trip_state"], "completed");
    let payment_count = count(
        &server.database,
        &format!("SELECT COUNT(*) AS n FROM payments WHERE trip_id = '{trip_id}'"),
    )
    .await;
    assert_eq!(
        payment_count, 1,
        "completion replay must not duplicate the payment row"
    );

    // Active-trip reads return 404 and history contains the trip for both roles.
    let no_active = server.get("/api/v1/customer/trips/active", &customer).await;
    assert_eq!(no_active.status(), StatusCode::NOT_FOUND);
    let customer_history = server
        .get("/api/v1/customer/trips/history", &customer)
        .await
        .json::<serde_json::Value>()
        .await
        .expect("history json");
    assert_eq!(customer_history["data"]["total_items"], 1);
    assert_eq!(customer_history["data"]["items"][0]["id"], trip_id);
    let driver_history = server
        .get("/api/v1/driver/trips/history", &d1)
        .await
        .json::<serde_json::Value>()
        .await
        .expect("driver history json");
    assert_eq!(driver_history["data"]["total_items"], 1);

    // Membership guard: a non-participant cannot read the trip.
    let other_customer = access_token("stranger-user", "customer");
    seed_stranger(&server).await;
    let foreign_read = server
        .get(
            &format!("/api/v1/customer/trips/{trip_id}"),
            &other_customer,
        )
        .await;
    assert_eq!(foreign_read.status(), StatusCode::FORBIDDEN);
    assert_eq!(error_code(foreign_read).await, "ERR_CONVERSATION_FORBIDDEN");
}

/// Phase 13 network contract: both payment answers are idempotent, denials
/// open a durable dispute, admin resolution is permissioned and terminal, the
/// direct-payment console records visibility, and violation points suspend the
/// customer without creating platform-held money.
#[tokio::test]
async fn phase13_direct_p2p_handshake_dispute_and_violation_contract() {
    let server = TestServer::start().await;
    seed_phase13_admin(&server).await;
    let customer = access_token(CUSTOMER_ID, "customer");
    let driver = access_token(DRIVER_1_USER_ID, "driver");
    let dispute_driver = access_token(DRIVER_2_USER_ID, "driver");
    let admin = access_token("phase13-admin", "super_admin");
    let mut customer_ws = websocket(&server.ws_url(), &customer).await;
    let mut driver_ws = websocket(&server.ws_url(), &driver).await;
    let mut dispute_driver_ws = websocket(&server.ws_url(), &dispute_driver).await;

    let confirmed_trip = create_and_accept(
        &server,
        &customer,
        "d1",
        &driver,
        &mut customer_ws,
        &mut driver_ws,
    )
    .await;
    let conversation = server
        .get(
            &format!("/api/v1/customer/trips/{confirmed_trip}/conversation"),
            &customer,
        )
        .await;
    assert_eq!(conversation.status(), StatusCode::OK);
    complete_trip_for_payment(
        &server,
        &confirmed_trip,
        &driver,
        &mut customer_ws,
        &mut driver_ws,
    )
    .await;

    let customer_answer = server
        .post(
            &format!("/api/v1/customer/trips/{confirmed_trip}/payment-answer"),
            &customer,
            serde_json::json!({"answer":"yes","client_request_id":"customer-pay-1"}),
        )
        .await;
    assert_eq!(customer_answer.status(), StatusCode::OK);
    assert_eq!(
        customer_answer
            .json::<serde_json::Value>()
            .await
            .expect("answer")["data"]["payment_state"],
        "pending_driver_confirmation"
    );
    await_event(&mut customer_ws, "payment.awaiting_driver_confirmation").await;
    await_event(&mut driver_ws, "payment.awaiting_driver_confirmation").await;

    let replay = server
        .post(
            &format!("/api/v1/customer/trips/{confirmed_trip}/payment-answer"),
            &customer,
            serde_json::json!({"answer":"yes","client_request_id":"customer-pay-1"}),
        )
        .await;
    assert_eq!(replay.status(), StatusCode::OK);

    let driver_answer = server
        .post(
            &format!("/api/v1/driver/trips/{confirmed_trip}/payment-answer"),
            &driver,
            serde_json::json!({"answer":"yes","client_request_id":"driver-pay-1"}),
        )
        .await;
    assert_eq!(driver_answer.status(), StatusCode::OK);
    assert_eq!(
        driver_answer
            .json::<serde_json::Value>()
            .await
            .expect("driver answer")["data"]["payment_state"],
        "confirmed"
    );
    await_event(&mut customer_ws, "payment.confirmed").await;
    await_event(&mut driver_ws, "payment.confirmed").await;

    let disputed_trip = create_and_accept(
        &server,
        &customer,
        "d2",
        &dispute_driver,
        &mut customer_ws,
        &mut dispute_driver_ws,
    )
    .await;
    let conversation = server
        .get(
            &format!("/api/v1/customer/trips/{disputed_trip}/conversation"),
            &customer,
        )
        .await;
    assert_eq!(conversation.status(), StatusCode::OK);
    complete_trip_for_payment(
        &server,
        &disputed_trip,
        &dispute_driver,
        &mut customer_ws,
        &mut dispute_driver_ws,
    )
    .await;
    let denial = server
        .post(
            &format!("/api/v1/customer/trips/{disputed_trip}/payment-answer"),
            &customer,
            serde_json::json!({"answer":"no","client_request_id":"customer-deny-1"}),
        )
        .await;
    assert_eq!(denial.status(), StatusCode::OK);
    assert_eq!(
        denial.json::<serde_json::Value>().await.expect("denial")["data"]["payment_state"],
        "disputed"
    );
    await_event(&mut customer_ws, "payment.disputed").await;
    await_event(&mut dispute_driver_ws, "payment.disputed").await;

    let disputes = server.get("/api/v1/admin/disputes", &admin).await;
    assert_eq!(disputes.status(), StatusCode::OK);
    let dispute_id = disputes
        .json::<serde_json::Value>()
        .await
        .expect("disputes")["data"][0]["id"]
        .as_str()
        .expect("dispute id")
        .to_owned();
    assert!(
        count(
            &server.database,
            "SELECT COUNT(*) AS n FROM direct_p2p_visibility_audit"
        )
        .await
            > 0
    );
    let assigned = server
        .post(
            &format!("/api/v1/admin/disputes/{dispute_id}/assign"),
            &admin,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(assigned.status(), StatusCode::OK);
    let resolved = server
        .post(
            &format!("/api/v1/admin/disputes/{dispute_id}/resolve"),
            &admin,
            serde_json::json!({
                "status":"resolved_driver_favor",
                "resolution_code":"customer_failed_to_pay",
                "resolution_notes":"direct P2P evidence reviewed"
            }),
        )
        .await;
    assert_eq!(resolved.status(), StatusCode::OK);
    let resolved_again = server
        .post(
            &format!("/api/v1/admin/disputes/{dispute_id}/resolve"),
            &admin,
            serde_json::json!({
                "status":"dismissed",
                "resolution_code":"replay",
                "resolution_notes":"must remain terminal"
            }),
        )
        .await;
    assert_eq!(resolved_again.status(), StatusCode::CONFLICT);
    assert_eq!(
        error_code(resolved_again).await,
        "ERR_DISPUTE_ALREADY_RESOLVED"
    );

    let points = server
        .post(
            &format!("/api/v1/admin/customers/{CUSTOMER_ID}/violations"),
            &admin,
            serde_json::json!({
                "trip_id": disputed_trip,
                "points":3,
                "reason_code":"customer_failed_to_pay"
            }),
        )
        .await;
    assert_eq!(points.status(), StatusCode::OK);
    assert_eq!(
        query_str(
            &server.database,
            &format!("SELECT status AS v FROM users WHERE id = '{CUSTOMER_ID}'"),
            "v"
        )
        .await,
        "suspended"
    );
    let blocked = server
        .get("/api/v1/customer/trips/history", &customer)
        .await;
    assert_eq!(blocked.status(), StatusCode::UNAUTHORIZED);

    let reactivated = server
        .post(
            &format!("/api/v1/admin/customers/{CUSTOMER_ID}/reactivate"),
            &admin,
            serde_json::json!({"reason":"review complete"}),
        )
        .await;
    assert_eq!(reactivated.status(), StatusCode::OK);
    let reset = server
        .post(
            &format!("/api/v1/admin/customers/{CUSTOMER_ID}/reset-violation-points"),
            &admin,
            serde_json::json!({"reason":"manual reset"}),
        )
        .await;
    assert_eq!(reset.status(), StatusCode::OK);
    let direct_payments = server.get("/api/v1/admin/direct-payments", &admin).await;
    assert_eq!(direct_payments.status(), StatusCode::OK);
    let direct_json = direct_payments
        .json::<serde_json::Value>()
        .await
        .expect("payments");
    assert_eq!(direct_json["data"][0]["commission_rate"], "0");
    assert_eq!(direct_json["data"][0]["platform_collected_amount"], "0");
}

/// Payment handshakes must not remain pending forever when a participant is
/// offline; the runtime timeout sweep opens a durable dispute and broadcasts
/// the committed terminal state.
#[tokio::test]
async fn phase13_payment_handshake_timeout_opens_dispute() {
    let server = TestServer::start().await;
    let customer = access_token(CUSTOMER_ID, "customer");
    let driver = access_token(DRIVER_1_USER_ID, "driver");
    let mut customer_ws = websocket(&server.ws_url(), &customer).await;
    let mut driver_ws = websocket(&server.ws_url(), &driver).await;
    let trip_id = create_and_accept(
        &server,
        &customer,
        "d1",
        &driver,
        &mut customer_ws,
        &mut driver_ws,
    )
    .await;
    let conversation = server
        .get(
            &format!("/api/v1/customer/trips/{trip_id}/conversation"),
            &customer,
        )
        .await;
    assert_eq!(conversation.status(), StatusCode::OK);
    complete_trip_for_payment(&server, &trip_id, &driver, &mut customer_ws, &mut driver_ws).await;
    execute(
        &server.database,
        &format!(
            "UPDATE payments SET updated_at = '2000-01-01T00:00:00Z' WHERE trip_id = '{trip_id}'"
        ),
    )
    .await;

    for _ in 0..20 {
        if query_str(
            &server.database,
            &format!("SELECT payment_state AS v FROM payments WHERE trip_id = '{trip_id}'"),
            "v",
        )
        .await
            == "disputed"
        {
            break;
        }
        sleep(Duration::from_millis(500)).await;
    }
    assert_eq!(
        query_str(
            &server.database,
            &format!("SELECT payment_state AS v FROM payments WHERE trip_id = '{trip_id}'"),
            "v",
        )
        .await,
        "disputed"
    );
    assert_eq!(
        count(
            &server.database,
            &format!("SELECT COUNT(*) AS n FROM dispute_tickets WHERE trip_id = '{trip_id}'"),
        )
        .await,
        1
    );
    await_event(&mut customer_ws, "payment.disputed").await;
    await_event(&mut driver_ws, "payment.disputed").await;
}

/// Cancellation FSM (§8.1, §8.3, §11): customer cancel while matching expires
/// the pending offer; cancel after assignment restores the driver's original
/// seniority; replays are idempotent; non-participants are rejected.
#[tokio::test]
async fn cancellation_paths_respect_fsm_and_queue_reentry_policy() {
    let server = TestServer::start().await;
    let customer = access_token(CUSTOMER_ID, "customer");
    let d2 = access_token(DRIVER_2_USER_ID, "driver");
    let mut customer_ws = websocket(&server.ws_url(), &customer).await;
    let joined_30 = query_str(
        &server.database,
        "SELECT queue_joined_at AS v FROM drivers WHERE id = 'd1'",
        "v",
    )
    .await;

    // --- Trip A: cancel while matching (offer pending) ---
    let trip_a = create_trip_only(&server, &customer, "req-a").await;
    wait_for_pending_offer(&server, &trip_a, "d1").await;
    let cancel_a = server
        .post(
            &format!("/api/v1/customer/trips/{trip_a}/cancel"),
            &customer,
            serde_json::json!({"reason_code": "changed_mind"}),
        )
        .await;
    assert_eq!(cancel_a.status(), StatusCode::OK);
    let cancel_a_json = cancel_a
        .json::<serde_json::Value>()
        .await
        .expect("cancel json");
    assert_eq!(cancel_a_json["data"]["trip_state"], "cancelled");
    assert_eq!(cancel_a_json["data"]["customer_id"], CUSTOMER_ID);
    assert!(cancel_a_json["data"]["cancelled_at"].is_string());

    let cancelled_event = await_event(&mut customer_ws, "trip.cancelled").await;
    assert_eq!(cancelled_event["payload"]["trip_id"], trip_a);
    assert_eq!(
        cancelled_event["payload"]["cancel_reason_code"],
        "changed_mind"
    );

    assert_eq!(
        query_str(
            &server.database,
            &format!("SELECT trip_state AS v FROM trips WHERE id = '{trip_a}'"),
            "v",
        )
        .await,
        "cancelled"
    );
    assert_eq!(
        query_str(
            &server.database,
            &format!("SELECT status AS v FROM dispatch_offers WHERE trip_id = '{trip_a}'"),
            "v",
        )
        .await,
        "expired"
    );
    // The offered driver returns to idle with a fresh seniority stamp.
    assert_eq!(
        query_str(
            &server.database,
            "SELECT driver_state AS v FROM drivers WHERE id = 'd1'",
            "v"
        )
        .await,
        "online_idle"
    );
    assert_ne!(
        query_str(
            &server.database,
            "SELECT queue_joined_at AS v FROM drivers WHERE id = 'd1'",
            "v"
        )
        .await,
        joined_30,
        "matching-cancel restores the offered driver with a new seniority stamp"
    );

    // Idempotent replay of the cancel.
    let replay_a = server
        .post(
            &format!("/api/v1/customer/trips/{trip_a}/cancel"),
            &customer,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(replay_a.status(), StatusCode::OK);
    let replay_a_json = replay_a
        .json::<serde_json::Value>()
        .await
        .expect("replay json");
    assert_eq!(replay_a_json["data"]["trip_state"], "cancelled");

    // --- Trip B: cancel after assignment restores original seniority ---
    // d1 was demoted by trip A's matching-cancel, so d2 is now the senior
    // candidate and receives trip B's offer.
    let trip_b = create_trip_only(&server, &customer, "req-b").await;
    wait_for_pending_offer(&server, &trip_b, "d2").await;
    let offer_id = query_str(
        &server.database,
        &format!("SELECT id AS v FROM dispatch_offers WHERE trip_id = '{trip_b}'"),
        "v",
    )
    .await;
    let accepted = server
        .post(
            &format!("/api/v1/driver/dispatch-offers/{offer_id}/accept"),
            &d2,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(accepted.status(), StatusCode::OK);

    let cancel_b = server
        .post(
            &format!("/api/v1/customer/trips/{trip_b}/cancel"),
            &customer,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(cancel_b.status(), StatusCode::OK);
    // Customer-caused cancel keeps the assigned driver's original
    // queue_joined_at (§11).
    assert_eq!(
        query_str(
            &server.database,
            "SELECT queue_joined_at AS v FROM drivers WHERE id = 'd2'",
            "v"
        )
        .await,
        joined_30
    );
    let marker_reason = query_str(
        &server.database,
        "SELECT reason AS v FROM driver_queue_markers WHERE driver_id = 'd2' ORDER BY created_at DESC LIMIT 1",
        "v",
    )
    .await;
    assert_eq!(marker_reason, "trip_cancelled_customer_caused");
    await_event(&mut customer_ws, "trip.cancelled").await;

    // A stranger cannot cancel the customer's trip.
    seed_stranger(&server).await;
    let stranger = access_token("stranger-user", "customer");
    let foreign_cancel = server
        .post(
            &format!("/api/v1/customer/trips/{trip_b}/cancel"),
            &stranger,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(foreign_cancel.status(), StatusCode::FORBIDDEN);
}

/// Location privacy + live broadcast (§11, §6.3) and H3 queue move debounce.
#[tokio::test]
async fn driver_location_broadcasts_during_trip_and_moves_cells_after_debounce() {
    let server = TestServer::start().await;
    let customer = access_token(CUSTOMER_ID, "customer");
    let d1 = access_token(DRIVER_1_USER_ID, "driver");
    let mut customer_ws = websocket(&server.ws_url(), &customer).await;
    let mut d1_ws = websocket(&server.ws_url(), &d1).await;

    // Before any trip: the sample persists but nothing broadcasts (§11).
    let pre_trip = server
        .post(
            "/api/v1/driver/location",
            &d1,
            serde_json::json!({
                "lat": PICKUP_LAT, "lng": PICKUP_LNG,
                "accuracy_m": 10.0, "recorded_at": Utc::now().to_rfc3339()
            }),
        )
        .await;
    assert_eq!(pre_trip.status(), StatusCode::OK);
    assert!(
        timeout(Duration::from_millis(300), customer_ws.next())
            .await
            .is_err(),
        "no driver.location broadcast may happen outside an active trip"
    );

    let trip_id =
        create_and_accept(&server, &customer, "d1", &d1, &mut customer_ws, &mut d1_ws).await;

    // During the trip: authorized location broadcast + server ETA (§6.3).
    let during_trip = server
        .post(
            "/api/v1/driver/location",
            &d1,
            serde_json::json!({
                "lat": 32.8600, "lng": 13.1800,
                "accuracy_m": 8.0,
                "recorded_at": Utc::now().to_rfc3339(),
                "trip_id": trip_id,
                "heading_deg": 90.0,
                "speed_kph": 24.0
            }),
        )
        .await;
    assert_eq!(during_trip.status(), StatusCode::OK);
    let location_event = await_event(&mut customer_ws, "driver.location").await;
    assert_eq!(location_event["payload"]["trip_id"], trip_id);
    assert_eq!(location_event["payload"]["driver_id"], "d1");
    let eta = await_event(&mut d1_ws, "trip.eta").await;
    assert_eq!(eta["payload"]["trip_id"], trip_id);
    assert_eq!(eta["payload"]["routing_source"], "fallback_geodesic");
    assert_eq!(eta["payload"]["routing_confidence"], "low");

    let snapshot_count = count(
        &server.database,
        &format!("SELECT COUNT(*) AS n FROM location_snapshots WHERE trip_id = '{trip_id}'"),
    )
    .await;
    assert_eq!(
        snapshot_count, 1,
        "in-trip sample must persist with the trip id"
    );

    // Cancel so the driver returns to `online_idle` for the cell-move phase.
    let cancel = server
        .post(
            &format!("/api/v1/customer/trips/{trip_id}/cancel"),
            &customer,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(cancel.status(), StatusCode::OK);
    await_event(&mut customer_ws, "trip.cancelled").await;

    // H3 cell move needs debounce + 5 consecutive samples (§11).
    let far_lat = 32.9900;
    let far_lng = 13.3500;
    let expected_cell = LatLng::new(far_lat, far_lng)
        .expect("far coordinates")
        .to_cell(Resolution::Eight)
        .to_string();
    for index in 1..=5 {
        let response = server
            .post(
                "/api/v1/driver/location",
                &d1,
                serde_json::json!({"lat": far_lat, "lng": far_lng, "accuracy_m": 9.0, "recorded_at": Utc::now().to_rfc3339()}),
            )
            .await;
        assert_eq!(response.status(), StatusCode::OK, "sample {index}");
        let moved = query_str(
            &server.database,
            "SELECT active_h3_cell_8 AS v FROM drivers WHERE id = 'd1'",
            "v",
        )
        .await;
        if index < 5 {
            assert_ne!(
                moved, expected_cell,
                "cell must not move before hysteresis passes"
            );
        } else {
            assert_eq!(
                moved, expected_cell,
                "fifth consecutive sample commits the cell move"
            );
        }
    }
    let marker = query_str(
        &server.database,
        "SELECT reason AS v FROM driver_queue_markers WHERE driver_id = 'd1' AND reason = 'cell_change'",
        "v",
    )
    .await;
    assert_eq!(marker, "cell_change");

    // Batch endpoint compensates reconnect samples on a fresh trip (§11).
    // d1 now lives outside the dispatch rings, so d2 receives the offer.
    let d2 = access_token(DRIVER_2_USER_ID, "driver");
    let mut d2_ws = websocket(&server.ws_url(), &d2).await;
    let trip_2 =
        create_and_accept(&server, &customer, "d2", &d2, &mut customer_ws, &mut d2_ws).await;
    let batch = server
        .post(
            "/api/v1/driver/location/batch",
            &d2,
            serde_json::json!({
                "trip_id": trip_2,
                "client_request_id": "batch-1",
                "samples": [
                    {"lat": 32.8610, "lng": 13.1810, "accuracy_m": 8.0, "recorded_at": Utc::now().to_rfc3339()},
                    {"lat": 32.8620, "lng": 13.1820, "accuracy_m": 8.0, "recorded_at": Utc::now().to_rfc3339()}
                ]
            }),
        )
        .await;
    assert_eq!(batch.status(), StatusCode::OK);
    let batch_count = count(
        &server.database,
        &format!("SELECT COUNT(*) AS n FROM location_snapshots WHERE trip_id = '{trip_2}'"),
    )
    .await;
    assert_eq!(batch_count, 2);
}

/// Presence FSM guards (§8.3): KYC approval + subscription eligibility gate
/// go-online; break kinds are policy-validated; invalid states conflict.
#[tokio::test]
async fn presence_transitions_enforce_kyc_subscription_and_break_guards() {
    let server = TestServer::start().await;
    let d1 = access_token(DRIVER_1_USER_ID, "driver");
    let unapproved = access_token("unapproved-user", "driver");
    let expired = access_token("expired-user", "driver");

    // Unapproved driver cannot go online.
    let denied = server
        .patch_with_json(
            "/api/v1/driver/status",
            &unapproved,
            serde_json::json!({"status": "online_idle"}),
        )
        .await;
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    assert_eq!(error_code(denied).await, "ERR_DRIVER_NOT_APPROVED");

    // Approved driver with an expired subscription cannot go online.
    let expired_denied = server
        .patch_with_json(
            "/api/v1/driver/status",
            &expired,
            serde_json::json!({"status": "online_idle"}),
        )
        .await;
    assert_eq!(expired_denied.status(), StatusCode::FORBIDDEN);
    assert_eq!(error_code(expired_denied).await, "ERR_SUBSCRIPTION_EXPIRED");

    // Break without a kind fails validation (§4.2).
    let missing_kind = server
        .patch_with_json(
            "/api/v1/driver/status",
            &d1,
            serde_json::json!({"status": "on_break"}),
        )
        .await;
    assert_eq!(missing_kind.status(), StatusCode::BAD_REQUEST);
    assert_eq!(error_code(missing_kind).await, "ERR_VALIDATION_FAILED");

    // Going online from online_idle is an idempotent no-op.
    let noop_online = server
        .patch_with_json(
            "/api/v1/driver/status",
            &d1,
            serde_json::json!({"status": "online_idle"}),
        )
        .await;
    assert_eq!(noop_online.status(), StatusCode::OK);

    // Break start: policy-validated kind, break log persisted.
    let on_break = server
        .patch_with_json(
            "/api/v1/driver/status",
            &d1,
            serde_json::json!({"status": "on_break", "break_kind": "prayer", "note": "asr"}),
        )
        .await;
    assert_eq!(on_break.status(), StatusCode::OK);
    let on_break_json = on_break
        .json::<serde_json::Value>()
        .await
        .expect("on_break json");
    assert_eq!(on_break_json["data"]["driver_state"], "on_break");
    assert_eq!(on_break_json["data"]["break_state"], "active");
    assert_eq!(on_break_json["data"]["break_kind"], "prayer");
    assert_eq!(
        count(&server.database, "SELECT COUNT(*) AS n FROM driver_break_logs WHERE driver_id = 'd1' AND ended_at IS NULL").await,
        1
    );

    // A driver on break cannot go offline (FSM only allows end-of-break).
    let offline_from_break = server
        .patch_with_json(
            "/api/v1/driver/status",
            &d1,
            serde_json::json!({"status": "offline"}),
        )
        .await;
    assert_eq!(offline_from_break.status(), StatusCode::CONFLICT);
    assert_eq!(
        error_code(offline_from_break).await,
        "ERR_TRIP_INVALID_STATE"
    );

    // Break end returns to idle at the back of the queue.
    let back_idle = server
        .patch_with_json(
            "/api/v1/driver/status",
            &d1,
            serde_json::json!({"status": "online_idle"}),
        )
        .await;
    let back_idle_json = back_idle
        .json::<serde_json::Value>()
        .await
        .expect("back json");
    assert_eq!(back_idle_json["data"]["driver_state"], "online_idle");
    assert_eq!(back_idle_json["data"]["break_state"], "none");
    assert_eq!(
        query_str(
            &server.database,
            "SELECT reason AS v FROM driver_queue_markers WHERE driver_id = 'd1' ORDER BY created_at DESC LIMIT 1",
            "v",
        )
        .await,
        "break_end"
    );

    // Offline clears queue seniority.
    let offline = server
        .patch_with_json(
            "/api/v1/driver/status",
            &d1,
            serde_json::json!({"status": "offline"}),
        )
        .await;
    assert_eq!(offline.status(), StatusCode::OK);
    assert_eq!(
        query_str(
            &server.database,
            "SELECT driver_state AS v FROM drivers WHERE id = 'd1'",
            "v"
        )
        .await,
        "offline"
    );

    // Role guard: customers cannot use the driver status surface.
    let customer = access_token(CUSTOMER_ID, "customer");
    let forbidden = server.get("/api/v1/driver/status", &customer).await;
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);
}

/// WebSocket incoming contract (§6.2): heartbeat, status, location, trip
/// cancel, and unknown-payload rejection.
#[tokio::test]
async fn websocket_driver_events_and_trip_cancel_enforce_the_contract() {
    let server = TestServer::start().await;
    let customer = access_token(CUSTOMER_ID, "customer");
    let d1 = access_token(DRIVER_1_USER_ID, "driver");
    let mut customer_ws = websocket(&server.ws_url(), &customer).await;
    let mut d1_ws = websocket(&server.ws_url(), &d1).await;

    // heartbeat updates the durable freshness stamp (server time, §11).
    send_ws(
        &mut d1_ws,
        "driver.heartbeat",
        serde_json::json!({"heartbeat_at": Utc::now().to_rfc3339()}),
    )
    .await;
    wait_for_condition(
        &server.database,
        "SELECT heartbeat_at AS v FROM drivers WHERE id = 'd1'",
        |value| {
            chrono::DateTime::parse_from_rfc3339(&value)
                .map(|time| Utc::now().signed_duration_since(time).num_seconds() < 10)
                .unwrap_or(false)
        },
    )
    .await;

    // driver.status via WS moves the driver onto break and back.
    send_ws(
        &mut d1_ws,
        "driver.status",
        serde_json::json!({"status": "on_break", "break_kind": "fuel"}),
    )
    .await;
    wait_for_condition(
        &server.database,
        "SELECT driver_state AS v FROM drivers WHERE id = 'd1'",
        |value| value == "on_break",
    )
    .await;
    send_ws(
        &mut d1_ws,
        "driver.status",
        serde_json::json!({"status": "online_idle"}),
    )
    .await;
    wait_for_condition(
        &server.database,
        "SELECT driver_state AS v FROM drivers WHERE id = 'd1'",
        |value| value == "online_idle",
    )
    .await;

    // Unknown event type returns ERR_WS_INVALID_PAYLOAD without closing.
    send_raw(
        &mut d1_ws,
        r#"{"type":"voip.call","event_id":"e-x","sent_at":"2026-08-16T00:00:00Z","payload":{}}"#,
    )
    .await;
    let error = await_event(&mut d1_ws, "error").await;
    assert_eq!(error["payload"]["code"], "ERR_WS_INVALID_PAYLOAD");
    send_ws(&mut d1_ws, "driver.heartbeat", serde_json::json!({})).await;
    let heartbeat_error = await_event(&mut d1_ws, "error").await;
    assert_eq!(heartbeat_error["payload"]["code"], "ERR_WS_INVALID_PAYLOAD");
    send_ws(
        &mut d1_ws,
        "driver.location",
        serde_json::json!({"lat": PICKUP_LAT, "lng": PICKUP_LNG}),
    )
    .await;
    let location_error = await_event(&mut d1_ws, "error").await;
    assert_eq!(location_error["payload"]["code"], "ERR_WS_INVALID_PAYLOAD");

    // trip.cancel over WS cancels a matching trip and broadcasts (§8.1).
    // After the break cycle d1 has a fresh queue_joined_at. The first matching
    // pass therefore selects d2, whose original seniority is still older.
    let trip_id = create_trip_only(&server, &customer, "req-ws").await;
    wait_for_pending_offer(&server, &trip_id, "d2").await;
    send_ws(
        &mut customer_ws,
        "trip.cancel",
        serde_json::json!({"trip_id": trip_id, "reason_code": "ws_cancel"}),
    )
    .await;
    let cancelled = await_event(&mut customer_ws, "trip.cancelled").await;
    assert_eq!(cancelled["payload"]["trip_id"], trip_id);
    assert_eq!(cancelled["payload"]["cancel_reason_code"], "ws_cancel");
    assert_eq!(
        query_str(
            &server.database,
            &format!("SELECT trip_state AS v FROM trips WHERE id = '{trip_id}'"),
            "v"
        )
        .await,
        "cancelled"
    );

    // driver.location via WS during an assigned trip reaches only the customer.
    // The customer cancellation also demotes d2, so d1 is the next candidate
    // by the durable queue timestamps and accepts the second trip.
    let trip_2 = create_trip_only(&server, &customer, "req-ws-2").await;
    wait_for_pending_offer(&server, &trip_2, "d1").await;
    let offer_id = query_str(
        &server.database,
        &format!("SELECT id AS v FROM dispatch_offers WHERE trip_id = '{trip_2}'"),
        "v",
    )
    .await;
    server
        .post(
            &format!("/api/v1/driver/dispatch-offers/{offer_id}/accept"),
            &d1,
            serde_json::json!({}),
        )
        .await;
    // Drain the assignment events on both sockets.
    await_event(&mut customer_ws, "dispatch.trip_assigned").await;
    await_event(&mut d1_ws, "dispatch.trip_assigned").await;
    send_ws(
        &mut d1_ws,
        "driver.location",
        serde_json::json!({"trip_id": trip_2, "lat": 32.8650, "lng": 13.1850, "accuracy_m": 7.0, "recorded_at": Utc::now().to_rfc3339()}),
    )
    .await;
    let ws_location = await_event(&mut customer_ws, "driver.location").await;
    assert_eq!(ws_location["payload"]["trip_id"], trip_2);

    // A customer socket speaking a driver namespace is rejected.
    send_ws(
        &mut customer_ws,
        "driver.heartbeat",
        serde_json::json!({"heartbeat_at": Utc::now().to_rfc3339()}),
    )
    .await;
    let role_error = await_event(&mut customer_ws, "error").await;
    assert!(role_error["payload"]["code"].is_string());
}

/// Concurrent cancellation retries must collapse to one durable transition and
/// one audit row; the losing request returns the already-cancelled trip.
#[tokio::test]
async fn concurrent_customer_cancellation_is_idempotent_and_single_effect() {
    let server = TestServer::start().await;
    let customer = access_token(CUSTOMER_ID, "customer");
    let driver = access_token(DRIVER_1_USER_ID, "driver");
    let trip_id = create_trip_only(&server, &customer, "req-cancel-race").await;
    wait_for_pending_offer(&server, &trip_id, "d1").await;
    let offer_id = query_str(
        &server.database,
        &format!("SELECT id AS v FROM dispatch_offers WHERE trip_id = '{trip_id}'"),
        "v",
    )
    .await;
    let accepted = server
        .post(
            &format!("/api/v1/driver/dispatch-offers/{offer_id}/accept"),
            &driver,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(accepted.status(), StatusCode::OK);

    let cancel_path = format!("/api/v1/customer/trips/{trip_id}/cancel");
    let (first, second) = tokio::join!(
        server.post(
            &cancel_path,
            &customer,
            serde_json::json!({"reason_code": "race_a"})
        ),
        server.post(
            &cancel_path,
            &customer,
            serde_json::json!({"reason_code": "race_b"})
        ),
    );
    let first_status = first.status();
    let first_body = first.text().await.expect("first cancellation body");
    let second_status = second.status();
    let second_body = second.text().await.expect("second cancellation body");
    assert_eq!(first_status, StatusCode::OK, "{first_body}");
    assert_eq!(second_status, StatusCode::OK, "{second_body}");
    assert_eq!(
        count(
            &server.database,
            &format!(
                "SELECT COUNT(*) AS n FROM auth_audit_log WHERE action = 'trip_cancelled' AND user_id = '{CUSTOMER_ID}'"
            ),
        )
        .await,
        1
    );
    assert_eq!(
        query_str(
            &server.database,
            &format!("SELECT trip_state AS v FROM trips WHERE id = '{trip_id}'"),
            "v",
        )
        .await,
        "cancelled"
    );
}

/// Concurrent driver stage retries must produce one FSM transition and one
/// audit record instead of duplicate `driver.arrived` broadcasts.
#[tokio::test]
async fn concurrent_driver_stage_retries_are_single_effect() {
    let server = TestServer::start().await;
    let customer = access_token(CUSTOMER_ID, "customer");
    let driver = access_token(DRIVER_1_USER_ID, "driver");
    let trip_id = create_trip_only(&server, &customer, "req-stage-race").await;
    wait_for_pending_offer(&server, &trip_id, "d1").await;
    let offer_id = query_str(
        &server.database,
        &format!("SELECT id AS v FROM dispatch_offers WHERE trip_id = '{trip_id}'"),
        "v",
    )
    .await;
    assert_eq!(
        server
            .post(
                &format!("/api/v1/driver/dispatch-offers/{offer_id}/accept"),
                &driver,
                serde_json::json!({}),
            )
            .await
            .status(),
        StatusCode::OK
    );

    let stage_path = format!("/api/v1/driver/trips/{trip_id}/arrived");
    let (first, second) = tokio::join!(
        server.post(&stage_path, &driver, serde_json::json!({})),
        server.post(&stage_path, &driver, serde_json::json!({})),
    );
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(second.status(), StatusCode::OK);
    assert_eq!(
        count(
            &server.database,
            &format!(
                "SELECT COUNT(*) AS n FROM auth_audit_log WHERE action = 'trip_driver_arrived' AND user_id = '{DRIVER_1_USER_ID}'"
            ),
        )
        .await,
        1
    );
    assert_eq!(
        query_str(
            &server.database,
            &format!("SELECT trip_state AS v FROM trips WHERE id = '{trip_id}'"),
            "v",
        )
        .await,
        "arrived"
    );
}

/// Shared flow: estimate → create → accept. Returns the trip id after the
/// `driver_assigned` broadcast reaches both sides.
async fn create_and_accept(
    server: &TestServer,
    customer: &str,
    driver_id: &str,
    driver_token: &str,
    customer_ws: &mut WebSocketStream<MaybeTlsStream<TcpStream>>,
    d_ws: &mut WebSocketStream<MaybeTlsStream<TcpStream>>,
) -> String {
    let trip_id = create_trip_only(server, customer, &format!("req-{}", uuid_v4())).await;
    wait_for_pending_offer(server, &trip_id, driver_id).await;
    let offer_id = query_str(
        &server.database,
        &format!("SELECT id AS v FROM dispatch_offers WHERE trip_id = '{trip_id}'"),
        "v",
    )
    .await;
    let accepted = server
        .post(
            &format!("/api/v1/driver/dispatch-offers/{offer_id}/accept"),
            driver_token,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(accepted.status(), StatusCode::OK);
    await_event(customer_ws, "dispatch.trip_assigned").await;
    await_event(d_ws, "dispatch.trip_assigned").await;
    trip_id
}

async fn create_trip_only(server: &TestServer, token: &str, client_request_id: &str) -> String {
    let response = server
        .post(
            "/api/v1/customer/trips",
            token,
            serde_json::json!({
                "pickup":{"lat":PICKUP_LAT,"lng":PICKUP_LNG,"text":"center"},
                "dropoff":{"lat":DROPOFF_LAT,"lng":DROPOFF_LNG,"text":"airport"},
                "vehicle_type_id":"vehicle",
                "payment_method":"cash",
                "estimate_id":"est-phase12",
                "client_request_id":client_request_id
            }),
        )
        .await;
    assert_eq!(response.status(), StatusCode::OK);
    response
        .json::<serde_json::Value>()
        .await
        .expect("create json")["data"]["id"]
        .as_str()
        .expect("trip id")
        .to_owned()
}

/// Drive an accepted trip through arrival, start, and completion while
/// draining the participant WebSocket events needed by the next assertion.
async fn complete_trip_for_payment(
    server: &TestServer,
    trip_id: &str,
    driver: &str,
    customer_ws: &mut WebSocketStream<MaybeTlsStream<TcpStream>>,
    driver_ws: &mut WebSocketStream<MaybeTlsStream<TcpStream>>,
) {
    server
        .post(
            &format!("/api/v1/driver/trips/{trip_id}/arrived"),
            driver,
            serde_json::json!({}),
        )
        .await;
    await_event(customer_ws, "driver.arrived").await;
    await_event(customer_ws, "trip.status_changed").await;
    await_event(driver_ws, "trip.status_changed").await;

    server
        .post(
            &format!("/api/v1/driver/trips/{trip_id}/start"),
            driver,
            serde_json::json!({}),
        )
        .await;
    await_event(customer_ws, "trip.status_changed").await;
    await_event(driver_ws, "trip.status_changed").await;

    let completed = server
        .post(
            &format!("/api/v1/driver/trips/{trip_id}/complete"),
            driver,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(completed.status(), StatusCode::OK);
    await_event(customer_ws, "trip.status_changed").await;
    await_event(customer_ws, "payment.awaiting_customer_answer").await;
    await_event(customer_ws, "trip.conversation_frozen").await;
    await_event(driver_ws, "trip.status_changed").await;
    await_event(driver_ws, "payment.awaiting_customer_answer").await;
    await_event(driver_ws, "trip.conversation_frozen").await;
}

/// Add a full-permission admin only to the isolated phase-13 server database.
async fn seed_phase13_admin(server: &TestServer) {
    let timestamp = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    execute(
        &server.database,
        &format!(
            "INSERT INTO users (id, role, permissions_mask, gender, full_name, email, phone, phone_network, password_hash, token_version, status, created_at, updated_at) VALUES ('phase13-admin','super_admin',32767,'male','Phase 13 Admin','phase13-admin@example.com','299','','hash',0,'active','{timestamp}','{timestamp}')"
        ),
    )
    .await;
}

fn uuid_v4() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos()
        .to_string()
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
    async fn patch_with_json(
        &self,
        path: &str,
        token: &str,
        body: serde_json::Value,
    ) -> reqwest::Response {
        http_client()
            .patch(format!("{}{}", self.base_url, path))
            .bearer_auth(token)
            .json(&body)
            .send()
            .await
            .expect("request")
    }
    async fn get(&self, path: &str, token: &str) -> reqwest::Response {
        http_client()
            .get(format!("{}{}", self.base_url, path))
            .bearer_auth(token)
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

async fn seed(database: &DatabaseConnection) {
    let now = Utc::now();
    let ts = now.format("%Y-%m-%d %H:%M:%S").to_string();
    let joined_30 = (now - chrono::Duration::minutes(30))
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    let stale_cell_change = (now - chrono::Duration::hours(2))
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    let now_rfc = now.to_rfc3339();
    let future = (now + chrono::Duration::days(30)).to_rfc3339();
    let past = (now - chrono::Duration::days(30)).to_rfc3339();
    let cell = LatLng::new(PICKUP_LAT, PICKUP_LNG)
        .expect("pickup")
        .to_cell(Resolution::Eight)
        .to_string();

    execute(
        database,
        &format!(
            "INSERT INTO users (id, role, permissions_mask, gender, full_name, email, phone, phone_network, password_hash, token_version, status, created_at, updated_at) VALUES \
             ('{CUSTOMER_ID}','customer',0,'female','','customer@example.com','100','','hash',0,'active','{ts}','{ts}'), \
             ('d1-user','driver',0,'female','Driver One','d1@example.com','201','','hash',0,'active','{ts}','{ts}'), \
             ('d2-user','driver',0,'female','Driver Two','d2@example.com','204','','hash',0,'active','{ts}','{ts}'), \
             ('unapproved-user','driver',0,'female','Unapproved','u@example.com','202','','hash',0,'active','{ts}','{ts}'), \
             ('expired-user','driver',0,'female','Expired','e@example.com','203','','hash',0,'active','{ts}','{ts}')"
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
             ('d1','d1-user','female','1990-01-01','211','','vehicle','plate-1','brand','model','white','online_idle','approved',0,'{cell}','{joined_30}','{stale_cell_change}',NULL,'none','{now_rfc}','{ts}','{ts}'), \
             ('d2','d2-user','female','1990-01-01','214','','vehicle','plate-4','brand','model','white','online_idle','approved',0,'{cell}','{joined_30}','{stale_cell_change}',NULL,'none','{now_rfc}','{ts}','{ts}'), \
             ('unapproved','unapproved-user','female','1990-01-01','212','','vehicle','plate-2','brand','model','white','offline','documents_pending',0,NULL,NULL,NULL,NULL,'none',NULL,'{ts}','{ts}'), \
             ('expired','expired-user','female','1990-01-01','213','','vehicle','plate-3','brand','model','white','offline','approved',0,NULL,NULL,NULL,NULL,'none',NULL,'{ts}','{ts}')"
        ),
    )
    .await;
    execute(
        database,
        &format!(
            "INSERT INTO driver_subscriptions (id, driver_id, plan_id, subscription_state, starts_at, ends_at, checkout_currency, checkout_amount, created_at, updated_at) VALUES \
             ('s1','d1','plan-1','active','{ts}','{future}','LYD','0','{ts}','{ts}'), \
             ('s2','d2','plan-1','active','{ts}','{future}','LYD','0','{ts}','{ts}'), \
             ('s3','expired','plan-1','expired','{past}','{past}','LYD','0','{ts}','{ts}')"
        ),
    )
    .await;
}

async fn seed_stranger(server: &TestServer) {
    let ts = Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    execute(
        &server.database,
        &format!(
            "INSERT INTO users (id, role, permissions_mask, gender, full_name, email, phone, phone_network, password_hash, token_version, status, created_at, updated_at) VALUES \
             ('stranger-user','customer',0,'female','','stranger@example.com','999','','hash',0,'active','{ts}','{ts}')"
        ),
    )
    .await;
}

async fn wait_for_pending_offer(server: &TestServer, trip_id: &str, driver_id: &str) {
    let database = &server.database;
    for _ in 0..50 {
        let row = database
            .query_one(Statement::from_string(
                DatabaseBackend::Sqlite,
                format!(
                    "SELECT status AS status FROM dispatch_offers WHERE trip_id = '{trip_id}' AND driver_id = '{driver_id}'"
                ),
            ))
            .await
            .expect("offer query");
        if row.is_some_and(|row| row.try_get::<String>("", "status").expect("status") == "pending")
        {
            return;
        }
        sleep(Duration::from_millis(100)).await;
    }
    let trip_state = query_str(
        database,
        &format!("SELECT trip_state AS v FROM trips WHERE id = '{trip_id}'"),
        "v",
    )
    .await;
    panic!("pending offer for driver {driver_id} was never created; trip_state={trip_state}");
}

async fn wait_for_condition<F: Fn(String) -> bool>(
    database: &DatabaseConnection,
    sql: &str,
    predicate: F,
) {
    for _ in 0..50 {
        if let Some(row) = database
            .query_one(Statement::from_string(
                DatabaseBackend::Sqlite,
                sql.to_owned(),
            ))
            .await
            .expect("condition query")
        {
            if let Ok(value) = row.try_get::<String>("", "v") {
                if predicate(value) {
                    return;
                }
            }
        }
        sleep(Duration::from_millis(100)).await;
    }
    panic!("condition never held for: {sql}");
}

async fn query_str(database: &DatabaseConnection, sql: &str, column: &str) -> String {
    database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            sql.to_owned(),
        ))
        .await
        .expect("query")
        .expect("row")
        .try_get::<String>("", column)
        .expect("value")
}

async fn count(database: &DatabaseConnection, sql: &str) -> i64 {
    database
        .query_one(Statement::from_string(
            DatabaseBackend::Sqlite,
            sql.to_owned(),
        ))
        .await
        .expect("count query")
        .expect("count row")
        .try_get::<i64>("", "n")
        .expect("count value")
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

async fn send_ws(
    socket: &mut WebSocketStream<MaybeTlsStream<TcpStream>>,
    event_type: &str,
    payload: serde_json::Value,
) {
    let envelope = serde_json::json!({
        "type": event_type,
        "event_id": uuid_v4(),
        "sent_at": Utc::now().to_rfc3339(),
        "payload": payload
    });
    socket
        .send(Message::Text(envelope.to_string().into()))
        .await
        .expect("send");
}

async fn send_raw(socket: &mut WebSocketStream<MaybeTlsStream<TcpStream>>, text: &str) {
    socket
        .send(Message::Text(text.to_owned().into()))
        .await
        .expect("send");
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
        .unwrap_or_else(|_| panic!("event timeout waiting for {event_type}"))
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
        .timeout(Duration::from_secs(5))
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
