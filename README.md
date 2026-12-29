`agent-ask` lets agents and automation run fresh requests or persisted sessions through an installed, authenticated Claude Code, Codex, or Antigravity (`agy`) harness. Pass instructions, optional data, and optional JSON schemas directly on the command line, from files, or through stdin.

CLI tools and workflows often need single-turn or resumable LLM runs with schema validation, spending caps, and structured results without managing separate API keys. `agent-ask` reuses each installed harness's native authentication and permissions through one consistent interface.

# What It Does

- **Reuse existing login:** Use the selected harness's configured authentication and model selection.
- **Run fresh, resumed, or live sessions:** Keep one-shot calls ephemeral with `request run`, run single resumed turns with `session run`, or keep one persistent interactive session open over NDJSON stdio with `session serve`.
- **Validate transformations:** Check input before launch and structured output before success.
- **Track cost and budgets:** Enforce per-call dollar caps where supported (`--max-budget-usd`) and surface whole-session cost (`session_cost_usd`) and typed failures (`budget_exhausted`, `model_failed`) with surviving session metadata.
- **Choose output:** Return a JSON envelope, the answer alone, a normalized event stream, or a stream that also carries untouched native harness records (`--output-stream-native`).
- **Control configuration:** Inherit native settings, select a clean baseline, or supply an explicit native overlay and home directory.

# How It Works

- Select `claude`, `codex`, or `agy` (alias `antigravity`) and supply a prompt.
- Choose `request run` for an unsaved request, `session run` (optionally with `--session-id`) for a single turn in a persisted session, or `session serve` for a long-lived interactive session over stdin/stdout NDJSON.
- Add text or JSON input, optionally validating it against an input schema.
- Add an output schema for a structured answer, or receive text.
- Consume the final answer or watch provisional events while the harness works.

# How it Really Works

- `request run` disables session persistence where supported; `session run` saves the native session and resumes it when `--session-id` is provided. The harness can use its tools and make internal model calls or retries; native permissions remain applicable.
- Authentication belongs to the selected harness. Calls consume the account's normal subscription usage or configured API billing.
- Clean mode suppresses discovered customizations while preserving authentication and administrator policy. Explicit model, effort, budget, and native configuration options customize the run.
- Buffered output reaches stdout only after a successful process exit and output validation. Failures use a stable JSON error on stderr and exit 1, retaining observed `session_id`, `model`, `usage`, and `session_cost_usd` when known. Streaming writes sequenced NDJSON with one terminal result or error.
- Schema resolution is local. Native constrained output may accept a smaller JSON Schema subset than local validation.
- Disposable schemas and merged settings use an owned OS temporary directory and are removed after the run. On timeout, Unix targets interrupt the harness first (`SIGINT`) with a short grace period to capture cost and usage before killing the process tree.

# Installation

