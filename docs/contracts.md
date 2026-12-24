# الوثيقة المرجعية النهائية للمشروع

> **English overview:** [README.md](../README.md). This deep reference document is currently written in Arabic.


هذا الملف هو العقد التنفيذي الوحيد المعتمد لهذا المشروع. أي enum أو DTO أو endpoint أو event أو جدول أو انتقال FSM أو صلاحية إدارية أو قاعدة تشغيلية غير مذكورة هنا غير معتمدة للتنفيذ. لا يُسمح باشتقاق سلوك محلي من الواجهة أو من التخطيط السابق خارج هذه الوثيقة، ولا يجوز لأي ملف آخر أن يضيف تعريفًا حاكمًا بديلًا.

## 1) الثوابت المعمارية

المنصة منصة نقل محلية متعددة الواجهات. الخلفية `Rust + Loco.rs + SeaORM + SQLite WAL`. الواجهة `Tauri 2.x + React 18 + TypeScript + Vite`. المصادقة `JWT + Argon2id`. لا توجد حيازة أموال لدى المنصة لثمن الرحلات. الدفع المباشر بين العميل والسائق فقط، بينما `MyPay` مخصص لاشتراكات السائقين فقط. أي شرح لاحق في `docs/architecture.md` يجب أن يطابق هذه الحقيقة الحاكمة ولا يوسّعها.

`RAM` تستخدم كطبقة runtime سريعة لحالة الرحلات والمطابقة والاتصال، لكن الحقيقة الدائمة هي `SQLite`. عند التعارض، يفوز التخزين الدائم ويعاد بناء `RAM`.

تدوير refresh token يتم باستبدال السجل الحالي بسجل جديد مرتبط بـ `replaced_by_token_id`. أما `token_version` فيستخدم فقط للإبطال الشامل للجلسات.

أي تكامل `MyPay` يبقى blocked حتى تُثبت payloads والـ webhook signature من مزود الخدمة. لا يوجد timeline موثق من MyPay داخل مصدر المشروع الحالي؛ لذلك تبقى إيرادات الاشتراك المدفوعة خلف feature flag معطلة حتى يصل عقد المزود. التشغيل غير المدفوع عبر الإعفاءات والحملات مسموح لأنه لا يحتاج MyPay. هذه هي مخرجات المرحلة الأولى من ضبط الثوابت، وأي تعريف حاكم جديد يجب أن يدخل هنا قبل أن يُشرح في أي ملف آخر.

القيم في هذا القسم والقسم التالي مغلقة. إذا احتاج المشروع حالة أو نوعًا أو سياسة جديدة، يجب إضافتها هنا أولًا ثم تُشرح آثارها في السرد المعماري بعد ذلك.

## 2) القيم المشتركة Canonical Enums

### 2.1 الأدوار

`Role = customer | driver | analyst | support_agent | fleet_operator | admin | super_admin | worker`

`worker` هو هوية خدمة داخلية غير بشرية، ولا يجب أن ينشأ عبر مسارات التسجيل العامة.

### 2.2 الجنس

`Gender = male | female`

### 2.3 حالة المستخدم

`UserStatus = active | suspended | deleted`

### 2.4 حالة السائق

`DriverPresenceState = offline | online_idle | dispatch_pending | assigned | on_break | on_trip`

### 2.5 حالة KYC

`KycState = documents_pending | under_review | rejected | approved | expired`

### 2.6 حالة الرحلة

`TripState = requested | matching | driver_assigned | arrived | in_progress | completed | cancelled | rated`

### 2.7 حالة عرض الإسناد

`DispatchOfferState = pending | accepted | declined | expired`

### 2.8 حالة محادثة الرحلة

`ConversationState = not_created | active | frozen | retained_for_dispute | expired`

`expired` هو الخروج النهائي بعد انتهاء retention سواء وُجد نزاع أم لا.

### 2.9 حالة الدفع المباشر

`PaymentHandshakeState = not_started | pending_customer | pending_driver_confirmation | confirmed | customer_denied | driver_denied | conflict_disputed | disputed`

`customer_denied` و`driver_denied` حالتان انتقاليتان لأغراض التدقيق قبل فتح النزاع.
`disputed` و`conflict_disputed` حالتان نهائيتان في payment handshake؛ الحسم النهائي يسجل في `dispute_tickets.status` و`resolution_code` ولا يُعاد تدوير handshake بعد الإغلاق.

### 2.10 حالة الاشتراك

`SubscriptionState = pending_payment | active | grace_period | expired | cancelled | overridden | exempted | discounted_checkout`

`discounted_checkout` حالة عرض checkout مؤقتة، وإذا انتهت جلسة checkout تعود إلى `pending_payment`.
`grace_period` يمكن أن ينتقل إلى `active` عند renewal ناجح، ويمكن أن ينتقل إلى `exempted` عند منح إعفاء إداري خلال فترة السماح.
`expired` ليس سجلًا قابلًا لإعادة التنشيط؛ أي renewal بعده ينشئ سجل اشتراك جديدًا بحالة `pending_payment` بينما يبقى السجل القديم immutable.
`exempted` قد ينتج من `SYSTEM_PROMO` أو من إعفاء إداري مباشر قبل أول checkout.
عند إنشاء أول سجل اشتراك لسائق جديد ضمن حملة `SYSTEM_PROMO`، قد يُmaterialize السجل مباشرة بحالة `exempted` دون المرور بحالة `active`.

### 2.11 حالة تغيير المركبة / KYC

`VehicleKycResetState = none | reset_required | awaiting_driver_update | under_review | approved | rejected`

### 2.11.1 حالة طلب تغيير المركبة

`DriverVehicleChangeRequestState = pending | approved | rejected`

`pending` يعني أن الطلب في انتظار مراجعة الإدارة. `approved` يعني أن طلب السائق قُبل وأنه يجب إدخال ملف المركبة/KYC في مسار reset. `rejected` يعني أن الطلب رُفض ولا يغيّر حالة المركبة أو KYC.

### 2.12 حالة النزاع

`DisputeState = open | assigned | resolved_driver_favor | resolved_customer_favor | dismissed`

### 2.13 حالة تذكرة الدعم

`SupportTicketState = open | assigned | waiting_customer | resolved | closed | reopened`

### 2.14 حالة الطوارئ

`PanicState = active | acknowledged | resolved`

### 2.15 نوع الاستراحة

`BreakKind = prayer | fuel | lunch | personal`

### 2.16 مدة الاشتراك

`SubscriptionDuration = monthly | semi_annual | annual`

### 2.17 حالة خطة الاشتراك والسعر

`CatalogRecordState = active | disabled`

### 2.18 طريقة التسوية المباشرة

`DirectSettlementMethod = cash | local_transfer | onepay`

### 2.19 نوع مطابقة السائق

`DriverClassification = gender + vehicle_type_id`

### 2.20 مفتاح الطابور

`QueueKey = h3_cell_8 + gender + vehicle_type_id`

### 2.21 تخزين الملفات

`FileObjectKind = driver_kyc_document | payment_proof_image | support_attachment | panic_attachment | admin_evidence`

`FileScanState = pending | clean | rejected | quarantined`

`FileRetentionClass = kyc_7y | financial_7y | payment_proof_1y | support_5y | conversation_30d | pending_purge`

`ObjectStorageProvider = s3_compatible | local_dev`

`object_store` في الإنتاج يستخدم S3-compatible API، و`MinIO` هو ملف التشغيل self-hosted الافتراضي. لا يجوز تخزين ملفات KYC أو صور الإثبات في SQLite أو في public filesystem path.

### 2.22 الوظائف الخلفية

`BackgroundJobKind = subscription_expiry | subscription_grace_expiry | subscription_day_credit_apply | exemption_expiry | discount_expiry | dispatch_offer_timeout | trip_auto_close | support_auto_close | heartbeat_stale_scan | email_queue_delivery | push_notification_delivery | file_retention_purge | sqlite_backup | restore_verification | wal_checkpoint | routing_cache_refresh | mypay_webhook_reconciliation`

`BackgroundJobState = queued | leased | succeeded | retry_wait | dead_letter | cancelled`

### 2.23 التنبيهات والبريد

`NotificationChannel = websocket | push_fcm | push_apns | local_tauri | email`

`NotificationEventKind = trip_assigned | driver_arrived | payment_action_required | payment_disputed | support_updated | panic_updated | subscription_expiring | kyc_decision`

`EmailTemplateKey = auth_password_reset | admin_invite | driver_kyc_approved | driver_kyc_rejected | subscription_activated | subscription_expiring | subscription_expired | payment_dispute_opened | payment_dispute_resolved | support_ticket_created | support_ticket_updated | panic_incident_created`

`EmailLocale = ar_LY | en`

### 2.24 التوجيه

`RoutingProvider = osrm_self_hosted | valhalla | fallback_geodesic`

`RoutingConfidence = high | medium | low`

### 2.25 حدود REST والإصدارات

`ApiVersion = v1`

`RestRateLimitScope = auth_login | auth_register | auth_password_reset | auth_refresh | trip_mutation | estimate | file_upload | admin_read | admin_write | general_user`

`SecretVisibility = masked_only | rotated`

## 3) الصلاحيات الإدارية وbitmask

الصلاحيات الإدارية ثابتة ومقفلة. `super_admin` يملك القناع الكامل `32767` لأن عدد الصلاحيات 15.

| permission | bit value |
| --- | ---: |
| `VIEW_ANALYTICS` | 1 |
| `EXPORT_REPORTS` | 2 |
| `MANAGE_CUSTOMERS` | 4 |
| `MANAGE_DRIVERS` | 8 |
| `VERIFY_DRIVERS` | 16 |
| `MANAGE_SETTINGS` | 32 |
| `MANAGE_DISPUTES` | 64 |
| `MANAGE_VEHICLE_TYPES` | 128 |
| `MANAGE_SUBSCRIPTION_PLANS` | 256 |
| `MANAGE_EXEMPTIONS` | 512 |
| `MANAGE_SUBSCRIPTION_DISCOUNTS` | 1024 |
| `MANAGE_DRIVER_VEHICLE_CHANGES` | 2048 |
| `MANAGE_PROMOTIONS` | 4096 |
| `MANAGE_SUPPORT` | 8192 |
| `MANAGE_EMERGENCIES` | 16384 |

## 4) DTO Naming Contract

النمط الإلزامي هو `DomainActionNounRequestDTO` و`DomainActionNounResponseDTO` و`DomainItemDTO` و`DomainListResponseDTO` و`WsEventEnvelopeDTO`. الأسماء التالية معتمدة:

| module | canonical DTO names |
| --- | --- |
| auth | `AuthRegisterCustomerRequestDTO`, `AuthRegisterDriverRequestDTO`, `AuthLoginRequestDTO`, `AuthRefreshRequestDTO`, `AuthLogoutRequestDTO`, `AuthPasswordResetRequestDTO`, `AuthPasswordResetConfirmRequestDTO`, `AuthSessionDTO`, `AuthTokenPairDTO` |
| customer trips | `CustomerTripEstimateRequestDTO`, `CustomerTripEstimateResponseDTO`, `CustomerTripCreateRequestDTO`, `CustomerActiveTripResponseDTO`, `CustomerTripCancelRequestDTO`, `CustomerTripLocationRelayRequestDTO`, `CustomerTripPaymentAnswerRequestDTO`, `CustomerTripRatingCreateRequestDTO`, `CustomerPanicCreateRequestDTO`, `CustomerRiderInfoConsentRequestDTO`, `CustomerSupportTicketCreateRequestDTO`, `RoutingEstimateDTO` |
| trip conversation | `TripConversationDTO`, `TripMessageCreateRequestDTO`, `TripMessageDTO`, `TripConversationReadResponseDTO` |
| support | `SupportTicketMessageCreateRequestDTO`, `SupportTicketMessageDTO` |
| payment | `PaymentHandshakeStatusDTO`, `AdminDisputeTicketDTO`, `AdminDirectPaymentDTO` |
| core domain | `TripDTO`, `DriverStatusDTO`, `DriverActiveTripDTO`, `PanicIncidentDTO`, `SupportTicketDTO`, `DispatchOfferDTO` |
| driver | `DriverProfileDTO`, `DriverProfileUpdateRequestDTO`, `DriverDocumentUploadRequestDTO`, `DriverDocumentDTO`, `DriverKycSubmitRequestDTO`, `DriverStatusUpdateRequestDTO`, `DriverLocationUpdateRequestDTO`, `DriverBatchLocationUpdateRequestDTO`, `DriverDispatchOfferDTO`, `DriverDispatchOfferAcceptRequestDTO`, `DriverDispatchOfferDeclineRequestDTO`, `DriverTripArriveRequestDTO`, `DriverTripStartRequestDTO`, `DriverTripCompleteRequestDTO`, `DriverTripPaymentAnswerRequestDTO`, `DriverPanicCreateRequestDTO`, `DriverVehicleChangeRequestCreateRequestDTO`, `DriverVehicleChangeRequestDTO`, `DriverSupportTicketCreateRequestDTO` |
| subscription | `DriverSubscriptionPlanDTO`, `DriverSubscriptionCheckoutRequestDTO`, `DriverSubscriptionCheckoutResponseDTO`, `DriverSubscriptionActiveDTO`, `DriverSubscriptionExemptionDTO`, `DriverSubscriptionDiscountDTO`, `MyPayWebhookSubscriptionActivationDTO` |
| admin | `AdminAnalyticsOverviewDTO`, `AdminAnalyticsExportRequestDTO`, `AdminSettingsPatchRequestDTO`, `AdminSettingsItemDTO`, `AdminBreakPolicyDTO`, `AdminBreakPolicyUpsertRequestDTO`, `AdminBreakPolicyDisableRequestDTO`, `AdminKycDecisionRequestDTO`, `AdminDisputeDecisionRequestDTO`, `AdminVehicleTypeUpsertRequestDTO`, `AdminSubscriptionPlanUpsertRequestDTO`, `AdminDriverExemptionGrantRequestDTO`, `AdminSubscriptionDiscountGrantRequestDTO`, `AdminVehicleKycResetRequestDTO`, `AdminPromotionUpsertRequestDTO`, `AdminSupportTicketDecisionRequestDTO`, `AdminEmergencyDecisionRequestDTO`, `AdminH3QueueControlRequestDTO`, `AdminAuditLogEntryDTO`, `AdminCustomerViolationDTO`, `AdminCustomerViolationIncrementRequestDTO`, `AdminCustomerSuspensionRequestDTO`, `AdminCustomerReactivationRequestDTO`, `AdminViolationPointsResetRequestDTO`, `AdminSubscriptionDayCreditGrantRequestDTO`, `EmailTemplateDTO` |
| files | `FileObjectDTO`, `FileUploadCreateRequestDTO`, `FileUploadIntentResponseDTO`, `FileSignedAccessRequestDTO`, `FileSignedAccessResponseDTO` |
| notifications | `PushDeviceRegistrationRequestDTO`, `PushDeviceDTO`, `NotificationOutboxDTO` |
| websocket payloads | `DispatchOfferDecisionEventDTO`, `DriverLocationEventDTO`, `DriverHeartbeatEventDTO`, `DriverStatusEventDTO`, `TripCancelEventDTO`, `TripMessageSendEventDTO`, `SupportTypingEventDTO`, `DispatchRideRequestEventDTO`, `DispatchTripAssignedEventDTO`, `TripStatusChangedEventDTO`, `TripCancelledEventDTO`, `DriverLocationBroadcastEventDTO`, `DriverArrivedEventDTO`, `TripEtaEventDTO`, `TripMessageCreatedEventDTO`, `TripMessageDeliveredEventDTO`, `TripConversationFrozenEventDTO`, `PaymentAwaitingCustomerAnswerEventDTO`, `PaymentAwaitingDriverConfirmationEventDTO`, `PaymentConfirmedEventDTO`, `PaymentDisputedEventDTO`, `DirectP2PDriverCredentialsVisibleEventDTO`, `DirectP2PRiderInfoConsentChangedEventDTO`, `PanicActivatedEventDTO`, `PanicResolvedEventDTO`, `SupportTicketCreatedEventDTO`, `SupportTicketUpdatedEventDTO`, `MonitorMetricsEventDTO`, `MonitorH3CellStatusEventDTO`, `MonitorDriverHeartbeatEventDTO`, `SettingsChangedEventDTO` |
| shared envelopes | `ApiSuccessEnvelopeDTO`, `ApiErrorEnvelopeDTO`, `PagedListResponseDTO`, `WsEventEnvelopeDTO` |

