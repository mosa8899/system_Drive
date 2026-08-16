// Trip + dispatch fixtures — docs/contracts.md §12.5, §12.6, §12.9.
// Values are illustrative contract examples, not real trip data.

import type {
  CustomerTripCreateRequestDTO,
  DispatchRideRequestEventDTO,
  TripDTO,
} from '../contracts';

export const customerTripCreateRequestFixture: CustomerTripCreateRequestDTO = {
  pickup: { lat: 32.8872, lng: 13.1913, text: 'Tripoli Center' },
  dropoff: { lat: 32.8133, lng: 13.1655, text: 'Airport Road' },
  vehicle_type_id: 'veh_moto',
  payment_method: 'onepay',
  estimate_id: 'est_01',
  client_request_id: 'req_trip_create_01',
  promo_code: 'SUMMER10',
};

export const customerTripCreateResponseFixture: TripDTO = {
  id: 'trip_01',
  estimate_id: 'est_01',
  trip_state: 'matching',
  customer_id: 'usr_01',
  driver_id: undefined,
  gender: 'female',
  vehicle_type_id: 'veh_moto',
  settlement_method: 'onepay',
  applied_promo_id: 'promo_01',
  quoted_discount_amount: '2.000',
  pickup_h3_cell_8: '882b8d',
  pickup: { lat: 32.8872, lng: 13.1913, text: 'Tripoli Center' },
  dropoff: { lat: 32.8133, lng: 13.1655, text: 'Airport Road' },
  quoted_currency: 'LYD',
  quoted_base_fare: '10.000',
  quoted_total_fare: '12.500',
  dispatch_ring: 0,
  created_at: '2026-07-05T21:20:00Z',
  assigned_at: undefined,
  started_at: undefined,
  completed_at: undefined,
  cancelled_at: undefined,
};

export const dispatchRideRequestEventFixture: DispatchRideRequestEventDTO = {
  trip_id: 'trip_01',
  offer_id: 'offer_01',
  queue_key: '882b8d:female:veh_moto',
  pickup: { lat: 32.8872, lng: 13.1913, text: 'Tripoli Center' },
  dropoff: { lat: 32.8133, lng: 13.1655, text: 'Airport Road' },
  eta_seconds: 420,
  distance_km: '4.8',
};
