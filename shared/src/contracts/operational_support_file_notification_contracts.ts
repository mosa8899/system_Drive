// Operational customer/driver contracts — docs/contracts.md §4–§6.
// This file owns support, panic, rating, upload, device, and driver-operation
// DTOs only. It deliberately contains types, never transport logic.

import type {
  BreakKind,
  DriverPresenceState,
  DriverVehicleChangeRequestState,
  FileObjectKind,
  FileRetentionClass,
  FileScanState,
  PanicState,
  Role,
  SupportTicketState,
} from '../enums';

export interface DriverStatusDTO {
  driver_id: string;
  driver_state: DriverPresenceState;
  kyc_state: string;
  subscription_state: string;
  active_h3_cell_8?: string;
  queue_key?: string;
  heartbeat_at?: string;
  break_state: string;
  break_kind?: BreakKind;
}

export interface DriverStatusUpdateRequestDTO {
  status: 'offline' | 'online_idle' | 'on_break';
  break_kind?: BreakKind;
  note?: string;
}

export interface CustomerTripLocationRelayRequestDTO {
  lat: number;
  lng: number;
  accuracy_m?: number;
  recorded_at: string;
  client_request_id: string;
}

export interface CustomerTripRatingCreateRequestDTO {
  rating: number;
  comment?: string;
}

export interface CustomerRiderInfoConsentRequestDTO {
  consent: boolean;
  client_request_id: string;
}

export interface CustomerPanicCreateRequestDTO {
  lat: number;
  lng: number;
  accuracy_m?: number;
  trip_id?: string;
  source: string;
}

export interface DriverPanicCreateRequestDTO extends CustomerPanicCreateRequestDTO {}

export interface PanicIncidentDTO {
  id: string;
  trip_id?: string;
  actor_user_id: string;
  actor_role: Role;
  state: PanicState;
  lat: number;
  lng: number;
  accuracy_m?: number;
  created_at: string;
  acknowledged_at?: string;
  resolved_at?: string;
}

export interface CustomerSupportTicketCreateRequestDTO {
  subject: string;
  category: string;
  priority: string;
  body: string;
  trip_id?: string;
  client_request_id?: string;
}

export interface DriverSupportTicketCreateRequestDTO extends CustomerSupportTicketCreateRequestDTO {}

export interface SupportTicketDTO {
  id: string;
  state: SupportTicketState;
  subject: string;
  category: string;
  priority: string;
  created_by_user_id: string;
  trip_id?: string;
  dispute_ticket_id?: string;
  assigned_agent_id?: string;
  created_at: string;
  updated_at: string;
  resolved_at?: string;
  closed_at?: string;
}

export interface SupportTicketMessageCreateRequestDTO {
  body: string;
  client_message_id: string;
  parent_message_id?: string;
}

export interface SupportTicketMessageDTO {
  message_id: string;
  ticket_id: string;
  sequence_number: number;
  sender_user_id: string;
  sender_role: Role;
  body: string;
  sent_at: string;
  created_at: string;
  client_message_id?: string;
  parent_message_id?: string;
}

export interface DriverVehicleChangeRequestCreateRequestDTO {
  requested_vehicle_type_id: string;
  reason: string;
  note?: string;
}

export interface DriverVehicleChangeRequestDTO {
  id: string;
  driver_id: string;
  requested_vehicle_type_id: string;
  status: DriverVehicleChangeRequestState;
  reason: string;
  review_notes?: string;
  reviewed_by_admin_id?: string;
  created_at: string;
  updated_at: string;
}

export interface FileObjectDTO {
  file_ref: string;
  kind: FileObjectKind;
  owner_user_id?: string;
  context_type: string;
  context_id?: string;
  mime_type: string;
  size_bytes: number;
  sha256: string;
  scan_state: FileScanState;
  retention_class: FileRetentionClass;
  created_at: string;
  expires_at?: string;
}

export interface FileUploadCreateRequestDTO {
  kind: FileObjectKind;
  mime_type: string;
  size_bytes: number;
  sha256: string;
  context_type: string;
  context_id?: string;
}

export interface FileUploadIntentResponseDTO {
  file: FileObjectDTO;
  upload_url: string;
  upload_headers: Record<string, string>;
  upload_expires_at: string;
}

export interface FileSignedAccessRequestDTO {
  purpose: string;
  expires_in_seconds?: number;
}

export interface FileSignedAccessResponseDTO {
  file_ref: string;
  signed_url: string;
  expires_at: string;
}

export interface PushDeviceRegistrationRequestDTO {
  platform: string;
  provider: string;
  device_token: string;
  locale: string;
  device_name?: string;
  app_version?: string;
}

export interface PushDeviceDTO {
  id: string;
  user_id: string;
  platform: string;
  provider: string;
  token_hash: string;
  enabled: boolean;
  last_seen_at?: string;
  created_at: string;
}
