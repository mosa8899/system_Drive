// Trip + dispatch DTOs — docs/contracts.md §4.1, §5.2, §5.3, §6.3.
// Mirrors the backend Rust DTOs exactly; no field invented outside the contract.

import type { Gender } from '../enums';

export interface GeoPointDTO {
  lat: number;
  lng: number;
  text?: string;
}

export interface CustomerTripCreateRequestDTO {
  pickup: GeoPointDTO;
  dropoff: GeoPointDTO;
  vehicle_type_id: string;
  payment_method: string;
  estimate_id: string;
  client_request_id: string;
  promo_code?: string;
}

export interface TripDTO {
  id: string;
  estimate_id: string;
  trip_state: string;
  customer_id: string;
  driver_id?: string;
  gender: Gender;
  vehicle_type_id: string;
  settlement_method: string;
  applied_promo_id?: string;
  quoted_discount_amount?: string;
  pickup_h3_cell_8: string;
  pickup: GeoPointDTO;
  dropoff: GeoPointDTO;
  quoted_currency: string;
  quoted_base_fare: string;
  quoted_total_fare: string;
  dispatch_ring: number;
  created_at: string;
  assigned_at?: string;
  started_at?: string;
  completed_at?: string;
  cancelled_at?: string;
}

export interface DriverActiveTripDTO {
  trip_id: string;
  trip_state: string;
  dispatch_offer_id?: string;
  driver_id: string;
  customer_id: string;
  pickup: GeoPointDTO;
  dropoff: GeoPointDTO;
  quoted_total_fare: string;
  quoted_currency: string;
}

export interface DispatchOfferDTO {
  id: string;
  trip_id: string;
  driver_id: string;
  queue_key: string;
  ring: number;
  status: string;
  expires_at: string;
  accepted_at?: string;
  declined_at?: string;
  timeout_at?: string;
  created_at: string;
}

export interface DriverDispatchOfferAcceptRequestDTO {
  client_request_id?: string;
}

export interface DriverDispatchOfferDeclineRequestDTO {
  client_request_id?: string;
}

export interface DispatchRideRequestEventDTO {
  trip_id: string;
  offer_id: string;
  queue_key: string;
  pickup: GeoPointDTO;
  dropoff: GeoPointDTO;
  eta_seconds: number;
  distance_km: string;
}

export interface DispatchTripAssignedEventDTO {
  trip_id: string;
  offer_id: string;
  driver_id: string;
}

export interface TripStatusChangedEventDTO {
  trip_id: string;
  trip_state: string;
  changed_at: string;
}

export interface TripCancelledEventDTO {
  trip_id: string;
  cancel_reason_code?: string;
  cancelled_at: string;
  cancelled_by_user_id?: string;
}

export interface ActiveTripDriverInfoDTO {
  driver_id: string;
  full_name: string;
  phone: string;
  vehicle_brand: string;
  vehicle_model: string;
  vehicle_color: string;
  vehicle_plate_number: string;
}

export interface CustomerActiveTripResponseDTO extends TripDTO {
  driver?: ActiveTripDriverInfoDTO;
}

export interface CustomerTripCancelRequestDTO {
  reason_code?: string;
  note?: string;
  client_request_id?: string;
}

export interface DriverTripArriveRequestDTO {
  client_request_id?: string;
}

export interface DriverTripStartRequestDTO {
  client_request_id?: string;
}

export interface DriverTripCompleteRequestDTO {
  client_request_id?: string;
}

export interface CustomerTripPaymentAnswerRequestDTO {
  answer: 'yes' | 'no';
  client_request_id: string;
  external_ref_id?: string;
  proof_image_ref?: string;
  note?: string;
}

export interface DriverTripPaymentAnswerRequestDTO {
  answer: 'yes' | 'no';
  client_request_id: string;
  note?: string;
}

export interface DriverLocationUpdateRequestDTO {
  lat: number;
  lng: number;
  accuracy_m: number;
  recorded_at: string;
  trip_id?: string;
  heading_deg?: number;
  speed_kph?: number;
  client_request_id?: string;
}

export interface DriverBatchLocationUpdateRequestDTO {
  samples: DriverLocationUpdateRequestDTO[];
  trip_id?: string;
  client_request_id?: string;
}

export interface DriverArrivedEventDTO {
  trip_id: string;
  arrived_at: string;
}

export interface DriverLocationBroadcastEventDTO {
  trip_id: string;
  driver_id: string;
  lat: number;
  lng: number;
  recorded_at: string;
  heading_deg?: number;
  speed_kph?: number;
}

export interface TripEtaEventDTO {
  trip_id: string;
  eta_seconds: number;
  distance_km: string;
  routing_source: string;
  routing_confidence: string;
}

export interface PaymentAwaitingCustomerAnswerEventDTO {
  trip_id: string;
  settlement_method: string;
  quoted_total_fare: string;
  quoted_currency: string;
  opened_at: string;
}

export interface PaymentAwaitingDriverConfirmationEventDTO {
  trip_id: string;
  settlement_method: string;
  quoted_total_fare: string;
  quoted_currency: string;
  answered_at: string;
}

export interface PaymentConfirmedEventDTO {
  trip_id: string;
  confirmed_at: string;
}

export interface PaymentDisputedEventDTO {
  trip_id: string;
  dispute_ticket_id: string;
  payment_state: string;
  opened_at: string;
}

export interface TripConversationFrozenEventDTO {
  trip_id: string;
  frozen_at: string;
  retention_until: string;
}
