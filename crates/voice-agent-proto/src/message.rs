//! What the app and the worker say to each other.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::frame::MAX_FRAME;

pub const PROTOCOL_VERSION: u32 = 1;

/// The most samples one [`WorkerRequest::Chunk`] may carry and still fit in a frame.
///
/// At 16 kHz this is about 8.7 minutes of audio.
pub const MAX_CHUNK_SAMPLES: usize = (MAX_FRAME - 64) / 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModelFamily {
    GigaAmE2eRnnt,
    ParakeetTdtV3,
    WhisperLargeV3Turbo,
}

/// One model file and the sha256 it must have (lowercase hex).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelFile {
    pub path: PathBuf,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelSpec {
    pub id: String,
    pub family: ModelFamily,
    pub files: Vec<ModelFile>,
    /// ISO 639-1 code such as `ru`; `None` lets the model detect the language.
    pub language: Option<String>,
}

/// App → worker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkerRequest {
    Load(ModelSpec),
    /// A piece of audio: mono, 16 kHz, `i16` samples.
    Chunk {
        session: u64,
        seq: u32,
        samples: Vec<i16>,
        last: bool,
    },
    Unload,
    Shutdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorCode {
    BadFrame,
    FrameTooLarge,
    ModelInvalid,
    UnsupportedModel,
    LoadFailed,
    ModelNotLoaded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkerEvent {
    /// Always the first frame, and always variant 0, in every protocol version.
    Hello {
        protocol: u32,
    },
    Ready {
        model_id: String,
    },
    ChunkText {
        session: u64,
        seq: u32,
        text: String,
    },
    Done {
        session: u64,
    },
    Error {
        code: ErrorCode,
        message: String,
    },
}
