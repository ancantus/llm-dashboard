use super::*;

#[test]
fn output_buffer_assigns_sequences_and_evicts_oldest() {
    let mut buffer = OutputBuffer::new();
    for index in 0..(OUTPUT_BUFFER_CAPACITY + 5) {
        buffer.push("stdout", &format!("line {index}"), index as i64);
    }
    assert_eq!(buffer.lines.len(), OUTPUT_BUFFER_CAPACITY);
    let first = buffer.lines.front().expect("buffer keeps newest lines");
    assert_eq!(first.seq, 6);
    assert_eq!(first.text, "line 5");
    assert_eq!(first.timestamp, "1970-01-01T00:00:00.005Z");
    let last = buffer.lines.back().expect("buffer has a last line");
    assert_eq!(last.seq, (OUTPUT_BUFFER_CAPACITY + 5) as u64);
}
