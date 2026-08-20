//! Response/request wire shapes for the admin exemptions / discounts /
//! vehicle-change-review controller. Kept in a dedicated module so the HTTP
//! handler file stays below the ~300-line ceiling mandated by the project
//! coding standards; field names mirror `shared/src/contracts` exactly.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Shared success envelope; `request_id` correlates server-side audit traces.
#[derive(Serialize)]
pub struct Envelope<T> {
    pub data: T,
    pub request_id: String,
}

/// Build a success envelope with a freshly-generated request id.
pub fn envelope<T>(data: T) -> Envelope<T> {
    Envelope {
        data,
        request_id: Uuid::new_v4().to_string(),
    }
}

#[derive(Deserialize)]
pub struct ExemptionGrantRequest {
    pub driver_id: String,
    pub reason: String,
    pub starts_at: String,
    #[serde(default)]
    pub expires_at: Option<String>,
}

#[derive(Deserialize)]
pub struct ExemptionRevokeRequest {
    pub reason: String,
}

#[derive(Serialize)]
pub struct ExemptionDto {
    pub id: String,
    pub driver_id: String,
    pub admin_id: String,
    pub reason: String,
    pub starts_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revoked_at: Option<String>,
    pub created_at: String,
}

impl From<crate::models::_entities::driver_subscription_exemptions::Model> for ExemptionDto {
    fn from(model: crate::models::_entities::driver_subscription_exemptions::Model) -> Self {
        Self {
            id: model.id,
            driver_id: model.driver_id,
            admin_id: model.admin_id,
            reason: model.reason,
            starts_at: model.starts_at,
            expires_at: model.expires_at,
            status: model.status,
            revoked_at: model.revoked_at,
            created_at: model.created_at,
        }
    }
}

#[derive(Deserialize)]
pub struct DiscountGrantRequest {
    #[serde(default)]
    pub driver_id: Option<String>,
    #[serde(default)]
    pub gender: Option<String>,
    #[serde(default)]
    pub vehicle_type_id: Option<String>,
    #[serde(default)]
    pub plan_id: Option<String>,
    pub discount_type: String,
    pub discount_value: String,
    pub reason: String,
    pub starts_at: String,
    #[serde(default)]
    pub expires_at: Option<String>,
}

#[derive(Deserialize)]
pub struct DiscountExpireRequest {
    pub reason: String,
}

#[derive(Serialize)]
pub struct DiscountDto {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub driver_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gender: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vehicle_type_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan_id: Option<String>,
    pub admin_id: String,
    pub discount_type: String,
    pub discount_value: String,
    pub reason: String,
    pub starts_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    pub status: String,
    pub created_at: String,
}

impl From<crate::models::_entities::driver_subscription_discount_grants::Model> for DiscountDto {
    fn from(model: crate::models::_entities::driver_subscription_discount_grants::Model) -> Self {
        Self {
            id: model.id,
            driver_id: model.driver_id,
            gender: model.gender,
            vehicle_type_id: model.vehicle_type_id,
            plan_id: model.plan_id,
            admin_id: model.admin_id,
            discount_type: model.discount_type,
            discount_value: model.discount_value,
            reason: model.reason,
            starts_at: model.starts_at,
            expires_at: model.expires_at,
            status: model.status,
            created_at: model.created_at,
        }
    }
}

#[derive(Deserialize)]
pub struct VehicleResetReviewRequest {
    pub status: String,
    pub reason: String,
    #[serde(default)]
    pub review_notes: Option<String>,
}

#[derive(Serialize)]
pub struct VehicleChangeRequestDto {
    pub id: String,
    pub driver_id: String,
    pub requested_vehicle_type_id: String,
    pub status: String,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review_notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reviewed_by_admin_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl From<crate::models::_entities::driver_vehicle_change_requests::Model>
    for VehicleChangeRequestDto
{
    fn from(model: crate::models::_entities::driver_vehicle_change_requests::Model) -> Self {
        Self {
            id: model.id,
            driver_id: model.driver_id,
            requested_vehicle_type_id: model.requested_vehicle_type_id,
            status: model.status,
            reason: model.reason,
            review_notes: model.review_notes,
            reviewed_by_admin_id: model.reviewed_by_admin_id,
            created_at: model.created_at,
            updated_at: model.updated_at,
        }
    }
}

#[derive(Serialize)]
pub struct VehicleHistoryDto {
    pub id: String,
    pub driver_id: String,
    pub old_vehicle_type_id: String,
    pub new_vehicle_type_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub admin_id: Option<String>,
    pub reason: String,
    pub effective_at: String,
    pub created_at: String,
}

impl From<crate::models::_entities::driver_vehicle_history::Model> for VehicleHistoryDto {
    fn from(model: crate::models::_entities::driver_vehicle_history::Model) -> Self {
        Self {
            id: model.id,
            driver_id: model.driver_id,
            old_vehicle_type_id: model.old_vehicle_type_id,
            new_vehicle_type_id: model.new_vehicle_type_id,
            admin_id: model.admin_id,
            reason: model.reason,
            effective_at: model.effective_at,
            created_at: model.created_at,
        }
    }
}
