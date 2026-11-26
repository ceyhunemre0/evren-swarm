use evren_swarm::{
    config::MAX_TASK_BYTES,
    worker::{WorkerState, parse_jsonl},
};

#[test]
fn malformed_jsonl_is_ignored_without_panicking() {
    let events = parse_jsonl(b"{bad}\n{\"type\":\"unknown\"}\n", 1024);
    assert_eq!(events.malformed_lines, 1);
}
#[test]
fn terminal_states_are_not_running() {
    assert!(WorkerState::Cancelled.terminal());
    assert!(WorkerState::TimedOut.terminal());
    assert!(!WorkerState::Running.terminal());
}
#[test]
fn task_bound_is_documented_in_code() {
    assert_eq!(MAX_TASK_BYTES, 32 * 1024);
}

#[test]
fn failed_turn_is_distinct_from_metadata_warning() {
    let warning = parse_jsonl(
        br#"{"type":"item.completed","item":{"type":"error","message":"metadata warning"}}"#,
        1024,
    );
    assert!(!warning.turn_failed);
    let failed = parse_jsonl(
        br#"{"type":"turn.failed","error":{"message":"provider failure"}}"#,
        1024,
    );
    assert!(failed.turn_failed);
}
