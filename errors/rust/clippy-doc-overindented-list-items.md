---
title: "clippy::doc_overindented_list_items — doc コメントのリスト項目が過剰インデント"
tags: [clippy, rust, doc-comment]
severity: low
date: "2026-08-13"
---

## 症状

```
error: doc list item without indentation
  --> src/llm.rs:6:5
   |
 6 | //!             `OLLAMA_MODEL` (既定 qwen2.5-coder:7b)。
   |
   = help: if this is supposed to be its own paragraph, add a blank line
```

## 原因

`//!` doc コメントのリスト継続行を 12 スペースでインデントしていた。
clippy は Markdown リストの継続行として 2〜4 スペース程度を期待する。

## 解決策

インデントを 2 スペースに縮小する。

```rust
// 修正前
//!             `OLLAMA_MODEL` (既定 qwen2.5-coder:7b)。

// 修正後
//!   `OLLAMA_MODEL` (既定 qwen2.5-coder:7b)。
```

## 予防

モジュールレベル doc コメント (`//!`) でリストを書く場合、継続行のインデントを 2〜4 スペースに抑える。
