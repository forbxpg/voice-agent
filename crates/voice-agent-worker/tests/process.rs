use std::{
    io::{BufReader, BufWriter},
    process::{Command, Stdio},
};

use voice_agent_proto::{
    ModelFamily, ModelSpec, PROTOCOL_VERSION, WorkerEvent, WorkerRequest, read_frame, write_frame,
};

#[test]
fn real_process_answers_over_pipes() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_voice-agent-worker"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();

    let mut stdin = BufWriter::new(child.stdin.take().unwrap());
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    let hello: Option<WorkerEvent> = read_frame(&mut stdout).unwrap();
    assert_eq!(
        hello,
        Some(WorkerEvent::Hello {
            protocol: PROTOCOL_VERSION
        })
    );

    let spec = ModelSpec {
        id: "test".into(),
        family: ModelFamily::GigaAmE2eRnnt,
        files: Vec::new(),
        language: Some("en".into()),
    };

    write_frame(&mut stdin, &WorkerRequest::Load(spec)).unwrap();
    let ready: Option<WorkerEvent> = read_frame(&mut stdout).unwrap();
    assert_eq!(
        ready,
        Some(WorkerEvent::Ready {
            model_id: "test".into()
        })
    );
    write_frame(&mut stdin, &WorkerRequest::Shutdown).unwrap();
    assert!(child.wait().unwrap().success());
}
