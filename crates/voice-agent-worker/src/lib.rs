//! The speech worker: reads requests on stdin, answers with events on stdout.
//!
//! The first frame it writes is always [`WorkerEvent::Hello`]. It loads one model
//! at a time and turns audio chunks into text with an [`Engine`].
//!
//!

#![deny(clippy::print_stdout)]

use std::io::{Read, Write};

use voice_agent_proto::{
    ErrorCode, FrameError, ModelSpec, PROTOCOL_VERSION, WorkerEvent, WorkerRequest, read_frame,
    write_frame,
};

/// Turns speech into text with one loaded model.
pub trait Engine: Sized {
    /// Loads the model for the given specification.
    /// The model is loaded into memory and ready to use.
    /// If the model is not found, an error is returned.
    fn load(spec: &ModelSpec) -> Result<Self, String>;

    /// Returns the transcribed text for the given audio data.
    /// The samples are always 16kHz, mono, 16-bit signed PCM.
    /// The returned text is the best guess at what was spoken.
    fn transcribe(&mut self, samples: &[i16]) -> String;
}

/// Stands in for the real engine until it arrives: reports how much audio it got.
pub struct FakeEngine {
    model_id: String,
}

impl Engine for FakeEngine {
    fn load(spec: &ModelSpec) -> Result<Self, String> {
        let model_id = spec.id.clone();
        if model_id == "missing" {
            return Err("model not found".into());
        }
        Ok(Self { model_id })
    }

    fn transcribe(&mut self, samples: &[i16]) -> String {
        match self.model_id.as_str() {
            "crash" => std::process::abort(),
            "hang" => loop {
                std::thread::park();
            },
            "noisy" => {
                let _ = std::io::stdout().write_all(b"engine: warming up\n");
                format!("[noisy] {} samples", samples.len())
            }
            _ => format!("[{}] {} samples", self.model_id, samples.len()),
        }
    }
}

/// Answers requests from `input` on `output` until the input ends or asks to shut down.
///
/// Returns an error only when the stream is broken and cannot be read any
pub fn serve<E: Engine, R: Read, W: Write>(
    input: &mut R,
    output: &mut W,
) -> Result<(), FrameError> {
    // For the first time we must send the hello message.
    write_frame(
        output,
        &WorkerEvent::Hello {
            protocol: PROTOCOL_VERSION,
        },
    )?;

    // We will load the model here.
    let mut engine: Option<E> = None;

    loop {
        let request = match read_frame::<_, WorkerRequest>(input) {
            // If the request is valid, return it.
            Ok(Some(request)) => request,

            // If the request is None, the client has shutdown.
            Ok(None) => return Ok(()),
            Err(err @ (FrameError::TrailingBytes(_) | FrameError::Decode(_))) => {
                send_error(output, &err, ErrorCode::BadFrame)?;
                continue;
            }
            Err(err @ FrameError::TooLarge(_)) => {
                let _ = send_error(output, &err, ErrorCode::FrameTooLarge);
                return Err(err);
            }
            Err(err) => return Err(err),
        };

        match request {
            // Load the model.
            // If the model is already loaded, unload it first.
            WorkerRequest::Load(spec) => {
                engine = None;
                let event = match E::load(&spec) {
                    Ok(loaded) => {
                        engine = Some(loaded);
                        WorkerEvent::Ready { model_id: spec.id }
                    }
                    Err(message) => WorkerEvent::Error {
                        code: ErrorCode::LoadFailed,
                        message,
                    },
                };
                write_frame(output, &event)?;
            }

            // Send the audio chunk to the engine and get the text.
            // After text transcribed, send the text to the client.
            // If the last chunk is sent, send the done event to the client.
            WorkerRequest::Chunk {
                session,
                seq,
                samples,
                last,
            } => {
                let Some(engine) = engine.as_mut() else {
                    write_frame(
                        output,
                        &WorkerEvent::Error {
                            code: ErrorCode::ModelNotLoaded,
                            message: "load a model before sending audio".into(),
                        },
                    )?;
                    continue;
                };
                let text = engine.transcribe(&samples);
                write_frame(output, &WorkerEvent::ChunkText { session, seq, text })?;
                if last {
                    write_frame(output, &WorkerEvent::Done { session })?;
                }
            }
            // Unload the model.
            // We do not need to send any event to the client.
            // The client knows when the model is loaded by the presence of the Ready event.
            WorkerRequest::Unload => engine = None,

            // Shutdown the worker.
            // We do not need to send any event to the client.
            // The client knows when the worker is shutdown by the absence of the Ready event.
            WorkerRequest::Shutdown => return Ok(()),
        }
    }
}

fn send_error<W: Write>(w: &mut W, error: &FrameError, code: ErrorCode) -> Result<(), FrameError> {
    write_frame(
        w,
        &WorkerEvent::Error {
            code,
            message: error.to_string(),
        },
    )
}
