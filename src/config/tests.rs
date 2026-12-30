use super::*;

#[test]
fn parses_bool_values() {
    for value in ["1", "true", "True", "yes", "on", " true "] {
        assert_eq!(parse_bool_value("test", value).ok(), Some(true), "{value}");
    }
    for value in ["0", "false", "no", "off", ""] {
        assert_eq!(parse_bool_value("test", value).ok(), Some(false), "{value}");
    }
    assert!(parse_bool_value("test", "maybe").is_err());
}

#[test]
fn parses_metrics_interval() {
    assert_eq!(parse_metrics_interval("60").ok(), Some(60));
    assert!(parse_metrics_interval("0").is_err());
    assert!(parse_metrics_interval("abc").is_err());
    assert!(parse_metrics_interval("-1").is_err());
}
