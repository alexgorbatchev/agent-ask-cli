use crate::{
    input::{self, CliOptions},
    output::{Emitter, Failure, OutputMode},
};
use agent_harness::HarnessError;
use std::io::{Read, Write};

pub fn run(
    options: Result<CliOptions, HarnessError>,
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    mode: OutputMode,
) -> Result<(), Failure> {
    let mut emitter = Emitter::new(stdout, mode);
    run_inner(options, stdin, &mut emitter).map_err(|error| emitter.failure(error))
}

fn run_inner(
    options: Result<CliOptions, HarnessError>,
    stdin: &mut dyn Read,
    emitter: &mut Emitter<'_>,
) -> Result<(), HarnessError> {
    let options = options?;
    let request = input::build_request(options, stdin)?;
    let outcome = agent_harness::run(&request, emitter)?;
    emitter.answer(&outcome)
}
