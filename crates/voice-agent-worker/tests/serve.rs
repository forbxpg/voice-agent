use voice_agent_proto::{
    ErrorCode, FrameError, ModelSpec, PROTOCOL_VERSION, WorkerEvent, WorkerRequest, read_frame,
    write_frame,
};
use voice_agent_worker::{Engine, FakeEngine, serve};

struct BrokenEngine;

impl Engine for BrokenEngine {
    fn load(_spec: &ModelSpec) -> Result<Self, String> {
        Err("model file is missing".into())
    }

    fn transcribe(&mut self, _samples: &[i16]) -> String {
        unreachable!("BrokenEngine should never be used")
    }
}

fn spec(id: &str) -> ModelSpec {
    ModelSpec {
        id: id.into(),
        family: voice_agent_proto::ModelFamily::GigaAmE2eRnnt,
        files: Vec::new(),
        language: Some("en".into()),
    }
}

fn chunk(session: u64, seq: u32, len: usize, last: bool) -> WorkerRequest {
    WorkerRequest::Chunk {
        session,
        seq,
        samples: vec![0; len],
        last,
    }
}

fn frames(requests: &[WorkerRequest]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for req in requests {
        write_frame(&mut bytes, req).unwrap();
    }
    bytes
}

fn events(mut output: &[u8]) -> Vec<WorkerEvent> {
    let mut events = Vec::new();
    while let Some(event) = read_frame(&mut output).unwrap() {
        events.push(event);
    }
    events
}

fn run_bytes<E: Engine>(input: &[u8]) -> (Result<(), FrameError>, Vec<WorkerEvent>) {
    let mut input = input;
    let mut output = Vec::new();
    let result = serve::<E, _, _>(&mut input, &mut output);
    (result, events(&output))
}

fn talk(requests: &[WorkerRequest]) -> Vec<WorkerEvent> {
    let (result, events) = run_bytes::<FakeEngine>(&frames(requests));
    result.unwrap();
    events
}

fn hello() -> WorkerEvent {
    WorkerEvent::Hello {
        protocol: PROTOCOL_VERSION,
    }
}

#[test]
fn says_hello_first_even_without_requests() {
    assert_eq!(&talk(&[]), &[hello()]);
}

#[test]
fn loads_model_and_reads_chunks() {
    let model_name = "test";
    let events = talk(&[
        WorkerRequest::Load(spec(model_name)),
        chunk(7, 0, 1600, false),
        chunk(7, 1, 800, true),
    ]);
    assert_eq!(
        events,
        [
            hello(),
            WorkerEvent::Ready {
                model_id: model_name.into()
            },
            WorkerEvent::ChunkText {
                session: 7,
                seq: 0,
                text: format!("[{}] 1600 samples", model_name),
            },
            WorkerEvent::ChunkText {
                session: 7,
                seq: 1,
                text: format!("[{}] 800 samples", model_name),
            },
            WorkerEvent::Done { session: 7 },
        ]
    )
}

#[test]
fn chunk_without_model_is_error() {
    let events = talk(&[chunk(7, 0, 1600, false)]);
    assert_eq!(
        events,
        [
            hello(),
            WorkerEvent::Error {
                code: ErrorCode::ModelNotLoaded,
                message: "load a model before sending audio".into()
            }
        ]
    );
}

#[test]
fn unload_forgets_the_model() {
    let events = talk(&[
        WorkerRequest::Load(spec("test")),
        WorkerRequest::Unload,
        chunk(7, 0, 1600, false),
    ]);
    assert_eq!(
        events,
        [
            hello(),
            WorkerEvent::Ready {
                model_id: "test".into()
            },
            WorkerEvent::Error {
                code: ErrorCode::ModelNotLoaded,
                message: "load a model before sending audio".into()
            },
        ]
    );
}

#[test]
fn failed_load_is_reported_with_the_engine_message() {
    let (result, events) = run_bytes::<BrokenEngine>(&frames(&[WorkerRequest::Load(spec("test"))]));
    result.unwrap();
    assert_eq!(
        events[1],
        WorkerEvent::Error {
            code: ErrorCode::LoadFailed,
            message: "model file is missing".into()
        }
    );
}

#[test]
fn shutdown_stops_reading() {
    let events = talk(&[WorkerRequest::Shutdown, WorkerRequest::Load(spec("test"))]);
    assert_eq!(events, [hello()]);
}

#[test]
fn bad_frame_is_reported_and_the_worker_goes_on() {
    let mut input = vec![1, 0, 0, 0, 0xFF];
    input.extend(frames(&[WorkerRequest::Load(spec("test"))]));

    let (result, events) = run_bytes::<FakeEngine>(&input);

    result.unwrap();
    assert!(
        matches!(&events[1], WorkerEvent::Error { code, .. } if *code == ErrorCode::BadFrame),
        "{events:?}"
    );
    assert_eq!(
        events[2],
        WorkerEvent::Ready {
            model_id: "test".into()
        }
    );
}

#[test]
fn too_large_frame_is_reported_and_the_worker_stops() {
    let input = u32::MAX.to_le_bytes();

    let (result, events) = run_bytes::<FakeEngine>(&input);

    assert!(matches!(result, Err(FrameError::TooLarge(_))), "{result:?}");
    assert!(
        matches!(&events[1], WorkerEvent::Error { code, .. } if *code == ErrorCode::FrameTooLarge),
        "{events:?}"
    );
}
