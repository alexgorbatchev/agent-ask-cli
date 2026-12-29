---
name: agent-ask
description: Use agent-ask to submit fresh requests, run persisted session turns, or serve long-lived interactive sessions through installed Claude Code, Codex, or Antigravity (agy) harnesses.
author: alexgorbatchev
metadata:
  created_on: 2026-10-23 11:18
  last_modified: 2026-12-27 11:03
  status: current
---

`agent-ask` sends prompts to an installed `claude`, `codex`, or `agy` harness using its existing
authentication. Use `agent-ask request run` for one fresh, unsaved request, `agent-ask session run`
to start or continue a persisted session for one turn, or `agent-ask session serve` to hold one
long-lived interactive session over NDJSON stdio. The harness runs with its native permissions, may
call tools and may modify files, so choose a working directory suited to the task. There is no
wrapper configuration file or automatic installation.

## `agent-ask request run` and `agent-ask session run`

```sh
agent-ask request run --harness claude --prompt 'Summarize' --input 'some notes' --output-plain
printf '%s' 'some notes' | agent-ask request run --harness codex --prompt 'Summarize' --input-stdin --output-stream
agent-ask session run --harness claude --max-budget-usd 2.0 --prompt 'Inspect the repository' --output-stream-native
agent-ask session run --harness claude --session-id <id> --prompt 'Continue from the last step'
```

Supply exactly one nonempty prompt source; every other source group is optional with at most one
source, and only one group may read stdin. Literal flags hold content; `-file` flags hold paths
(even `-`), resolved against the caller's directory regardless of `--working-dir`.
`agent-ask request` and `agent-ask session` alone print help; none of these commands take positional
arguments.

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
| `--agent` | `string` | `""` | Named agent the harness already defines (Claude and Antigravity; `unsupported_option` on Codex) |
| `--thinking` | `string` | `auto` | auto, on, off |
| `--max-budget-usd` | `string` | `""` | Positive per-call USD budget cap (Claude only; `unsupported_option` elsewhere) |
| `--session-id` | `string` | `""` | `session run` and `session serve`: existing native session ID to resume; omitted starts a new persisted session |
| `--timeout` | `duration` | `5m0s` | Positive duration, e.g. 90s, 5m, or 75m |
| `--working-dir` | `path` | `""` | Caller directory when omitted |
| `--harness-executable-file` | `path` | `""` | Resolve harness on PATH when omitted |
| `--output-json` | `bool` | `false` | Buffered JSON envelope; effective default |
| `--output-plain` | `bool` | `false` | Answer only |
| `--output-stream` | `bool` | `false` | NDJSON events and terminal result/error |
| `--output-stream-native` | `bool` | `false` | NDJSON stream including untouched `native` harness records (unredacted) |

### Input and schemas

