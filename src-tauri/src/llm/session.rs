use crate::config::{LlmConfig, SessionInfo};
use crate::llm::client::LlmConnection;
use std::collections::VecDeque;
use std::sync::Arc;
use tokio::sync::Mutex;

struct PooledSession {
    conn: Arc<Mutex<LlmConnection>>,
    info: Arc<Mutex<SessionInfo>>,
}

pub struct SessionPool {
    config: LlmConfig,
    available: VecDeque<usize>,
    all: Vec<PooledSession>,
    next_id: u32,
}

impl SessionPool {
    pub fn new(config: LlmConfig) -> Self {
        Self {
            config,
            available: VecDeque::new(),
            all: Vec::new(),
            next_id: 0,
        }
    }

    pub async fn acquire(&mut self) -> (usize, Arc<Mutex<LlmConnection>>) {
        while let Some(idx) = self.available.pop_front() {
            let pooled = &self.all[idx];
            let conn = pooled.conn.lock().await;
            if !conn.is_near_limit() {
                drop(conn);
                return (idx, pooled.conn.clone());
            }
            drop(conn);
        }

        let id = format!("session-{}", self.next_id);
        self.next_id += 1;
        let conn = LlmConnection::new(self.config.clone(), id.clone());

        let info = SessionInfo {
            id,
            token_usage: conn.token_usage(),
            token_percent: conn.token_percent(),
            files_processed: 0,
        };

        let pooled = PooledSession {
            conn: Arc::new(Mutex::new(conn)),
            info: Arc::new(Mutex::new(info)),
        };

        self.all.push(pooled);
        let idx = self.all.len() - 1;
        (idx, self.all[idx].conn.clone())
    }

    pub async fn return_session(&mut self, index: usize) {
        if let Some(pooled) = self.all.get(index) {
            let mut info = pooled.info.lock().await;
            let conn = pooled.conn.lock().await;
            info.token_usage = conn.token_usage();
            info.token_percent = conn.token_percent();
            info.files_processed = conn.files_processed();
            let near_limit = conn.is_near_limit();
            drop(conn);
            drop(info);

            if !near_limit {
                self.available.push_back(index);
            }
        }
    }

    pub async fn status(&self) -> Vec<SessionInfo> {
        let mut results = Vec::new();
        for pooled in &self.all {
            let info = pooled.info.lock().await;
            results.push(info.clone());
        }
        results
    }

    #[allow(dead_code)]
    pub fn active_count(&self) -> usize {
        self.all.len()
    }

    #[allow(dead_code)]
    pub fn max_parallel(&self) -> u32 {
        self.config.max_parallel
    }
}

impl Default for SessionPool {
    fn default() -> Self {
        Self::new(LlmConfig::default())
    }
}
