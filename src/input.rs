use agent_harness::{
    ConfigMode, Harness, HarnessError, InputFormat, RunRequest, SchemaInput, SessionMode, Thinking,
};
use std::{fs::File, io::Read, path::PathBuf, time::Duration};

const MAX_INPUT: usize = 16 << 20;

#[derive(Debug)]
pub enum Source {
    Literal(String),
    File(PathBuf),
    Stdin(bool),
}

pub struct CliOptions {
    pub harness: Harness,
    pub prompt: Option<Source>,
    pub input: Option<Source>,
    pub input_schema: Option<Source>,
    pub output_schema: Option<Source>,
    pub input_format: InputFormat,
    pub config_mode: ConfigMode,
    pub config_file: Option<PathBuf>,
    pub home_dir: Option<PathBuf>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub agent: Option<String>,
    pub thinking: Thinking,
    pub work_dir: Option<PathBuf>,
    pub executable: Option<PathBuf>,
    pub timeout: Duration,
    pub session: SessionMode,
    pub max_budget_usd: Option<f64>,
}

pub fn build_request(
    options: CliOptions,
    stdin: &mut dyn Read,
) -> Result<RunRequest, HarnessError> {
    let Some(prompt_source) = &options.prompt else {
        return Err(HarnessError::invalid_request("Supply one prompt source"));
    };
    let mut stdin_count = 0;
    for source in [
        &options.prompt,
        &options.input,
        &options.input_schema,
        &options.output_schema,
    ]
    .into_iter()
    .flatten()
    {
        match source {
            Source::File(path) if path.as_os_str().is_empty() => {
                return Err(HarnessError::invalid_request(
                    "File source paths must not be empty",
                ));
            }
            Source::Stdin(false) => {
                return Err(HarnessError::invalid_request(
                    "Stdin source flags must be true",
                ));
            }
            Source::Stdin(true) => stdin_count += 1,
            _ => (),
        }
    }
    if stdin_count > 1 {
        return Err(HarnessError::invalid_request(
            "Only one content source may read stdin",
        ));
    }
    if options.input_schema.is_some() && options.input.is_none() {
        return Err(HarnessError::invalid_request(
            "An input schema requires input",
        ));
    }
    let prompt = read_source(prompt_source, stdin)?;
    let input = options
        .input
        .as_ref()
        .map(|source| read_source(source, stdin))
        .transpose()?;
    let input_schema = options
        .input_schema
        .as_ref()
        .map(|source| read_schema_source(source, stdin))
        .transpose()?;
    let output_schema = options
        .output_schema
        .as_ref()
        .map(|source| read_schema_source(source, stdin))
        .transpose()?;

    let mut request = RunRequest::new(options.harness, prompt);
    request.input = input;
    request.input_format = options.input_format;
    request.input_schema = input_schema;
    request.output_schema = output_schema;
    request.config_mode = options.config_mode;
    request.config_file = options.config_file;
    request.home_dir = options.home_dir;
    request.model = options.model;
    request.effort = options.effort;
    request.agent = options.agent;
    request.thinking = options.thinking;
    request.work_dir = options.work_dir;
    request.executable = options.executable;
    request.timeout = options.timeout;
    request.session = options.session;
    request.max_budget_usd = options.max_budget_usd;
    Ok(request)
}

fn read_schema_source(source: &Source, stdin: &mut dyn Read) -> Result<SchemaInput, HarnessError> {
    let content = read_source(source, stdin)?;
    Ok(match source {
        Source::File(path) => SchemaInput::from_file(content, path),
        _ => SchemaInput::inline(content),
    })
}

fn read_source(source: &Source, stdin: &mut dyn Read) -> Result<String, HarnessError> {
    let mut bytes = Vec::new();
    let result = match source {
        Source::Literal(value) if value.len() <= MAX_INPUT => return Ok(value.clone()),
        Source::Literal(_) => return Err(invalid_input()),
        Source::Stdin(_) => stdin.take(MAX_INPUT as u64 + 1).read_to_end(&mut bytes),
        Source::File(path) => File::open(path)
            .map_err(|_| HarnessError::invalid_input("Cannot open the requested input file"))?
            .take(MAX_INPUT as u64 + 1)
            .read_to_end(&mut bytes),
    };
    if result.is_err() || bytes.len() > MAX_INPUT {
        return Err(invalid_input());
    }
    String::from_utf8(bytes).map_err(|_| invalid_input())
}

const fn invalid_input() -> HarnessError {
    HarnessError::invalid_input("Input must be readable UTF-8 and at most 16 MiB")
}
