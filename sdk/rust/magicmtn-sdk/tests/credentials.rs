use magicmtn_sdk::plugin::{CredentialSpec, CredentialValues};
use std::collections::BTreeMap;

#[test]
fn optional_credentials_allow_workload_identity_and_provider_owned_json() {
    let optional = CredentialSpec { fields: vec![] };
    optional.validate().unwrap();
    optional
        .check_values(&CredentialValues(BTreeMap::new()))
        .unwrap();
    optional
        .check_values(&CredentialValues(
            [
                ("type".into(), "authorized_user".into()),
                ("account".into(), "".into()),
                ("refresh_token".into(), "fixture".into()),
            ]
            .into(),
        ))
        .unwrap();
    for (key, value) in [
        ("invalid-key".into(), "value".into()),
        ("token".into(), "x".repeat(65_537)),
    ] {
        assert!(optional
            .check_values(&CredentialValues([(key, value)].into()))
            .is_err());
    }
}

#[test]
fn required_credentials_still_reject_missing_empty_and_extra_fields() {
    let required = CredentialSpec {
        fields: vec!["API_KEY".into()],
    };
    for values in [
        BTreeMap::new(),
        [("API_KEY".into(), "".into())].into(),
        [
            ("API_KEY".into(), "fixture".into()),
            ("EXTRA".into(), "value".into()),
        ]
        .into(),
    ] {
        assert!(required.check_values(&CredentialValues(values)).is_err());
    }
    required
        .check_values(&CredentialValues(
            [("API_KEY".into(), "fixture".into())].into(),
        ))
        .unwrap();
}
