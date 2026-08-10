# تاكسي — نظام حجز مركبات ومطابقة سائقين

## وثائق المشروع

- **`docs/architecture.md`** — السرد المعماري: الأهداف، الأدوار، سير العمل، الحالات والانتقالات، الذاكرة الحية، الأمن، المطابقة والطوابير، المخاطر، معايير القبول، ترتيب التنفيذ.
- **`docs/contracts.md`** — العقود التنفيذية: enums، DTOs، REST endpoints، WebSocket events، error catalog، FSM، ERD، transaction boundaries، RAM rebuild rules، fixtures، اختبارات القبول، المحددات.

## ملف الإعدادات

- **`.opencode/AGENTS.md`** — تكوين مساحة العمل، stack، validation targets، conventions.

## المرحلة 1 — الأساس (مكتملة)

تم بناء الطبقة التأسيسية للمشروع وفق ترتيب التنفيذ في `docs/architecture.md` (الخطوات 1–4):

### shared/ (TypeScript)
- العقود المشتركة: enums كاملة من §2، error catalog من §7، permissions bitmask من §3.
- DTOs للمصادقة والأغلفة (envelopes) من §4 و §5.1.
- Fixtures من §12.1–12.4.
- `npm --prefix shared run build` ينجح.

### backend/ (Rust + Loco.rs 0.16.4 + SeaORM 1.1 + SQLite WAL)
- **shared-runtime/**: Argon2id (OWASP m=19MiB/t=2/p=1)، JWT issue/verify، SHA-256-fingerprint.
- **migration/**: `m01_identity_auth`، `m02_settings_break_policies_recovery`، و`m03_password_reset_tokens`؛ وكلها تُنشأ وتُفهرس بصياغة SQLite صحيحة.
- **bootstrap/**: SQLite WAL enable، super_admin seed idempotent، default break policies seed.
- **controllers/**: `auth` (register customer/driver, login, refresh rotation, bearer logout/session، rate limiting، password-reset عبر SMTP)، `health` (live/ready)، `error` (StandardError مع IntoResponse).
- **models/**: 8 SeaORM entities، بما فيها password reset tokens المخزنة كـ hash.
- `cargo check/test/clippy --manifest-path backend/Cargo.toml` ينجح.
- 5 اختبارات تكاملية، تشمل password hash/JWT وتهيئة migrations كاملة على SQLite نظيفة.

### خارج النطاق
- MyPay / checkout مدفوع (blocked §14).
- رحلات، مطابقة H3، payment handshake، وواجهات Tauri.
- بقية الأسطح الإدارية والتشغيلية.

## المرحلة 5 — محادثة الرحلة الآمنة

- REST للعميل والسائق، وWebSocket مصادق عليه عبر `/api/v1/ws?protocol_version=1`.
- إنشاء كسول بعد إسناد السائق فقط، تحقق عضوية، ترتيب ذري، وidempotency لـ `client_message_id`.
- تخزين مشفر بـ AES-256-GCM، قائمة بث ثابتة لطرفي الرحلة، وتجميد تلقائي عند قراءة أو محاولة إرسال لاحقة بعد انتهاء الرحلة.
- `CHAT_ENCRYPTION_KEY` مطلوب عند بدء الخلفية، بصيغة base64url لمفتاح مكوّن من 32 بايت.

## المرحلة 7 — كتالوج خطط الاشتراك

- إدارة إدارية مدققة لعرض وإنشاء وتحديث وتعطيل خطط الاشتراك ضمن `gender + vehicle_type + duration`.
- أسعار مؤرخة بقيم عشرية ونوافذ سريان غير متداخلة؛ تحديث السعر يغلق النافذة السابقة داخل المعاملة نفسها.
- مسار السائق يعرض الخطط النشطة ذات السعر الساري فقط، بعد تقييدها بتصنيفه وموافقة KYC.

## بدء سريع

```bash
# عقود TypeScript
npm --prefix shared run build

# خلفية Rust
cargo check --manifest-path backend/Cargo.toml
cargo test  --manifest-path backend/Cargo.toml
cargo clippy --manifest-path backend/Cargo.toml
```

## إعدادات التشغيل المطلوبة

يجب توفير `JWT_SECRET` بطول 32 حرفاً على الأقل، و`CHAT_ENCRYPTION_KEY` كقيمة base64url لمفتاح بطول 32 بايت لتشفير محادثات الرحلات. لإنشاء المشرف الأول، وفّر معاً `SUPER_ADMIN_EMAIL` و`SUPER_ADMIN_PASSWORD`؛ لا توجد بيانات دخول افتراضية. لتفعيل استعادة كلمة المرور، وفّر `SMTP_HOST` و`SMTP_USERNAME` و`SMTP_PASSWORD` و`SMTP_FROM` و`PASSWORD_RESET_URL`.

راجع `docs/contracts.md` للعقود الثابتة قبل أي تنفيذ. راجع `docs/architecture.md` لفهم السياق قبل أي تصميم.
