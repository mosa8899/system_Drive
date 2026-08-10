//! Validation and time-window rules for subscription-plan administration.

use std::str::FromStr;

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;

use crate::controllers::error::StandardError;

pub(crate) const ACTIVE: &str = "active";
pub(crate) const DISABLED: &str = "disabled";

#[derive(Clone)]
pub(crate) struct SubscriptionPlanInput {
    pub(crate) code: String,
    pub(crate) gender: String,
    pub(crate) vehicle_type_id: String,
    pub(crate) duration: String,
    pub(crate) renewal_policy: String,
    pub(crate) currency: String,
    pub(crate) amount: String,
    pub(crate) effective_from: String,
    pub(crate) effective_to: Option<String>,
    pub(crate) reason: String,
}

pub(crate) fn validate_input(
    input: SubscriptionPlanInput,
) -> Result<SubscriptionPlanInput, StandardError> {
    let code = canonical_required(&input.code, "code")?;
    let vehicle_type_id = required(&input.vehicle_type_id, "vehicle_type_id")?;
    let reason = required(&input.reason, "reason")?;
    if !matches!(input.gender.as_str(), "male" | "female") {
        return Err(StandardError::BadRequest(
            "gender must be male or female".into(),
        ));
    }
    if !matches!(
        input.duration.as_str(),
        "monthly" | "semi_annual" | "annual"
    ) {
        return Err(StandardError::BadRequest(
            "unsupported subscription duration".into(),
        ));
    }
    if !matches!(input.renewal_policy.as_str(), "manual" | "automatic") {
        return Err(StandardError::BadRequest(
            "renewal_policy must be manual or automatic".into(),
        ));
    }
    let currency = canonical_currency(&input.currency)?;
    let amount = decimal_amount(&input.amount)?;
    let effective_from = parse_time(&input.effective_from, "price.effective_from")?;
    let effective_to = input
        .effective_to
        .as_deref()
        .map(|value| parse_time(value, "price.effective_to"))
        .transpose()?;
    if effective_to.is_some_and(|end| end <= effective_from) {
        return Err(StandardError::BadRequest(
            "price.effective_to must follow price.effective_from".into(),
        ));
    }
    Ok(SubscriptionPlanInput {
        code,
        gender: input.gender,
        vehicle_type_id,
        duration: input.duration,
        renewal_policy: input.renewal_policy,
        currency,
        amount,
        effective_from: effective_from.to_rfc3339(),
        effective_to: effective_to.map(|time| time.to_rfc3339()),
        reason,
    })
}

pub(crate) fn default_effective_from(value: Option<String>) -> String {
    value.unwrap_or_else(|| Utc::now().to_rfc3339())
}

pub(crate) fn parse_time(value: &str, field: &str) -> Result<DateTime<Utc>, StandardError> {
    DateTime::parse_from_rfc3339(value)
        .map(|time| time.with_timezone(&Utc))
        .map_err(|_| StandardError::BadRequest(format!("{field} must be RFC3339")))
}

pub(crate) fn price_is_current(
    effective_from: &str,
    effective_to: Option<&str>,
    now: DateTime<Utc>,
) -> bool {
    let Ok(start) = parse_time(effective_from, "effective_from") else {
        return false;
    };
    let end = effective_to.and_then(|value| parse_time(value, "effective_to").ok());
    start <= now && end.is_none_or(|value| value > now)
}

fn required(value: &str, field: &str) -> Result<String, StandardError> {
    let value = value.trim();
    if value.is_empty() {
        return invalid(&format!("{field} is required"));
    }
    Ok(value.to_owned())
}

fn canonical_required(value: &str, field: &str) -> Result<String, StandardError> {
    Ok(required(value, field)?.to_ascii_uppercase())
}

fn canonical_currency(value: &str) -> Result<String, StandardError> {
    let value = required(value, "price.currency")?.to_ascii_uppercase();
    if value.len() != 3
        || !value
            .bytes()
            .all(|character| character.is_ascii_uppercase())
    {
        return invalid("price.currency must be a three-letter ISO code");
    }
    Ok(value)
}

fn decimal_amount(value: &str) -> Result<String, StandardError> {
    let amount = Decimal::from_str(value)
        .map_err(|_| StandardError::BadRequest("price.amount must be a decimal string".into()))?;
    if amount.is_sign_negative() {
        return invalid("price.amount must not be negative");
    }
    Ok(amount.round_dp(3).to_string())
}

fn invalid(message: &str) -> Result<String, StandardError> {
    Err(StandardError::BadRequest(message.into()))
}

#[cfg(test)]
mod tests {
    use super::{default_effective_from, validate_input, SubscriptionPlanInput};

    #[test]
    fn accepts_canonical_catalog_values_and_decimal_money() {
        let input = validate_input(SubscriptionPlanInput {
            code: " sedan monthly ".into(),
            gender: "female".into(),
            vehicle_type_id: "vehicle-1".into(),
            duration: "monthly".into(),
            renewal_policy: "manual".into(),
            currency: "lyd".into(),
            amount: "12.3456".into(),
            effective_from: default_effective_from(None),
            effective_to: None,
            reason: " launch ".into(),
        })
        .expect("valid plan");
        assert_eq!(input.code, "SEDAN MONTHLY");
        assert_eq!(input.currency, "LYD");
        assert_eq!(input.amount, "12.346");
    }
}