### 4.1 Shared payload fields

| DTO | required fields |
| --- | --- |
| `ApiSuccessEnvelopeDTO` | `data`, `request_id` |
| `ApiErrorEnvelopeDTO` | `error.code`, `error.message`, `error.fields?`, `error.retryable`, `error.request_id` |
| `PagedListResponseDTO` | `items`, `page`, `page_size`, `total_items`, `total_pages` |
| `AuthTokenPairDTO` | `access_token`, `refresh_token`, `token_type`, `expires_in`, `session` |
| `AuthSessionDTO` | `user_id`, `role`, `gender`, `token_version`, `permissions_mask` |
| `CustomerTripEstimateResponseDTO` | `estimate_id`, `vehicle_type_id`, `gender`, `pickup_h3_cell_8`, `quoted_currency`, `quoted_base_fare`, `quoted_total_fare`, `estimated_distance_km`, `estimated_duration_min`, `routing_source`, `routing_confidence`, `expires_at` |
| `TripDTO` | `id`, `estimate_id`, `trip_state`, `customer_id`, `driver_id?`, `gender`, `vehicle_type_id`, `settlement_method`, `applied_promo_id?`, `quoted_discount_amount?`, `pickup_h3_cell_8`, `pickup`, `dropoff`, `quoted_currency`, `quoted_base_fare`, `quoted_total_fare`, `dispatch_ring`, `created_at`, `assigned_at?`, `started_at?`, `completed_at?`, `cancelled_at?` |
| `CustomerActiveTripResponseDTO` | كل حقول `TripDTO`، ويُضاف إليها `driver?` (كائن يظهر فقط من `driver_assigned` فما بعد): `driver.driver_id`, `driver.full_name`, `driver.phone`, `driver.vehicle_brand`, `driver.vehicle_model`, `driver.vehicle_color`, `driver.vehicle_plate_number` |
| `DispatchOfferDTO` | `id`, `trip_id`, `driver_id`, `queue_key`, `ring`, `status`, `expires_at`, `accepted_at?`, `declined_at?`, `timeout_at?`, `created_at` |
| `DriverStatusDTO` | `driver_id`, `driver_state`, `kyc_state`, `subscription_state`, `active_h3_cell_8?`, `queue_key?`, `heartbeat_at?`, `break_state`, `break_kind?` |
| `DriverActiveTripDTO` | `trip_id`, `trip_state`, `dispatch_offer_id?`, `driver_id`, `customer_id`, `pickup`, `dropoff`, `quoted_total_fare`, `quoted_currency` |
| `TripMessageDTO` | `message_id`, `client_message_id?`, `trip_id`, `sequence_number`, `sender_id`, `sender_role`, `body`, `sent_at`, `delivered_at?`, `read_at?` |
| `DriverLocationUpdateRequestDTO` | `lat`, `lng`, `accuracy_m`, `recorded_at` (optional: `trip_id`, `heading_deg`, `speed_kph`, `client_request_id`) |
| `DispatchRideRequestEventDTO` | `trip_id`, `offer_id`, `queue_key`, `pickup`, `dropoff`, `eta_seconds`, `distance_km` |
| `PanicIncidentDTO` | `id`, `trip_id?`, `actor_user_id`, `actor_role`, `state`, `lat`, `lng`, `accuracy_m`, `created_at`, `acknowledged_at?`, `resolved_at?` |
| `SupportTicketDTO` | `id`, `state`, `subject`, `category`, `priority`, `created_by_user_id`, `trip_id?`, `dispute_ticket_id?`, `assigned_agent_id?`, `created_at`, `updated_at`, `resolved_at?`, `closed_at?` |
| `DriverSubscriptionCheckoutResponseDTO` | `checkout_session_id`, `token`, `payment_url`, `amount`, `currency`, `plan_id`, `plan_snapshot` |
| `MyPayWebhookSubscriptionActivationDTO` | `event_id`, `event_type`, `provider_session_id`, `provider_reference`, `driver_subscription_id`, `amount`, `currency`, `signature` |
| `AdminCustomerViolationDTO` | `id`, `user_id`, `trip_id?`, `points`, `reason_code`, `admin_id`, `created_at` |
| `AdminCustomerViolationIncrementRequestDTO` | `trip_id?`, `points`, `reason_code` |
| `AdminCustomerSuspensionRequestDTO` | `reason` |
| `AdminCustomerReactivationRequestDTO` | `reason` |
| `AdminViolationPointsResetRequestDTO` | `reason` |
| `AdminSubscriptionDayCreditGrantRequestDTO` | `trip_id?`, `days_credited`, `reason` |
| `AdminBreakPolicyDTO` | `id`, `break_kind`, `default_duration_minutes`, `max_duration_minutes`, `max_daily_count`, `status`, `created_by_admin_id?`, `updated_by_admin_id?`, `reason?`, `created_at`, `updated_at`, `disabled_at?` |
| `SupportTicketMessageDTO` | `message_id`, `ticket_id`, `sequence_number`, `sender_user_id`, `sender_role`, `body`, `sent_at`, `created_at`, `client_message_id?`, `parent_message_id?` |
| `DriverVehicleChangeRequestDTO` | `id`, `driver_id`, `requested_vehicle_type_id`, `status`, `reason`, `review_notes?`, `reviewed_by_admin_id?`, `created_at`, `updated_at` |
| `DirectP2PRiderInfoConsentChangedEventDTO` | `trip_id`, `consent`, `changed_at` |
| `FileObjectDTO` | `file_ref`, `kind`, `owner_user_id?`, `context_type`, `context_id?`, `mime_type`, `size_bytes`, `sha256`, `scan_state`, `retention_class`, `created_at`, `expires_at?` |
| `FileUploadIntentResponseDTO` | `file`, `upload_url`, `upload_headers`, `upload_expires_at` |
| `FileSignedAccessResponseDTO` | `file_ref`, `signed_url`, `expires_at` |
| `PushDeviceDTO` | `id`, `user_id`, `platform`, `provider`, `token_hash`, `enabled`, `last_seen_at`, `created_at` |
| `NotificationOutboxDTO` | `id`, `user_id`, `event_kind`, `channel`, `status`, `attempts`, `created_at`, `delivered_at?` |
| `RoutingEstimateDTO` | `routing_source`, `routing_confidence`, `distance_km`, `duration_min`, `low_confidence_reason?` |
| `AdminSettingsItemDTO` | `key`, `value_type`, `is_secret`, `masked_value`, `fingerprint?`, `updated_at`, `updated_by_admin_id?` |
| `EmailTemplateDTO` | `template_key`, `locale`, `subject`, `body_text`, `body_html?`, `dir`, `status`, `updated_at` |
| `DriverSubscriptionActiveDTO` | `id`, `plan_id`, `subscription_state`, `starts_at`, `ends_at?`, `grace_until?`, `checkout_currency`, `checkout_amount`, `created_at`, `updated_at` |
| `DriverSubscriptionExemptionDTO` | `id`, `driver_id`, `admin_id`, `reason`, `starts_at`, `expires_at?`, `status`, `created_at` |
| `DriverSubscriptionDiscountDTO` | `id`, `driver_id?`, `gender?`, `vehicle_type_id?`, `plan_id?`, `admin_id`, `discount_type`, `discount_value`, `reason`, `starts_at`, `expires_at?`, `status`, `created_at` |
| `DispatchOfferDecisionEventDTO` | `offer_id`, `reason_code?`, `client_request_id?` |
| `DispatchTripAssignedEventDTO` | `trip_id`, `offer_id`, `driver_id` |
| `TripStatusChangedEventDTO` | `trip_id`, `trip_state`, `changed_at` |
| `TripCancelledEventDTO` | `trip_id`, `cancel_reason_code?`, `cancelled_at`, `cancelled_by_user_id?` |
| `DriverArrivedEventDTO` | `trip_id`, `arrived_at` |
| `DriverLocationBroadcastEventDTO` | `trip_id`, `driver_id`, `lat`, `lng`, `recorded_at`, `heading_deg?`, `speed_kph?` |
| `TripEtaEventDTO` | `trip_id`, `eta_seconds`, `distance_km`, `routing_source`, `routing_confidence` |
| `PaymentAwaitingCustomerAnswerEventDTO` | `trip_id`, `settlement_method`, `quoted_total_fare`, `quoted_currency`, `opened_at` |
| `PaymentAwaitingDriverConfirmationEventDTO` | `trip_id`, `settlement_method`, `quoted_total_fare`, `quoted_currency`, `answered_at` |
| `PaymentConfirmedEventDTO` | `trip_id`, `confirmed_at` |
| `PaymentDisputedEventDTO` | `trip_id`, `dispute_ticket_id`, `payment_state`, `opened_at` |
| `PaymentHandshakeStatusDTO` | `trip_id`, `settlement_method`, `payment_state`, `customer_answer?`, `driver_answer?`, `dispute_ticket_id?`, `updated_at` |
| `AdminDisputeTicketDTO` | `id`, `trip_id`, `payment_id?`, `status`, `opened_by_user_id`, `assigned_admin_id?`, `resolution_code?`, `resolution_notes?`, `created_at`, `closed_at?` |
| `AdminDirectPaymentDTO` | `id`, `trip_id`, `settlement_method`, `payment_state`, `customer_answer?`, `driver_answer?`, `external_ref_id?`, `proof_image_ref?`, `dispute_ticket_id?`, `commission_rate`, `platform_collected_amount`, `created_at`, `updated_at` |
| `TripConversationFrozenEventDTO` | `trip_id`, `frozen_at`, `retention_until` |

### 4.2 Request payload notes

| DTO | required fields | optional fields |
| --- | --- | --- |
| `AuthRegisterCustomerRequestDTO` | `email`, `phone`, `gender`, `password`, `password_confirm` | `full_name` |
| `CustomerTripEstimateRequestDTO` | `pickup`, `dropoff`, `vehicle_type_id` | `payment_method`, `client_request_id` |
| `CustomerTripCreateRequestDTO` | `pickup`, `dropoff`, `vehicle_type_id`, `payment_method`, `estimate_id`, `client_request_id` | `promo_code` |
| `CustomerTripRatingCreateRequestDTO` | `rating` | `comment` |
| `AuthRegisterDriverRequestDTO` | `full_name`, `birth_date`, `gender`, `primary_phone`, `primary_phone_network`, `secondary_phone`, `secondary_phone_network`, `vehicle_type_id`, `vehicle_plate_number`, `vehicle_brand`, `vehicle_model`, `vehicle_color`, `password`, `password_confirm`, `email` |  |
| `CustomerTripPaymentAnswerRequestDTO` | `answer`, `client_request_id` | `external_ref_id`, `proof_image_ref`, `note` |
| `DriverTripPaymentAnswerRequestDTO` | `answer`, `client_request_id` | `note` |
| `TripMessageCreateRequestDTO` | `body`, `client_message_id` | `parent_message_id` |
| `SupportTicketMessageCreateRequestDTO` | `body`, `client_message_id` | `parent_message_id` |
| `CustomerSupportTicketCreateRequestDTO` | `subject`, `category`, `priority`, `body` | `trip_id`, `client_request_id` |
| `DriverSupportTicketCreateRequestDTO` | `subject`, `category`, `priority`, `body` | `trip_id`, `client_request_id` |
| `CustomerRiderInfoConsentRequestDTO` | `consent`, `client_request_id` |  |
| `DriverStatusUpdateRequestDTO` | `status` | `break_kind`, `note` |
| `DriverLocationUpdateRequestDTO` | `lat`, `lng`, `accuracy_m`, `recorded_at` | `trip_id`, `heading_deg`, `speed_kph`, `client_request_id` |
| `DriverBatchLocationUpdateRequestDTO` | `samples`, `client_request_id` | `trip_id` |
| `CustomerTripCancelRequestDTO` | none | `reason_code`, `note`, `client_request_id` |
| `DriverTripArriveRequestDTO` | none | `client_request_id` |
| `DriverTripStartRequestDTO` | none | `client_request_id` |
| `DriverTripCompleteRequestDTO` | none | `client_request_id` |
| `DriverVehicleChangeRequestCreateRequestDTO` | `requested_vehicle_type_id`, `reason` | `note` |
| `AdminVehicleKycResetRequestDTO` | `status`, `reason` | `review_notes` |
| `AdminBreakPolicyUpsertRequestDTO` | `break_kind`, `default_duration_minutes`, `max_duration_minutes`, `max_daily_count`, `reason` |  |
| `AdminBreakPolicyDisableRequestDTO` | `reason` |  |
| `PushDeviceRegistrationRequestDTO` | `platform`, `provider`, `device_token`, `locale` | `device_name`, `app_version` |
| `FileUploadCreateRequestDTO` | `kind`, `mime_type`, `size_bytes`, `sha256`, `context_type` | `context_id` |
| `FileSignedAccessRequestDTO` | `purpose` | `expires_in_seconds` |
| `AdminVehicleTypeUpsertRequestDTO` | `code`, `title`, `sort_order`, `pricing_cards`, `reason` | `generate_default_plans` |
| `AdminPromotionUpsertRequestDTO` | `code`, `title`, `starts_at`, `ends_at`, `discount_type`, `discount_value`, `reason` | `currency`, `vehicle_type_id`, `gender` |
| `AdminSubscriptionPlanUpsertRequestDTO` | `code`, `gender`, `vehicle_type_id`, `duration`, `renewal_policy`, `price`, `reason` | none |
| `AdminDisputeDecisionRequestDTO` | `status`, `resolution_code`, `resolution_notes` | none |