Download the archive for your operating system and architecture from the [latest GitHub release](https://github.com/alexgorbatchev/agent-ask-cli/releases/latest), extract it, and place `agent-ask` on your `PATH`.

For macOS with Apple Silicon:

```sh
release_url=$(curl -fsSLI -o /dev/null -w '%{url_effective}' https://github.com/alexgorbatchev/agent-ask-cli/releases/latest)
tag=${release_url##*/}
version=${tag#v}
archive="agent-ask-cli_${version}_darwin_arm64.tar.gz"
curl -fLO "https://github.com/alexgorbatchev/agent-ask-cli/releases/download/${tag}/${archive}"
tar -xzf "$archive"
mkdir -p "$HOME/.local/bin"
install -m 755 agent-ask "$HOME/.local/bin/agent-ask"
"$HOME/.local/bin/agent-ask" --version
```

For Intel Macs, replace `darwin_arm64` with `darwin_amd64`.

# Setup

- Install and authenticate the selected harness: [Claude Code](https://code.claude.com/docs/en/quickstart), [Codex](https://learn.chatgpt.com/docs/quickstart), or the Antigravity (`agy`) CLI. Make its executable available on `PATH`, or supply it through `--harness-executable-file`.
- Use a harness version with the documented native options. Older builds may reject unsupported native flags.

# Quick Start

```sh
agent-ask request run --harness claude \
  --prompt 'Reply with exactly OK' --output-plain
```

Sample Output:

```text
OK
```

```sh
agent-ask session run --harness claude --max-budget-usd 2.0 \
  --prompt 'Summarize the repository layout'
```

Sample Output (session, usage, and cost values vary):

```json
{"harness":"claude","output_kind":"text","output":"...","model":"claude-opus-5-6","session_id":"01a16a6a-9bf5-7340-b9b3-4f8c217d5cb0","usage":{"input":1240,"output":88,"cacheRead":0,"cacheWrite":0,"reasoning":0,"total":1328},"session_cost_usd":0.018}
```

```sh
agent-ask session run --harness claude --session-id 01a16a6a-9bf5-7340-b9b3-4f8c217d5cb0 \
  --prompt 'Now list the entry points'
```

```sh
printf '%s' 'Meeting notes: finish the CLI today and publish the release tomorrow.' | agent-ask request run \
  --harness claude --prompt 'Summarize' --input-stdin --output-stream
```

Sample Output (abridged; intermediate events and metadata omitted):

```jsonl
{"sequence":1,"type":"started","data":{"harness":"claude"}}
{"sequence":3,"type":"event","data":{"eventType":"agent_message_delta","data":{"delta":"Finish the CLI today; "}}}
{"sequence":7,"type":"result","data":{"harness":"claude","output_kind":"text","output":"Finish the CLI today; publish the release tomorrow."}}
```

# Options & Flags

`agent-ask`

| Flag | Short | Default | Description |
| :--- | :--- | :--- | :--- |
| `--help` | `-h` | false | Print help |
| `--version` | `-v` | false | Print raw version |

`agent-ask request run`

| Flag | Short | Default | Description |
| :--- | :--- | :--- | :--- |
| `--harness` | | required | claude, codex, or agy (alias: antigravity) |
| `--prompt`, `--prompt-file`, `--prompt-stdin` | | one required | Instructions as literal content, file, or stdin |
| `--input`, `--input-file`, `--input-stdin` | | absent | Optional input through one source |
| `--input-format` | | text | text or json |
| `--input-schema`, `--input-schema-file`, `--input-schema-stdin` | | absent | Optional input JSON Schema through one source |
| `--output-schema`, `--output-schema-file`, `--output-schema-stdin` | | absent | Optional output JSON Schema through one source |
| `--harness-config-mode` | | inherit | inherit or clean |
| `--harness-config-file` | | absent | Claude JSON, Codex TOML, or Antigravity JSON native overlay |
| `--harness-home-dir` | | native home | Existing configuration, state and authentication directory |
| `--model` | | native default | Native model name |
| `--effort` | | native default | Native effort level |
| `--agent` | | native default | Named native agent to run as (Claude and Antigravity only) |
| `--thinking` | | auto | auto, on, or supported off |
| `--max-budget-usd` | | absent | Positive per-call USD spending cap (Claude only) |
| `--timeout` | | 5m | Positive execution timeout |
| `--working-dir` | | caller directory | Directory for native tools |
| `--harness-executable-file` | | lookup on PATH | Explicit executable |
| `--output-json` | | effective default | Validated JSON result envelope |
| `--output-plain` | | false | Answer only |
| `--output-stream` | | false | NDJSON events and terminal result or error |
| `--output-stream-native` | | false | NDJSON stream including untouched native harness records |

`agent-ask session run`

Accepts every flag of `agent-ask request run`, persists the native session, and adds:

| Flag | Short | Default | Description |
| :--- | :--- | :--- | :--- |
| `--session-id` | | absent | Existing native session ID to resume; omitted starts a new persisted session |

`agent-ask session serve`

Runs a long-lived interactive session over NDJSON stdin (`send`, `respond`, `interrupt`, `close`) and sequenced NDJSON stdout (`started`, `state`, `event`, `native`, `request`, `command_result`, `closed`, `error`). Accepts `--harness` (required), `--session-id`, `--harness-config-mode`, `--harness-config-file`, `--harness-home-dir`, `--model`, `--effort`, `--max-budget-usd`, `--working-dir`, `--harness-executable-file`, `--output-stream` (default), and `--output-stream-native`.

Only one content source may read stdin. Output modes are mutually exclusive. See the [CLI contract](docs/cli-contract.md) and [operational skill](skills/agent-ask/SKILL.md) for complete validation, native option mappings, configuration precedence, output schemas, error codes, and examples.

# License

[MIT](LICENSE).
