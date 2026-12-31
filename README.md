# SafeCode Arena

Release type: `reference`

[日本語版 README](README.ja.md)

A verification runner that takes multiple AI-generated code candidates, **evaluates them automatically in an isolated sandbox, scores them, and picks the best one to adopt**.

> The point of this project is not code generation — it's the verification pipeline that turns generated code into something you can actually trust.

## Pipeline

```text
spec → N code candidates → compile → test → (property test / lint / mutation / Wasm sandbox / benchmark / audit / LLM review) → score → adoption decision
```

The optional stages depend on the language and on the flags passed (see the language table below). Fuzzing is not implemented yet.

## Usage

```bash
# Evaluate a single candidate
safecode evaluate candidate.rs --tests tests/

# Compare multiple candidates and emit a report
safecode evaluate cand_a.rs cand_b.rs cand_c.rs --tests tests/ --out report.md

# Run property tests (proptest) as well
safecode evaluate candidate.rs --prop-tests prop/

# JSON output / override the scoring rubric
safecode evaluate candidate.rs --format json --config safecode.toml

# Persist results to a DB (regression detection against past runs)
safecode evaluate candidate.rs --db history.db
safecode history --db history.db

# Isolated execution in a Wasm sandbox (candidate needs a pub fn run())
safecode evaluate candidate.rs --wasm-entry run --wasm-fuel 100000000

# Python / Go / JavaScript candidates work too (auto-detected by extension)
safecode evaluate solution.py --tests py_tests/
safecode evaluate solution.go --tests tests/
safecode evaluate solution.js
safecode evaluate cand.rs cand.py cand.go    # cross-language comparison in one run

# LLM semantic review (reasoning axis)
safecode evaluate candidate.rs --llm-review

# Generate N candidates from a spec file, evaluate, and rank
safecode generate examples/specs/fibonacci.md --candidates 3
safecode generate myspec.md --candidates 5 --out report.md --format json
```

### Supported languages

| Language   | compile        | test                  | lint                     | wasm             | mutation (`--mutation`)      |
| ---------- | -------------- | --------------------- | ------------------------ | ---------------- | ---------------------------- |
| Rust       | `cargo build`  | `cargo test`          | `clippy`                 | ✅ wasm32-wasip1 | `cargo-mutants` (if in PATH) |
| Python     | `py_compile`   | `pytest`              | `ruff`                   | —                | `mutmut` (if in PATH)        |
| Go         | `go build`     | `go test`             | `staticcheck` → `go vet` | —                | `gremlins` (if in PATH)      |
| JavaScript | `node --check` | `node --test`         | `eslint` (if in PATH)    | —                | —                            |
| TypeScript | `tsc --noEmit` | `tsc` + `node --test` | `eslint` (if in PATH)    | —                | —                            |

## Scoring rubric

| Axis            | Weight | How it's computed                                                                       |
| --------------- | ------ | --------------------------------------------------------------------------------------- |
| correctness     | 50     | compile 40% + tests 40% + prop tests 20% (with `--mutation`: 30% + 30% + 15% + 25% mut) |
| security        | 20     | `unsafe` heuristics 40% + clippy/lint 40% + `cargo audit` 20%                          |
| performance     | 15     | `bench_ns` (Criterion) preferred; falls back to relative compile+test time              |
| maintainability | 10     | function-length heuristics 60% + clippy 40%                                             |
| resource_usage  | 5      | pass/fail of sandboxed Wasm (wasm32-wasip1) execution                                   |
| reasoning       | —      | LLM semantic review score (needs `--llm-review` and a positive `reasoning` weight; default weight is 0) |

Weights can be overridden via `[weights]` in `safecode.toml`.

## Environment Variables

| Variable | Default | Purpose |
|---|---|---|
| `SAFECODE_LLM_BACKEND` | `claude` | `claude` or `ollama` — selects LLM for `--llm-review` and `generate` |
| `ANTHROPIC_API_KEY` | — | Required when `SAFECODE_LLM_BACKEND=claude` |
| `ANTHROPIC_MODEL` | `claude-haiku-4-5-20251001` | Claude model to use |
| `OLLAMA_HOST` | `http://localhost:11434` | Ollama API endpoint |
| `OLLAMA_MODEL` | `qwen2.5-coder:7b` | Ollama model for code generation/review |

### CI configuration (required)

The workflows that use `runs-on: ${{ vars.GATE_RUNNER }}` (`eval.yml`, `ignored-tests.yml`) have no default runner. Set the repository or organization variable `GATE_RUNNER` to a runner label. If it is unset, these jobs cannot be assigned a runner and will not complete (they fail or stay queued).

## Development

```bash
cargo build
cargo test --lib --tests      # plain `cargo test` fails: examples/ holds sample candidates, not Cargo examples
cargo clippy --lib --tests --bins -- -D warnings
cargo fmt
```

## Documentation (Japanese)

- [Spec and CLI reference](docs/spec.md)
- [Manual](docs/manual.md)
- [Design](docs/design.md)
- [Tech stack](docs/tech-stack.md)
- [Data model](docs/data-model.md)
- [Implementation guide](docs/implementation-guide.md)
- [ADRs](docs/adr/)
- [Changelog](CHANGELOG.md)

## v1 scope

Checked statically against code and tests (not executed).

- [x] `safecode evaluate` evaluates one or more candidates and emits a report (`--out`, `--format json`, `--config` weights)
- [x] `--db` persists runs and `safecode history` shows them, with regression detection
- [x] Wasm sandbox execution via `--wasm-entry` / `--wasm-fuel`
- [x] Rust / Python / Go / JavaScript / TypeScript are auto-detected by extension, with the stages in the language table
- [x] `--llm-review` and `safecode generate <spec> --candidates N` work with the documented environment variables
- [ ] The pipeline includes a fuzz stage (planned; not implemented, so it is not in the Pipeline diagram)
- [ ] `cargo test --lib --tests` and `cargo clippy ... -D warnings` pass in CI, including the ignored-tests workflow
- [ ] Version is 1.0.0 in `Cargo.toml`, and CHANGELOG has a released section

## Status

Current version: `0.1.0` (not tagged or released yet). Recent changes are listed in the [changelog](CHANGELOG.md).

Implemented features (merged changes are in the [changelog](CHANGELOG.md); per-language stages are in the table above): SQLite persistence + regression detection. Wasm sandbox. **Multi-language**: Rust / Python / Go / JavaScript / TypeScript auto-detected by extension. **Mutation testing**: Rust (`cargo-mutants`), Python (`mutmut`), Go (`gremlins`) integrated and weight-aware. **Criterion benchmarks** integrated for performance axis. **LLM semantic review** (Claude/Ollama) for reasoning axis. **`generate` command**: produce N candidates from a natural-language spec and rank them automatically. GitHub Actions CI with regression detection.

## Analysis / 分析

- [Analysis](docs/analysis.md) (Japanese): guidelines for changes, assessment, and improvements / 改修の指針・観点別の評価・改善点
- [Metrics](docs/metrics.csv): weekly commits, pull requests, and issues / 週ごとのコミット・PR・Issue など

## License

MIT