`AdminVehicleTypeUpsertRequestDTO.pricing_cards` is a non-empty list. Each item contains `gender`, `base_fare`, `per_km`, `per_minute`, `min_fare`, `waiting_grace_minutes`, `waiting_per_minute_fare`, `currency`, and optional `valid_from`. Money values are decimal strings, never floating-point numbers. `generate_default_plans` defaults to `false`; when true, the caller must also hold `MANAGE_SUBSCRIPTION_PLANS` and the service creates the contract's default subscription plans and zero-priced draft prices atomically for later administrative pricing.

`AdminPromotionUpsertRequestDTO.discount_type` is `percentage` or `fixed_amount`. A percentage is in `(0, 100]`; a fixed amount requires `currency`, which must match the trip pricing card currency. `starts_at` must precede `ends_at`; promo codes are canonicalized to uppercase.

`AdminSubscriptionPlanUpsertRequestDTO.duration` is `monthly`, `semi_annual`, or `annual`; `renewal_policy` is `manual` or `automatic`. Its `price` contains decimal-string `amount`, three-letter `currency`, and optional RFC3339 `effective_from`/`effective_to`. A price window may not be negative or overlap another price of the same plan. Updating a plan creates a new price record and closes the preceding active window atomically; disabling a plan immediately makes it unavailable to drivers.

`CustomerTripRatingCreateRequestDTO.rating` value range is 1..5.

`DriverDocumentUploadRequestDTO.document_type` is exactly one of `national_id`, `driver_license`, `vehicle_registration`, `vehicle_insurance`, `vehicle_inspection`, `criminal_record_certificate`, `profile_photo`, or `vehicle_photo`. A driver must submit one current document of every type before KYC enters `under_review`.
`AdminVehicleKycResetRequestDTO.status` accepts `approved` or `rejected` only and the route operates on `driver_vehicle_change_requests.id`.
`CustomerTripPaymentAnswerRequestDTO.external_ref_id` and `proof_image_ref` are required when `settlement_method` is `onepay` or `local_transfer`.
`DriverStatusUpdateRequestDTO.break_kind` is required when `status = on_break` and ignored for other status values.
`DriverBatchLocationUpdateRequestDTO.samples` is the reconnect compensation path and represents an ordered list of location samples with the same coordinates and timestamp shape as `DriverLocationUpdateRequestDTO`.

`AdminSubscriptionDayCreditGrantRequestDTO.days_credited` must be a positive integer. When `trip_id` is present, the referenced trip must have at least one `dispute_tickets` row; otherwise the call fails with `ERR_DAY_CREDIT_REQUIRES_DISPUTED_TRIP`. Day credits apply FIFO by `created_at`: if the driver has a subscription in `active` or `grace_period`, the grant atomically extends `driver_subscriptions.ends_at` by `days_credited` counted from `max(now, ends_at)` and sets `applied_at` + `applied_subscription_id`; otherwise the credit stays pending until the first later subscription becomes `active`. Any older pending credits are drained FIFO onto the live subscription within the same atomic grant before the new credit applies. Applying credits never changes `subscription_state`; only `ends_at` moves. `driver.getActiveSubscription` returns the latest live subscription row (`active`, `grace_period`, `exempted`, or `overridden`); a `pending_payment` row is not a live subscription and is not surfaced. An active exemption without a subscription row renders `driver.getActiveSubscription` as `subscription_state = exempted` (derived), only while the exemption window is live (`starts_at <= now`, and `expires_at` absent or in the future); otherwise 404.

`CustomerTripCancelRequestDTO` may carry an empty body. Cancellation is idempotent: replaying against an already-cancelled trip returns the final `TripDTO`. Only `matching`, `driver_assigned`, and `arrived` active trips can be cancelled; cancelling `in_progress` fails with `ERR_TRIP_INVALID_STATE` because settlement/dispute handling governs the remainder of the lifecycle. `DriverTripArriveRequestDTO`, `DriverTripStartRequestDTO`, and `DriverTripCompleteRequestDTO` have no required fields; each action is idempotent against its target state (replay returns the current `TripDTO`) and only the assigned driver may execute it. `driver.completeTrip` opens the payment handshake server-side to `pending_customer`, freezes the trip conversation, and emits `payment.awaiting_customer_answer` + `trip.status_changed`; the customer and driver answer endpoints complete the handshake or open a dispute.

`CustomerTripPaymentAnswerRequestDTO.answer` and `DriverTripPaymentAnswerRequestDTO.answer` accept `yes` or `no`. A repeated request with the same `client_request_id` is an idempotent replay and returns the current `PaymentHandshakeStatusDTO`. For `onepay` and `local_transfer`, the customer must supply both `external_ref_id` and `proof_image_ref` when answering `yes`. The server persists the payment answer, proof references, dispute creation, and financial audit in one transaction before publishing payment events.
The server timeout sweep uses `payment_handshake_timeout_seconds` and opens `disputed` when an answer window expires. A contradictory answer from an actor who already stored the opposite answer opens `conflict_disputed` without overwriting the original evidence.

`AdminDisputeDecisionRequestDTO.status` accepts only `resolved_driver_favor`, `resolved_customer_favor`, or `dismissed`. Assignment is idempotent for the same admin; resolution is terminal and cannot be repeated. A driver-favor decision may be followed by `admin.incrementCustomerViolationPoints` and `admin.grantSubscriptionDayCredits`; neither action moves platform money.

## 5) REST Endpoints and Operation IDs

الـ REST contract مغلق. كل endpoint أدناه معتمد مع `operationId` ثابت، ويجب أن يولد OpenAPI منه حرفيًا. المسار العام الخارجي لكل endpoint تحت `/api/v1`؛ الجداول تعرض مسارات `/api/...` كمسارات منطقية، وعلى توليد OpenAPI إدخال `v1` بعد `/api`. health endpoints تبقى غير versioned.

### 5.1 Auth

| method | path | operationId | auth | request DTO | response DTO |
| --- | --- | --- | --- | --- | --- |
| POST | `/api/v1/auth/register/customer` | `auth.registerCustomer` | none | `AuthRegisterCustomerRequestDTO` | `AuthTokenPairDTO` |
| POST | `/api/v1/auth/register/driver` | `auth.registerDriver` | none | `AuthRegisterDriverRequestDTO` | `AuthTokenPairDTO` |
| POST | `/api/v1/auth/login` | `auth.login` | none | `AuthLoginRequestDTO` | `AuthTokenPairDTO` |
| POST | `/api/v1/auth/refresh` | `auth.refresh` | refresh token | `AuthRefreshRequestDTO` | `AuthTokenPairDTO` |
| POST | `/api/v1/auth/logout` | `auth.logout` | bearer | `AuthLogoutRequestDTO` | `ApiSuccessEnvelopeDTO` |
| POST | `/api/v1/auth/password-reset/request` | `auth.requestPasswordReset` | none | `AuthPasswordResetRequestDTO` | `ApiSuccessEnvelopeDTO` |
| POST | `/api/v1/auth/password-reset/confirm` | `auth.confirmPasswordReset` | none | `AuthPasswordResetConfirmRequestDTO` | `ApiSuccessEnvelopeDTO` |
| GET | `/api/v1/auth/session` | `auth.getSession` | bearer | none | `AuthSessionDTO` |

### 5.2 Customer

| method | path | operationId | auth | request DTO | response DTO |
| --- | --- | --- | --- | --- | --- |
| POST | `/api/customer/trips/estimate` | `customer.tripEstimate` | bearer | `CustomerTripEstimateRequestDTO` | `CustomerTripEstimateResponseDTO` |
| POST | `/api/customer/trips` | `customer.tripCreate` | bearer | `CustomerTripCreateRequestDTO` | `TripDTO` |
| GET | `/api/customer/trips/active` | `customer.getActiveTrip` | bearer | none | `CustomerActiveTripResponseDTO` |
| GET | `/api/customer/trips/history` | `customer.listTripHistory` | bearer | none | `PagedListResponseDTO<TripDTO>` |
| GET | `/api/customer/trips/{trip_id}` | `customer.getTrip` | bearer | none | `TripDTO` |
| POST | `/api/customer/trips/{trip_id}/cancel` | `customer.cancelTrip` | bearer | `CustomerTripCancelRequestDTO` | `TripDTO` |
| POST | `/api/customer/trips/{trip_id}/location` | `customer.relayTripLocation` | bearer | `CustomerTripLocationRelayRequestDTO` | `ApiSuccessEnvelopeDTO` |
| POST | `/api/customer/trips/{trip_id}/payment-answer` | `customer.answerPaymentHandshake` | bearer | `CustomerTripPaymentAnswerRequestDTO` | `ApiSuccessEnvelopeDTO` |
| POST | `/api/customer/trips/{trip_id}/rider-info-consent` | `customer.updateRiderInfoConsent` | bearer | `CustomerRiderInfoConsentRequestDTO` | `ApiSuccessEnvelopeDTO` |
| POST | `/api/customer/trips/{trip_id}/rating` | `customer.createTripRating` | bearer | `CustomerTripRatingCreateRequestDTO` | `ApiSuccessEnvelopeDTO` |
| POST | `/api/customer/trips/{trip_id}/panic` | `customer.createPanicIncident` | bearer | `CustomerPanicCreateRequestDTO` | `PanicIncidentDTO` |
| GET | `/api/customer/support-tickets` | `customer.listSupportTickets` | bearer | none | `PagedListResponseDTO<SupportTicketDTO>` |
| GET | `/api/customer/support-tickets/{ticket_id}` | `customer.getSupportTicket` | bearer | none | `SupportTicketDTO` |
| GET | `/api/customer/support-tickets/{ticket_id}/messages` | `customer.listSupportTicketMessages` | bearer | none | `PagedListResponseDTO<SupportTicketMessageDTO>` |
| POST | `/api/customer/support-tickets/{ticket_id}/messages` | `customer.replySupportTicket` | bearer | `SupportTicketMessageCreateRequestDTO` | `SupportTicketMessageDTO` |
| POST | `/api/customer/support-tickets/{ticket_id}/reopen` | `customer.reopenSupportTicket` | bearer | none | `SupportTicketDTO` |
| GET | `/api/customer/trips/{trip_id}/conversation` | `customer.getTripConversation` | bearer | none | `TripConversationReadResponseDTO` |
| POST | `/api/customer/trips/{trip_id}/conversation/messages` | `customer.sendTripMessage` | bearer | `TripMessageCreateRequestDTO` | `TripMessageDTO` |
| POST | `/api/customer/support-tickets` | `customer.createSupportTicket` | bearer | `CustomerSupportTicketCreateRequestDTO` | `SupportTicketDTO` |

### 5.3 Driver

| method | path | operationId | auth | request DTO | response DTO |
| --- | --- | --- | --- | --- | --- |
| GET | `/api/driver/profile` | `driver.getProfile` | bearer | none | `DriverProfileDTO` |
| PATCH | `/api/driver/profile` | `driver.updateProfile` | bearer | `DriverProfileUpdateRequestDTO` | `DriverProfileDTO` |
| GET | `/api/driver/documents` | `driver.listDocuments` | bearer | none | `DriverDocumentDTO[]` |
| POST | `/api/driver/documents` | `driver.uploadDocument` | bearer | `DriverDocumentUploadRequestDTO` | `DriverDocumentDTO` |
| POST | `/api/driver/kyc/submit` | `driver.submitKyc` | bearer | `DriverKycSubmitRequestDTO` | `ApiSuccessEnvelopeDTO` |
| GET | `/api/driver/status` | `driver.getStatus` | bearer | none | `DriverStatusDTO` |
| PATCH | `/api/driver/status` | `driver.updateStatus` | bearer | `DriverStatusUpdateRequestDTO` | `DriverStatusDTO` |
| POST | `/api/driver/location` | `driver.publishLocation` | bearer | `DriverLocationUpdateRequestDTO` | `ApiSuccessEnvelopeDTO` |
| POST | `/api/driver/location/batch` | `driver.publishBatchLocation` | bearer | `DriverBatchLocationUpdateRequestDTO` | `ApiSuccessEnvelopeDTO` |
| GET | `/api/driver/trips/active` | `driver.getActiveTrip` | bearer | none | `DriverActiveTripDTO` |
| GET | `/api/driver/trips/history` | `driver.listTripHistory` | bearer | none | `PagedListResponseDTO<TripDTO>` |
| POST | `/api/driver/dispatch-offers/{offer_id}/accept` | `driver.acceptDispatchOffer` | bearer | `DriverDispatchOfferAcceptRequestDTO` | `TripDTO` |
| POST | `/api/driver/dispatch-offers/{offer_id}/decline` | `driver.declineDispatchOffer` | bearer | `DriverDispatchOfferDeclineRequestDTO` | `ApiSuccessEnvelopeDTO` |
| POST | `/api/driver/trips/{trip_id}/arrived` | `driver.markTripArrived` | bearer | `DriverTripArriveRequestDTO` | `TripDTO` |
| POST | `/api/driver/trips/{trip_id}/start` | `driver.startTrip` | bearer | `DriverTripStartRequestDTO` | `TripDTO` |
| POST | `/api/driver/trips/{trip_id}/complete` | `driver.completeTrip` | bearer | `DriverTripCompleteRequestDTO` | `TripDTO` |
| POST | `/api/driver/trips/{trip_id}/payment-answer` | `driver.answerPaymentHandshake` | bearer | `DriverTripPaymentAnswerRequestDTO` | `ApiSuccessEnvelopeDTO` |
| POST | `/api/driver/trips/{trip_id}/panic` | `driver.createPanicIncident` | bearer | `DriverPanicCreateRequestDTO` | `PanicIncidentDTO` |
| GET | `/api/driver/subscriptions/plans` | `driver.listSubscriptionPlans` | bearer | none | `DriverSubscriptionPlanDTO[]` |
| POST | `/api/driver/subscriptions/checkout` | `driver.createSubscriptionCheckout` | bearer | `DriverSubscriptionCheckoutRequestDTO` | `DriverSubscriptionCheckoutResponseDTO` |
| GET | `/api/driver/subscriptions/active` | `driver.getActiveSubscription` | bearer | none | `DriverSubscriptionActiveDTO` |
| GET | `/api/driver/support-tickets` | `driver.listSupportTickets` | bearer | none | `PagedListResponseDTO<SupportTicketDTO>` |
| GET | `/api/driver/support-tickets/{ticket_id}` | `driver.getSupportTicket` | bearer | none | `SupportTicketDTO` |
| GET | `/api/driver/support-tickets/{ticket_id}/messages` | `driver.listSupportTicketMessages` | bearer | none | `PagedListResponseDTO<SupportTicketMessageDTO>` |
| POST | `/api/driver/support-tickets/{ticket_id}/messages` | `driver.replySupportTicket` | bearer | `SupportTicketMessageCreateRequestDTO` | `SupportTicketMessageDTO` |
| POST | `/api/driver/support-tickets/{ticket_id}/reopen` | `driver.reopenSupportTicket` | bearer | none | `SupportTicketDTO` |
| POST | `/api/driver/support-tickets` | `driver.createSupportTicket` | bearer | `DriverSupportTicketCreateRequestDTO` | `SupportTicketDTO` |
| POST | `/api/driver/trips/{trip_id}/conversation/messages` | `driver.sendTripMessage` | bearer | `TripMessageCreateRequestDTO` | `TripMessageDTO` |
| GET | `/api/driver/trips/{trip_id}/conversation` | `driver.getTripConversation` | bearer | none | `TripConversationReadResponseDTO` |
| GET | `/api/driver/vehicle-change-requests` | `driver.listVehicleChangeRequests` | bearer | none | `PagedListResponseDTO<DriverVehicleChangeRequestDTO>` |
| POST | `/api/driver/vehicle-change-requests` | `driver.createVehicleChangeRequest` | bearer | `DriverVehicleChangeRequestCreateRequestDTO` | `DriverVehicleChangeRequestDTO` |

