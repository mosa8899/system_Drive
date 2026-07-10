// Shared API + auth DTO contracts — docs/contracts.md §4, §5.1.
// Wire DTOs use exact names from the contract; keep field shapes identical
// to the backend Rust DTOs. Only auth + envelope contracts are exported in
// phase 1; other modules land with their implementation phases.

import type { ConversationState, Role, Gender } from '../enums';
import type { ApiErrorPayloadDTO } from '../errors';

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
