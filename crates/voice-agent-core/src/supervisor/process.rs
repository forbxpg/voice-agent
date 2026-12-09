//! One running worker process and the pipes to it.

use std::{
    io::BufWriter,
    path::Path,
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    thread,
    time::Duration,
};
use voice_agent_proto::{
    FrameError, PROTOCOL_VERSION, WorkerEvent, WorkerRequest, read_frame, write_frame,
};

/// What went wrong with the worker process.
#[derive(Debug, thiserror::Error)]
pub enum ProcessError {
    #[error("cannot start the worker process")]
    Spawn(#[source] std::io::Error),

    #[error("the worker process exited")]
    Exited,

    #[error("the worker did not answer in {0:?}")]
    Timeout(Duration),

    #[error("cannot send the request to the worker process")]
    Send(#[source] voice_agent_proto::FrameError),

    #[error("the worker speaks protocol {got}, we speak {PROTOCOL_VERSION}")]
    Protocol { got: u32 },

    #[error("the worker did not start with Hello, got {0:?}")]
    NoHello(Box<WorkerEvent>),

    #[error("the worker wrote something that is not a frame")]
    Garbled(#[source] FrameError),
}

/// One running worker process and the pipes to it.
#[derive(Debug)]
pub struct WorkerProcess {
    // The descriptor of the running process.
    // With this we can wait and kill the process.
    child: Child,

    // With buffer we got only one system call per frame.
    stdin: BufWriter<ChildStdin>,

    events: Receiver<Result<WorkerEvent, FrameError>>,
}

impl WorkerProcess {
    /// Starts the worker at `path` and waits for its `Hello`
    pub fn spawn(path: &Path, startup_timeout: Duration) -> Result<Self, ProcessError> {
        // Stdio::piped() creates pipe between the parent and the child (us).
        let mut child_process = Command::new(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(ProcessError::Spawn)?;

        let stdin = child_process.stdin.take().expect("stdin is piped");
        let mut stdout = child_process.stdout.take().expect("stdout is piped");
        let (sender, events) = mpsc::channel();
        thread::spawn(move || {
            loop {
                let item = match read_frame::<_, WorkerEvent>(&mut stdout) {
                    Ok(Some(event)) => Ok(event),
                    Ok(None) => break,
                    Err(err) => Err(err),
                };
                let stop = item.is_err();
                if sender.send(item).is_err() || stop {
                    break;
                }
            }
        });
        let process = Self {
            child: child_process,
            stdin: BufWriter::new(stdin),
            events,
        };

        match process.recv(startup_timeout)? {
            WorkerEvent::Hello { protocol } if protocol == PROTOCOL_VERSION => Ok(process),
            WorkerEvent::Hello { protocol } => Err(ProcessError::Protocol { got: protocol }),
            other => Err(ProcessError::NoHello(Box::new(other))),
        }
    }

    /// Sends one request.
    pub fn send(&mut self, request: &WorkerRequest) -> Result<(), ProcessError> {
        write_frame(&mut self.stdin, request).map_err(ProcessError::Send)
    }

    /// Waits up to `timeout` for the next event.
    pub fn recv(&self, timeout: Duration) -> Result<WorkerEvent, ProcessError> {
        let item = self.events.recv_timeout(timeout).map_err(|err| match err {
            RecvTimeoutError::Timeout => ProcessError::Timeout(timeout),
            RecvTimeoutError::Disconnected => ProcessError::Exited,
        })?;
        item.map_err(ProcessError::Garbled)
    }

    /// Returns the ID of the child process.
    pub fn id(&self) -> u32 {
        self.child.id()
    }
}

impl Drop for WorkerProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
