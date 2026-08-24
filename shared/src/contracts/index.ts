// Shared API + auth DTO contracts — docs/contracts.md §4, §5.1.
// Wire DTOs use exact names from the contract; keep field shapes identical
// to the backend Rust DTOs. Only auth + envelope contracts are exported in
// phase 1; other modules land with their implementation phases.

import type { CatalogRecordState, ConversationState, DriverKycDocumentType, Gender, Role, SubscriptionDuration } from '../enums';
import type { ApiErrorPayloadDTO } from '../errors';
import type { GeoPointDTO } from './trips';

export * from './trips';
export * from './operational_support_file_notification_contracts';
export { GeoPointDTO };

export interface ApiSuccessEnvelopeDTO<T = unknown> {
  data: T;
  request_id: string;
}

export type ApiErrorEnvelopeDTO = ApiErrorPayloadDTO;

export interface PagedListResponseDTO<T> {
  items: T[];
  page: number;
  page_size: number;
  total_items: number;
  total_pages: number;
}

export interface WsEventEnvelopeDTO<T = unknown> {
  type: string;
  event_id: string;
  sent_at: string;
  correlation_id?: string;
  trip_id?: string;
  driver_id?: string;
  ticket_id?: string;
  payload: T;
}

export interface AuthSessionDTO {
  user_id: string;
  role: Role;
  gender: Gender;
  token_version: number;
  permissions_mask: number;
}

export interface AuthTokenPairDTO {
  access_token: string;
  refresh_token: string;
  token_type: string;
  expires_in: number;
  session: AuthSessionDTO;
}

export interface AuthRegisterCustomerRequestDTO {
  email: string;
  phone: string;
  gender: Gender;
  password: string;
  password_confirm: string;
  full_name?: string;
}

export interface AuthRegisterDriverRequestDTO {
  full_name: string;
  birth_date: string;
  gender: Gender;
  primary_phone: string;
  primary_phone_network: string;
  secondary_phone: string;
  secondary_phone_network: string;
  vehicle_type_id: string;
  vehicle_plate_number: string;
  vehicle_brand: string;
  vehicle_model: string;
  vehicle_color: string;
  password: string;
  password_confirm: string;
  email: string;
}

export interface AuthLoginRequestDTO {
  identifier: string;
  password: string;
}

export interface AuthRefreshRequestDTO {
  refresh_token: string;
}

export interface AuthLogoutRequestDTO {
  refresh_token: string;
}

export interface AuthPasswordResetRequestDTO {
  email: string;
}

export interface AuthPasswordResetConfirmRequestDTO {
    token: string;
    password: string;
    password_confirm: string;
}

export interface DriverProfileDTO {
  id: string;
  user_id: string;
  full_name: string;
  email: string;
  gender: Gender;
  birth_date: string;
  primary_phone: string;
  primary_phone_network: string;
  secondary_phone: string;
  secondary_phone_network: string;
  vehicle_type_id: string;
  vehicle_plate_number: string;
  vehicle_brand: string;
  vehicle_model: string;
  vehicle_color: string;
  driver_state: string;
  kyc_state: string;
  final_approved_at?: string;
}

export interface DriverProfileUpdateRequestDTO {
  full_name?: string;
  primary_phone?: string;
  primary_phone_network?: string;
  secondary_phone?: string;
  secondary_phone_network?: string;
}

export interface DriverDocumentUploadRequestDTO {
  document_type: DriverKycDocumentType;
  file_ref: string;
  issued_at?: string;
  expires_at?: string;
}

export interface DriverDocumentDTO {
  id: string;
  driver_id: string;
  document_type: DriverKycDocumentType;
  file_ref: string;
  status: string;
  issued_at?: string;
  expires_at?: string;
  rejection_reason?: string;
  created_at: string;
  updated_at: string;
}

export interface DriverKycSubmitRequestDTO {}

export interface AdminKycDecisionRequestDTO {
  reason: string;
}

export interface TripConversationDTO {
  id: string;
  trip_id: string;
  state: ConversationState;
  frozen_at?: string;
  retention_until?: string;
  created_at: string;
  updated_at: string;
}

export interface TripMessageCreateRequestDTO {
  body: string;
  client_message_id: string;
  parent_message_id?: string;
}

export interface TripMessageDTO {
  message_id: string;
  client_message_id?: string;
  trip_id: string;
  sequence_number: number;
  sender_id: string;
  sender_role: Role;
  body: string;
  sent_at: string;
  delivered_at?: string;
  read_at?: string;
}

export interface TripConversationReadResponseDTO {
  conversation: TripConversationDTO;
  messages: TripMessageDTO[];
}

export interface TripMessageSendEventDTO {
  trip_id: string;
  client_message_id: string;
  body: string;
}

export interface TripMessageCreatedEventDTO {
  message: TripMessageDTO;
}

export interface AdminSettingsPatchRequestDTO {
  key: string;
  value_json: unknown;
  value_type: string;
  is_secret: boolean;
  reason: string;
}

export interface AdminSettingsItemDTO {
  key: string;
  value_type: string;
  is_secret: boolean;
  masked_value: string;
  fingerprint?: string;
  updated_at: string;
  updated_by_admin_id?: string;
}

export interface AdminBreakPolicyDTO {
  id: string;
  break_kind: string;
  default_duration_minutes: number;
  max_duration_minutes: number;
  max_daily_count: number;
  status: string;
  created_by_admin_id?: string;
  updated_by_admin_id?: string;
  reason?: string;
  created_at: string;
  updated_at: string;
  disabled_at?: string;
}

