use voice_agent_proto::{
    ErrorCode, FrameError, MAX_FRAME, ModelFamily, ModelFile, ModelSpec, PROTOCOL_VERSION,
    WorkerEvent, WorkerRequest, read_frame, write_frame,
};

fn load() -> WorkerRequest {
    WorkerRequest::Load(ModelSpec {
        id: "giga".into(),
        family: ModelFamily::GigaAmE2eRnnt,
        files: vec![ModelFile {
            path: "модели/encoder.onnx".into(),
            sha256: "00ff".into(),
        }],
        language: Some("ru".into()),
    })
}

fn frame_of<T: serde::Serialize>(msg: &T) -> Vec<u8> {
    let mut wire = Vec::new();
    write_frame(&mut wire, msg).unwrap();
    wire
}

fn read_request(wire: &[u8]) -> Result<Option<WorkerRequest>, FrameError> {
    read_frame(&mut &wire[..])
}

#[test]
fn request_survives_roundtrip() {
    assert_eq!(read_request(&frame_of(&load())).unwrap(), Some(load()));
}

#[test]
fn audio_survives_roundtrip() {
    let chunk = WorkerRequest::Chunk {
        session: u64::MAX,
        seq: 3,
        samples: vec![i16::MIN, -1, 0, 1, i16::MAX],
        last: true,
    };
    assert_eq!(read_request(&frame_of(&chunk)).unwrap(), Some(chunk));
}

#[test]
fn frames_follow_each_other_and_end_cleanly() {
    let events = [
        WorkerEvent::Hello {
            protocol: PROTOCOL_VERSION,
        },
        WorkerEvent::Ready {
            model_id: "giga".into(),
        },
        WorkerEvent::ChunkText {
            session: 7,
            seq: 0,
            text: "Привет.".into(),
        },
        WorkerEvent::Done { session: 7 },
        WorkerEvent::Error {
            code: ErrorCode::LoadFailed,
            message: "x".into(),
        },
    ];
    let wire: Vec<u8> = events.iter().flat_map(frame_of).collect();
    let mut reader = wire.as_slice();
    for event in &events {
        let back: Option<WorkerEvent> = read_frame(&mut reader).unwrap();
        assert_eq!(back.as_ref(), Some(event));
    }
    assert!(read_frame::<_, WorkerEvent>(&mut reader).unwrap().is_none());
}

#[test]
fn header_is_payload_length_little_endian() {
    let wire = frame_of(&WorkerRequest::Shutdown);
    let len = u32::from_le_bytes([wire[0], wire[1], wire[2], wire[3]]);
    assert_eq!(len as usize, wire.len() - 4);
}

#[test]
fn audio_costs_two_bytes_per_sample() {
    let samples = vec![i16::MAX; 16_000];
    let chunk = WorkerRequest::Chunk {
        session: 0,
        seq: 0,
        samples,
        last: false,
    };
    let overhead = frame_of(&chunk).len() - 16_000 * 2;
    assert!(overhead < 64, "overhead {overhead} bytes");
}

#[test]
fn hello_is_variant_zero() {
    // An app of any version recognises Hello only if its index never moves.
    let wire = frame_of(&WorkerEvent::Hello { protocol: 9 });
    assert_eq!(&wire[4..8], &[0, 0, 0, 0]);
}

#[test]
fn empty_stream_is_a_clean_end() {
    assert!(read_request(&[]).unwrap().is_none());
}

#[test]
fn stream_cut_inside_header_is_an_error() {
    assert!(matches!(read_request(&[5, 0]), Err(FrameError::Io(_))));
}

#[test]
fn stream_cut_inside_payload_is_an_error() {
    let mut wire = frame_of(&load());
    wire.pop();
    assert!(matches!(read_request(&wire), Err(FrameError::Io(_))));
}

#[test]
fn too_large_length_is_rejected_before_reading() {
    let header = (MAX_FRAME as u32 + 1).to_le_bytes();
    assert!(matches!(
        read_request(&header),
        Err(FrameError::TooLarge(n)) if n == MAX_FRAME + 1
    ));
}

#[test]
fn garbage_payload_is_a_decode_error() {
    assert!(matches!(
        read_request(&[1, 0, 0, 0, 255]),
        Err(FrameError::Decode(_))
    ));
}

#[test]
fn huge_length_inside_payload_is_a_decode_error() {
    // Chunk (variant 1), session, seq, then a Vec length of u64::MAX.
    let mut payload = vec![1, 0, 0, 0];
    payload.extend([0; 8 + 4]);
    payload.extend(u64::MAX.to_le_bytes());
    let mut wire = (payload.len() as u32).to_le_bytes().to_vec();
    wire.extend(payload);
    assert!(matches!(read_request(&wire), Err(FrameError::Decode(_))));
}

#[test]
fn bytes_after_the_message_are_an_error() {
    let mut payload = frame_of(&WorkerRequest::Shutdown)[4..].to_vec();
    payload.push(0);
    let mut wire = (payload.len() as u32).to_le_bytes().to_vec();
    wire.extend(payload);
    assert!(matches!(
        read_request(&wire),
        Err(FrameError::TrailingBytes(1))
    ));
}