### 5.4 Admin

| method | path | operationId | permission |
| --- | --- | --- | --- |
| GET | `/api/admin/analytics/overview` | `admin.getAnalyticsOverview` | `VIEW_ANALYTICS` |
| GET | `/api/admin/analytics/export` | `admin.exportAnalytics` | `EXPORT_REPORTS` |
| GET | `/api/admin/settings` | `admin.getSettings` | `MANAGE_SETTINGS` |
| PATCH | `/api/admin/settings` | `admin.patchSettings` | `MANAGE_SETTINGS` |
| GET | `/api/admin/break-policies` | `admin.listBreakPolicies` | `MANAGE_SETTINGS` |
| POST | `/api/admin/break-policies` | `admin.createBreakPolicy` | `MANAGE_SETTINGS` |
| PATCH | `/api/admin/break-policies/{policy_id}` | `admin.updateBreakPolicy` | `MANAGE_SETTINGS` |
| POST | `/api/admin/break-policies/{policy_id}/disable` | `admin.disableBreakPolicy` | `MANAGE_SETTINGS` |
| GET | `/api/admin/kyc/review-queue` | `admin.listKycReviewQueue` | `VERIFY_DRIVERS` |
| POST | `/api/admin/drivers/{driver_id}/kyc/final-approval` | `admin.finalApproveDriverKyc` | `VERIFY_DRIVERS` |
| POST | `/api/admin/drivers/{driver_id}/kyc/reject` | `admin.rejectDriverKyc` | `VERIFY_DRIVERS` |
| GET | `/api/admin/disputes` | `admin.listDisputes` | `MANAGE_DISPUTES` |
| POST | `/api/admin/disputes/{dispute_id}/assign` | `admin.assignDispute` | `MANAGE_DISPUTES` |
| POST | `/api/admin/disputes/{dispute_id}/resolve` | `admin.resolveDispute` | `MANAGE_DISPUTES` |
| GET | `/api/admin/direct-payments` | `admin.listDirectPayments` | `MANAGE_DISPUTES` |
| GET | `/api/admin/vehicle-types` | `admin.listVehicleTypes` | `MANAGE_VEHICLE_TYPES` |
| POST | `/api/admin/vehicle-types` | `admin.createVehicleType` | `MANAGE_VEHICLE_TYPES` |
| PATCH | `/api/admin/vehicle-types/{vehicle_type_id}` | `admin.updateVehicleType` | `MANAGE_VEHICLE_TYPES` |
| POST | `/api/admin/vehicle-types/{vehicle_type_id}/disable` | `admin.disableVehicleType` | `MANAGE_VEHICLE_TYPES` |
| GET | `/api/admin/subscription-plans` | `admin.listSubscriptionPlans` | `MANAGE_SUBSCRIPTION_PLANS` |
| POST | `/api/admin/subscription-plans` | `admin.createSubscriptionPlan` | `MANAGE_SUBSCRIPTION_PLANS` |
| PATCH | `/api/admin/subscription-plans/{plan_id}` | `admin.updateSubscriptionPlan` | `MANAGE_SUBSCRIPTION_PLANS` |
| POST | `/api/admin/subscription-plans/{plan_id}/disable` | `admin.disableSubscriptionPlan` | `MANAGE_SUBSCRIPTION_PLANS` |
| GET | `/api/admin/driver-exemptions` | `admin.listDriverExemptions` | `MANAGE_EXEMPTIONS` |
| POST | `/api/admin/driver-exemptions` | `admin.grantDriverExemption` | `MANAGE_EXEMPTIONS` |
| POST | `/api/admin/driver-exemptions/{exemption_id}/revoke` | `admin.revokeDriverExemption` | `MANAGE_EXEMPTIONS` |
| GET | `/api/admin/subscription-discounts` | `admin.listSubscriptionDiscounts` | `MANAGE_SUBSCRIPTION_DISCOUNTS` |
| POST | `/api/admin/subscription-discounts` | `admin.grantSubscriptionDiscount` | `MANAGE_SUBSCRIPTION_DISCOUNTS` |
| POST | `/api/admin/subscription-discounts/{discount_id}/expire` | `admin.expireSubscriptionDiscount` | `MANAGE_SUBSCRIPTION_DISCOUNTS` |
| GET | `/api/admin/vehicle-kyc-reset-requests` | `admin.listVehicleKycResetRequests` | `MANAGE_DRIVER_VEHICLE_CHANGES` |
| POST | `/api/admin/vehicle-kyc-reset-requests/{request_id}/review` | `admin.reviewVehicleKycResetRequest` | `MANAGE_DRIVER_VEHICLE_CHANGES` |
| GET | `/api/admin/driver-vehicle-history/{driver_id}` | `admin.getDriverVehicleHistory` | `MANAGE_DRIVER_VEHICLE_CHANGES` |
| GET | `/api/admin/promotions` | `admin.listPromotions` | `MANAGE_PROMOTIONS` |
| POST | `/api/admin/promotions` | `admin.createPromotion` | `MANAGE_PROMOTIONS` |
| PATCH | `/api/admin/promotions/{promotion_id}` | `admin.updatePromotion` | `MANAGE_PROMOTIONS` |
| POST | `/api/admin/promotions/{promotion_id}/disable` | `admin.disablePromotion` | `MANAGE_PROMOTIONS` |
| GET | `/api/admin/support-tickets` | `admin.listSupportTickets` | `MANAGE_SUPPORT` |
| POST | `/api/admin/support-tickets/{ticket_id}/assign` | `admin.assignSupportTicket` | `MANAGE_SUPPORT` |
| POST | `/api/admin/support-tickets/{ticket_id}/resolve` | `admin.resolveSupportTicket` | `MANAGE_SUPPORT` |
| GET | `/api/admin/emergencies` | `admin.listEmergencyIncidents` | `MANAGE_EMERGENCIES` |
| POST | `/api/admin/emergencies/{incident_id}/acknowledge` | `admin.acknowledgeEmergencyIncident` | `MANAGE_EMERGENCIES` |
| POST | `/api/admin/emergencies/{incident_id}/resolve` | `admin.resolveEmergencyIncident` | `MANAGE_EMERGENCIES` |
| GET | `/api/admin/h3/queues` | `admin.listH3Queues` | `MANAGE_DRIVERS` |
| POST | `/api/admin/h3/queues/{queue_key}/force-offline` | `admin.forceDriverOfflineFromQueue` | `MANAGE_DRIVERS` |
| POST | `/api/admin/h3/queues/{queue_key}/move-to-back` | `admin.moveDriverToBack` | `MANAGE_DRIVERS` |
| GET | `/api/admin/audit-logs` | `admin.listAuditLogs` | `VIEW_ANALYTICS` |
| GET | `/api/admin/customers/{customer_id}/violations` | `admin.getCustomerViolations` | `MANAGE_CUSTOMERS` |
| POST | `/api/admin/customers/{customer_id}/violations` | `admin.incrementCustomerViolationPoints` | `MANAGE_CUSTOMERS` |
| POST | `/api/admin/customers/{customer_id}/suspend` | `admin.suspendCustomerAccount` | `MANAGE_CUSTOMERS` |
| POST | `/api/admin/customers/{customer_id}/reactivate` | `admin.reactivateCustomerAccount` | `MANAGE_CUSTOMERS` |
| POST | `/api/admin/customers/{customer_id}/reset-violation-points` | `admin.resetCustomerViolationPoints` | `MANAGE_CUSTOMERS` |
| POST | `/api/admin/drivers/{driver_id}/subscription-day-credits` | `admin.grantSubscriptionDayCredits` | `MANAGE_DRIVERS` |

`/api/admin/vehicle-kyc-reset-requests/{request_id}/review` operates on `driver_vehicle_change_requests.id`; an approved review transitions the request to `approved` and seeds the driver's vehicle/KYC reset flow to `reset_required`.

`POST /api/admin/vehicle-types` materializes default subscription plans and prices atomically when the caller asks for default plan generation. That compound operation requires `MANAGE_VEHICLE_TYPES` and `MANAGE_SUBSCRIPTION_PLANS`, and it must not commit a vehicle type without the matching default plans.

### 5.5 Webhook and Health

| method | path | operationId | auth |
| --- | --- | --- | --- |
| POST | `/api/webhooks/mypay/subscriptions` | `webhook.handleMyPaySubscriptionActivation` | provider signature |
| GET | `/health/live` | `health.liveness` | none |
| GET | `/health/ready` | `health.readiness` | none |

### 5.6 Shared user device and file endpoints

| method | path | operationId | auth | request DTO | response DTO |
| --- | --- | --- | --- | --- | --- |
| POST | `/api/me/push-devices` | `notifications.registerPushDevice` | bearer | `PushDeviceRegistrationRequestDTO` | `PushDeviceDTO` |
| DELETE | `/api/me/push-devices/{device_id}` | `notifications.disablePushDevice` | bearer | none | `ApiSuccessEnvelopeDTO` |
| POST | `/api/files/uploads` | `files.createUploadIntent` | bearer | `FileUploadCreateRequestDTO` | `FileUploadIntentResponseDTO` |
| POST | `/api/files/{file_ref}/complete` | `files.completeUpload` | bearer | none | `FileObjectDTO` |
| POST | `/api/files/{file_ref}/signed-access` | `files.createSignedAccess` | bearer | `FileSignedAccessRequestDTO` | `FileSignedAccessResponseDTO` |

## 6) WebSocket Contracts

اتصال WebSocket المعتمد هو `GET /api/v1/ws?protocol_version=1` مع bearer token صالح في ترويسة `Authorization` أثناء الترقية.

### 6.1 Envelope

`WsEventEnvelopeDTO<T> = { type, event_id, sent_at, correlation_id?, trip_id?, driver_id?, ticket_id?, payload }`

`type` هو اسم الحدث الكامل. `event_id` فريد وقابل للتتبع. `sent_at` بصيغة UTC ISO-8601. WebSocket handshake يحمل `protocol_version = 1`، وأي عميل غير مدعوم يرفض قبل الاشتراك في القنوات.

### 6.2 Incoming events

| event | payload DTO | required fields |
| --- | --- | --- |
| `dispatch.accept` | `DispatchOfferDecisionEventDTO` | `offer_id` |
| `dispatch.decline` | `DispatchOfferDecisionEventDTO` | `offer_id`, `reason_code?` |
| `driver.location` | `DriverLocationEventDTO` | `trip_id?`, `lat`, `lng`, `accuracy_m`, `recorded_at`, `heading_deg?`, `speed_kph?` |
| `driver.heartbeat` | `DriverHeartbeatEventDTO` | `heartbeat_at` |
| `driver.status` | `DriverStatusEventDTO` | `status` |
| `trip.cancel` | `TripCancelEventDTO` | `trip_id`, `reason_code`, `note?` |
| `trip.message_send` | `TripMessageSendEventDTO` | `trip_id`, `client_message_id`, `body` |
| `support.typing` | `SupportTypingEventDTO` | `ticket_id`, `is_typing` |

### 6.3 Outgoing events

| event | payload DTO | meaning |
| --- | --- | --- |
| `dispatch.ride_request` | `DispatchRideRequestEventDTO` | إرسال عرض رحلة لسائق مطابق |
| `dispatch.trip_assigned` | `DispatchTripAssignedEventDTO` | قبول العرض وتثبيت الإسناد |
| `trip.status_changed` | `TripStatusChangedEventDTO` | أي انتقال FSM مهم في الرحلة |
| `trip.cancelled` | `TripCancelledEventDTO` | إلغاء الرحلة النهائي |
| `driver.location` | `DriverLocationBroadcastEventDTO` | بث موقع السائق المصرح به |
| `driver.arrived` | `DriverArrivedEventDTO` | وصول السائق |
| `trip.eta` | `TripEtaEventDTO` | ETA محسوب من الخادم |
| `trip.message_created` | `TripMessageCreatedEventDTO` | حفظ الرسالة قبل البث |
| `trip.message_delivered` | `TripMessageDeliveredEventDTO` | delivery/read tracking |
| `trip.conversation_frozen` | `TripConversationFrozenEventDTO` | تجميد المحادثة بعد نهاية الرحلة |
| `payment.awaiting_customer_answer` | `PaymentAwaitingCustomerAnswerEventDTO` | انتظار جواب العميل على payment handshake |
| `payment.awaiting_driver_confirmation` | `PaymentAwaitingDriverConfirmationEventDTO` | انتظار تأكيد السائق |
| `payment.confirmed` | `PaymentConfirmedEventDTO` | اكتمال الإقرار الثنائي |
| `payment.disputed` | `PaymentDisputedEventDTO` | فتح نزاع |
| `direct_p2p.driver_credentials_visible` | `DirectP2PDriverCredentialsVisibleEventDTO` | كشف بيانات السائق المسموحة بعد assignment |
| `direct_p2p.rider_info_consent_changed` | `DirectP2PRiderInfoConsentChangedEventDTO` | تحديث موافقة إظهار بيانات العميل |
| `panic.activated` | `PanicActivatedEventDTO` | تفعيل حادث طوارئ |
| `panic.resolved` | `PanicResolvedEventDTO` | حل حادث الطوارئ |
| `support.ticket_created` | `SupportTicketCreatedEventDTO` | إنشاء تذكرة دعم |
| `support.ticket_updated` | `SupportTicketUpdatedEventDTO` | تحديث تذكرة الدعم |
| `monitor.metrics` | `MonitorMetricsEventDTO` | بث snapshot للمراقبة |
| `monitor.h3_cell_status` | `MonitorH3CellStatusEventDTO` | حالة خلية H3 |
| `monitor.driver_heartbeat` | `MonitorDriverHeartbeatEventDTO` | حالة freshness للسائق |
| `settings.changed` | `SettingsChangedEventDTO` | تغيير إعدادات server-side |

