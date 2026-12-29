---
created_on: 2026-10-23 11:12
last_modified: 2026-12-27 11:03
status: current
---

# agent-ask contract

This CLI serves agents and automation that submit requests or persisted session
turns to an already installed, authenticated Claude Code, Codex, or Antigravity
(`agy`) harness. Tools, internal model requests, and native retries are allowed
until the turn finishes. There is no API-key management, harness installation,
or domain-specific behavior.

## Commands

- `agent-ask request run --harness claude|codex|agy [options]` executes one fresh, unsaved request (`antigravity` is accepted as an alias for `agy` and normalized to `agy` in output).
- `agent-ask session run --harness claude|codex|agy [options]` starts a persisted session or continues an existing one with `--session-id <ID>`.
- `agent-ask session serve --harness claude|codex|agy [options]` runs a long-lived interactive harness session over NDJSON stdio (`send`, `respond`, `interrupt`, and `close` commands on stdin; sequenced NDJSON records on stdout).
- `agent-ask skill` prints the operational skill installation reference; `agent-ask skill install <dir>` installs the skill.
- `--help`, `--version`, and `completion` commands expose CLI metadata.

## Content sources

| Content | Literal value | File | stdin |
| --- | --- | --- | --- |
| Prompt | `--prompt TEXT` | `--prompt-file PATH` | `--prompt-stdin` |
| Input | `--input VALUE` | `--input-file PATH` | `--input-stdin` |
| Input schema | `--input-schema JSON` | `--input-schema-file PATH` | `--input-schema-stdin` |
| Output schema | `--output-schema JSON` | `--output-schema-file PATH` | `--output-schema-stdin` |

Exactly one prompt source is required. Input and both schemas are optional. At
most one source may supply each field, and at most one field may consume stdin.
Explicitly supplied empty values count as sources; an empty prompt is invalid.
Literal options always contain content, including a literal `-`; they never
guess filenames or read stdin. File paths resolve against the caller's working
directory. No files are needed for inline or piped calls.

Every content source must be readable UTF-8 and at most 16 MiB. Explicit
`-stdin=false` and empty file paths are invalid. A file path of `-` names a file;
only a `-stdin` flag consumes stdin.

`--input-format text|json` defaults to `text`. Text input is a JSON string when
validating its input schema. JSON input must contain exactly one JSON value.
Schemas are JSON Schema documents, validated locally before launching a harness;
input validation failures also prevent launch. Schema references must resolve
locally; no remote schema downloads occur. Output schema constraints are sent to
the native harness and independently validated against the final JSON value.
Invalid or unsupported native schemas fail explicitly; they are not weakened.

The submitted prompt distinguishes trusted task instructions from the optional
input data and input schema. These fields are separate from the CLI's own result
envelope and never interpreted as command-line arguments or shell commands.

## Harness settings

| Option | Default | Behavior |
| --- | --- | --- |
| `--harness-config-mode inherit\|clean` | `inherit` | Load existing configuration, or suppress personal/project customizations while retaining authentication. Built-in tools and administrative policy remain applicable. |
| `--harness-config-file PATH` | absent | Apply native Claude JSON, Codex TOML, or Antigravity JSON configuration over the selected baseline. Explicit request flags win where administrative policy permits. |
| `--harness-home-dir PATH` | native default/environment | Select an alternate complete harness home, including its authentication and state. This is not a settings-only override. |
| `--model NAME` | native selection | Override the model. |
| `--effort LEVEL` | native selection | Override effort using a supported native value. |
| `--agent NAME` | native selection | Run as an agent the harness already defines. Passed as `--agent` on Claude and Antigravity; fails with `unsupported_option` on Codex. An empty name or one starting with `-` fails with `invalid_request`. |
| `--thinking auto\|on\|off` | `auto` | Leave native behavior unchanged, or explicitly request supported thinking behavior. Unsupported requests fail instead of being ignored. |
| `--max-budget-usd USD` | absent | Positive per-call USD spending cap. Supported on Claude (`--max-budget-usd`); fails with `unsupported_option` on Codex and Antigravity. |
| `--session-id ID` (`session run` / `session serve`) | absent | Resume an existing native session ID. Must be non-empty and must not start with `-`. Omitted starts a new persisted session. |
| `--timeout DURATION` | `5m` | Native execution deadline; must be positive. On timeout, Unix targets interrupt the harness first (`SIGINT`) with a bounded grace period to capture final cost/usage before terminating the owned process tree. |
| `--working-dir PATH` | caller's current directory | Working directory for harness tools. Wrapper input/config paths still resolve against the caller's directory. |
| `--harness-executable-file PATH` | selected executable on PATH | Override the harness executable without invoking a shell. |

