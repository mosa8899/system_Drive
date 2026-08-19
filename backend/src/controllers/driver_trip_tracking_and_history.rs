//! Driver trip tracking + lifecycle surface (contracts.md §5.3):
//! `driver.getActiveTrip`, `driver.getTrip`, `driver.listTripHistory`,
//! `driver.markTripArrived`, `driver.startTrip`, `driver.completeTrip`.
//! Each lifecycle action delegates to the domain FSM, publishes its events
//! after commit, and replays idempotently against its target state.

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
    controllers::error::StandardError,
    domain::{
        driver_kyc_lifecycle_policy as kyc,
        trip_creation_and_price_snapshot_policy::{to_dto, TripDto},
        trip_lifecycle_stage_transition_policy as lifecycle,
    },
    models::_entities::{dispatch_offers, trips},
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

#[derive(Debug, Serialize)]
struct DriverActiveTripResponse {
    trip_id: String,
    trip_state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    dispatch_offer_id: Option<String>,
    driver_id: String,
    customer_id: String,
    pickup: crate::domain::trip_creation_and_price_snapshot_policy::GeoPointDto,
    dropoff: crate::domain::trip_creation_and_price_snapshot_policy::GeoPointDto,
    quoted_total_fare: String,
    quoted_currency: String,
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
pub(crate) struct StageBody {
    #[serde(default)]
    #[allow(dead_code)]
    client_request_id: Option<String>,
}

/// `GET /api/v1/driver/trips/active` — `DriverActiveTripDTO` (§4.1). 404 when
/// the driver has no trip in an active stage.
pub async fn active(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    let (_actor, driver, _user) = kyc::current_driver(&ctx, &headers).await?;
    let trip = trips::Entity::find()
        .filter(trips::Column::DriverId.eq(&driver.id))
        .filter(trips::Column::TripState.is_in(["driver_assigned", "arrived", "in_progress"]))
        .one(&ctx.db)
        .await
        .map_err(database_error("load driver active trip"))?
        .ok_or_else(|| StandardError::NotFound("no active trip".into()))?;
    let offer_id = trip.dispatch_offer_id_or_none(&ctx).await?;
    let dto = to_dto(&trip);
    Ok(Json(envelope(DriverActiveTripResponse {
        trip_id: trip.id,
        trip_state: trip.trip_state,
        dispatch_offer_id: offer_id,
        driver_id: driver.id,
        customer_id: trip.customer_id,
        pickup: dto.pickup,
        dropoff: dto.dropoff,
        quoted_total_fare: trip.quoted_total_fare,
        quoted_currency: trip.quoted_currency,
    })))
}

/// `GET /api/v1/driver/trips/{trip_id}` — membership-guarded read.
pub async fn get(
    Path(trip_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    let (_actor, driver, _user) = kyc::current_driver(&ctx, &headers).await?;
    let trip = trips::Entity::find_by_id(&trip_id)
        .one(&ctx.db)
        .await
        .map_err(database_error("load trip"))?
        .ok_or_else(|| StandardError::NotFound("trip not found".into()))?;
    if trip.driver_id.as_deref() != Some(driver.id.as_str()) {
        return Err(StandardError::ForbiddenCode(
            "ERR_CONVERSATION_FORBIDDEN".into(),
        ));
    }
    Ok(Json(envelope(to_dto(&trip))))
}

/// `GET /api/v1/driver/trips/history` — paged, newest first.
pub(crate) async fn history(
    Query(query): Query<PageQuery>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StandardError> {
    let (_actor, driver, _user) = kyc::current_driver(&ctx, &headers).await?;
    let page = query.page.unwrap_or(1).max(1);
    let page_size = query.page_size.unwrap_or(20).clamp(1, 100);
    let total_items = trips::Entity::find()
        .filter(trips::Column::DriverId.eq(&driver.id))
        .count(&ctx.db)
        .await
        .map_err(database_error("count driver trip history"))?;
    let items = trips::Entity::find()
        .filter(trips::Column::DriverId.eq(&driver.id))
        .order_by_desc(trips::Column::CreatedAt)
        .paginate(&ctx.db, page_size)
        .fetch_page(page - 1)
        .await
        .map_err(database_error("page driver trip history"))?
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

/// `POST /api/v1/driver/trips/{trip_id}/arrived` — `driver.markTripArrived`.
pub(crate) async fn arrived(
    Path(trip_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    _body: Option<Json<StageBody>>,
) -> Result<impl IntoResponse, StandardError> {
    run_stage(&ctx, &headers, &trip_id, Stage::Arrived).await
}

/// `POST /api/v1/driver/trips/{trip_id}/start` — `driver.startTrip`.
pub(crate) async fn start(
    Path(trip_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    _body: Option<Json<StageBody>>,
) -> Result<impl IntoResponse, StandardError> {
    run_stage(&ctx, &headers, &trip_id, Stage::Started).await
}

/// `POST /api/v1/driver/trips/{trip_id}/complete` — `driver.completeTrip`.
pub(crate) async fn complete(
    Path(trip_id): Path<String>,
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    _body: Option<Json<StageBody>>,
) -> Result<impl IntoResponse, StandardError> {
    run_stage(&ctx, &headers, &trip_id, Stage::Completed).await
}

enum Stage {
    Arrived,
    Started,
    Completed,
}

async fn run_stage(
    ctx: &AppContext,
    headers: &HeaderMap,
    trip_id: &str,
    stage: Stage,
) -> Result<Json<ApiEnvelope<TripDto>>, StandardError> {
    let (actor, _driver, _user) = kyc::current_driver(ctx, headers).await?;
    let outcome = match stage {
        Stage::Arrived => lifecycle::mark_arrived(ctx, &actor.id, trip_id).await?,
        Stage::Started => lifecycle::start_trip(ctx, &actor.id, trip_id).await?,
        Stage::Completed => lifecycle::complete_trip(ctx, &actor.id, trip_id).await?,
    };
    for event in &outcome.events {
        publish_dispatch_event(ctx, event);
    }
    Ok(Json(envelope(to_dto(&outcome.trip))))
}

trait DispatchOfferIdOrNone {
    async fn dispatch_offer_id_or_none(
        &self,
        ctx: &AppContext,
    ) -> Result<Option<String>, StandardError>;
}

impl DispatchOfferIdOrNone for trips::Model {
    async fn dispatch_offer_id_or_none(
        &self,
        ctx: &AppContext,
    ) -> Result<Option<String>, StandardError> {
        dispatch_offers::Entity::find()
            .filter(dispatch_offers::Column::TripId.eq(&self.id))
            .filter(dispatch_offers::Column::Status.eq("accepted"))
            .order_by_desc(dispatch_offers::Column::CreatedAt)
            .one(&ctx.db)
            .await
            .map_err(database_error("load accepted offer"))
            .map(|offer| offer.map(|offer| offer.id))
    }
}

fn database_error(context: &str) -> impl Fn(sea_orm::DbErr) -> StandardError + '_ {
    move |error| StandardError::InternalServerError(format!("{context}: {error}"))
}
