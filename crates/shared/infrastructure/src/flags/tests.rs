use std::time::Duration;

use shared_domain::port::flags::FlagEvaluator as _;

use super::{FlagsSettings, OfrepFeatureFlags};

const TIMEOUT: Duration = Duration::from_millis(200);

#[tokio::test]
async fn without_a_relay_every_flag_takes_its_default() {
    let flags = OfrepFeatureFlags::new(&FlagsSettings {
        ofrep_url: None,
        timeout: TIMEOUT,
        targeting_key: "orders".to_owned(),
    })
    .await;

    assert!(flags.evaluate("any", true).await);
    assert!(!flags.evaluate("any", false).await);
}

#[tokio::test]
async fn a_relay_url_the_provider_rejects_is_treated_as_no_relay() {
    let flags = OfrepFeatureFlags::new(&FlagsSettings {
        ofrep_url: Some("ftp://flags".to_owned()),
        timeout: TIMEOUT,
        targeting_key: "orders".to_owned(),
    })
    .await;

    assert!(flags.evaluate("any", true).await);
    assert!(!flags.evaluate("any", false).await);
}
