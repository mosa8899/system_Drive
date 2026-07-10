use chrono::{Duration, Utc};
use sea_orm::{ConnectionTrait, Database, DatabaseBackend, Statement};
use sea_orm_migration::{MigratorTrait, SchemaManager};
use system_drive_migration::Migrator;

use super::{durable_runtime_rebuilder::RuntimeRebuilder, RuntimeState};

#[tokio::test]
async fn rebuild_expires_elapsed_offers_and_restores_durable_queue_projection() {
    let database = Database::connect("sqlite::memory:")
        .await
        .expect("in-memory SQLite connects");
    let manager = SchemaManager::new(&database);
    for migration in Migrator::migrations() {
        migration
            .up(&manager)
            .await
            .unwrap_or_else(|error| panic!("migration {} failed: {error}", migration.name()));
    }

    let now = Utc::now().naive_utc();
    let timestamp = now.format("%Y-%m-%d %H:%M:%S").to_string();
    let joined_at = (now - Duration::minutes(10))
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    let expired_at = (now - Duration::seconds(1))
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    let queue_key = "8928308280fffff:male:vehicle-1";
    let fixture = format!(
        "INSERT INTO users (id,role,permissions_mask,gender,full_name,email,phone,phone_network,password_hash,token_version,status,created_at,updated_at) VALUES \
         ('customer-1','customer',0,'female','Customer','customer@example.test','100','Madar','hash',0,'active','{timestamp}','{timestamp}'), \
         ('driver-user-1','driver',0,'male','Driver','driver@example.test','101','Madar','hash',0,'active','{timestamp}','{timestamp}'); \
         INSERT INTO vehicle_types (id,code,title,status,sort_order,created_at,updated_at) VALUES ('vehicle-1','sedan','Sedan','active',1,'{timestamp}','{timestamp}'); \
         INSERT INTO subscription_plans (id,code,gender,vehicle_type_id,duration,status,renewal_policy,created_at,updated_at) VALUES ('plan-1','sedan-monthly','male','vehicle-1','monthly','active','manual','{timestamp}','{timestamp}'); \
         INSERT INTO drivers (id,user_id,gender,birth_date,secondary_phone,secondary_phone_network,vehicle_type_id,vehicle_plate_number,vehicle_brand,vehicle_model,vehicle_color,driver_state,kyc_state,is_suspended,active_h3_cell_8,queue_joined_at,last_cell_changed_at,last_assigned_at,break_state,heartbeat_at,created_at,updated_at) VALUES ('driver-1','driver-user-1','male','1990-01-01','102','Madar','vehicle-1','1','Brand','Model','White','dispatch_pending','approved',0,'8928308280fffff','{joined_at}','{joined_at}',NULL,'none','{timestamp}','{timestamp}','{timestamp}'); \
         INSERT INTO driver_subscriptions (id,driver_id,plan_id,subscription_state,checkout_currency,checkout_amount,created_at,updated_at) VALUES ('subscription-1','driver-1','plan-1','active','LYD','0','{timestamp}','{timestamp}'); \
         INSERT INTO trips (id,estimate_id,client_request_id,customer_id,driver_id,vehicle_type_id,gender,trip_state,settlement_method,pickup_lat,pickup_lng,pickup_h3_cell_8,dropoff_lat,dropoff_lng,pickup_text,dropoff_text,estimated_distance_km,estimated_duration_min,quoted_currency,quoted_total_fare,quoted_base_fare,created_at) VALUES ('trip-1','estimate-1','request-1','customer-1','driver-1','vehicle-1','female','matching','cash','0','0','8928308280fffff','0','0','Pickup','Dropoff','1','1','LYD','1','1','{timestamp}'); \
         INSERT INTO dispatch_offers (id,trip_id,driver_id,queue_key,ring,status,expires_at,created_at) VALUES ('offer-expired','trip-1','driver-1','{queue_key}',0,'pending','{expired_at}','{timestamp}'); \
         INSERT INTO driver_queue_markers (id,driver_id,old_queue_key,new_queue_key,active_h3_cell_8,queue_joined_at,last_cell_changed_at,reason,source,created_at) VALUES ('marker-1','driver-1',NULL,'{queue_key}','8928308280fffff','{joined_at}','{joined_at}','restart','test','{timestamp}');"
    );
    database
        .execute(Statement::from_string(DatabaseBackend::Sqlite, fixture))
        .await
        .expect("runtime fixture inserts");

    let state = RuntimeState::new();
    RuntimeRebuilder::new(&database)
        .rebuild(&state)
        .await
        .expect("first rebuild succeeds");
    let first_snapshot = state.snapshot().await;

    assert!(state.is_ready());
    assert!(first_snapshot.dispatch_offers.is_empty());
    assert_eq!(
        first_snapshot.active_drivers["driver-1"].driver_state,
        "online_idle"
    );
    let first_queue = first_snapshot
        .h3_queues
        .values()
        .next()
        .expect("eligible driver enters the rebuilt H3 queue");
    assert_eq!(first_queue[0].driver_id, "driver-1");

    RuntimeRebuilder::new(&database)
        .rebuild(&state)
        .await
        .expect("second rebuild succeeds");
    let second_snapshot = state.snapshot().await;
    assert_eq!(second_snapshot.h3_queues, first_snapshot.h3_queues);
}
