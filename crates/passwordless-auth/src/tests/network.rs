//! The daily limit of one network: a default of 200, a host setting, and
//! one more count in the guarded insert of the issue batch.

use super::*;
use crate::sql::{self, SendSubject, Value};

#[test]
fn the_default_network_limit_is_200_a_day_and_a_host_can_change_it() {
    let limits = SendLimits::default();
    assert_eq!(limits.network_per_day(), 200);
    assert_eq!(DEFAULT_NETWORK_MAILS_PER_DAY, 200);
    let new = SendLimits::new(1, 1, 2, 3, 4, 5).unwrap();
    assert_eq!(new.network_per_day(), DEFAULT_NETWORK_MAILS_PER_DAY);
    assert_eq!(limits.with_network_per_day(7).unwrap().network_per_day(), 7);
    assert_eq!(
        limits.with_network_per_day(0),
        Err(Error::InvalidPolicy),
        "a limit is at least one"
    );
}

#[test]
fn the_issue_batch_binds_the_network_and_its_limit() {
    let (record, _, _) = issued(&keys(35));
    let (address, client, network) = ([1_u8; 32], [2_u8; 32], [3_u8; 32]);
    let send = SendSubject {
        limits: SendLimits::default().with_network_per_day(150).unwrap(),
        address_digest: &address,
        client_digest: &client,
        network_digest: &network,
    };
    let batch = sql::issue(&record, &send, None);
    let params = batch[0].params();
    assert_eq!(params.len(), 15);
    assert!(matches!(params[13], Value::Blob(bytes) if bytes == network));
    assert!(matches!(params[14], Value::Integer(150)));
}

#[test]
fn the_network_count_is_in_the_where_of_the_insert_and_records_the_network() {
    assert!(sql::RECORD_SEND.contains(
        "AND (SELECT count(*) FROM passwordless_sends \
         WHERE app = ?1 AND network_digest = ?14 AND sent_at > ?4 - 86400) < ?15"
    ));
    let insert = sql::RECORD_SEND.split("SELECT").next().unwrap();
    assert!(insert.contains("network_digest"), "{insert}");
    assert!(sql::SCHEMA.contains("ON passwordless_sends(app, network_digest, sent_at)"));
    assert!(sql::MIGRATION_0_3.contains("ON passwordless_sends(app, network_digest, sent_at)"));
    assert!(
        sql::MIGRATION_0_3
            .contains("ALTER TABLE passwordless_sends ADD COLUMN network_digest BLOB")
    );
}
