# agent-ask-cli

Thin Rust CLI wrapper over `agent-harness` for running fresh requests (`request run`), single persisted session turns (`session run`), and long-lived interactive sessions (`session serve`) through an installed Claude Code, Codex, or Antigravity (`agy`) harness. The executable and skill are both named `agent-ask`.

## Source installation

From this checkout with the Rust toolchain installed, run `cargo install --locked --path .`. Install and authenticate a native harness before running a request.

## Commands

- `just setup`: fetch the locked Cargo dependencies.
- `just build`: compile `bin/agent-ask`.
- `just run [args...]` / `just run-ai [args...]`: run the CLI.
- `just test`, `just lint`, and `just check`: fixture tests, static checks, and coverage.
- `just fmt`: format Rust sources.

## Contract

- Maintain `docs/cli-contract.md` as the CLI contract. Literal values use unqualified flags, paths use `-file` or `-dir`, and stdin uses `-stdin`. All output selection flags have the `--output-` prefix.
- Keep `agent-ask-cli` thin: this crate owns CLI flags, reading files and stdin, output formats, and exit codes. All harness-specific discovery, native options, settings schema validation, session/resume wiring, process supervision, and failure classification belong in `agent-harness` (and live stream decoding in `agent-parser`). Do not add harness-specific branches here.
- Request and session output is machine oriented in every environment: buffered JSON by default, answer-only `--output-plain`, NDJSON `--output-stream`, or `--output-stream-native` (which includes untouched native records skipping error redaction). Keep stderr separate and return stable error codes with surviving session/cost/usage metadata when known.
- Keep `skills/agent-ask/SKILL.md` synchronized in the same change as every public command, option, default, environment variable, output or side-effect change. The top-level `skill` command prints the fixed Skills CLI install instructions and URL; it never embeds or reads the skill at runtime.
- Use clap and `cli-command-kit`. Agent help begins with the operational skill alert. Raw `--version` output contains only the Cargo package version and a newline.
- Keep tests offline and hermetic. For executable behavior changes, add or update meaningful behavioral tests and apply the coverage scope and metrics in the `programming` skill.
- Select checks by affected inputs under the `programming` skill. Run the aggregate `just check` when its full scope applies or an existing protected gate requires it.
- Preserve unrelated workspace changes. Ask before registering a workspace submodule. Inspect destination hosts and staged changes for private domains before committing or pushing.
