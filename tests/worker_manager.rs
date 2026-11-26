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
    assert!(matches!(
        manager.result(ids[3]).await,
        Err(evren_swarm::error::Error::ResultNotReady)
    ));
    assert!(matches!(
        manager.result(ids[0]).await,
        Err(evren_swarm::error::Error::ResultNotReady)
    ));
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

#[tokio::test]
async fn rejects_other_workspace_even_inside_project() {
    let (dir, manager) = fixture();
    let child = dir.path().join("other");
    std::fs::create_dir(&child).unwrap();
    let mut request = request(&dir, 60);
    request.workspace = child;
    assert!(manager.spawn(request).await.is_err());
}

#[tokio::test]
async fn wait_expires_without_cancelling_and_wakes_all_waiters() {
    let (dir, manager) = fixture();
    let id = manager.spawn(request(&dir, 60)).await.unwrap();
    assert!(
        manager
            .wait(id, Duration::from_secs(1))
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        manager.status(id).await.unwrap().state,
        WorkerState::Running
    );
    let first = manager.clone();
    let second = manager.clone();
    let a = tokio::spawn(async move { first.wait(id, Duration::from_secs(10)).await.unwrap() });
    let b = tokio::spawn(async move { second.wait(id, Duration::from_secs(10)).await.unwrap() });
    manager.cancel(id).await.unwrap();
    assert_eq!(a.await.unwrap().unwrap().state, WorkerState::Cancelled);
    assert_eq!(b.await.unwrap().unwrap().state, WorkerState::Cancelled);
    assert_eq!(
        manager
            .wait(id, Duration::from_secs(1))
            .await
            .unwrap()
            .unwrap()
            .state,
        WorkerState::Cancelled
    );
    assert!(manager.wait(id, Duration::ZERO).await.is_err());
}

#[tokio::test]
async fn wait_receives_queued_cancellation_and_process_timeout() {
    let (dir, manager) = fixture();
    let mut ids = Vec::new();
    for _ in 0..4 {
        ids.push(manager.spawn(request(&dir, 1)).await.unwrap());
    }
    let id = ids[3];
    let waiting = manager.clone();
    let waiter =
        tokio::spawn(async move { waiting.wait(id, Duration::from_secs(10)).await.unwrap() });
    manager.cancel(id).await.unwrap();
    assert_eq!(waiter.await.unwrap().unwrap().state, WorkerState::Cancelled);
    assert_eq!(
        manager
            .wait(ids[0], Duration::from_secs(10))
            .await
            .unwrap()
            .unwrap()
            .state,
        WorkerState::TimedOut
    );
    assert!(matches!(
        manager
            .wait(Default::default(), Duration::from_secs(1))
            .await,
        Err(evren_swarm::error::Error::NotFound)
    ));
}