### 6.4 WebSocket rules

- `dispatch.*`, `trip.*`, `driver.*`, `payment.*`, `direct_p2p.*`, `panic.*`, `support.*`, `monitor.*`, and `settings.changed` are server-authoritative namespaces.
- No `voip.*`, `webrtc.*`, `global_chat.*`, or `anonymous_chat.*` namespaces exist.
- `driver.location` uses its own throttle bucket; location updates are validated with server `recorded_at`, not device time.
- `dispatch.accept` and `dispatch.decline` are REST canonical shortcuts. Both paths execute the same idempotent transaction keyed by `offer_id`, and exactly one winner exists.
- `trip.message_send` and `support.typing` are validated server-side before any broadcast.
- Unknown namespaces or malformed payloads return `ERR_WS_INVALID_PAYLOAD`.
- `ws_non_location_rate_limit_per_minute = 60`, `driver_location_rate_limit_per_minute = 30`, `burst = 90`, and abusive clients are closed with `4004`.

## 7) Error Catalog

القاموس خطي ومغلق. أي code غير موجود هنا غير معتمد.

| code | typical HTTP | meaning |
| --- | ---: | --- |
| `ERR_VALIDATION_FAILED` | 400 | payload أو rules invalid |
| `ERR_RATE_LIMITED` | 429 | تجاوز REST rate limit عام |
| `ERR_AUTH_THROTTLED` | 429 | حماية auth من brute force أو enumeration |
| `ERR_API_VERSION_UNSUPPORTED` | 426 | نسخة API أو WebSocket protocol غير مدعومة |
| `ERR_FILE_UPLOAD_INVALID` | 400 | ملف أو metadata upload غير صالح |
| `ERR_FILE_ACCESS_FORBIDDEN` | 403 | لا يملك المستخدم صلاحية عرض الملف |
| `ERR_AUTH_EMAIL_EXISTS` | 409 | البريد موجود |
| `ERR_AUTH_PHONE_EXISTS` | 409 | الهاتف موجود |
| `ERR_AUTH_INVALID_CREDENTIALS` | 401 | بيانات دخول غير صحيحة |
| `ERR_INSUFFICIENT_PERMISSIONS` | 403 | صلاحية غير كافية |
| `ERR_TRIP_ALREADY_ACTIVE` | 409 | لدى المستخدم رحلة فعالة |
| `ERR_TRIP_INVALID_STATE` | 409 | الانتقال لا يناسب FSM |
| `ERR_DISPATCH_CONFLICT` | 409 | عرض أو إسناد متعارض |
| `ERR_TRACKING_PRIVACY_GUARD` | 403 | منع موقع العميل في state غير مسموح |
| `ERR_SUBSCRIPTION_EXPIRED` | 403 | الاشتراك انتهى |
| `ERR_SUBSCRIPTION_LOCKED_PENDING_APPROVAL` | 403 | السائق غير معتمد بعد |
| `ERR_SUBSCRIPTION_PLAN_NOT_AVAILABLE` | 404 | الخطة غير موجودة أو غير مناسبة |
| `ERR_EXEMPTION_ALREADY_ACTIVE` | 409 | إعفاء متداخل موجود |
| `ERR_DISCOUNT_NOT_APPLICABLE` | 409 | الخصم غير مطابق للتصنيف |
| `ERR_DRIVER_NOT_APPROVED` | 403 | لم تصل الموافقة النهائية |
| `ERR_DRIVER_DOCS_PENDING` | 409 | وثائق ناقصة |
| `ERR_DRIVER_DOCS_EXPIRED` | 409 | وثائق منتهية |
| `ERR_VEHICLE_KYC_RESET_REQUIRED` | 409 | reset vehicle/KYC مطلوب |
| `ERR_INVALID_H3_CELL` | 400 | خلية H3 غير صالحة |
| `ERR_GENDER_MISMATCH` | 409 | الجنس لا يطابق العقد |
| `ERR_NO_SAME_GENDER_DRIVER_AVAILABLE` | 404 | لا سائق من نفس الجنس |
| `ERR_NO_MATCHING_VEHICLE_TYPE_DRIVER_AVAILABLE` | 404 | لا سائق من نفس نوع المركبة |
| `ERR_CONVERSATION_NOT_AVAILABLE` | 409 | المحادثة لم تنشأ بعد |
| `ERR_CONVERSATION_FORBIDDEN` | 403 | ليس طرفًا في الرحلة |
| `ERR_MESSAGE_INVALID_STATE` | 409 | الحالة لا تسمح بالرسالة |
| `ERR_MESSAGE_SEQUENCE_CONFLICT` | 409 | sequence غير متسق |
| `ERR_PAYMENT_HANDSHAKE_INVALID_STATE` | 409 | payment handshake في state خاطئ |
| `ERR_ALREADY_MARKED_PAID` | 409 | تم تثبيت الدفع مسبقًا |
| `ERR_PAYMENT_DENIED_OPENED_DISPUTE` | 409 | denial فتح نزاعًا |
| `ERR_DISPUTE_ALREADY_RESOLVED` | 409 | النزاع حُسم |
| `ERR_ACCOUNT_SUSPENDED` | 403 | account suspended due to direct P2P violations |
| `ERR_MYPAY_PAYMENT_FAILED` | 502 | فشل مزود الاشتراك |
| `ERR_SMTP_CONFIGURATION_INVALID` | 500 | إعداد البريد غير صالح |
| `ERR_PANIC_ALREADY_ACTIVE` | 409 | حادث طوارئ قائم |
| `ERR_SUPPORT_TICKET_INVALID_STATE` | 409 | ticket state غير صالح |
| `ERR_PROMO_OVERLAP` | 409 | تداخل promo أو price window |
| `ERR_DAY_CREDIT_REQUIRES_DISPUTED_TRIP` | 400 | trip_id يفتقر إلى نزاع موثق |
| `ERR_WS_INVALID_PAYLOAD` | 400 | payload websocket غير صالح |

`ERR_NO_SAME_GENDER_DRIVER_AVAILABLE` و`ERR_NO_MATCHING_VEHICLE_TYPE_DRIVER_AVAILABLE` يستخدمان فقط في rejection متزامن قبل الإسناد. عند استنفاد التوسعة الجغرافية تُلغى الرحلة مع `cancel_reason_code = no_driver_available` ويُبث `trip.cancelled`.
`ERR_CONVERSATION_NOT_AVAILABLE` يستخدم فقط قبل `driver_assigned`; بعد الإسناد تُنشأ المحادثة lazily عند أول GET أو أول رسالة.

## 8) FSM Transition Tables

### 8.1 Trip FSM

| from | allowed action | to | side effects |
| --- | --- | --- | --- |
| `requested` | create trip | `matching` | snapshot `estimate_id`, السعر، الجنس، نوع المركبة، `settlement_method`, `applied_promo_id?`, `quoted_discount_amount?`, و`pickup_h3_cell_8` |
| `matching` | offer accepted | `driver_assigned` | تثبيت السائق والعرض وqueue marker |
| `matching` | expansion exhausted (no driver) | `cancelled` | حفظ `cancel_reason_code = no_driver_available` وبث `trip.cancelled` |
| `matching` | cancel | `cancelled` | حفظ سبب الإلغاء |
| `driver_assigned` | driver arrived | `arrived` | بث `driver.arrived` |
| `arrived` | driver start | `in_progress` | بدء التتبع التشغيلي |
| `in_progress` | complete | `completed` | فتح payment handshake server-side مباشرة إلى `pending_customer` وبث `payment.awaiting_customer_answer` |
| `completed` | rating submitted or auto-close timeout | `rated` | إغلاق الرحلة، ويغلق النظام الرحلات غير المقيمة تلقائيًا بعد مدة الاحتفاظ |
| any active state | cancel under policy | `cancelled` | حفظ الطرف والسبب |

### 8.2 DispatchOffer FSM

| from | allowed action | to |
| --- | --- | --- |
| `pending` | accept | `accepted` |
| `pending` | decline | `declined` |
| `pending` | timeout | `expired` |

### 8.3 Driver Presence FSM

| from | allowed action | to | notes |
| --- | --- | --- | --- |
| `offline` | go online | `online_idle` |  |
| `online_idle` | driver goes offline | `offline` | voluntary offline from idle only |
| `online_idle` | offer sent | `dispatch_pending` |  |
| `dispatch_pending` | accept | `assigned` |  |
| `dispatch_pending` | decline/timeout | `online_idle` |  |
| `online_idle` | break start | `on_break` |  |
| `on_break` | break end | `online_idle` |  |
| `assigned` | driver arrived | `assigned` | side effect: trip state becomes `arrived` |
| `assigned` | trip start | `on_trip` |  |
| `assigned` | trip cancelled before start | `online_idle` |  |
| `on_trip` | trip complete | `online_idle` |  |
| `on_trip` | trip cancelled | `online_idle` |  |
| any state | force offline | `offline` |  |

### 8.4 Conversation FSM

| from | allowed action | to |
| --- | --- | --- |
| `not_created` | first GET or first message after `driver_assigned` | `active` |
| `active` | trip completed/cancelled | `frozen` |
| `frozen` | dispute opened | `retained_for_dispute` |
| `frozen` | retention expires and no dispute exists | `expired` |
| `retained_for_dispute` | retention expires | `expired` |

`GET /api/customer/trips/{trip_id}/conversation` و`GET /api/driver/trips/{trip_id}/conversation` ينشآن المحادثة lazily فقط بعد `driver_assigned` أو أول رسالة بعدها. قبل ذلك يعود `ERR_CONVERSATION_NOT_AVAILABLE`.

### 8.5 Payment Handshake FSM

| from | allowed action | to |
| --- | --- | --- |
| `not_started` | server-side settlement init after trip complete | `pending_customer` |
| `not_started` | init watchdog timeout | `disputed` |
| `pending_customer` | customer confirms paid | `pending_driver_confirmation` |
| `pending_customer` | customer denies | `customer_denied` |
| `customer_denied` | system opens dispute record | `disputed` |
| `pending_customer` | timeout | `disputed` |
| `pending_driver_confirmation` | driver confirms received | `confirmed` |
| `pending_driver_confirmation` | driver denies | `driver_denied` |
| `driver_denied` | system opens dispute record | `disputed` |
| `pending_driver_confirmation` | timeout | `disputed` |
| any | contradictory duplicate answer | `conflict_disputed` |

`disputed` و`conflict_disputed` حالتان نهائيتان في payment handshake؛ مرجع الحسم النهائي هو `dispute_tickets.status` و`resolution_code`.

### 8.6 Subscription FSM

| from | allowed action | to |
| --- | --- | --- |
| `pending_payment` | MyPay success | `active` |
| `active` | expiry | `grace_period` |
| `grace_period` | late renewal success | `active` |
| `grace_period` | admin exemption granted | `exempted` |
| `grace_period` | grace ends | `expired` |
| `active` | admin override | `overridden` |
| `active` | admin exemption granted | `exempted` |
| `pending_payment` | discounted quote applied | `discounted_checkout` |
| `discounted_checkout` | checkout session expires | `pending_payment` |
| `discounted_checkout` | MyPay success | `active` |
| `pending_payment` | promo or system exemption granted | `exempted` |
| `exempted` | admin revoke exemption | `pending_payment` |
| `exempted` | exemption expires | `expired` |
| `overridden` | admin restore | `active` |
| any | cancel | `cancelled` |

`expired` subscription لا يُعاد تنشيطه داخل السجل نفسه؛ renewal بعده ينشئ سجل `driver_subscriptions` جديدًا بحالة `pending_payment`.

### 8.7 Driver KYC FSM

| from | allowed action | to |
| --- | --- | --- |
| `documents_pending` | submit docs | `under_review` |
| `under_review` | approve | `approved` |
| `under_review` | reject | `rejected` |
| `rejected` | driver resubmits docs | `under_review` |
| `approved` | expiry | `expired` |
| `expired` | driver resubmits docs | `under_review` |

### 8.8 Driver Vehicle Change Request FSM

| from | allowed action | to | notes |
| --- | --- | --- | --- |
| `pending` | admin review approves | `approved` | side effect: the driver's vehicle/KYC flow is entered into `reset_required` and the requested vehicle type is preserved |
| `pending` | admin review rejects | `rejected` | terminal for this request |

### 8.9 Vehicle/KYC Reset FSM

This FSM is entered either by direct admin reset or by an approved driver vehicle change request reviewed through `/api/admin/vehicle-kyc-reset-requests/{request_id}/review`.

| from | allowed action | to |
| --- | --- | --- |
| `none` | admin reset | `reset_required` |
| `reset_required` | driver uploads new docs | `awaiting_driver_update` |
| `awaiting_driver_update` | admin review | `under_review` |
| `under_review` | admin final approval | `approved` |
| `under_review` | admin reject | `rejected` |
| `approved` | finalization writes `drivers.vehicle_type_id` and `driver_vehicle_history` | terminal |

### 8.10 Dispute, Support, Panic FSM

| domain | from | action | to | notes |
| --- | --- | --- | --- | --- |
| dispute | `open` | assign | `assigned` |  |
| dispute | `assigned` | resolve | `resolved_driver_favor` / `resolved_customer_favor` / `dismissed` |  |
| support | `open` | assign | `assigned` |  |
| support | `assigned` | reply | `waiting_customer` | agent response awaits customer reply |
| support | `waiting_customer` | customer replies | `assigned` | ticket returns to the assigned queue |
| support | `waiting_customer` | resolve | `resolved` |  |
| support | `resolved` | customer reopens | `reopened` |  |
| support | `resolved` | auto-close timeout | `closed` | auto-close after `support_auto_close_days` |
| support | `closed` | reopen | `reopened` |  |
| support | `reopened` | assign | `assigned` | ticket is routed back to an agent |
| panic | `active` | acknowledge | `acknowledged` |  |
| panic | `acknowledged` | resolve | `resolved` |  |

### 8.11 Operational constants

