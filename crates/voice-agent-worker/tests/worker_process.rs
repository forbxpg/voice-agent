use std::path::Path;
use std::time::Duration;

use voice_agent_core::supervisor::process::{ProcessError, WorkerProcess};
use voice_agent_proto::{ModelFamily, ModelSpec, WorkerEvent, WorkerRequest};

const PATIENT: Duration = Duration::from_secs(10);
const SHORT: Duration = Duration::from_millis(200);

fn worker() -> WorkerProcess {
    WorkerProcess::spawn(Path::new(env!("CARGO_BIN_EXE_voice-agent-worker")), PATIENT).unwrap()
}

fn load(process: &mut WorkerProcess, model: &str) {
    let spec = ModelSpec {
        id: model.into(),
        family: ModelFamily::GigaAmE2eRnnt,
        files: Vec::new(),
        language: None,
    };
    process.send(&WorkerRequest::Load(spec)).unwrap();
    assert_eq!(
        process.recv(PATIENT).unwrap(),
        WorkerEvent::Ready {
            model_id: model.into()
        }
    );
}

fn chunk() -> WorkerRequest {
    WorkerRequest::Chunk {
        session: 1,
        seq: 0,
        samples: vec![0; 160],
        last: true,
    }
}

#[test]
fn starts_and_transcribes() {
    let mut process = worker();
    load(&mut process, "fake");

    process.send(&chunk()).unwrap();

    assert_eq!(
        process.recv(PATIENT).unwrap(),
        WorkerEvent::ChunkText {
            session: 1,
            seq: 0,
            text: "[fake] 160 samples".into()
        }
    );
    assert_eq!(
        process.recv(PATIENT).unwrap(),
        WorkerEvent::Done { session: 1 }
    );
}

#[test]
fn missing_binary_is_a_spawn_error() {
    let result = WorkerProcess::spawn(Path::new("/no/such/worker"), PATIENT);
    assert!(matches!(result.err(), Some(ProcessError::Spawn(_))));
}

#[test]
fn silence_is_a_timeout() {
    let process = worker();
    assert!(matches!(process.recv(SHORT), Err(ProcessError::Timeout(_))));
}

#[test]
fn crash_is_seen_as_exit() {
    let mut process = worker();
    load(&mut process, "crash");

    process.send(&chunk()).unwrap();

    assert!(matches!(process.recv(PATIENT), Err(ProcessError::Exited)));
}

#[test]
fn hang_is_seen_as_timeout() {
    let mut process = worker();
    load(&mut process, "hang");

    process.send(&chunk()).unwrap();

    assert!(matches!(process.recv(SHORT), Err(ProcessError::Timeout(_))));
}
