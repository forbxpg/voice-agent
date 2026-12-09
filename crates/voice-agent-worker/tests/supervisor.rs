use std::time::Duration;

use voice_agent_core::supervisor::{
    Supervisor, SupervisorConfig, SupervisorError, process::ProcessError, restart::RestartPolicy,
};
use voice_agent_proto::{FrameError, MAX_CHUNK_SAMPLES, ModelFamily, ModelSpec};

fn config() -> SupervisorConfig {
    let mut config = SupervisorConfig::new(env!("CARGO_BIN_EXE_voice-agent-worker"));
    config.chunk_timeout = Duration::from_millis(300);
    config
}

fn spec(id: &str) -> ModelSpec {
    ModelSpec {
        id: id.into(),
        family: ModelFamily::GigaAmE2eRnnt,
        files: Vec::new(),
        language: None,
    }
}

fn say(supervisor: &mut Supervisor) -> Result<String, SupervisorError> {
    supervisor.transcribe(1, 0, vec![0; 160], true)
}

#[test]
fn loads_and_transcribes() {
    let mut supervisor: Supervisor = Supervisor::new(config());
    let spec = spec("test");
    supervisor.load(spec).unwrap();

    /*
        Check `FakeEngine` implementation in `@voice-agent-worker/src/lib.rs`
    */
    assert_eq!(say(&mut supervisor).unwrap(), "[test] 160 samples");
    assert_eq!(say(&mut supervisor).unwrap(), "[test] 160 samples");
}

#[test]
fn transcribe_without_model_is_refused() {
    let mut supervisor: Supervisor = Supervisor::new(config());
    assert!(matches!(
        say(&mut supervisor),
        Err(SupervisorError::NoModel)
    ));
}

#[test]
fn refused_load_keeps_the_worker_and_counts_alive() {
    let mut conf = config();
    conf.policy = RestartPolicy {
        max_restarts: 0,
        window: Duration::from_secs(60),
    };
    let mut supervisor = Supervisor::new(conf);
    let err = supervisor.load(spec("missing")).unwrap_err();
    assert!(matches!(err, SupervisorError::LoadRefused(_)), "{err:?}");
    assert!(matches!(
        say(&mut supervisor),
        Err(SupervisorError::NoModel)
    ));

    supervisor.load(spec("fake")).unwrap();
    assert_eq!(say(&mut supervisor).unwrap(), "[fake] 160 samples");
}

#[test]
fn crash_loses_the_chunk_and_the_next_call_restarts_with_the_same_model() {
    let mut supervisor = Supervisor::new(config());
    supervisor.load(spec("crash")).unwrap();

    let err = say(&mut supervisor).unwrap_err();
    assert!(
        matches!(err, SupervisorError::Worker(ProcessError::Exited)),
        "{err:?}"
    );
    let err = say(&mut supervisor).unwrap_err();
    assert!(
        matches!(err, SupervisorError::Worker(ProcessError::Exited)),
        "{err:?}"
    );
}

#[test]
fn hang_is_a_failure_and_another_model_recovers() {
    let mut supervisor = Supervisor::new(config());
    supervisor.load(spec("hang")).unwrap();

    let err = say(&mut supervisor).unwrap_err();
    assert!(
        matches!(err, SupervisorError::Worker(ProcessError::Timeout(_))),
        "{err:?}"
    );

    supervisor.load(spec("fake")).unwrap();
    assert_eq!(say(&mut supervisor).unwrap(), "[fake] 160 samples");
}

#[test]
fn gives_up_after_too_many_crashes_until_reset() {
    let mut config = config();
    config.policy = RestartPolicy {
        max_restarts: 2,
        window: Duration::from_secs(60),
    };
    let mut supervisor = Supervisor::new(config);
    supervisor.load(spec("crash")).unwrap();

    assert!(matches!(
        say(&mut supervisor),
        Err(SupervisorError::Worker(ProcessError::Exited))
    ));
    assert!(matches!(
        say(&mut supervisor),
        Err(SupervisorError::Worker(ProcessError::Exited))
    ));
    assert!(matches!(say(&mut supervisor), Err(SupervisorError::GaveUp)));
    assert!(matches!(say(&mut supervisor), Err(SupervisorError::GaveUp)));
    assert!(matches!(
        supervisor.load(spec("fake")),
        Err(SupervisorError::GaveUp)
    ));

    supervisor.reset();
    supervisor.load(spec("fake")).unwrap();
    assert_eq!(say(&mut supervisor).unwrap(), "[fake] 160 samples");
}

#[test]
fn missing_worker_binary_counts_as_a_crash() {
    let mut config = SupervisorConfig::new("/no/such/worker");
    config.policy = RestartPolicy {
        max_restarts: 1,
        window: Duration::from_secs(60),
    };
    let mut supervisor = Supervisor::new(config);

    let err = supervisor.load(spec("fake")).unwrap_err();
    assert!(
        matches!(err, SupervisorError::Worker(ProcessError::Spawn(_))),
        "{err:?}"
    );
    assert!(matches!(
        supervisor.load(spec("fake")),
        Err(SupervisorError::GaveUp)
    ));
}

#[test]
fn garbage_on_stdout_is_reported_as_garbled_not_exited() {
    let mut supervisor = Supervisor::new(config());
    supervisor.load(spec("noisy")).unwrap();

    let err = say(&mut supervisor).unwrap_err();
    assert!(
        matches!(
            err,
            SupervisorError::Worker(ProcessError::Garbled(FrameError::TooLarge(_)))
        ),
        "{err:?}"
    );
}

#[test]
fn too_long_chunk_is_refused_without_touching_the_worker() {
    let mut conf = config();
    conf.chunk_timeout = Duration::from_secs(10);
    conf.policy = RestartPolicy {
        max_restarts: 0,
        window: Duration::from_secs(60),
    };
    let mut supervisor = Supervisor::new(conf);
    supervisor.load(spec("fake")).unwrap();

    let err = supervisor
        .transcribe(1, 0, vec![0; MAX_CHUNK_SAMPLES + 1], true)
        .unwrap_err();
    assert!(matches!(err, SupervisorError::ChunkTooLong(_)), "{err:?}");

    let text = supervisor
        .transcribe(2, 0, vec![0; MAX_CHUNK_SAMPLES], true)
        .unwrap();
    assert_eq!(text, format!("[fake] {MAX_CHUNK_SAMPLES} samples"));
}
