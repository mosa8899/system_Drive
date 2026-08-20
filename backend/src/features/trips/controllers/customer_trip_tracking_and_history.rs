//! Customer trip tracking surface (contracts.md §5.2): `customer.getActiveTrip`,
//! `customer.getTrip`, `customer.listTripHistory`, `customer.cancelTrip`.
//! The active-trip read adds the post-assignment driver contact block
//! (`CustomerActiveTripResponseDTO`, §4.1); cancellation delegates to the
//! domain policy and broadcasts `trip.cancelled`.

use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    response::IntoResponse,
    Json,
};
use loco_rs::app::AppContext;
use sea_orm::{ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    controllers::{
        auth::authentication_security_and_password_recovery as security, error::StandardError,
    },
    domain::trip_cancellation_policy::{cancel_trip, TripCancelOutcome},
    domain::trip_creation_and_price_snapshot_policy::{to_dto, TripDto},
    models::_entities::{drivers, trips, users},
    ws::publish_dispatch_event,
};

#[derive(Debug, Serialize)]
struct ApiEnvelope<T> {
    data: T,
    request_id: String,
}

fn envelope<T: Serialize>(data: T) -> ApiEnvelope<T> {
    ApiEnvelope {
        data,
        request_id: Uuid::new_v4().to_string(),
    }
}

/// `Driver` contact block visible to the customer after `driver_assigned`.
#[derive(Debug, Serialize)]
struct ActiveTripDriverInfo {
    driver_id: String,
    full_name: String,
    phone: String,
    vehicle_brand: String,
    vehicle_model: String,
    vehicle_color: String,
    vehicle_plate_number: String,
}

#[derive(Debug, Serialize)]
struct CustomerActiveTripResponse {
    #[serde(flatten)]
    trip: TripDto,
    #[serde(skip_serializing_if = "Option::is_none")]
    driver: Option<ActiveTripDriverInfo>,
}

#[derive(Debug, Serialize)]
struct PagedTrips {
    items: Vec<TripDto>,
    page: u64,
    page_size: u64,
    total_items: u64,
    total_pages: u64,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PageQuery {
    page: Option<u64>,
    page_size: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CancelBody {
    #[serde(default)]
    reason_code: Option<String>,
    // Accepted for wire compatibility (§4.2); not consumed server-side.
    #[serde(default)]
    #[allow(dead_code)]
    note: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    client_request_id: Option<String>,
}

async fn authenticated_customer(
    ctx: &AppContext,
    headers: &HeaderMap,
) -> Result<security::AuthenticatedUser, StandardError> {
    let actor = security::authenticated_user(ctx, headers).await?;
    if actor.role != "customer" {
        return Err(StandardError::Forbidden("customer role required".into()));
    }
    Ok(actor)
}

/// `GET /api/v1/customer/trips/active` — 404 when no live trip exists.
pub async fn active(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    let actor = authenticated_customer(&ctx, &headers).await?;
    let trip = trips::Entity::find()
        .filter(trips::Column::CustomerId.eq(&actor.id))
        .filter(trips::Column::TripState.is_in([
            "requested",
            "matching",
            "driver_assigned",
            "arrived",
            "in_progress",
        ]))
        .one(&ctx.db)
        .await
        .map_err(database_error("load active trip"))?
        .ok_or_else(|| StandardError::NotFound("no active trip".into()))?;
    let driver = contact_block(&ctx, &trip).await?;
    Ok(Json(envelope(CustomerActiveTripResponse {
        trip: to_dto(&trip),
        driver,
    })))
}

/// `GET /api/v1/customer/trips/{trip_id}` — membership-guarded read.
pub async fn get(
    Path(trip_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    let actor = authenticated_customer(&ctx, &headers).await?;
    let trip = owned_trip(&ctx, &actor.id, &trip_id).await?;
    Ok(Json(envelope(to_dto(&trip))))
}

/// `GET /api/v1/customer/trips/history` — paged, newest first.
pub(crate) async fn history(
    Query(query): Query<PageQuery>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    let actor = authenticated_customer(&ctx, &headers).await?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let total_items = trips::Entity::find()
        .filter(trips::Column::CustomerId.eq(&actor.id))
        .count(&ctx.db)
        .await
        .map_err(database_error("count trip history"))?;
    let items = trips::Entity::find()
        .filter(trips::Column::CustomerId.eq(&actor.id))
        .order_by_desc(trips::Column::CreatedAt)
        .paginate(&ctx.db, page_size)
        .fetch_page(page - 1)
        .await
        .map_err(database_error("page trip history"))?
        .into_iter()
        .map(|trip| to_dto(&trip))
        .collect::<Vec<_>>();
    Ok(Json(envelope(PagedTrips {
        total_pages: total_items.div_ceil(page_size),
        items,
        page,
        page_size,
        total_items,
    })))
}

/// `POST /api/v1/customer/trips/{trip_id}/cancel` — idempotent; replays return
/// the final cancelled trip row (§4.2).
pub(crate) async fn cancel(
    Path(trip_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    body: Option<Json<CancelBody>>,
) -> Result<impl IntoResponse, StandardError> {
    let actor = authenticated_customer(&ctx, &headers).await?;
    let reason_code = body.and_then(|Json(body)| body.reason_code);
    let TripCancelOutcome { trip, events } = cancel_trip(
        &ctx,
        &actor.id,
        "customer",
        &trip_id,
        reason_code.as_deref(),
    )
    .await?;
    for event in &events {
        publish_dispatch_event(&ctx, event);
    }
    Ok(Json(envelope(to_dto(&trip))))
}

async fn owned_trip(
    ctx: &AppContext,
    customer_id: &str,
    trip_id: &str,
) -> Result<trips::Model, StandardError> {
    let trip = trips::Entity::find_by_id(trip_id)
        .one(&ctx.db)
        .await
        .map_err(database_error("load trip"))?
        .ok_or_else(|| StandardError::NotFound("trip not found".into()))?;
    if trip.customer_id != customer_id {
        return Err(StandardError::ForbiddenCode(
            "ERR_CONVERSATION_FORBIDDEN".into(),
        ));
    }
    Ok(trip)
}

/// Driver contact block after `driver_assigned` (§4.1, security §"بيانات
/// السائق للعميل"): absent while the trip is still matching.
async fn contact_block(
    ctx: &AppContext,
    trip: &trips::Model,
) -> Result<Option<ActiveTripDriverInfo>, StandardError> {
    let Some(driver_id) = &trip.driver_id else {
        return Ok(None);
    };
    if matches!(trip.trip_state.as_str(), "requested" | "matching") {
        return Ok(None);
    }
    let driver = drivers::Entity::find_by_id(driver_id)
        .one(&ctx.db)
        .await
        .map_err(database_error("load trip driver"))?;
    let Some(driver) = driver else {
        return Ok(None);
    };
    let user = users::Entity::find_by_id(&driver.user_id)
        .one(&ctx.db)
        .await
        .map_err(database_error("load driver user"))?;
    Ok(user.map(|user| ActiveTripDriverInfo {
        driver_id: driver.id.clone(),
        full_name: user.full_name,
        phone: user.phone,
        vehicle_brand: driver.vehicle_brand,
        vehicle_model: driver.vehicle_model,
        vehicle_color: driver.vehicle_color,
        vehicle_plate_number: driver.vehicle_plate_number,
    }))
}

fn database_error(context: &str) -> impl Fn(sea_orm::DbErr) -> StandardError + '_ {
    move |error| StandardError::InternalServerError(format!("{context}: {error}"))
}