| constant | value | scope |
| --- | ---: | --- |
| `dispatch_offer_timeout_seconds` | 30 | offer visibility before expiry |
| `driver_accept_timeout_seconds` | 30 | accept window for the dispatched offer |
| `trip_estimate_ttl_seconds` | 120 | estimate validity |
| `trip_completed_auto_close_days` | 7 | unrated completed trips auto-close |
| `support_auto_close_days` | 7 | resolved support tickets auto-close |
| `conversation_retention_days` | 30 | frozen conversation expiry without dispute |
| `ws_non_location_rate_limit_per_minute` | 60 | all websocket traffic except driver location |
| `driver_location_rate_limit_per_minute` | 30 | soft bucket for location updates |
| `driver_location_tick_seconds` | 3 | runtime location update cadence |
| `driver_heartbeat_seconds` | 60 | heartbeat cadence |
| `driver_stale_after_seconds` | 120 | exclusion from matching after stale |
| `heartbeat_recovery_grace_seconds` | 300 | preserve queue seniority if heartbeat returns quickly |
| `runtime_location_flush_seconds` | 60 | durable snapshot cadence for live GPS |
| `h3_matching_resolution` | 8 | dispatch matching and queueing |
| `h3_analytics_resolution` | 6 | maps and analytics aggregation |
| `h3_cell_change_debounce_seconds` | 45 | prevent GPS jitter queue churn |
| `h3_cell_change_min_consecutive_samples` | 5 | stable samples before cell move |
| `queue_key_formula` | `h3_cell_8 + gender + vehicle_type_id` | fairness and rebuild key |
| `max_dispatch_ring` | 3 | geo expansion rings (distance from the pickup cell) scanned during matching |
| `dispatch_continuation_poll_seconds` | 5 | runtime poll cadence for offer timeout expiry and matching continuation |
| `payment_handshake_timeout_seconds` | 300 | server-authoritative answer window before a dispute is opened |
| `rest_general_user_rate_limit_per_minute` | 120 | authenticated non-admin REST requests |
| `rest_auth_login_per_identifier_per_minute` | 5 | login brute-force guard by email/phone |
| `rest_auth_login_per_ip_per_hour` | 60 | login brute-force guard by IP |
| `rest_auth_register_per_ip_per_hour` | 3 | account creation abuse guard |
| `rest_auth_password_reset_per_identifier_per_hour` | 3 | password reset abuse guard |
| `rest_auth_refresh_per_user_per_minute` | 30 | refresh token rotation guard |
| `rest_trip_mutation_per_user_per_minute` | 20 | trip create/cancel/payment/rating writes |
| `rest_estimate_per_user_per_minute` | 30 | trip estimate requests |
| `rest_file_upload_per_user_per_hour` | 30 | upload intent and signed upload creation |
| `rest_admin_read_per_user_per_minute` | 300 | admin list/read endpoints |
| `rest_admin_write_per_user_per_minute` | 60 | admin mutation endpoints |
| `routing_timeout_seconds` | 5 | OSRM/Valhalla response SLA before fallback |
| `job_max_attempts` | 5 | background job attempts before dead letter |
| `job_lease_seconds` | 120 | worker lease TTL |
| `email_delivery_max_attempts` | 5 | email retry cap |
| `push_delivery_max_attempts` | 5 | push retry cap |
| `file_signed_access_ttl_seconds` | 300 | signed file access URL lifetime |
| `kyc_file_retention_years` | 7 | KYC and identity evidence retention |
| `financial_evidence_retention_years` | 7 | disputed payment proof and audit evidence |
| `payment_proof_no_dispute_retention_days` | 365 | receipt images without dispute |
| `support_file_retention_years` | 5 | support attachments and ticket evidence |
| `secret_mask_literal` | `********` | displayed value for all secret settings |
| `secret_fingerprint_chars` | 8 | non-secret sha256 fingerprint prefix for identifying rotated secrets |

All timeouts, ordering comparisons, and age calculations use server time only. Clients may display timestamps, but the server is authoritative for every state transition and dedupe decision. `dispatch_offer_timeout_seconds` و`driver_accept_timeout_seconds` كلاهما 30 بالافتراضي لكنهما يمثلان مرحلتين مختلفتين ولا يجوز دمجهما سلوكيًا.

Estimates are stateless: `customer.tripEstimate` derives a quote server-side and returns `estimate_id` with `expires_at` as display TTL only. `customer.tripCreate` re-derives the authoritative quote server-side from the same inputs, snapshots the price, and stores the client-supplied `estimate_id` on `trips` for correlation. There is no `estimates` table and no server-side estimate lock.

## 9) Database ERD

كل جدول أدناه هو جدول دائم في SQLite ما لم يذكر أنه RAM projection فقط. الأعمدة المذكورة هي الأعمدة التنفيذية الدنيا.

### 9.1 Identity and auth

| table | columns | indexes / constraints |
| --- | --- | --- |
| `users` | `id`, `role`, `permissions_mask`, `gender`, `full_name`, `email`, `phone`, `phone_network`, `password_hash`, `token_version`, `status`, `created_at`, `updated_at` | unique `email`, unique `phone`, index `role`, index `status` |
| `refresh_tokens` | `id`, `user_id`, `token_hash`, `expires_at`, `revoked_at`, `replaced_by_token_id`, `created_at` | unique `token_hash`, index `user_id`, FK `user_id -> users.id` |
| `password_reset_tokens` | `id`, `user_id`, `token_hash`, `expires_at`, `used_at`, `created_at` | unique `token_hash`, index `user_id`, FK `user_id -> users.id`; raw token is delivered only through SMTP and is never persisted |
| `auth_audit_log` | `id`, `user_id`, `action`, `ip_address`, `user_agent`, `request_id`, `payload_json`, `created_at` | index `user_id, created_at` |

### 9.2 Drivers and KYC

| table | columns | indexes / constraints |
| --- | --- | --- |
| `drivers` | `id`, `user_id`, `gender`, `birth_date`, `secondary_phone`, `secondary_phone_network`, `vehicle_type_id`, `vehicle_plate_number`, `vehicle_brand`, `vehicle_model`, `vehicle_color`, `driver_state`, `kyc_state`, `is_suspended`, `final_approved_at`, `current_subscription_id`, `active_h3_cell_8`, `queue_joined_at`, `last_cell_changed_at`, `last_assigned_at`, `break_state`, `break_kind?`, `heartbeat_at`, `created_at`, `updated_at` | unique `user_id`, index `(active_h3_cell_8, gender, vehicle_type_id)`, index `kyc_state`, FK `user_id` |
| `driver_documents` | `id`, `driver_id`, `document_type`, `file_ref`, `status`, `issued_at`, `expires_at`, `reviewer_id`, `reviewed_at`, `rejection_reason`, `created_at`, `updated_at` | unique `(driver_id, document_type)`, index `status`, FK `driver_id` |
| `driver_background_checks` | `id`, `driver_id`, `provider_name`, `provider_ref`, `result`, `checked_at`, `reviewer_id`, `notes`, `created_at` | unique `driver_id`, index `result` |
| `driver_vehicle_history` | `id`, `driver_id`, `old_vehicle_type_id`, `new_vehicle_type_id`, `admin_id`, `reason`, `effective_at`, `created_at` | index `driver_id, effective_at` |
| `driver_vehicle_change_requests` | `id`, `driver_id`, `requested_vehicle_type_id`, `status`, `reason`, `review_notes`, `reviewed_by_admin_id`, `created_at`, `updated_at` | index `status`, FK `driver_id` |

### 9.3 Catalog and pricing

| table | columns | indexes / constraints |
| --- | --- | --- |
| `vehicle_types` | `id`, `code`, `title`, `status`, `sort_order`, `created_at`, `updated_at` | unique `code`, index `status` |
| `vehicle_type_pricing_cards` | `id`, `vehicle_type_id`, `gender`, `base_fare`, `per_km`, `per_minute`, `min_fare`, `waiting_grace_minutes`, `waiting_per_minute_fare`, `currency`, `status`, `valid_from`, `valid_to`, `created_by_admin_id`, `reason` | unique `(vehicle_type_id, gender, valid_from)`, index `status` |
| `promotional_discounts` | `id`, `code`, `title`, `status`, `starts_at`, `ends_at`, `discount_type`, `discount_value`, `currency`, `vehicle_type_id?`, `gender?`, `created_by_admin_id`, `reason`, `created_at`, `updated_at` | unique `code`, index `status`, index `starts_at, ends_at` |

### 9.4 Trips, dispatch, location

| table | columns | indexes / constraints |
| --- | --- | --- |
| `trips` | `id`, `estimate_id`, `client_request_id`, `customer_id`, `driver_id`, `vehicle_type_id`, `gender`, `trip_state`, `settlement_method`, `applied_promo_id?`, `quoted_discount_amount?`, `pickup_lat`, `pickup_lng`, `pickup_h3_cell_8`, `dropoff_lat`, `dropoff_lng`, `pickup_text`, `dropoff_text`, `estimated_distance_km`, `estimated_duration_min`, `actual_waiting_minutes`, `calculated_waiting_fare`, `quoted_currency`, `quoted_total_fare`, `quoted_base_fare`, `dispatch_ring`, `created_at`, `assigned_at`, `started_at`, `completed_at`, `cancelled_at`, `cancelled_by_user_id`, `cancel_reason_code`, `rated_at` | unique `(customer_id, client_request_id)`, index `customer_id`, `driver_id`, `trip_state`, `pickup_h3_cell_8`, index `estimate_id`, index `settlement_method` |
| `dispatch_offers` | `id`, `trip_id`, `driver_id`, `queue_key`, `ring`, `status`, `expires_at`, `accepted_at`, `declined_at`, `timeout_at`, `created_at` | unique `(trip_id, driver_id)`, index `status`, index `expires_at` |
| `driver_queue_markers` | `id`, `driver_id`, `old_queue_key`, `new_queue_key`, `active_h3_cell_8`, `queue_joined_at`, `last_cell_changed_at`, `reason`, `source`, `created_at` | index `driver_id`, index `new_queue_key`, index `created_at` |
| `location_snapshots` | `id`, `driver_id`, `trip_id?`, `lat`, `lng`, `accuracy_m`, `heading_deg`, `speed_kph`, `recorded_at`, `source`, `persisted_at` | index `driver_id, recorded_at`, index `trip_id, recorded_at` |
| `driver_break_logs` | `id`, `driver_id`, `break_kind`, `started_at`, `ended_at`, `source`, `outcome`, `queue_key_before`, `queue_key_after`, `created_by_user_id?`, `note`, `created_at` | index `driver_id, started_at` |
| `trip_ratings` | `id`, `trip_id`, `customer_id`, `driver_id`, `rating_value`, `comment?`, `created_at`, `updated_at` | unique `trip_id`, check `rating_value between 1 and 5`, index `driver_id, created_at`, index `customer_id, created_at` |

### 9.5 Conversation and chat audit

| table | columns | indexes / constraints |
| --- | --- | --- |
| `trip_conversations` | `id`, `trip_id`, `state`, `frozen_at`, `retention_until`, `created_at`, `updated_at` | unique `trip_id`, index `state` |
| `trip_messages` | `id`, `trip_id`, `conversation_id`, `sequence_number`, `message_id`, `client_message_id?`, `sender_id`, `sender_role`, `body_ciphertext`, `body_sha256`, `delivered_at`, `read_at`, `created_at` | unique `(trip_id, sequence_number)`, unique `(trip_id, message_id)`, unique `(trip_id, client_message_id)`, index `conversation_id` |
| `chat_audit_access` | `id`, `trip_id`, `admin_id`, `reason`, `accessed_at`, `expires_at` | index `trip_id, accessed_at` |

### 9.6 Payments and disputes

| table | columns | indexes / constraints |
| --- | --- | --- |
| `payments` | `id`, `trip_id`, `settlement_method`, `payment_state`, `customer_answer_client_request_id?`, `driver_answer_client_request_id?`, `customer_answer_at`, `driver_answer_at`, `customer_answer`, `driver_answer`, `dispute_ticket_id?`, `proof_image_ref?`, `external_ref_id?`, `commission_rate`, `platform_collected_amount`, `proof_json`, `created_at`, `updated_at` | unique `trip_id`, index `payment_state`, index `external_ref_id`, index `customer_answer_client_request_id`, index `driver_answer_client_request_id`, check `commission_rate = 0`, check `platform_collected_amount = 0` |
| `dispute_tickets` | `id`, `trip_id`, `payment_id?`, `status`, `opened_by_user_id`, `assigned_admin_id?`, `resolution_code?`, `resolution_notes?`, `created_at`, `closed_at` | index `status`, index `trip_id` |
| `financial_audit` | `id`, `trip_id?`, `payment_id?`, `event_type`, `actor_user_id?`, `payload_json`, `created_at` | append-only, index `event_type, created_at` |
| `direct_p2p_visibility_audit` | `id`, `trip_id`, `viewer_user_id`, `viewer_role`, `visible_fields_json`, `accessed_at` | index `trip_id, accessed_at` |
| `direct_p2p_violation_points` | `id`, `user_id`, `trip_id?`, `points`, `reason_code`, `admin_id`, `created_at` | index `user_id`, index `trip_id` |

### 9.7 Subscriptions and MyPay

| table | columns | indexes / constraints |
| --- | --- | --- |
| `subscription_plans` | `id`, `code`, `gender`, `vehicle_type_id`, `duration`, `status`, `renewal_policy`, `created_at`, `updated_at` | unique `(code)`, partial unique `(gender, vehicle_type_id, duration)` where `status = active`, index `status` |
| `subscription_plan_prices` | `id`, `plan_id`, `currency`, `amount`, `status`, `effective_from`, `effective_to`, `created_by_admin_id`, `reason`, `created_at` | unique `(plan_id, effective_from)`, index `status` |
| `driver_subscriptions` | `id`, `driver_id`, `plan_id`, `subscription_state`, `starts_at`, `ends_at`, `grace_until`, `checkout_currency`, `checkout_amount`, `mypay_session_id`, `mypay_transaction_ref`, `created_at`, `updated_at` | index `mypay_session_id`, index `driver_id, subscription_state` |
| `driver_subscription_exemptions` | `id`, `driver_id`, `admin_id`, `reason`, `starts_at`, `expires_at`, `status`, `revoked_at`, `created_at` | index `driver_id, status`, partial unique `driver_id` where `status = active` |
| `driver_subscription_discount_grants` | `id`, `driver_id?`, `gender?`, `vehicle_type_id?`, `plan_id?`, `admin_id`, `discount_type`, `discount_value`, `reason`, `starts_at`, `expires_at`, `status`, `created_at` | index `driver_id, status`, index `plan_id, status` |
| `subscription_day_credits` | `id`, `driver_id`, `trip_id?`, `days_credited`, `reason`, `admin_id`, `applied_at?`, `applied_subscription_id?`, `created_at` | index `driver_id, created_at`, index `applied_subscription_id` |
| `mypay_transactions` | `id`, `event_id`, `driver_subscription_id`, `provider_session_id`, `provider_reference`, `signature_status`, `event_type`, `payload_json`, `processed_at`, `created_at` | unique `event_id`, unique `provider_session_id`, unique `provider_reference` |

### 9.8 Break policies, settings, support, panic, operations

