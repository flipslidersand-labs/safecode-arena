---
title: "self-hosted runner で cargo build が cc not found / Scrt1.o not found で失敗"
tags: [github-actions, rust, self-hosted-runner, build-essential]
severity: high
date: "2026-08-14"
---

## 症状

self-hosted runner で `cargo build --release` が exit code 101 で失敗。

```
error: linker `cc` not found
  = note: No such file or directory (os error 2)
```

gcc を追加しても今度は：

```
rust-lld: error: cannot open Scrt1.o: No such file or directory
rust-lld: error: cannot open crti.o: No such file or directory
rust-lld: error: unable to find library -lc
```

## 原因

self-hosted runner に C コンパイラ環境が未インストール。
`gcc` パッケージだけでは `libc6-dev`（`Scrt1.o` / `crti.o` 等）が含まれない。

## 解決策

`build-essential` をインストールする（`gcc` + `libc6-dev` 等を一括取得）。
`ubuntu-latest` を汚染しないよう `runner.environment == 'self-hosted'` で条件付き：

```yaml
- name: Install system dependencies (self-hosted runner)
  if: runner.environment == 'self-hosted'
  run: |
    if ! dpkg -l build-essential &>/dev/null 2>&1 || ! command -v cc &>/dev/null; then
      sudo apt-get update -qq && sudo apt-get install -y --no-install-recommends build-essential
    fi
```

## 予防

self-hosted runner をセットアップする際は `build-essential` を事前インストールしておく。
または CI ワークフローにこのステップを常に含める。
