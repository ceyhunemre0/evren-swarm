use super::*;
use crate::{
    config::{Config, MAX_TASK_BYTES},
    error::{Error, Result},
};
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

struct Record {
    request: SpawnRequest,
    state: WorkerState,
    result: Option<WorkerResult>,
    cancel: CancellationToken,
    completion: tokio::sync::watch::Sender<Option<WorkerResult>>,
}
struct Inner {
    records: HashMap<WorkerId, Record>,
    queue: VecDeque<WorkerId>,
    terminal: VecDeque<WorkerId>,
    running: usize,
}
#[derive(Clone)]
pub struct WorkerManager {
    config: Config,
    inner: Arc<Mutex<Inner>>,
}
impl WorkerManager {
    pub fn workspace_root(&self) -> &std::path::Path {
        &self.config.workspace_root
    }
    pub fn new(config: Config) -> Self {
        Self {
            config,
            inner: Arc::new(Mutex::new(Inner {
                records: HashMap::new(),
                queue: VecDeque::new(),
                terminal: VecDeque::new(),
                running: 0,
            })),
        }
    }
    pub async fn spawn(&self, request: SpawnRequest) -> Result<WorkerId> {
        if request.task.len() > MAX_TASK_BYTES {
            return Err(Error::InvalidRequest("task exceeds 32 KiB".into()));
        }
        if request
            .timeout
            .is_some_and(|t| t.is_zero() || t.as_secs() > crate::config::MAX_TIMEOUT_SECS)
        {
            return Err(Error::InvalidRequest(
                "timeout must be 1..=1800 seconds".into(),
            ));
        }
        let root = self.config.workspace_root.canonicalize()?;
        let workspace = request.workspace.canonicalize()?;
        if workspace != root {
            return Err(Error::Workspace(workspace));
        }
        let id = WorkerId::new();
        let mut i = self.inner.lock().await;
        if i.queue.len() + i.running >= MAX_RUNNING + MAX_QUEUED {
            return Err(Error::InvalidRequest("worker queue is full".into()));
        }
        i.records.insert(
            id,
            Record {
                request,
                state: WorkerState::Queued,
                result: None,
                cancel: CancellationToken::new(),
                completion: tokio::sync::watch::channel(None).0,
            },
        );
        i.queue.push_back(id);
        drop(i);
        self.pump().await;
        Ok(id)
    }
    fn pump(&self) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            loop {
                let id = {
                    let mut i = self.inner.lock().await;
                    if i.running >= MAX_RUNNING {
                        return;
                    }
                    let Some(id) = i.queue.pop_front() else {
                        return;
                    };
                    let Some(r) = i.records.get_mut(&id) else {
                        continue;
                    };
                    r.state = WorkerState::Running;
                    i.running += 1;
                    id
                };
                let this = self.clone();
                tokio::spawn(async move {
                    this.execute(id).await;
                });
            }
        })
    }
    async fn execute(&self, id: WorkerId) {
        let (request, cancel) = {
            let i = self.inner.lock().await;
            let r = i.records.get(&id).expect("record exists");
            (r.request.clone(), r.cancel.clone())
        };
        let lease = prepare_workspace(
            &self.config.workspace_root,
            &request.workspace,
            request.mode,
            &id.to_string(),
        );
        let result = match lease {
            Ok(lease) => {
                CodexProcess::new(self.config.clone())
                    .run(
                        id,
                        &request.task,
                        &lease.path,
                        request.mode,
                        request.timeout.unwrap_or(self.config.worker_timeout),
                        cancel,
                    )
                    .await
            }
            Err(e) => Err(e),
        };
        let mut i = self.inner.lock().await;
        i.running = i.running.saturating_sub(1);
        let terminal = if let Some(r) = i.records.get_mut(&id) {
            if !r.state.terminal() {
                let finished = result.unwrap_or_else(|e| WorkerResult {
                    id,
                    state: WorkerState::Failed,
                    output: String::new(),
                    output_truncated: false,
                    detail: Some(e.to_string()),
                });
                r.state = finished.state;
                r.completion.send_replace(Some(finished.clone()));
                r.result = Some(finished);
                true
            } else {
                false
            }
        } else {
            false
        };
        if terminal {
            i.terminal.push_back(id);
        }
        while i.terminal.len() > MAX_TERMINAL {
            if let Some(old) = i.terminal.pop_front() {
                i.records.remove(&old);
            }
        }
        drop(i);
        self.pump().await;
    }
    pub async fn list(&self) -> Vec<WorkerSnapshot> {
        let i = self.inner.lock().await;
        i.records
            .iter()
            .map(|(id, r)| WorkerSnapshot {
                id: *id,
                state: r.state,
                mode: r.request.mode,
                workspace: r.request.workspace.clone(),
            })
            .collect()
    }
    pub async fn status(&self, id: WorkerId) -> Result<WorkerSnapshot> {
        self.list()
            .await
            .into_iter()
            .find(|x| x.id == id)
            .ok_or(Error::NotFound)
    }
    pub async fn result(&self, id: WorkerId) -> Result<WorkerResult> {
        let i = self.inner.lock().await;
        let record = i.records.get(&id).ok_or(Error::NotFound)?;
        record.result.clone().ok_or(Error::ResultNotReady)
    }
    /// A wait timeout does not cancel the worker. Each waiter retains its own subscription.
    pub async fn wait(
        &self,
        id: WorkerId,
        timeout: std::time::Duration,
    ) -> Result<Option<WorkerResult>> {
        if timeout.is_zero() || timeout > std::time::Duration::from_secs(1800) {
            return Err(Error::InvalidRequest(
                "wait timeout must be 1..=1800 seconds".into(),
            ));
        }
        let mut completion = {
            let inner = self.inner.lock().await;
            inner
                .records
                .get(&id)
                .ok_or(Error::NotFound)?
                .completion
                .subscribe()
        };
        let wait = async {
            loop {
                if let Some(result) = completion.borrow_and_update().clone() {
                    return Ok(Some(result));
                }
                completion.changed().await.map_err(|_| Error::NotFound)?;
            }
        };
        match tokio::time::timeout(timeout, wait).await {
            Ok(result) => result,
            Err(_) => Ok(None),
        }
    }

    pub async fn cancel(&self, id: WorkerId) -> Result<()> {
        let mut i = self.inner.lock().await;
        let queued = {
            let r = i.records.get_mut(&id).ok_or(Error::NotFound)?;
            if r.state == WorkerState::Queued {
                r.state = WorkerState::Cancelled;
                r.result = Some(WorkerResult {
                    id,
                    state: WorkerState::Cancelled,
                    output: String::new(),
                    output_truncated: false,
                    detail: None,
                });
                r.completion.send_replace(r.result.clone());
                true
            } else {
                if r.state == WorkerState::Running {
                    r.cancel.cancel();
                }
                false
            }
        };
        if queued {
            i.queue.retain(|x| *x != id);
            i.terminal.push_back(id);
        }
        Ok(())
    }
}