| table | columns | indexes / constraints |
| --- | --- | --- |
| `break_policies` | `id`, `break_kind`, `default_duration_minutes`, `max_duration_minutes`, `max_daily_count`, `status`, `created_by_admin_id`, `updated_by_admin_id`, `reason`, `created_at`, `updated_at`, `disabled_at?` | unique `break_kind` where `status = active`, index `status` |
| `system_settings` | `key`, `value_json`, `value_type`, `is_secret`, `updated_by_admin_id`, `updated_at`, `reason` | primary key `key` |
| `setting_audit_log` | `id`, `setting_key`, `old_value_json`, `new_value_json`, `admin_id`, `reason`, `created_at` | index `setting_key, created_at` |
| `support_tickets` | `id`, `created_by_user_id`, `trip_id?`, `dispute_ticket_id?`, `state`, `subject`, `category`, `priority`, `assigned_agent_id?`, `reopened_count`, `created_at`, `updated_at`, `resolved_at?`, `closed_at` | index `state`, index `trip_id` |
| `support_messages` | `id`, `ticket_id`, `message_id`, `client_message_id?`, `parent_message_id?`, `sender_user_id`, `sender_role`, `body_ciphertext`, `sequence_number`, `internal_note`, `created_at` | unique `message_id`, unique `(ticket_id, sequence_number)`, unique `(ticket_id, client_message_id)`, index `parent_message_id` |
| `panic_incidents` | `id`, `trip_id?`, `actor_user_id`, `actor_role`, `state`, `lat`, `lng`, `accuracy_m`, `source`, `acknowledged_by_admin_id?`, `resolved_by_admin_id?`, `created_at`, `acknowledged_at`, `resolved_at` | index `state`, index `trip_id` |
| `panic_audit_log` | `id`, `incident_id`, `action`, `actor_user_id`, `payload_json`, `created_at` | index `incident_id, created_at` |
| `file_objects` | `id`, `file_ref`, `owner_user_id?`, `kind`, `context_type`, `context_id?`, `storage_provider`, `bucket`, `object_key_ciphertext`, `mime_type`, `size_bytes`, `sha256`, `encryption_key_ref`, `scan_state`, `retention_class`, `uploaded_at?`, `expires_at?`, `purge_after?`, `created_at`, `updated_at` | unique `file_ref`, index `owner_user_id`, index `(context_type, context_id)`, index `retention_class, purge_after` |
| `file_access_audit` | `id`, `file_ref`, `actor_user_id`, `action`, `purpose`, `ip_address`, `user_agent`, `created_at` | index `file_ref, created_at`, index `actor_user_id, created_at` |
| `push_devices` | `id`, `user_id`, `platform`, `provider`, `token_hash`, `locale`, `device_name?`, `app_version?`, `enabled`, `last_seen_at`, `created_at`, `disabled_at?` | unique `token_hash`, index `user_id, enabled` |
| `notification_outbox` | `id`, `user_id`, `event_kind`, `channel`, `payload_json`, `status`, `attempts`, `next_retry_at`, `provider_message_id?`, `created_at`, `delivered_at?`, `failed_at?` | index `status, next_retry_at`, index `user_id, created_at` |
| `background_jobs` | `id`, `job_kind`, `job_key`, `state`, `payload_json`, `attempts`, `max_attempts`, `run_after`, `leased_by_worker_id?`, `lease_expires_at?`, `last_error?`, `created_at`, `updated_at` | unique `(job_kind, job_key)`, index `state, run_after`, index `lease_expires_at` |
| `background_job_dead_letters` | `id`, `background_job_id`, `job_kind`, `job_key`, `payload_json`, `final_error`, `failed_at` | unique `background_job_id`, index `job_kind, failed_at` |
| `email_templates` | `template_key`, `locale`, `subject`, `body_text`, `body_html?`, `dir`, `status`, `updated_by_admin_id?`, `updated_at` | primary key `(template_key, locale)`, check `dir in (rtl,ltr)` |
| `email_queue` | `id`, `template_code`, `recipient_email`, `subject`, `body_json`, `status`, `attempts`, `scheduled_at`, `next_retry_at`, `created_at` | index `status, next_retry_at` |
| `email_delivery_log` | `id`, `email_queue_id`, `provider_message_id`, `status`, `error_code?`, `delivered_at`, `created_at` | index `email_queue_id` |
| `routing_cache` | `id`, `provider`, `pickup_hash`, `dropoff_hash`, `distance_km`, `duration_min`, `confidence`, `route_polyline?`, `expires_at`, `created_at` | unique `(provider, pickup_hash, dropoff_hash)`, index `expires_at` |
| `rate_limit_events` | `id`, `scope`, `identifier_hash`, `ip_address_hash`, `user_id?`, `request_id`, `decision`, `retry_after_seconds?`, `created_at` | index `scope, identifier_hash, created_at`, index `user_id, created_at` |
| `monitor_alerts` | `id`, `alert_code`, `severity`, `scope_type`, `scope_id`, `payload_json`, `status`, `created_at`, `resolved_at` | index `status`, index `severity` |
| `job_recovery_records` | `id`, `job_name`, `last_success_at`, `last_attempt_at`, `last_error`, `recovery_state`, `created_at` | unique `job_name` |

### 9.9 ERD rules

- `users` هو الأصل لكل الحسابات.
- `users.permissions_mask` default = 0 ويُستخدم فقط للأدوار الإدارية/الشبه إدارية، بينما `super_admin` يحتفظ بالقناع الكامل.
- `drivers.user_id` فريد ويمثل extension لحساب `users`.
- `trips.customer_id` و`trips.driver_id` يربطان العميل والسائق، و`trips` يحتفظ ب`estimate_id` ولقطة التسوية `settlement_method` ولقطة الخصم `applied_promo_id?` و`quoted_discount_amount?`.
- `trip_messages.trip_id` و`trip_conversations.trip_id` يربطان المحادثة بالرحلة.
- `trip_messages.client_message_id` و`support_messages.client_message_id` هما مفاتيح dedupe للرسائل القادمة من العميل.
- `trip_ratings.trip_id` فريد ويحفظ درجة العميل وتعليقه بعد نهاية الرحلة أو auto-close.
- `payments.trip_id` فريد لأن الرحلة تملك تسوية مباشرة واحدة.
- `driver_vehicle_history` لا يعدل الرحلات القديمة.
- `admin/vehicle-kyc-reset-requests` هو سطح مراجعة إداري على `driver_vehicle_change_requests`.
- عند إنشاء `vehicle_type` جديد، يجب إنشاء خطط اشتراك افتراضية (`subscription_plans`) لكل تركيبة `gender + duration` (`male`/`female` × `monthly`/`semi_annual`/`annual`) مع أسعارها في `subscription_plan_prices` قبل أن يتمكن أي سائق من تسجيل مركبة من هذا النوع.
- `break_policies` جدول مرجعي ثابت لكل `BreakKind`، والواجهة تدير المدد والحدود من خلاله لا من خلال قيم حرة.
- `driver_subscriptions.mypay_session_id` حقل lookup فقط وليس مفتاح uniqueness؛ idempotency تُفرض عبر `mypay_transactions.event_id`.
- `file_objects.file_ref` هو المرجع الوحيد المسموح للواجهة؛ لا يظهر `bucket` أو `object_key_ciphertext` في أي DTO عام.
- ملفات KYC وصور الإثبات لا تحفظ في SQLite ولا تقرأ قبل `scan_state = clean` إلا لصلاحية أمنية محددة وسجل audit.
- إعدادات `is_secret = true` تعاد دائمًا بـ `masked_value = ********` و`fingerprint` اختياري؛ لا يوجد reveal endpoint حتى لـ `super_admin`.
- `email_templates` يجب أن تحتوي `ar_LY` مع `dir = rtl` و`en` مع `dir = ltr` لكل `EmailTemplateKey` إنتاجي.
- `push_devices.token_hash` يخزن token hash فقط، والإرسال يتم من `notification_outbox` ولا يغير حقيقة الرحلة أو الدفع.
- `background_jobs` تستخدم leases بساعة الخادم فقط، وكل job يصبح `dead_letter` بعد `max_attempts` مع حفظ payload وخطأ نهائي.
- REST rate limits تنفذ قبل controller transaction، وتسجل قرارات throttle الأمنية في `rate_limit_events` و`auth_audit_log` عند مسارات auth.
- `routing_cache` لا يغير لقطة السعر المثبتة في الرحلة؛ أي route منخفض الثقة يظهر عبر `routing_confidence = low`.
- كل audit وvisibility وfinancial table append-only.

## 10) Transaction Boundaries

| boundary | atomic writes | must not happen inside the same transaction |
| --- | --- | --- |
| auth register/login/refresh/logout | user/session rows, auth audit, refresh token replacement; token_version bump only for global revocation | external email send, websocket broadcast |
| REST rate limit throttle | `rate_limit_events`, auth audit عند مسارات المصادقة، `Retry-After` calculation | credential-specific error detail أو أي كشف account enumeration |
| driver document upload | document row, driver status shift, audit | file upload retries after commit |
| file upload intent | `file_objects` pending row, checksum metadata, retention class, audit | binary file bytes in SQLite, raw object key in response |
| file upload completion | object-storage HEAD verification, clean-state transition, upload audit | accepting a missing, wrong-size, or wrong-checksum object |
| signed file access | `file_access_audit`, short-lived signed URL metadata | signed URL longer than `file_signed_access_ttl_seconds`, raw object key reveal |
| driver final approval | driver row, queue marker reset, KYC approval audit; إذا كانت `promo_campaign_active = true` ضمن النطاق تنشأ تلقائياً `driver_subscription_exemptions` بمدة `promo_campaign_free_months` ومصدر `SYSTEM_PROMO` | dispatch generation before commit |
| vehicle type create with default plans | vehicle type row, default subscription plans, default plan prices, audit | committing vehicle type without matching default plans |
| trip create | trip row, estimate lock, price snapshot, client_request_id dedupe, runtime projection seed, audit | driver dispatch broadcast before commit |
| dispatch accept | offer status, trip state, driver presence state, queue marker changes | any second accept path |
| dispatch decline/timeout | offer status, counters, audit | trip state mutation unless no-driver path is closed |
| conversation message | message row, sequence number, client_message_id dedupe, audit | broadcast before commit |
| support ticket create/reply/reopen | ticket row, message row, state transition, client_message_id dedupe, audit | broadcast before commit |
| driver vehicle change request create | request row, audit | driver status mutation before commit |
| payment handshake answer | `payments` row updates, client_request_id dedupe, dispute open when needed, audit | marking confirmed before both answers exist |
| subscription checkout | subscription pending row, MyPay session record, price snapshot | activation before webhook |
| MyPay webhook | signature verification, provider event_id idempotency, subscription activation, audit | duplicate activation, non-idempotent replay |
| admin settings patch | setting row, audit, cache version bump | secrets revealed in response |
| background job lease/complete | job state, lease owner, attempts, recovery record or dead-letter row | external side effect before a valid lease exists |
| email or push delivery | outbox row lease, delivery log, attempt counter | mutating business state after provider send |
| break policy create/update/disable | break_policies row, audit, cache version bump | changing active break policy without durable record |
| panic create/ack/resolve | incident state, audit, websocket broadcast after commit | resolution before persist |
| queue movement / force offline | marker rows, driver state, audit | RAM-only demotion |

## 11) Runtime RAM Rebuild Rules

1. Start by loading `system_settings` (including promo campaign flags: `promo_campaign_active`, `promo_campaign_free_months`, `promo_campaign_eligibility_window`), `break_policies`, permissions, and feature flags.
2. Load active users, driver presence, driver KYC states, subscriptions, exemptions, and breaks.
3. Load open trips and their latest durable state.
4. Load non-expired dispatch offers and sort them by `expires_at`. Any offer whose expiry elapsed while the process was down is marked `expired` during rebuild, and any driver left in `dispatch_pending` on that dead offer is restored to `online_idle` before ready state.
5. Rebuild H3 queues from `driver_queue_markers`, `active_h3_cell_8`, `gender`, `vehicle_type_id`, `queue_joined_at`, `last_assigned_at`, break state, and demotion state. If heartbeat returns within `heartbeat_recovery_grace_seconds`, preserve the original `queue_joined_at`; otherwise treat the re-entry as fresh eligibility.
6. Rebuild conversations from `trip_conversations` and `trip_messages`.
7. Rebuild payment handshakes and dispute tickets.
8. Rebuild panic incidents and support tickets.
9. Treat durable state as source of truth whenever it disagrees with RAM.
10. Do not emit websocket events during rebuild; only after the service reaches ready state.

Rules that must hold:

- `RAM` may be stale temporarily; durable state may not.
- A driver in break or stale heartbeat state must not re-enter a queue until durable eligibility says so.
- `queue_joined_at` بعد a cell switch is always new; old seniority does not move across cells.
- The only reinstatement that preserves the original `queue_joined_at` is a customer cancellation that was not caused by the driver.
- **سياسة إعادة الطابور العادل (Queue Re-entry Policy):**
    - في حال إلغاء العميل للرحلة (دون خطأ من السائق): يعاد السائق للطابور باستخدام `queue_joined_at` الأصلي، مما يضمن عودته لرأس الطابور رياضياً عبر `priority-queue`.
    - في حال الإلغاء بسبب السائق (رفض، timeout، أو إلغاء بعد القبول): يمنح السائق طابعاً زمنياً جديداً `queue_joined_at = current_time` مما يرسله لآخر الطابور.
- GPS jitter does not trigger queue movement until debounce/hysteresis passes.
- Clients and drivers refetch canonical truth on every reconnect through `getActiveTrip` and `getTripConversation`; missed websocket events are never replayed.
- `driver.publishBatchLocation` is the reconnect compensation path for buffered GPS samples after disconnect.
- All timeout, age, and dedupe decisions use server time only, never device time.

## 12) Fixtures and Examples

### 12.1 Customer register request

`full_name` optional هنا، ويظهر فقط عندما يختاره العميل أثناء التسجيل.

```json
{
  "full_name": "Sara Ali",
  "email": "sara@example.com",
  "phone": "+218912345678",
  "gender": "female",
  "password": "StrongPassword#1",
  "password_confirm": "StrongPassword#1"
}
```

### 12.2 Customer register response

```json
{
  "request_id": "req_01",
  "data": {
    "access_token": "jwt-access",
    "refresh_token": "jwt-refresh",
    "token_type": "Bearer",
    "expires_in": 3600,
    "session": {
      "user_id": "usr_01",
      "role": "customer",
      "gender": "female",
      "token_version": 0
    }
  }
}
```

### 12.3 Driver register request

```json
{
  "full_name": "Ali Omar",
  "birth_date": "1992-04-17",
  "gender": "male",
  "email": "ali.driver@example.com",
  "primary_phone": "+218912345679",
  "primary_phone_network": "Madar",
  "secondary_phone": "+218918888888",
  "secondary_phone_network": "Libyana",
  "vehicle_type_id": "veh_moto",
  "vehicle_plate_number": "12345",
  "vehicle_brand": "Honda",
  "vehicle_model": "CB125",
  "vehicle_color": "white",
  "password": "StrongPassword#1",
  "password_confirm": "StrongPassword#1"
}
```

### 12.4 Driver register response

```json
{
  "request_id": "req_02",
  "data": {
    "access_token": "jwt-access",
    "refresh_token": "jwt-refresh",
    "token_type": "Bearer",
    "expires_in": 3600,
    "session": {
      "user_id": "usr_driver_01",
      "role": "driver",
      "gender": "male",
      "token_version": 0
    }
  }
}
```

