// Canonical enums — mirrored from docs/contracts.md §2.
// These are the single source of truth for TypeScript surfaces; backend
// mirrors the same variants in Rust. Any new variant must land in
// contracts.md first.

export type Role =
  | 'customer'
  | 'driver'
  | 'analyst'
  | 'support_agent'
  | 'fleet_operator'
  | 'admin'
  | 'super_admin'
  | 'worker';

export type Gender = 'male' | 'female';

export type UserStatus = 'active' | 'suspended' | 'deleted';

export type DriverPresenceState =
  | 'offline'
  | 'online_idle'
  | 'dispatch_pending'
  | 'assigned'
  | 'on_break'
  | 'on_trip';

export type KycState =
  | 'documents_pending'
  | 'under_review'
  | 'rejected'
  | 'approved'
  | 'expired';

export type TripState =
  | 'requested'
  | 'matching'
  | 'driver_assigned'
  | 'arrived'
  | 'in_progress'
  | 'completed'
  | 'cancelled'
  | 'rated';

export type DispatchOfferState = 'pending' | 'accepted' | 'declined' | 'expired';

export type ConversationState =
  | 'not_created'
  | 'active'
  | 'frozen'
  | 'retained_for_dispute'
  | 'expired';

export type PaymentHandshakeState =
  | 'not_started'
  | 'pending_customer'
  | 'pending_driver_confirmation'
  | 'confirmed'
  | 'customer_denied'
  | 'driver_denied'
  | 'conflict_disputed'
  | 'disputed';

export type SubscriptionState =
  | 'pending_payment'
  | 'active'
  | 'grace_period'
  | 'expired'
  | 'cancelled'
  | 'overridden'
  | 'exempted'
  | 'discounted_checkout';

export type VehicleKycResetState =
  | 'none'
  | 'reset_required'
  | 'awaiting_driver_update'
  | 'under_review'
  | 'approved'
  | 'rejected';

export type DriverVehicleChangeRequestState = 'pending' | 'approved' | 'rejected';

export type DisputeState =
  | 'open'
  | 'assigned'
  | 'resolved_driver_favor'
  | 'resolved_customer_favor'
  | 'dismissed';

export type SupportTicketState =
  | 'open'
  | 'assigned'
  | 'waiting_customer'
  | 'resolved'
  | 'closed'
  | 'reopened';

export type PanicState = 'active' | 'acknowledged' | 'resolved';

export type BreakKind = 'prayer' | 'fuel' | 'lunch' | 'personal';

export type SubscriptionDuration = 'monthly' | 'semi_annual' | 'annual';

export type CatalogRecordState = 'active' | 'disabled';

export type DirectSettlementMethod = 'cash' | 'local_transfer' | 'onepay';

export type FileObjectKind =
  | 'driver_kyc_document'
  | 'payment_proof_image'
  | 'support_attachment'
  | 'panic_attachment'
  | 'admin_evidence';

export type DriverKycDocumentType =
  | 'national_id'
  | 'driver_license'
  | 'vehicle_registration'
  | 'vehicle_insurance'
  | 'vehicle_inspection'
  | 'criminal_record_certificate'
  | 'profile_photo'
  | 'vehicle_photo';

export type FileScanState = 'pending' | 'clean' | 'rejected' | 'quarantined';

export type FileRetentionClass =
  | 'kyc_7y'
  | 'financial_7y'
  | 'payment_proof_1y'
  | 'support_5y'
  | 'conversation_30d'
  | 'pending_purge';

export type ObjectStorageProvider = 's3_compatible' | 'local_dev';

export type BackgroundJobKind =
  | 'subscription_expiry'
  | 'subscription_grace_expiry'
  | 'subscription_day_credit_apply'
  | 'exemption_expiry'
  | 'discount_expiry'
  | 'dispatch_offer_timeout'
  | 'trip_auto_close'
  | 'support_auto_close'
  | 'heartbeat_stale_scan'
  | 'email_queue_delivery'
  | 'push_notification_delivery'
  | 'file_retention_purge'
  | 'sqlite_backup'
  | 'restore_verification'
  | 'wal_checkpoint'
  | 'routing_cache_refresh'
  | 'mypay_webhook_reconciliation';

export type BackgroundJobState =
  | 'queued'
  | 'leased'
  | 'succeeded'
  | 'retry_wait'
  | 'dead_letter'
  | 'cancelled';

export type NotificationChannel =
  | 'websocket'
  | 'push_fcm'
  | 'push_apns'
  | 'local_tauri'
  | 'email';

export type NotificationEventKind =
  | 'trip_assigned'
  | 'driver_arrived'
  | 'payment_action_required'
  | 'payment_disputed'
  | 'support_updated'
  | 'panic_updated'
  | 'subscription_expiring'
  | 'kyc_decision';

export type EmailTemplateKey =
  | 'auth_password_reset'
  | 'admin_invite'
  | 'driver_kyc_approved'
  | 'driver_kyc_rejected'
  | 'subscription_activated'
  | 'subscription_expiring'
  | 'subscription_expired'
  | 'payment_dispute_opened'
  | 'payment_dispute_resolved'
  | 'support_ticket_created'
  | 'support_ticket_updated'
  | 'panic_incident_created';

export type EmailLocale = 'ar_LY' | 'en';

export type RoutingProvider = 'osrm_self_hosted' | 'valhalla' | 'fallback_geodesic';
export type RoutingConfidence = 'high' | 'medium' | 'low';

export type ApiVersion = 'v1';

export type RestRateLimitScope =
  | 'auth_login'
  | 'auth_register'
  | 'auth_password_reset'
  | 'auth_refresh'
  | 'trip_mutation'
  | 'estimate'
  | 'file_upload'
  | 'admin_read'
  | 'admin_write'
  | 'general_user';

export type SecretVisibility = 'masked_only' | 'rotated';

export const ROLES: readonly Role[] = [
  'customer',
  'driver',
  'analyst',
  'support_agent',
  'fleet_operator',
  'admin',
  'super_admin',
  'worker',
] as const;

export function isRole(value: unknown): value is Role {
  return typeof value === 'string' && (ROLES as readonly string[]).includes(value);
}
