---
title: "clippy::too_many_arguments — 引数 7 超で警告、struct でラップして解消"
tags: [clippy, rust, refactor]
severity: medium
date: "2026-08-13"
---

## 症状

```
error: this function has too many arguments (8/7)
  --> src/pipeline.rs:229:1
   |
   | pub fn evaluate_candidate(
   | ^
   = help: consider introducing a struct
```

`-D warnings` フラグがあると CI がブロックされる。

## 原因

`evaluate_candidate` に 8 つの引数（tests_dir, prop_tests_dir, wasm_opts×3, run_mutation, run_llm_review）を渡していたため、clippy のデフォルト上限 7 を超過。

## 解決策

関連する引数を `EvalOptions<'a>` struct にまとめて `opts: &EvalOptions` の 1 引数に置き換える。

```rust
#[derive(Default)]
pub struct EvalOptions<'a> {
    pub tests_dir: Option<&'a Path>,
    pub prop_tests_dir: Option<&'a Path>,
    pub wasm_opts: WasmOptions<'a>,
    pub run_mutation: bool,
    pub run_llm_review: bool,
}
```

ネストした struct（`WasmOptions`）があればその中に含める。`#[derive(Default)]` を付けると呼び出し側で `EvalOptions::default()` が使えて便利。

## 予防

関数引数が 5 を超えた時点で struct 化を検討する。特にオプション系フラグが増えるパイプライン関数は早めに struct にまとめる。