`--config-file` is reserved for a future configuration file belonging to this
CLI. It is not a public option. There are no public Claude settings or Codex
profile options; the selected harness determines the native configuration dialect.
Authentication is resolved by the harness. Clean mode must not use Claude's bare
mode, which bypasses OAuth/keychain login. Native authentication stores are
never read or copied by the wrapper, or exposed in its diagnostics.
Supplied native configuration errors are surfaced; options are not silently dropped.

Claude uses native print/stream-json mode, partial messages, and
`--permission-prompts none`: native actions that require an interactive approval
are denied unless permitted by configuration. `request run` passes
`--no-session-persistence`; `session run` omits it and passes `--resume <ID>`
when `--session-id` is set. Clean mode uses `--safe-mode` and an empty
`--setting-sources`. Explicit settings are checked against the bundled native
settings schema before launch, with unknown root keys rejected. Merged explicit
settings are passed by private temporary file rather than as settings JSON in
the process arguments. That schema is an offline snapshot; newly introduced
native settings may require a schema update.

Codex uses `exec --json --skip-git-repo-check` (`--ephemeral` for `request run`,
omitted for `session run`, and `exec resume --json --skip-git-repo-check ... <ID> -`
when `--session-id` is set) and its normal native configuration validation,
including tolerance for UI-state fields in its home. Native TOML overlays are
encoded as native `-c` overrides; paths inside those values follow native
override semantics relative to `--working-dir`. Clean mode ignores user config
and user/project rules, suppresses project instruction and skill discovery, disables
discovered plugins/hooks/memories, and marks the request directory untrusted so
project config does not load. Clean-mode suppression controls take precedence
over customization switches in an overlay; explicit model and effort flags take
precedence over corresponding overlay values. Native administrative requirements
remain effective. Codex has no option that skips the global `AGENTS.md` in its home, so
clean mode still sends that file; to leave it out, pass `--harness-home-dir` with a home
that holds only the sign-in.

Codex effort values are `none|minimal|low|medium|high|xhigh`. Thinking `off`
selects effort `none`; thinking `on` selects `medium` if effort is omitted.
Contradictory thinking/effort combinations fail. Claude effort values are
`low|medium|high|xhigh|max`; thinking `on` sets `alwaysThinkingEnabled`.
Thinking `off` is accepted for explicit Claude 4/4.1 dated model identifiers
and Claude 4.5 identifiers supported by this adapter. Unspecified models,
aliases, and later families reject `off`. Antigravity (`agy`) uses
`--input-format stream-json --output-format stream-json --disable-slash-commands`,
delivering the prompt as one NDJSON `user` message on stdin so arbitrary
prompts stay out of process arguments; `session run --session-id <ID>` adds
`--resume <ID>`. `--harness-home-dir` overrides `HOME` so `agy` resolves
`.gemini/` inside the alternate home. Clean mode pins `agentMode: ""` (the
default mode, where file edits need a permission rule) and
`disableSlashCommands: true` while retaining native authentication; global
`~/.gemini/config` hooks/MCP/rules are not stripped because `agy` CLI 1.5.x has
no flag to suppress them without relocating `HOME`. Explicit Antigravity JSON
settings are validated offline against the bundled native settings schema (with
unknown root keys rejected) and staged in a private temporary file passed via
`--settings`. Output schemas are staged in a private temporary file passed via
`--json-schema`. Antigravity effort values are `low|medium|high|xhigh|max`;
thinking `on` selects `medium` if effort is omitted, and thinking `off` is
rejected (`unsupported_option`). Models and native versions may reject options
their server does not support.

