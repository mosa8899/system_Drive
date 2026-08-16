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
