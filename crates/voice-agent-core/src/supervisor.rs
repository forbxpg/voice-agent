use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use voice_agent_proto::{MAX_CHUNK_SAMPLES, ModelSpec, WorkerEvent, WorkerRequest};

use crate::supervisor::{
    process::{ProcessError, WorkerProcess},
    restart::{AfterCrash, CrashHistory, RestartPolicy},
};

pub mod process;
pub mod restart;

#[derive(Debug, Clone)]
pub struct SupervisorConfig {
    pub worker_path: PathBuf,
    pub policy: RestartPolicy,

    /// From start to hello
    pub startup_timeout: Duration,

    /// From load to ready
    pub load_timeout: Duration,

    /// From `Chunk` to its text
    pub chunk_timeout: Duration,
}

impl SupervisorConfig {
    pub fn new(worker_path: impl Into<PathBuf>) -> Self {
        Self {
            worker_path: worker_path.into(),
            policy: RestartPolicy::default(),
            startup_timeout: Duration::from_secs(10),
            load_timeout: Duration::from_secs(120),
            chunk_timeout: Duration::from_secs(30),
        }
    }
}

/// Why a request to the supervisor failed.
#[derive(Debug, thiserror::Error)]
pub enum SupervisorError {
    #[error("the worker process cannot load the model: {0}")]
    LoadRefused(String),

    #[error("the chunk has {0} samples, at most {MAX_CHUNK_SAMPLES} fit in a frame")]
    ChunkTooLong(usize),

    #[error("the worker error")]
    Worker(#[source] process::ProcessError),

    #[error("the worker answered out of turn: {0:?}")]
    UnexpectedWorkerAnswer(Box<WorkerEvent>),

    #[error("the worker keeps crashing; gave up until reset")]
    GaveUp,

    #[error("no model is loaded")]
    NoModel,
}

#[derive(Debug)]
pub struct Supervisor {
    config: SupervisorConfig,
    process: Option<process::WorkerProcess>,
    model: Option<ModelSpec>,
    crashes: CrashHistory,
    gave_up: bool,
}

impl Supervisor {
    /// Creates the supervisor; the worker starts on the first request.
    pub fn new(config: SupervisorConfig) -> Self {
        Self {
            crashes: CrashHistory::new(config.policy),
            gave_up: false,
            process: None,
            model: None,
            config,
        }
    }

    /// Load `spec` into the worker, replacing the current model.
    pub fn load(&mut self, spec: ModelSpec) -> Result<(), SupervisorError> {
        // Clear previous model and load a new one for the new process.
        self.model = None;
        let process = self.take_worker()?;
        self.load_into(process, spec)
    }

    /// Recognize one chunk of a dictation session.
    ///
    /// When `last` is set, also wait for the worker to close the session.
    pub fn transcribe(
        &mut self,
        session: u64,
        seq: u32,
        samples: Vec<i16>,
        last: bool,
    ) -> Result<String, SupervisorError> {
        if self.gave_up {
            return Err(SupervisorError::GaveUp);
        }
        if self.model.is_none() {
            return Err(SupervisorError::NoModel);
        }
        // Проверяем ДО take_worker: процесс остаётся на месте, ничего не ломается.
        if samples.len() > MAX_CHUNK_SAMPLES {
            return Err(SupervisorError::ChunkTooLong(samples.len()));
        }

        let mut process = self.take_worker()?;
        let timeout = self.config.chunk_timeout;
        let request = WorkerRequest::Chunk {
            session,
            seq,
            samples,
            last,
        };
        let text = match Self::exchange(&mut process, &request, timeout) {
            Ok(WorkerEvent::ChunkText {
                session: s,
                seq: sq,
                text: t,
            }) if s == session && sq == seq => t,
            Ok(other) => {
                return Err(self.crashed(SupervisorError::UnexpectedWorkerAnswer(Box::new(other))));
            }
            Err(err) => {
                return Err(self.crashed(SupervisorError::Worker(err)));
            }
        };
        if last {
            match process.recv(timeout) {
                Ok(WorkerEvent::Done { session: s }) if s == session => {}
                Ok(other) => {
                    return Err(
                        self.crashed(SupervisorError::UnexpectedWorkerAnswer(Box::new(other)))
                    );
                }
                Err(err) => {
                    return Err(self.crashed(SupervisorError::Worker(err)));
                }
            }
        }
        self.process = Some(process);
        Ok(text)
    }

    /// Forget past crashes so the worker may start again after `GaveUpError`.
    pub fn reset(&mut self) {
        self.gave_up = false;
        self.crashes = CrashHistory::new(self.config.policy);
    }

    fn take_worker(&mut self) -> Result<process::WorkerProcess, SupervisorError> {
        if self.gave_up {
            return Err(SupervisorError::GaveUp);
        }
        if self.process.is_none() {
            let process = self.spawn_worker_process()?;
            match self.model.clone() {
                Some(spec) => self.load_into(process, spec)?,
                None => self.process = Some(process),
            }
        }
        Ok(self.process.take().expect("a worker is running"))
    }

    fn load_into(
        &mut self,
        mut process: process::WorkerProcess,
        spec: ModelSpec,
    ) -> Result<(), SupervisorError> {
        let request = WorkerRequest::Load(spec.clone());
        match Self::exchange(&mut process, &request, self.config.load_timeout) {
            Ok(WorkerEvent::Ready { model_id }) if model_id == spec.id => {
                self.process = Some(process);
                self.model = Some(spec);
                Ok(())
            }
            Ok(WorkerEvent::Error { message, .. }) => {
                self.process = Some(process);
                self.model = None;
                Err(SupervisorError::LoadRefused(message))
            }
            Ok(other) => {
                Err(self.crashed(SupervisorError::UnexpectedWorkerAnswer(Box::new(other))))
            }
            Err(err) => Err(self.crashed(SupervisorError::Worker(err))),
        }
    }

    fn exchange(
        process: &mut process::WorkerProcess,
        request: &WorkerRequest,
        timeout: Duration,
    ) -> Result<WorkerEvent, ProcessError> {
        process.send(request)?;
        process.recv(timeout)
    }

    /// Spawns a new worker process. Throw mapped error into SupervisorError if failed.
    fn spawn_worker_process(&mut self) -> Result<process::WorkerProcess, SupervisorError> {
        WorkerProcess::spawn(&self.config.worker_path, self.config.startup_timeout)
            .map_err(|err| self.crashed(SupervisorError::Worker(err)))
    }

    /// When worked crashed record the crash and decide to give up or restart.
    fn crashed(&mut self, error: SupervisorError) -> SupervisorError {
        match self.crashes.record(Instant::now()) {
            AfterCrash::Restart => error,
            AfterCrash::GiveUp => {
                self.gave_up = true;
                SupervisorError::GaveUp
            }
        }
    }
}