## Output

| Option | Purpose | stdout |
| --- | --- | --- |
| `--output-json` | Default agent response with metadata | One JSON result envelope after successful completion and validation. |
| `--output-plain` | Answer-only output requested by the caller | Final text unchanged, or the validated JSON value without the result envelope. No progress or metadata is printed. |
| `--output-stream` | Observe a running request and its tools | NDJSON events, ending with exactly one validated result or terminal error. |
| `--output-stream-native` | Observe a run and retain untouched raw transcripts | Same sequenced NDJSON stream as `--output-stream`, plus a `native` record containing each untouched harness JSON record before its normalized `event` records. `native` records skip error redaction. |

These modes are mutually exclusive. Omitting all modes selects JSON. There is no
`--raw`, `--stream`, `--json`, or alternative JSON request-envelope input option.
`AGENT` does not change request/result bytes: every caller receives machine output.

The JSON result contains `harness`, `output_kind` (`text` or `json`), and `output`.
Without an output schema, output is always a string, including JSON-looking text.
With an output schema, output is the parsed JSON value. Optional `model`,
`session_id`, `usage`, and `session_cost_usd` (whole-session USD total when
reported by the harness) come only from native reported metadata; unknown values
are omitted. Usage is the native run summary, not a sum of overlapping snapshots.

Stream envelopes contain `sequence` (strictly increasing, starting at 1), `type`,
and `data`. The wrapper emits `started`, optional `native` (in
`--output-stream-native`), `event`, and a terminal `result` or `error`. An
`event` contains a normalized `agent-parser` event, preserving source event
kinds such as text deltas and tool activity. The terminal result's data is the
same JSON result envelope returned in buffered mode. Streamed content is
provisional, and text deltas are emitted only when the harness supplies them.
Native end-of-turn events are not wrapper success: the subprocess must also exit
successfully and the final response must pass validation.

For buffered modes, failures leave stdout empty and put a JSON
`{"error":{"code":"...","message":"..."}}` diagnostic on stderr. In streaming
modes the terminal error carries that error object on stdout, and stderr is
reserved for diagnostic information. When a failure occurs after the harness has
reported metadata, the error object also includes optional `session_id`,
`model`, `usage`, and `session_cost_usd`. All failures exit nonzero. Successful
JSON and NDJSON records end in a newline; plain text is not decorated or
rewritten. Wrapper diagnostics do not forward panic dumps, credentials, or raw
harness stderr. Native answers and tool outputs remain data.

For example, a terminal stream error is
`{"sequence":3,"type":"error","data":{"code":"budget_exhausted","message":"...","session_id":"...","session_cost_usd":1.5}}`.
Command/flag parsing failures occur before request execution and use stderr.
An output-write failure can prevent delivery of a terminal record; the wrapper
then writes the same JSON error to stderr, so the failure is always reported.
Native records exceeding 32 MiB fail instead of growing memory without a bound.
Plain structured output is a JSON value followed by a newline. Answer text is
left unchanged; home-directory display folding does not rewrite model answers.

Stable error codes: `invalid_request`, `invalid_input`, `invalid_schema`,
`input_invalid`, `harness_unavailable`, `unsupported_option`,
`configuration_failed`, `budget_exhausted`, `model_failed`, `harness_failed`,
`output_invalid`, `timed_out`, `cancelled`, and `output_failed`.
Initial exit codes are 0 for success and 1 for a reported failure.

## Interactive sessions (`session serve`)

`agent-ask session serve --harness claude|codex|agy [options]` starts or resumes
one long-lived interactive harness process (Claude `stream-json`, Codex
`app-server`, or Antigravity ACP) and bridges NDJSON commands on stdin to
sequenced NDJSON records on stdout.