export interface AdminBreakPolicyUpsertRequestDTO {
  break_kind: string;
  default_duration_minutes: number;
  max_duration_minutes: number;
  max_daily_count: number;
  reason: string;
}

export interface AdminBreakPolicyDisableRequestDTO {
  reason: string;
}

export interface CustomerTripEstimateRequestDTO {
  pickup: GeoPointDTO;
  dropoff: GeoPointDTO;
  vehicle_type_id: string;
  payment_method?: string;
  client_request_id?: string;
}

export interface CustomerTripEstimateResponseDTO {
  estimate_id: string;
  vehicle_type_id: string;
  gender: Gender;
  pickup_h3_cell_8: string;
  quoted_currency: string;
  quoted_base_fare: string;
  quoted_total_fare: string;
  estimated_distance_km: string;
  estimated_duration_min: string;
  routing_source: 'fallback_geodesic';
  routing_confidence: 'low';
  expires_at: string;
}

export interface AdminPricingCardUpsertRequestDTO {
  gender: Gender;
  base_fare: string;
  per_km: string;
  per_minute: string;
  min_fare: string;
  waiting_grace_minutes: number;
  waiting_per_minute_fare: string;
  currency: string;
  valid_from?: string;
}

export interface AdminVehicleTypeUpsertRequestDTO {
  code: string;
  title: string;
  sort_order: number;
  pricing_cards: AdminPricingCardUpsertRequestDTO[];
  reason: string;
  generate_default_plans?: boolean;
}

export interface AdminPromotionUpsertRequestDTO {
  code: string;
  title: string;
  starts_at: string;
  ends_at: string;
  discount_type: 'percentage' | 'fixed_amount';
  discount_value: string;
  currency?: string;
  vehicle_type_id?: string;
  gender?: Gender;
  reason: string;
}

export interface SubscriptionPlanPriceDTO {
  id: string;
  currency: string;
  amount: string;
  status: CatalogRecordState;
  effective_from: string;
  effective_to?: string;
  reason: string;
}

export interface DriverSubscriptionPlanDTO {
  id: string;
  code: string;
  gender: Gender;
  vehicle_type_id: string;
  duration: SubscriptionDuration;
  renewal_policy: 'manual' | 'automatic';
  price: SubscriptionPlanPriceDTO;
}

export interface AdminSubscriptionPlanDTO extends DriverSubscriptionPlanDTO {
  status: CatalogRecordState;
  created_at: string;
  updated_at: string;
}

export interface AdminSubscriptionPlanPriceUpsertDTO {
  currency: string;
  amount: string;
  effective_from?: string;
  effective_to?: string;
}

export interface AdminSubscriptionPlanUpsertRequestDTO {
  code: string;
  gender: Gender;
  vehicle_type_id: string;
  duration: SubscriptionDuration;
  renewal_policy: 'manual' | 'automatic';
  price: AdminSubscriptionPlanPriceUpsertDTO;
  reason: string;
}

export interface AdminSubscriptionPlanDisableRequestDTO {
  reason: string;
}

export interface DriverSubscriptionActiveDTO {
  id?: string;
  plan_id?: string;
  subscription_state: string;
  starts_at?: string;
  ends_at?: string;
  grace_until?: string;
  checkout_currency?: string;
  checkout_amount?: string;
  created_at: string;
  updated_at: string;
}

export interface DriverSubscriptionExemptionDTO {
  id: string;
  driver_id: string;
  admin_id: string;
  reason: string;
  starts_at: string;
  expires_at?: string;
  status: string;
  created_at: string;
}

export interface DriverSubscriptionDiscountDTO {
  id: string;
  driver_id?: string;
  gender?: Gender;
  vehicle_type_id?: string;
  plan_id?: string;
  admin_id: string;
  discount_type: string;
  discount_value: string;
  reason: string;
  starts_at: string;
  expires_at?: string;
  status: string;
  created_at: string;
}

export interface AdminSubscriptionDayCreditGrantRequestDTO {
  trip_id?: string;
  days_credited: number;
  reason: string;
}

export interface PaymentHandshakeStatusDTO {
  trip_id: string;
  settlement_method: string;
  payment_state: string;
  customer_answer?: string;
  driver_answer?: string;
  dispute_ticket_id?: string;
  updated_at: string;
}

export interface AdminDisputeTicketDTO {
  id: string;
  trip_id: string;
  payment_id?: string;
  status: string;
  opened_by_user_id: string;
  assigned_admin_id?: string;
  resolution_code?: string;
  resolution_notes?: string;
  created_at: string;
  closed_at?: string;
}

export interface AdminDirectPaymentDTO {
  id: string;
  trip_id: string;
  settlement_method: string;
  payment_state: string;
  customer_answer?: string;
  driver_answer?: string;
  external_ref_id?: string;
  proof_image_ref?: string;
  dispute_ticket_id?: string;
  commission_rate: string;
  platform_collected_amount: string;
  created_at: string;
  updated_at: string;
}

export interface AdminDisputeDecisionRequestDTO {
  status: 'resolved_driver_favor' | 'resolved_customer_favor' | 'dismissed';
  resolution_code: string;
  resolution_notes: string;
}

export interface AdminCustomerViolationDTO {
  id: string;
  user_id: string;
  trip_id?: string;
  points: number;
  reason_code: string;
  admin_id: string;
  created_at: string;
}

export interface AdminCustomerViolationIncrementRequestDTO {
  trip_id?: string;
  points: number;
  reason_code: string;
}

export interface AdminCustomerSuspensionRequestDTO {
  reason: string;
}

export interface AdminCustomerReactivationRequestDTO {
  reason: string;
}

export interface AdminViolationPointsResetRequestDTO {
  reason: string;
}
