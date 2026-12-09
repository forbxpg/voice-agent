//! `voice-agent-worker`: the speech worker process. Run by the app, not by hand.

#![deny(clippy::print_stdout)]

use std::{
    io::{BufWriter, stdin, stdout},
    process::ExitCode,
};

use voice_agent_worker::{FakeEngine, serve};

fn main() -> ExitCode {
    let mut input = stdin().lock();
    let mut output = BufWriter::new(stdout().lock());
    match serve::<FakeEngine, _, _>(&mut input, &mut output) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("voice-agent-worker error: {error}");
            ExitCode::FAILURE
        }
    }
}
