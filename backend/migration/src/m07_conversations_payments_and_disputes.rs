use sea_orm_migration::prelude::*;
#[derive(DeriveMigrationName)]
pub struct Migration;
const UP: &str = r#"
CREATE TABLE trip_conversations (id TEXT PRIMARY KEY NOT NULL, trip_id TEXT NOT NULL UNIQUE, state TEXT NOT NULL, frozen_at DATETIME, retention_until DATETIME, created_at DATETIME NOT NULL, updated_at DATETIME NOT NULL, FOREIGN KEY(trip_id) REFERENCES trips(id)); CREATE INDEX idx_trip_conversations_state ON trip_conversations(state);
CREATE TABLE trip_messages (id TEXT PRIMARY KEY NOT NULL, trip_id TEXT NOT NULL, conversation_id TEXT NOT NULL, sequence_number INTEGER NOT NULL, message_id TEXT NOT NULL, client_message_id TEXT, sender_id TEXT NOT NULL, sender_role TEXT NOT NULL, body_ciphertext TEXT NOT NULL, body_sha256 TEXT NOT NULL, delivered_at DATETIME, read_at DATETIME, created_at DATETIME NOT NULL, UNIQUE(trip_id,sequence_number), UNIQUE(trip_id,message_id), UNIQUE(trip_id,client_message_id), FOREIGN KEY(trip_id) REFERENCES trips(id), FOREIGN KEY(conversation_id) REFERENCES trip_conversations(id)); CREATE INDEX idx_trip_messages_conversation ON trip_messages(conversation_id);
CREATE TABLE chat_audit_access (id TEXT PRIMARY KEY NOT NULL, trip_id TEXT NOT NULL, admin_id TEXT NOT NULL, reason TEXT NOT NULL, accessed_at DATETIME NOT NULL, expires_at DATETIME NOT NULL, FOREIGN KEY(trip_id) REFERENCES trips(id)); CREATE INDEX idx_chat_audit_trip_accessed ON chat_audit_access(trip_id,accessed_at);
CREATE TABLE payments (id TEXT PRIMARY KEY NOT NULL, trip_id TEXT NOT NULL UNIQUE, settlement_method TEXT NOT NULL, payment_state TEXT NOT NULL, customer_answer_client_request_id TEXT, driver_answer_client_request_id TEXT, customer_answer_at DATETIME, driver_answer_at DATETIME, customer_answer TEXT, driver_answer TEXT, dispute_ticket_id TEXT, proof_image_ref TEXT, external_ref_id TEXT, commission_rate TEXT NOT NULL DEFAULT '0', platform_collected_amount TEXT NOT NULL DEFAULT '0', proof_json TEXT NOT NULL DEFAULT '{}', created_at DATETIME NOT NULL, updated_at DATETIME NOT NULL, CHECK(commission_rate = '0'), CHECK(platform_collected_amount = '0'), FOREIGN KEY(trip_id) REFERENCES trips(id)); CREATE INDEX idx_payments_state ON payments(payment_state); CREATE INDEX idx_payments_external_ref ON payments(external_ref_id); CREATE INDEX idx_payments_customer_request ON payments(customer_answer_client_request_id); CREATE INDEX idx_payments_driver_request ON payments(driver_answer_client_request_id);
CREATE TABLE dispute_tickets (id TEXT PRIMARY KEY NOT NULL, trip_id TEXT NOT NULL, payment_id TEXT, status TEXT NOT NULL, opened_by_user_id TEXT NOT NULL, assigned_admin_id TEXT, resolution_code TEXT, resolution_notes TEXT, created_at DATETIME NOT NULL, closed_at DATETIME, FOREIGN KEY(trip_id) REFERENCES trips(id), FOREIGN KEY(payment_id) REFERENCES payments(id)); CREATE INDEX idx_disputes_status ON dispute_tickets(status); CREATE INDEX idx_disputes_trip ON dispute_tickets(trip_id);
CREATE TABLE financial_audit (id TEXT PRIMARY KEY NOT NULL, trip_id TEXT, payment_id TEXT, event_type TEXT NOT NULL, actor_user_id TEXT, payload_json TEXT NOT NULL, created_at DATETIME NOT NULL, FOREIGN KEY(trip_id) REFERENCES trips(id), FOREIGN KEY(payment_id) REFERENCES payments(id)); CREATE INDEX idx_financial_audit_event_created ON financial_audit(event_type,created_at);
"#;
const DOWN:&str="DROP TABLE financial_audit; DROP TABLE dispute_tickets; DROP TABLE payments; DROP TABLE chat_audit_access; DROP TABLE trip_messages; DROP TABLE trip_conversations;";
#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        m.get_connection().execute_unprepared(UP).await?;
        Ok(())
    }
    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        m.get_connection().execute_unprepared(DOWN).await?;
        Ok(())
    }
}
