use serde_json::Value;

#[derive(Clone, Debug, Default)]
pub struct EventSummary {
    pub final_message: Option<String>,
    pub malformed_lines: usize,
    pub turn_failed: bool,
}

/// Parses only complete JSONL records. Unknown event types are intentionally ignored.
pub fn parse_jsonl(input: &[u8], max_output: usize) -> EventSummary {
    let mut result = EventSummary::default();
    for line in input.split(|byte| *byte == b'\n') {
        if line.is_empty() {
            continue;
        }
        match serde_json::from_slice::<Value>(line) {
            Ok(value) => {
                result.turn_failed |=
                    value.get("type").and_then(Value::as_str) == Some("turn.failed");
                if value.get("type").and_then(Value::as_str) == Some("item.completed")
                    && let Some(text) = value.pointer("/item/text").and_then(Value::as_str)
                {
                    result.final_message = Some(text.chars().take(max_output).collect());
                }
            }
            Err(_) => result.malformed_lines += 1,
        }
    }
    result
}