Supported flags: `--harness` (required), `--session-id`,
`--harness-config-mode`, `--harness-config-file`, `--harness-home-dir`,
`--model`, `--effort`, `--max-budget-usd`, `--working-dir`,
`--harness-executable-file`, `--output-stream` (effective default), and
`--output-stream-native`.

Incoming stdin commands (one JSON object per line; blank lines ignored):

- `{"type":"send","command_id":"...","text":"...","model":"...","images":[{"data_url":"data:<media>;base64,<data>"}]}`:
  submit a prompt or steer an active turn. `command_id`, `model`, and `images`
  are optional; at least non-empty `text` or one valid image is required.
- `{"type":"respond","command_id":"...","request_id":<id>,"result":<json>}`:
  answer a pending approval or dialog request from the harness without waiting
  for an in-flight `send`.
- `{"type":"interrupt","command_id":"..."}`: interrupt the active turn.
- `{"type":"close"}`: close the session cleanly, reap its process group, emit
  `closed`, and exit 0.

Outgoing stdout records use the same `{sequence, type, data}` NDJSON envelope
starting at sequence 1:

- `started`: emitted once after handshake completes (`data` is the session
  snapshot: `harness`, `status`, `active`, `pending_request_ids`, and optional
  `native_session_id`, `model`, `capabilities`, `error`).
- `native`: untouched raw harness JSON frame (emitted only with
  `--output-stream-native`, before derived `event`, `request`, and `state`
  records).
- `event`: normalized live session event (`text_delta`, `assistant_message`,
  `turn_started`, `turn_completed`).
- `request`: incoming harness approval or dialog request (`request_id`,
  `method`, and raw `frame`).
- `state`: updated session snapshot emitted whenever lifecycle status, session
  ID, model, pending request IDs, or error state changes.
- `command_result`: acknowledgement for each `send`, `respond`, `interrupt`, or
  malformed command line (`command_id` when supplied, plus `delivery`, `ok`, or
  `error`). Malformed command lines do not terminate an active session.
- `closed`: terminal record emitted on clean `close` or stdin EOF after draining
  in-flight commands (exit 0).
- `error`: terminal error record emitted on startup failure, unexpected harness
  exit (`harness_failed`), or `SIGINT`/`SIGTERM` cancellation (`cancelled`),
  preserving known `session_id` and `model` metadata (exit 1).

## Examples

```sh
agent-ask request run --harness claude \
  --prompt 'Summarize this text' --input 'The meeting covered...' --output-plain

agent-ask session run --harness claude --max-budget-usd 5.0 \
  --prompt 'Implement the feature and summarize changes' --output-stream-native

agent-ask session run --harness claude --session-id <session-id> \
  --prompt 'Fix the failing check and report again'

agent-ask request run --harness codex --effort low \
  --prompt 'Remove duplicated artist prefixes; preserve mix names.' \
  --input-format json --input '{"title":"Artist - Song","artist":"Artist"}' \
  --output-schema '{"type":"object","properties":{"title":{"type":"string"},"artist":{"type":"string"}},"required":["title","artist"],"additionalProperties":false}'
```

## Ownership and verification

`agent-parser` owns live harness decoding, including Codex exec JSONL, Claude
stream deltas, cost/stop reasons, tool activity, errors, and final structured
results. `agent-harness` owns harness discovery, native invocation flags,
settings schema validation, local JSON Schema checks, session/resume wiring,
process-tree lifecycle, graceful timeout interrupts, and failure classification.
`agent-ask` owns CLI flags, reading files/stdin, output formatting, and exit
codes with no harness-specific branches.

Unit/integration tests use synthetic streams and local child-process fixtures.
They do not call paid models or inspect personal credentials. Behavioral tests
cover every content-source combination, schema rejection before launch,
configuration precedence, session persistence and resume, budget caps, typed
failures with surviving metadata, native stream records, cancellation, timeout
interrupts, output failures, ordering, and terminal event uniqueness. The
package maintains at least 90% line and function coverage.
