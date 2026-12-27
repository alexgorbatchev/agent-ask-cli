use agent_harness::{Harness, HarnessError, Observer, OutputKind, ParsedEvent, RunOutcome};
use serde::Serialize;
use serde_json::{Value, json};
use std::io::{self, Write};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputMode {
    Json,
    Plain,
    Stream,
    StreamNative,
}

impl OutputMode {
    const fn is_streaming(self) -> bool {
        matches!(self, Self::Stream | Self::StreamNative)
    }
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Error {
    Harness(HarnessError),
    Cli {
        code: &'static str,
        message: &'static str,
    },
}

impl Error {
    pub const fn cli(code: &'static str, message: &'static str) -> Self {
        Self::Cli { code, message }
    }

    pub const fn invalid_request(message: &'static str) -> Self {
        Self::Harness(HarnessError::invalid_request(message))
    }
}

impl From<HarnessError> for Error {
    fn from(error: HarnessError) -> Self {
        Self::Harness(error)
    }
}

impl From<io::Error> for Error {
    fn from(_: io::Error) -> Self {
        Self::Harness(HarnessError::output_failed("Cannot write output"))
    }
}

pub struct Failure {
    pub error: Error,
    pub delivered: bool,
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self {
            error,
            delivered: false,
        }
    }
}

impl From<HarnessError> for Failure {
    fn from(error: HarnessError) -> Self {
        Self::from(Error::from(error))
    }
}

pub fn write_error(out: &mut dyn Write, error: &Error) -> Result<(), Error> {
    write_json(out, &json!({ "error": error })).map_err(Error::from)
}

fn write_json(out: &mut dyn Write, value: &impl Serialize) -> Result<(), HarnessError> {
    let Ok(mut bytes) = serde_json::to_vec(value) else {
        return Err(output_failed());
    };
    bytes.push(b'\n');
    write_all_flushed(out, &bytes)
}

fn write_all_flushed(out: &mut dyn Write, bytes: &[u8]) -> Result<(), HarnessError> {
    if out.write_all(bytes).is_err() || out.flush().is_err() {
        return Err(output_failed());
    }
    Ok(())
}

const fn output_failed() -> HarnessError {
    HarnessError::output_failed("Cannot write output")
}

pub struct Emitter<'a> {
    out: &'a mut dyn Write,
    mode: OutputMode,
    sequence: u64,
}

#[derive(Serialize)]
struct Record<'a, T> {
    sequence: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    data: &'a T,
}

impl<'a> Emitter<'a> {
    pub fn new(out: &'a mut dyn Write, mode: OutputMode) -> Self {
        Self {
            out,
            mode,
            sequence: 0,
        }
    }

    pub fn send(&mut self, kind: &'static str, data: &impl Serialize) -> Result<(), HarnessError> {
        if !self.mode.is_streaming() {
            return Ok(());
        }
        self.sequence += 1;
        write_json(
            self.out,
            &Record {
                sequence: self.sequence,
                kind,
                data,
            },
        )
    }

    pub fn failure(&mut self, error: HarnessError) -> Failure {
        if !self.mode.is_streaming() {
            return error.into();
        }
        match self.send("error", &error) {
            Ok(()) => Failure {
                error: error.into(),
                delivered: true,
            },
            Err(write_error) => write_error.into(),
        }
    }

    pub fn answer(&mut self, outcome: &RunOutcome) -> Result<(), HarnessError> {
        match self.mode {
            OutputMode::Stream | OutputMode::StreamNative => self.send("result", outcome),
            OutputMode::Json => write_json(self.out, outcome),
            OutputMode::Plain => {
                if outcome.output_kind == OutputKind::Text
                    && let Some(text) = outcome.output.as_str()
                {
                    return write_all_flushed(self.out, text.as_bytes());
                }
                write_json(self.out, &outcome.output)
            }
        }
    }
}

impl Observer for Emitter<'_> {
    fn on_started(&mut self, harness: Harness) -> Result<(), HarnessError> {
        self.send("started", &json!({ "harness": harness }))
    }

    fn wants_native_records(&self) -> bool {
        self.mode == OutputMode::StreamNative
    }

    fn on_native_record(&mut self, record: &Value) -> Result<(), HarnessError> {
        self.send("native", record)
    }

    fn on_event(&mut self, mut event: ParsedEvent) -> Result<(), HarnessError> {
        agent_harness::redact_event(&mut event);
        self.send("event", &event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_harness::ErrorCode;

    struct FailingWriter;

    impl Write for FailingWriter {
        fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("broken pipe"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::other("broken pipe"))
        }
    }

    #[test]
    fn write_failures_map_to_output_failed() {
        let mut writer = FailingWriter;
        let outcome = RunOutcome {
            harness: Harness::Claude,
            output_kind: OutputKind::Text,
            output: json!("ok"),
            model: None,
            session_id: None,
            usage: None,
            session_cost_usd: None,
        };
        for mode in [OutputMode::Json, OutputMode::Plain, OutputMode::Stream] {
            let mut emitter = Emitter::new(&mut writer, mode);
            assert_eq!(
                emitter.answer(&outcome).unwrap_err().code,
                ErrorCode::OutputFailed
            );
        }
        let mut emitter = Emitter::new(&mut writer, OutputMode::Stream);
        let failure = emitter.failure(HarnessError::harness("boom"));
        assert!(!failure.delivered);
        let err = Error::from(io::Error::other("write failed"));
        assert!(matches!(
            err,
            Error::Harness(HarnessError {
                code: ErrorCode::OutputFailed,
                ..
            })
        ));
    }
}
