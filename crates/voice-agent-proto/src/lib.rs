//! Messages between the app and the speech worker process, and how they travel.
//!
//! A frame on the wire is `[u32 LE payload length][bincode payload]`.
//! The worker's first frame is always `WorkerEvent::Hello`.

mod frame;
mod message;

pub use frame::{FrameError, MAX_FRAME, read_frame, write_frame};
pub use message::{
    ErrorCode, MAX_CHUNK_SAMPLES, ModelFamily, ModelFile, ModelSpec, PROTOCOL_VERSION, WorkerEvent,
    WorkerRequest,
};
