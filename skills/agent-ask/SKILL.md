---
name: agent-ask
description: Use agent-ask to submit requests through installed Claude Code, Codex, or Antigravity (agy) harnesses.
author: alexgorbatchev
metadata:
  created_on: 2026-10-23 11:18
  last_modified: 2026-12-16 05:43
  status: current
---

`agent-ask request run` sends one fresh request to an installed `claude`, `codex` or `agy` harness
using its existing authentication. The harness runs with its native permissions, may call tools and
may modify files, so choose a working directory suited to the task. There is no conversation resume,
wrapper configuration file or automatic installation.

## `agent-ask request run`

```sh
agent-ask request run --harness claude --prompt 'Summarize' --input 'some notes' --output-plain
printf '%s' 'some notes' | agent-ask request run --harness codex --prompt 'Summarize' --input-stdin --output-stream
agent-ask request run --harness codex --prompt 'Clean the title' --input '{"title":"Artist - Title"}' --input-format json --output-schema '{"type":"object","properties":{"title":{"type":"string"}},"required":["title"],"additionalProperties":false}'
```

Supply exactly one nonempty prompt source; every other source group is optional with at most one
source, and only one group may read stdin. Literal flags hold content; `-file` flags hold paths
(even `-`), resolved against the caller's directory regardless of `--working-dir`.
`agent-ask request` alone prints help; neither command takes positional arguments.

| Flag | Type | Default | Meaning |
| :--- | :--- | :--- | :--- |
| `--harness` | `string` | `""` | Required: claude, codex, or agy (alias: antigravity) |
| `--prompt` | `string` | `""` | Literal instructions |
| `--prompt-file` | `path` | `""` | Instructions file |
| `--prompt-stdin` | `bool` | `false` | Instructions from stdin |
| `--input` | `string` | `""` | Literal input data |
| `--input-file` | `path` | `""` | Input file |
| `--input-stdin` | `bool` | `false` | Input from stdin |
| `--input-format` | `string` | `text` | text or json |
| `--input-schema` | `string` | `""` | Literal JSON Schema |
| `--input-schema-file` | `path` | `""` | Input schema file |
| `--input-schema-stdin` | `bool` | `false` | Input schema from stdin |
| `--output-schema` | `string` | `""` | Literal JSON Schema |
| `--output-schema-file` | `path` | `""` | Output schema file |
| `--output-schema-stdin` | `bool` | `false` | Output schema from stdin |
| `--harness-config-mode` | `string` | `inherit` | inherit or clean |
| `--harness-config-file` | `path` | `""` | Claude JSON, Codex TOML, or Antigravity JSON overlay |
| `--harness-home-dir` | `path` | `""` | Existing alternate native home with its own authentication |
| `--model` | `string` | `""` | Native default when omitted |
| `--effort` | `string` | `""` | Native default when omitted |
| `--thinking` | `string` | `auto` | auto, on, off |
| `--timeout` | `duration` | `5m0s` | Positive duration, e.g. 90s or 5m |
| `--working-dir` | `path` | `""` | Caller directory when omitted |
| `--harness-executable-file` | `path` | `""` | Resolve harness on PATH when omitted |
| `--output-json` | `bool` | `false` | Buffered JSON envelope; effective default |
| `--output-plain` | `bool` | `false` | Answer only |
| `--output-stream` | `bool` | `false` | NDJSON events and terminal result/error |

### Input and schemas

Each source is UTF-8, at most 16 MiB. Input is appended to the instructions as a JSON-encoded value;
`json` input must be exactly one JSON value (integer precision preserved). An input schema requires
input. Schemas support JSON Schema drafts 4, 6, 7, 2019-09 and 2020-12; local references resolve
relative to a schema file (or the caller's directory for inline/stdin schemas) and network
resolution is disabled. The output schema goes to the harness and is checked again after the
process exits; a native harness may reject a schema that validates locally. Without an output schema
the answer is always a string, even if it looks like JSON.

### Harness configuration

Precedence: native baseline, then the `--harness-config-file` overlay, then explicit
model/effort/thinking. Clean mode suppresses discovered personal and project customizations (even if
the overlay re-enables them) but keeps native authentication, administrator policy and built-in
tools. The wrapper never reads or copies credential files.

- Codex: overlays become native `-c` overrides, with paths relative to `--working-dir`. Effort
  `none|minimal|low|medium|high|xhigh`; thinking `off` means effort `none`, `on` defaults effort to
  `medium`; contradictory thinking and effort fail.
- Claude: settings go through `--settings` and are validated offline against a bundled schema
  (unknown root settings are rejected; new native settings may need a snapshot update). Print mode
  denies actions that would need interactive approval. Effort `low|medium|high|xhigh|max`; thinking
  `on` sets `alwaysThinkingEnabled`; `off` requires an explicit Claude 4/4.5 model.
- Antigravity: JSON settings are validated against a bundled schema; `--harness-home-dir` sets
  `HOME`; clean mode pins `--mode default` and `disableSlashCommands: true`. Effort
  `low|medium|high|xhigh|max`; thinking `on` defaults effort to `medium`; `off` is rejected.

The wrapper reads `PATH`, `CODEX_HOME`, `CLAUDE_CONFIG_DIR` and the harness's own provider
environment; `--harness-home-dir` overrides the native home variable. API keys are optional when the
harness is already signed in with a subscription.

### Output and errors

- Buffered JSON (default): `harness`, `output_kind` (`text|json`), `output`, plus native `model`,
  `session_id` and `usage` when reported. Nothing is written before the process succeeds and output
  validates.
- `--output-plain`: the answer unchanged with no added newline; structured JSON gets one trailing
  newline.
- `--output-stream`: NDJSON `{sequence,type,data}` records, sequence from 1, types `started`,
  `event`, `result`, `error`. An `event` holds a normalized agent-parser event: deltas in
  `data.data.delta`, complete snapshots in `data.data.content`; partial content is provisional and
  usage snapshots replace one another. Exactly one `result` (the buffered envelope) or `error` ends
  the stream.

Success exits 0. Failures exit 1 and write `{"error":{"code":"...","message":"..."}}` to stderr (in
stream mode a terminal `error` record on stdout, falling back to stderr if stdout fails). Codes:
`invalid_request`, `invalid_input`, `invalid_schema`, `input_invalid`, `harness_unavailable`,
`unsupported_option`, `configuration_failed`, `harness_failed`, `output_invalid`, `timed_out`,
`cancelled`, `output_failed`. Timeout or cancellation kills the harness and its tool descendants;
temporary schema and settings files are always removed.

## Other commands

`agent-ask` alone prints help; `--help` (`-h`, bool, default false) and `--version` (`-v`, bool,
default false; raw version only) work at the root. `AGENT=1` selects compact help and never changes
request output. `agent-ask skill` prints the Skills CLI install command and skill URL;
`agent-ask skill install <dir>` fetches this skill with Git into `<dir>/agent-ask`, refusing an
existing one. `agent-ask completion` prints help; `agent-ask completion bash`,
`agent-ask completion fish`, `agent-ask completion powershell` and `agent-ask completion zsh` print a
script, and each takes `--no-descriptions` (bool, default false) to omit descriptions.

## Contributing fixes

When you verify a bug in this tool or a mismatch between this skill and the tool, fix it in
<https://github.com/alexgorbatchev/agent-ask-cli> with a regression test that fails without the fix, and open a
pull request. Use a minimal sanitized reproduction; keep raw logs, transcripts, credentials, private
endpoints and caller data out of the pull request.
