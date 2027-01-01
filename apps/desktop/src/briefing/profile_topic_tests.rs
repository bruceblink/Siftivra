use super::*;

#[test]
fn old_profiles_read_and_topic_choices_round_trip() {
    let old = br#"{"schema_version":1,"scope":"local:test","personalization":true,"follows":[],"seen":[]}"#;
    let mut reader = decode(old, "local:test").unwrap();
    assert!(reader.rules().is_empty());
    assert!(reader.save_rule(TopicRule {
        id: 1,
        name: "Rust".into(),
        topic: "Rust".into(),
        aliases: vec!["Compiler".into()],
        exclusions: vec![],
        paused: true
    }));
    assert!(reader.dismiss_rule_match(2));
    let bytes = encode(&reader.state(), "local:test").unwrap();
    assert_eq!(
        decode(&bytes, "local:test").unwrap().state(),
        reader.state()
    );
    assert!(decode(&bytes, "local:other").is_err());
}
