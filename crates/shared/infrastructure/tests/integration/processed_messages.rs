//! The log of the processed messages against PostgreSQL.

use std::time::Duration;

use shared_domain::port::consumption::{Claim, MessageKey, ProcessedMessages as _};
use shared_domain::value_object::uuid::Uuid;
use shared_infrastructure::persistence::MIGRATOR;
use shared_infrastructure::persistence::processed_messages::{
    PgProcessedMessages, ProcessedWindow,
};
use sqlx::PgPool;

const WINDOW: ProcessedWindow = ProcessedWindow {
    lease: Duration::from_mins(5),
    retention: Duration::from_hours(24),
};

fn key(number: u128, event_type: &str) -> MessageKey {
    MessageKey {
        event_id: Uuid::from_uuid(uuid::Uuid::from_u128(number)),
        event_type: event_type.to_owned(),
    }
}

fn log(pool: &PgPool) -> PgProcessedMessages {
    PgProcessedMessages::new(pool.clone(), WINDOW)
}

/// Moves every time of the log into the past, as a clock that ran on would.
async fn let_time_pass(pool: &PgPool, seconds: f64) {
    sqlx::query(
        "UPDATE processed_messages SET \
         lease_expires_at = lease_expires_at - make_interval(secs => $1), \
         expires_at = expires_at - make_interval(secs => $1)",
    )
    .bind(seconds)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_new_message_is_started_and_a_second_claim_finds_it_in_flight(pool: PgPool) {
    let first = log(&pool).claim(&key(1, "thing.created")).await.unwrap();
    let second = log(&pool).claim(&key(1, "thing.created")).await.unwrap();

    assert_eq!((first, second), (Claim::Started, Claim::InFlight));
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_completed_message_is_a_duplicate_until_its_retention_ends(pool: PgPool) {
    let message = key(1, "thing.created");
    log(&pool).claim(&message).await.unwrap();
    log(&pool).complete(&message).await.unwrap();

    let within = log(&pool).claim(&message).await.unwrap();
    let_time_pass(&pool, 90_000.0).await;
    let after = log(&pool).claim(&message).await.unwrap();

    assert_eq!((within, after), (Claim::Duplicate, Claim::Started));
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn the_same_event_id_with_another_type_is_another_message(pool: PgPool) {
    let created = log(&pool).claim(&key(1, "thing.created")).await.unwrap();
    let removed = log(&pool).claim(&key(1, "thing.removed")).await.unwrap();

    assert_eq!((created, removed), (Claim::Started, Claim::Started));
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_lease_that_ran_out_is_taken_over(pool: PgPool) {
    let message = key(1, "thing.created");
    log(&pool).claim(&message).await.unwrap();

    let_time_pass(&pool, 240.0).await;
    let held = log(&pool).claim(&message).await.unwrap();
    let_time_pass(&pool, 120.0).await;
    let taken = log(&pool).claim(&message).await.unwrap();

    assert_eq!((held, taken), (Claim::InFlight, Claim::Started));
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_released_message_can_be_claimed_again(pool: PgPool) {
    let message = key(1, "thing.created");
    log(&pool).claim(&message).await.unwrap();

    log(&pool).release(&message).await.unwrap();

    assert_eq!(log(&pool).claim(&message).await.unwrap(), Claim::Started);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn releasing_never_forgets_a_completed_message(pool: PgPool) {
    let message = key(1, "thing.created");
    log(&pool).claim(&message).await.unwrap();
    log(&pool).complete(&message).await.unwrap();

    log(&pool).release(&message).await.unwrap();

    assert_eq!(log(&pool).claim(&message).await.unwrap(), Claim::Duplicate);
}

#[sqlx::test(migrations = false)]
async fn a_database_without_the_table_fails_every_operation(pool: PgPool) {
    let message = key(1, "thing.created");

    assert!(log(&pool).claim(&message).await.is_err());
    assert!(log(&pool).complete(&message).await.is_err());
    assert!(log(&pool).release(&message).await.is_err());
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn only_expired_entries_are_purged_and_in_bounded_batches(pool: PgPool) {
    for number in 1..=3 {
        log(&pool)
            .claim(&key(number, "thing.created"))
            .await
            .unwrap();
    }
    let_time_pass(&pool, WINDOW.retention.as_secs_f64() + 1.0).await;
    log(&pool).claim(&key(4, "thing.created")).await.unwrap();

    let first = log(&pool).purge_expired(2).await.unwrap();
    let second = log(&pool).purge_expired(10).await.unwrap();
    let third = log(&pool).purge_expired(10).await.unwrap();

    assert_eq!((first, second, third), (2, 1, 0));
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM processed_messages")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 1);
}