### 12.5 Trip create request

```json
{
  "pickup": { "lat": 32.8872, "lng": 13.1913, "text": "Tripoli Center" },
  "dropoff": { "lat": 32.8133, "lng": 13.1655, "text": "Airport Road" },
  "vehicle_type_id": "veh_moto",
  "payment_method": "onepay",
  "estimate_id": "est_01",
  "client_request_id": "req_trip_create_01",
  "promo_code": "SUMMER10"
}
```

### 12.6 Trip create response

```json
{
  "data": {
    "id": "trip_01",
    "estimate_id": "est_01",
    "trip_state": "matching",
    "customer_id": "usr_01",
    "driver_id": null,
    "gender": "female",
    "vehicle_type_id": "veh_moto",
    "settlement_method": "onepay",
    "applied_promo_id": "promo_01",
    "quoted_discount_amount": "2.000",
    "pickup_h3_cell_8": "882b8d...",
    "pickup": { "lat": 32.8872, "lng": 13.1913, "text": "Tripoli Center" },
    "dropoff": { "lat": 32.8133, "lng": 13.1655, "text": "Airport Road" },
    "quoted_currency": "LYD",
    "quoted_base_fare": "10.000",
    "quoted_total_fare": "12.500",
    "dispatch_ring": 0,
    "created_at": "2026-07-05T21:20:00Z",
    "assigned_at": null,
    "started_at": null,
    "completed_at": null,
    "cancelled_at": null
  }
}
```

### 12.7 Customer payment answer fixture

```json
{
  "answer": "yes",
  "client_request_id": "req_pay_01",
  "external_ref_id": "onepay_ref_123",
  "proof_image_ref": "fileobj_receipt_123",
  "note": "Paid by local transfer"
}
```

### 12.8 MyPay webhook fixture

```json
{
  "event_id": "mypay_evt_01",
  "event_type": "subscription.payment.succeeded",
  "provider_session_id": "sess_123",
  "provider_reference": "ref_456",
  "driver_subscription_id": "sub_01",
  "amount": "20.000",
  "currency": "LYD",
  "signature": "provider-hmac"
}
```

### 12.9 Dispatch ride request event

```json
{
  "type": "dispatch.ride_request",
  "event_id": "evt_01",
  "sent_at": "2026-07-05T21:20:00Z",
  "payload": {
    "trip_id": "trip_01",
    "offer_id": "offer_01",
    "queue_key": "882b8d...|female|veh_moto",
    "pickup": { "text": "Tripoli Center" },
    "dropoff": { "text": "Airport Road" },
    "eta_seconds": 420,
    "distance_km": "4.8"
  }
}
```

## 13) Acceptance Tests Per Module

| module | acceptance tests |
| --- | --- |
| auth | register customer and driver, login with Argon2id hash, refresh replaces refresh token without touching other sessions, global revocation bumps token_version, logout revokes refresh token, driver password recovery is possible because email is required, wrong credentials return `ERR_AUTH_INVALID_CREDENTIALS` |
| driver KYC | upload 8 required documents, reject incomplete file set, rejected/expired drivers can resubmit docs back to `under_review`, final approval blocked until background check passes, approved driver can see subscription plans only for `gender + vehicle_type_id` |
| dispatch | trip create stores estimate_id and price snapshot, first matching driver gets offer, accept commits exactly once, decline/timeout never changes the winner, matching exhaustion cancels the trip with `no_driver_available`, no cross-gender or cross-vehicle fallback occurs |
| trip lifecycle | trip transitions only through allowed FSM states, complete opens payment handshake server-side before broadcast, arrive/start/complete persist before broadcast, cancel reasons are stored, completed trips auto-close to `rated` after the retention window |
| conversation | no conversation before `driver_assigned`, only trip participants can send messages, first GET or first message lazily creates the conversation after assignment, sequence numbers are server-side and monotonic, messages persist before websocket broadcast, frozen conversations expire after retention if no dispute exists |
| payment handshake | customer yes moves to pending driver confirmation, `not_started` can timeout into dispute, denied answers flow through `customer_denied`/`driver_denied` before dispute, disputed handshakes are terminal and resolved through `dispute_tickets`, no platform money movement occurs |
| subscription | checkout requires approved driver after MyPay contract confirmation, plan is scoped by `gender + vehicle_type_id + duration`, webhook activates idempotently by `event_id` only after provider payloads are frozen, grace renewals reactivate, expired renewal creates a new row, promo exemptions can reach `exempted`, discount shows original and final price, day credits either extend active/grace subscriptions or stay pending for the next one |
| support and panic | customer can list/read/reply/reopen support tickets, driver can create support tickets, driver can read trip conversation and create panic incidents, resolved support tickets auto-close after the configured window, both sides of an active trip can open panic, all support replies and panic incidents persist before broadcast |
| driver ops | driver can submit vehicle change requests and view trip history, approved drivers can read subscription plans only for their scope, break start/end uses fixed break kinds with policy rows, vehicle/KYC reset review keeps history intact |
| admin | permissions gate each route, settings are masked, KYC approval writes audit, dispute resolution writes audit, vehicle type creation with default plans is atomic, break policy CRUD is audited, vehicle and plan changes never bypass server rules, customer violation points and suspension/reactivation are audited, subscription day credits are logged in financial_audit with application tracking |
| runtime rebuild | restart reconstructs active trips, offers, queues, conversations, payments, panic, support tickets, and settings from durable state, expired offers are marked expired on boot, drivers stuck on dead offers return to `online_idle`, reconnect uses `getActiveTrip` and `getTripConversation`, `driver.publishBatchLocation` handles buffered GPS after reconnect, and durable state wins over RAM |
| database | every table has explicit PK/FK/index rules, append-only audit tables never mutate, unique constraints prevent duplicate tokens, trips by `client_request_id`, messages, subscriptions, active `break_kind` policies, `client_message_id`, and MyPay events |
| websocket | envelope fields are present on every event, invalid payloads return `ERR_WS_INVALID_PAYLOAD`, unknown namespaces are rejected, `driver.location` uses its own bucket, `dispatch.accept` and `dispatch.decline` are idempotent on `offer_id`, abusive clients are closed with `4004` |
| files | upload intent creates `file_objects` metadata only, no file bytes enter SQLite, signed access expires within `file_signed_access_ttl_seconds`, KYC/proof access is permission-gated and audited, retention purge skips active disputes and legal holds |
| REST rate limiting | auth login/register/password reset throttle by IP and identifier, generic auth failure responses prevent enumeration, `Retry-After` is returned on 429, admin read/write buckets are separate from user buckets |
| background jobs | workers acquire leases before side effects, retries use bounded exponential backoff with jitter, jobs are idempotent by `job_kind + job_key`, failed jobs move to `background_job_dead_letters` after `job_max_attempts` |
| push and email | push device tokens are hashed, disabled devices stop delivery, app-closed notifications contain only event hints and require REST refetch, `ar_LY` email templates render RTL, email and push queues log delivery attempts |
| routing | OSRM self-hosted route returns high/medium confidence within 5 seconds, timeout produces `fallback_geodesic` with `routing_confidence = low`, low-confidence is visible to clients and does not mutate a committed trip price |
| API versioning and frontend state | public REST paths resolve under `/api/v1`, unsupported WebSocket `protocol_version` is rejected, reconnect refetches `getActiveTrip` and conversation truth, offline outbox mutations require `client_request_id` |

## 14) Blockers

- `MyPay` provider payload schema, HMAC header naming, signature canonicalization, webhook event catalog, and provider delivery timeline are not frozen in this project source. Paid subscription checkout/webhook integration must not be implemented or enabled until the provider contract is confirmed. Non-paid subscription paths such as admin exemptions, system promo exemptions, and day credits remain implementable.
- Any additional transport-only error code not listed in `ERR` catalog above must be added to this document before implementation.
- If a new business state, endpoint, event, or table becomes necessary, this document must be updated first; code cannot be the source of truth.

## 15) Definition of Ready

Implementation may start only when all of the following are true:

- canonical enums are fixed;
- DTO names are fixed;
- REST endpoints and operation ids are fixed;
- WebSocket events and payload contracts are fixed;
- error catalog is fixed;
- FSM transitions are fixed;
- ERD tables, columns, indexes, and constraints are fixed;
- admin permissions and bitmask values are fixed;
- transaction boundaries are fixed;
- runtime RAM rebuild rules are fixed;
- file storage, retention, notification, background job, REST rate-limit, routing fallback, and API versioning rules are fixed;
- fixtures/examples exist for main requests and responses;
- acceptance tests per module are written.

## 16) ملحق التقارير والتحليلات (Analyst Reports Annex)

يتم توفير التقارير التالية لدور `analyst` لضمان كفاءة التشغيل:

| التقرير | الغرض | الأعمدة الأساسية |
| --- | --- | --- |
| **جودة المطابقة الجندرية** | تحليل فجوات العرض والطلب حسب الجنس | `h3_cell`, `requested_gender`, `available_drivers`, `success_rate` |
| **نزاعات الدفع المباشر** | تتبع مشاكل الـ OnePay والتحويلات | `trip_id`, `external_ref_id`, `dispute_reason`, `admin_decision` |
| **كثافة الطلب الجغرافي** | تحديد المناطق الساخنة (Heatmap) | `h3_cell_6`, `trip_count`, `peak_time`, `avg_fare` |
| **أداء الاشتراكات** | تحليل إيرادات المنصة من السائقين | `plan_id`, `active_subscriptions`, `renewal_rate`, `total_revenue` |

## 17) سياسة التعويض التشغيلي ونظام نقاط المخالفة (Direct P2P Settlement & Subscription Day Credits)

### 17.1 المبدأ العام

لا تملك المنصة حيازة أموال لثمن الرحلات ولا تستطيع إرجاع أو سحب أو تحويل مبالغ مالية حقيقية. لذلك فإن آلية التعويض الوحيدة المتاحة للسائقين هي أداة تشغيلية بحتة: منح أيام اشتراك مجانية (subscription day credits) عبر لوحة التحكم الإدارية. لا يجوز تحت أي ظرف إنشاء حركة أموال وهمية أو حقيقية داخل المنصة لأغراض التسوية.

### 17.2 نقاط المخالفة التراكمية للعميل (Rider Violation Points)

عند فتح نزاع وإثبات تهرب العميل من الدفع (عدم مطابقة التحويل البنكي، الهرب من النقد، أو أي إثبات آخر)، يقوم المشرف بإسناد نقاط مخالفة للعميل عبر endpoint `admin.incrementCustomerViolationPoints`. تسجل النقاط في جدول `direct_p2p_violation_points` مع `user_id`, `trip_id?`, `points`, `reason_code`, `admin_id`, و`created_at`.

حد التعليق التلقائي (Suspension Threshold): عند تجاوز مجموع نقاط المخالفة غير المسددة حدًا معينًا (قيمة افتراضية 3 نقاط قابلة للتكوين في `system_settings`)، يتم تعليق حساب العميل تلقائيًا:
- تُحدّث حالة `users.status` إلى `suspended`.
- تُلغى جلسة WebSocket النشطة للعميل فورًا.
- يُمنع العميل من طلب أي رحلات جديدة بكافة وسائل الدفع حتى إعادة التنشيط الإداري.

إعادة التنشيط: يمكن للمشرف إعادة تنشيط الحساب عبر `admin.reactivateCustomerAccount` مع سبب، ويتم تسجيل القرار في `auth_audit_log` وإعادة تعيين رصيد النقاط إلى الصفر.

### 17.3 تعويض السائق بأيام الاشتراك (Subscription Day Credits)

عندما يُحسم نزاع لصالح السائق (تهرب العميل من الدفع، أو تعذّر التحصيل)، لا يتم تحويل أي مبلغ مالي. بدلاً من ذلك:

1. يمنح المشرف السائق أيام اشتراك مجانية عبر endpoint `admin.grantSubscriptionDayCredits`.
2. تسجل الأيام في جدول `subscription_day_credits` مع `driver_id`, `trip_id?`, `days_credited`, `reason`, `admin_id`, `applied_at?`, `applied_subscription_id?`, و`created_at`.
3. تُوثّق المعاملة في `financial_audit` كقرار تعويضي تشغيلي (event_type = `subscription_day_credit_granted`).
4. إذا كان لدى السائق اشتراك `active` أو `grace_period` عند المنح، يمدد النظام `driver_subscriptions.ends_at` فورًا ويثبت `applied_at` و`applied_subscription_id`.
5. إذا لم يوجد اشتراك `active` أو `grace_period`، يبقى الرصيد pending في `subscription_day_credits` ويُطبق تلقائيًا على أول اشتراك لاحق يصبح `active`.

هذه الآلية هي البديل الوحيد المعتمد للتعويض المالي، وهي متسقة مع مبدأ أن المنصة لا تحتفظ بأموال ولا تقتطع عمولة ولا تنفذ مدفوعات.

### 17.4 مسار النزاع الكامل (Direct P2P Settlement Flow)

| الخطوة | الفعل | المسؤول | الأثر |
| --- | --- | --- | --- |
| 1 | ينشأ نزاع دفع عند denial/conflict/timeout | system | فتح `dispute_ticket` بحالة `open` |
| 2 | يراجع المشرف الأدلة (صورة الإيصال، محادثة الرحلة عند النزاع، سجل التحويل) | admin | يحفظ `resolution_code` و`resolution_notes` |
| 3 | إذا ثبت تهرب العميل: إسناد نقاط مخالفة | admin | تسجيل في `direct_p2p_violation_points` |
| 4 | إذا تجاوزت النقاط الحد: تعليق تلقائي للحساب | system | تحديث `users.status` = `suspended` + قطع WebSocket |
| 5 | منح السائق أيام اشتراك مجانية | admin | تسجيل في `subscription_day_credits` + `financial_audit` |
| 6 | إغلاق النزاع | admin | تحديث `dispute_ticket.status` إلى `resolved_driver_favor` أو `resolved_customer_favor` أو `dismissed` |
| 7 | إعادة التنشيط (عند الطلب) | admin | `admin.reactivateCustomerAccount` + إعادة تعيين نقاط المخالفة |

### 17.5 القواعد التشغيلية

- `direct_p2p_violation_points` جدول append-only؛ لا تحذف النقاط بل يُعاد تعيينها بالصفر عند إعادة التنشيط.
- أي منح أيام اشتراك يتطلب `trip_id?` و`reason` وسجل `admin_id` في جدول `financial_audit`.
- تطبيق الأيام يكون FIFO حسب `created_at` عند تراكم credits غير مطبقة.
- لا يجوز منح أيام اشتراك لرحلة لم تمر بنزاع موثق.
- حد التعليق التلقائي (افتراضي 3 نقاط) قابل للتكوين عبر `system_settings` بمفتاح `direct_p2p.suspension_threshold`.