Each source is UTF-8, at most 16 MiB. Input is appended to the instructions as a JSON-encoded value;
`json` input must be exactly one JSON value (integer precision preserved). An input schema requires
input. Schemas support JSON Schema drafts 4, 6, 7, 2019-09 and 2020-12; local references resolve
relative to a schema file (or the caller's directory for inline/stdin schemas) and network
resolution is disabled. The output schema goes to the harness and is checked again after the
process exits; a native harness may reject a schema that validates locally. Without an output schema
the answer is always a string, even if it looks like JSON.

### Harness configuration and sessions

Precedence: native baseline, then the `--harness-config-file` overlay, then explicit
model/effort/thinking. Clean mode suppresses discovered personal and project customizations (even if
the overlay re-enables them) but keeps native authentication, administrator policy and built-in
tools. The wrapper never reads or copies credential files.

- Codex: overlays become native `-c` overrides, with paths relative to `--working-dir`. Clean mode
  still sends the global `AGENTS.md` of the Codex home, which Codex cannot skip; to leave it out, pass
  `--harness-home-dir` with a home that holds only the sign-in. Effort
  `none|minimal|low|medium|high|xhigh`; thinking `off` means effort `none`, `on` defaults effort to
  `medium`; contradictory thinking and effort fail. `request run` passes `--ephemeral`; `session
  run` omits it and uses `exec resume` when `--session-id` is set. `--max-budget-usd` fails with
  `unsupported_option`.
- Claude: settings go through `--settings` and are validated offline against a bundled schema
  (unknown root settings are rejected; new native settings may need a snapshot update). Print mode
  denies actions that would need interactive approval unless enabled by config. Effort
  `low|medium|high|xhigh|max`; thinking `on` sets `alwaysThinkingEnabled`; `off` requires an
  explicit Claude 4/4.5 model. `request run` passes `--no-session-persistence`; `session run` omits
  it and passes `--resume` when `--session-id` is set. `--max-budget-usd` passes `--max-budget-usd`.
- Antigravity: JSON settings are validated against a bundled schema; `--harness-home-dir` sets
  `HOME`; clean mode pins `agentMode: ""` (file edits need a
  permission rule) and `disableSlashCommands: true`. Effort
  `low|medium|high|xhigh|max`; thinking `on` defaults effort to `medium`; `off` is rejected.
  `session run --session-id` passes `--resume`. `--max-budget-usd` fails with `unsupported_option`.

The wrapper reads `PATH`, `CODEX_HOME`, `CLAUDE_CONFIG_DIR` and the harness's own provider
environment; `--harness-home-dir` overrides the native home variable. API keys are optional when the
harness is already signed in with a subscription.

### Output and errors

- Buffered JSON (default): `harness`, `output_kind` (`text|json`), `output`, plus native `model`,
  `session_id`, `usage`, and `session_cost_usd` (cumulative session total) when reported. Nothing is
  written before the process succeeds and output validates.
- `--output-plain`: the answer unchanged with no added newline; structured JSON gets one trailing
  newline.
- `--output-stream`: NDJSON `{sequence,type,data}` records, sequence from 1, types `started`,
  `event`, `result`, `error`. An `event` holds a normalized agent-parser event: deltas in
  `data.data.delta`, complete snapshots in `data.data.content`; partial content is provisional and
  usage snapshots replace one another. Exactly one `result` (the buffered envelope) or `error` ends
  the stream.
- `--output-stream-native`: same sequenced stream, plus `native` records holding each untouched
  native harness JSON line (skipping error redaction) for callers saving raw transcripts.

Success exits 0. Failures exit 1 and write `{"error":{"code":"...","message":"..."}}` to stderr (in
streaming modes a terminal `error` record on stdout, falling back to stderr if stdout fails). When
known before failure, error objects also include `session_id`, `model`, `usage`, and
`session_cost_usd`. Codes: `invalid_request`, `invalid_input`, `invalid_schema`, `input_invalid`,
`harness_unavailable`, `unsupported_option`, `configuration_failed`, `budget_exhausted`,
`model_failed`, `harness_failed`, `output_invalid`, `timed_out`, `cancelled`, `output_failed`.
Timeout sends `SIGINT` first with a short grace window so the harness can flush final cost/usage
before terminating the process group; cancellation kills the process group immediately. Temporary
schema and settings files are always removed.

## `agent-ask session serve`

```sh
agent-ask session serve --harness claude --model sonnet --output-stream-native
agent-ask session serve --harness codex --session-id <id>
```

Starts or resumes a long-lived interactive harness session (Claude `stream-json`, Codex
`app-server`, or Antigravity ACP) and communicates via NDJSON over stdin and stdout. Accepts
`--harness` (required), `--session-id`, `--harness-config-mode`, `--harness-config-file`,
`--harness-home-dir`, `--model`, `--effort`, `--max-budget-usd`, `--working-dir`,
`--harness-executable-file`, `--output-stream` (effective default), and `--output-stream-native`.

Write one JSON command per line to stdin:
- `{"type":"send","command_id":"c1","text":"Summarize changes","model":"...","images":[{"data_url":"data:image/png;base64,..."}]}`
- `{"type":"respond","command_id":"r1","request_id":123,"result":{"decision":"accept"}}`
- `{"type":"interrupt","command_id":"i1"}`
- `{"type":"close"}`

Read sequenced NDJSON `{sequence,type,data}` records from stdout: `started` (initial session
snapshot), optional `native` (raw harness frames in `--output-stream-native`), `event` (normalized
`text_delta`, `assistant_message`, `turn_started`, `turn_completed`), `request` (incoming approval
or dialog request), `state` (updated session snapshot), `command_result` (per-command delivery,
`ok`, or `error`), and terminal `closed` (exit 0) or `error` (exit 1, preserving known `session_id`
and `model`). Stdin EOF drains in-flight commands and closes cleanly; `SIGINT`/`SIGTERM` closes the
harness process group and emits `cancelled`.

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
