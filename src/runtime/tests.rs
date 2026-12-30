use super::*;

#[test]
fn parses_instance_listening_port() {
    assert_eq!(
        parse_listening_port(
            "0.19.635.365 I srv  server_on_li: listening on http://localhost:58152"
        ),
        Some(58152)
    );
    assert_eq!(
        parse_listening_port("listening on http://127.0.0.1:51997/metrics"),
        Some(51997)
    );
    assert_eq!(
        parse_listening_port("listening on http://[::1]:11434 "),
        Some(11434)
    );
}

#[test]
fn ignores_service_ready_line_and_garbage() {
    assert_eq!(
        parse_listening_port(
            "model unsloth/Qwen4-35B-A3B-GGUF:UD-IQ3_XXS is ready on http://0.0.0.0:11434"
        ),
        None
    );
    assert_eq!(
        parse_listening_port("listening on http://localhost:abc"),
        None
    );
    assert_eq!(parse_listening_port("no port here"), None);
    assert_eq!(parse_listening_port(""), None);
}
