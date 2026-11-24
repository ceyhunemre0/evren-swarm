#![cfg(unix)]
use evren_swarm::{
    config::Config,
    worker::{SpawnRequest, WorkerManager, WorkerMode, WorkerState},
};
use std::{os::unix::fs::PermissionsExt, time::Duration};

fn fixture() -> (tempfile::TempDir, WorkerManager) {
    let dir = tempfile::tempdir().unwrap();
    let fake = dir.path().join("fake-codex");
    std::fs::write(&fake, "#!/bin/sh\nsleep 30\nprintf '%s\\n' '{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"OK\"}}'\n").unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o700)).unwrap();
    let config = Config {
        workspace_root: dir.path().to_path_buf(),
        evren_endpoint: "https://evren-llmapi.ssyz.org.tr/v1".into(),
        evren_model: "deepseek-v4.1-flash".into(),
        worker_timeout: Duration::from_secs(300),
        codex_bin: fake,
    };
    let manager = WorkerManager::new(config);
    (dir, manager)
}

fn request(dir: &tempfile::TempDir, timeout: u64) -> SpawnRequest {
    SpawnRequest {
        task: "test".into(),
        workspace: dir.path().to_path_buf(),
        mode: WorkerMode::ReadOnly,
        timeout: Some(Duration::from_secs(timeout)),
    }
}

async fn wait_for(manager: &WorkerManager, id: evren_swarm::worker::WorkerId, state: WorkerState) {
    for _ in 0..100 {
        if manager.status(id).await.unwrap().state == state {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("worker did not reach {state:?}");
}

#[tokio::test]
async fn running_cancel_and_queued_cancel_are_terminal() {
    let (dir, manager) = fixture();
    let mut ids = Vec::new();
    for _ in 0..4 {
        ids.push(manager.spawn(request(&dir, 60)).await.unwrap());
    }
    assert_eq!(
        manager.status(ids[3]).await.unwrap().state,
        WorkerState::Queued
    );
    manager.cancel(ids[3]).await.unwrap();
    assert_eq!(
        manager.result(ids[3]).await.unwrap().state,
        WorkerState::Cancelled
    );
    manager.cancel(ids[0]).await.unwrap();
    wait_for(&manager, ids[0], WorkerState::Cancelled).await;
    for id in ids.into_iter().skip(1).take(2) {
        manager.cancel(id).await.unwrap();
    }
}

#[tokio::test]
async fn queue_limit_and_timeout() {
    let (dir, manager) = fixture();
    let mut ids = Vec::new();
    for _ in 0..19 {
        ids.push(manager.spawn(request(&dir, 60)).await.unwrap());
    }
    assert!(manager.spawn(request(&dir, 60)).await.is_err());
    for id in ids {
        manager.cancel(id).await.unwrap();
    }
    let id = manager.spawn(request(&dir, 1)).await.unwrap();
    wait_for(&manager, id, WorkerState::TimedOut).await;
}
