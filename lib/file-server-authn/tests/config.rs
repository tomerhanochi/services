use file_server_authn::prelude::*;

#[test]
fn oidc_settings_parse_without_runtime_resources() {
    let config: AuthConfig = toml::from_str(
        "[oidc]\nissuer='https://issuer.example'\nclient_id='files'\nredirect_uri='https://files.example/auth/callback'\n[oidc.users]\nsubject='alice'",
    )
    .unwrap();
    assert_eq!(config.oidc.issuer, "https://issuer.example");
}

#[test]
fn oidc_configuration_is_required() {
    assert!(toml::from_str::<AuthConfig>("").is_err());
    assert!(toml::from_str::<AuthConfig>("[static]\ndirectory='users'").is_err());
}

#[test]
fn secrets_are_redacted() {
    let config: AuthConfig = toml::from_str(
        "[oidc]\nissuer='https://issuer.example'\nclient_id='files'\nredirect_uri='https://files.example/auth/callback'\nclient_secret='top-secret'",
    )
    .unwrap();
    assert!(!format!("{config:?}").contains("top-secret"));
}
