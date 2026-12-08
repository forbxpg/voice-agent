/// Largest payload we agree to read: a bad length never makes us allocate gigabytes.
pub const MAX_FRAME: usize = 16 * 1024 * 1024;

use bincode::error::{DecodeError, EncodeError};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::io;
use std::io::{Error as IOError, Read, Write};
use thiserror::Error as ThisError;

#[derive(Debug, ThisError)]
pub enum FrameError {
    #[error("i/o: {0}")]
    Io(#[from] IOError),

    #[error("frame of {0} bytes is over the {MAX_FRAME} byte limit")]
    TooLarge(usize),

    #[error("cannot encode the message: {0}")]
    Encode(#[from] EncodeError),

    #[error("cannot decode the message: {0}")]
    Decode(#[from] DecodeError),

    #[error("{0} bytes left in the frame after the message")]
    TrailingBytes(usize), // (3)
}

fn bincode_config() -> impl bincode::config::Config {
    bincode::config::standard()
        .with_fixed_int_encoding()
        .with_limit::<MAX_FRAME>()
}

/// Fills `header`; `false` if the stream ended before its first byte.
fn read_header<R: Read>(r: &mut R, header: &mut [u8; 4]) -> io::Result<bool> {
    let mut got = 0;
    while got < header.len() {
        match r.read(&mut header[got..]) {
            Ok(0) if got == 0 => return Ok(false),
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => got += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(true)
}

/// Writes one message as a frame and flushes the writer.
pub fn write_frame<W: Write, T: Serialize>(w: &mut W, msg: &T) -> Result<(), FrameError> {
    let payload = bincode::serde::encode_to_vec(msg, bincode_config())?;
    if payload.len() > MAX_FRAME {
        return Err(FrameError::TooLarge(payload.len()));
    }
    let pu32 = payload.len() as u32;
    w.write_all(&pu32.to_le_bytes())?;
    w.write_all(&payload)?;
    w.flush()?;
    Ok(())
}

/// Reads one frame and decodes the message in it.
///
/// `Ok(None)` means the stream ended cleanly between frames.
/// A stream that ends inside a frame is an error.
pub fn read_frame<R: Read, T: DeserializeOwned>(r: &mut R) -> Result<Option<T>, FrameError> {
    let mut header = [0u8; 4];
    if !read_header(r, &mut header)? {
        return Ok(None);
    }
    let length = u32::from_le_bytes(header) as usize;
    if length > MAX_FRAME {
        return Err(FrameError::TooLarge(length));
    }

    let mut payload = vec![0u8; length];
    r.read_exact(&mut payload)?;
    let (msg, used) = bincode::serde::decode_from_slice(&payload, bincode_config())?;
    if used != payload.len() {
        return Err(FrameError::TrailingBytes(payload.len() - used));
    }
    Ok(Some(msg))
}
