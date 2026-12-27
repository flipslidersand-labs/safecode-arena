# 分析: safecode-arena

- 更新日: 2026-12-27
- 対象: `fe17e34`
- 結論: 良い点は、CI が通り、設計の判断が文書に残ること。弱点は、Rust の mutation 採点が取り逃しを反映しない疑い。

このファイルは、改修の前に読む指針と問題点の一覧です。数字の推移は [metrics.csv](metrics.csv)、リポの概要は [README](../README.md) にあります。コードは動かしていません。書いてあるのは、リポの中身と GitHub の記録から言えることだけです。

## 指針

- テストと lint は `CLAUDE.md` の引数で実行する(`cargo test --lib --tests`)。素の `cargo test` は使わない。`examples/broken.rs` と `examples/buggy.rs` は失敗する見本なので直さない。
- open の Issue は、着手の前に今のコードと突き合わせる。直っているのに open のものがある(R2)。Issue の本文にあるファイル名と行番号は、`src/pipeline.rs` を `src/pipeline/` に分割する前のものが残っている。
- `CHANGELOG.md` を、マージ済みの変更の完全な一覧として扱わない。#294・#295・#302・#304・#308・#325 の fix は載っていない。

## 観点別の評価

| 観点 | 評価 | 根拠 |
|---|---|---|
| 正しさ | 注意 | `src/pipeline/rust.rs` の `run_rust_mutation` は、`cargo mutants` が失敗終了すると件数を 0/0 にする。件数の解析テストは手書きの文字列が入力で、workflow は `cargo-mutants` を入れていない(R1) |
| 運用と監視 | 良い | workflow は `ci.yml`・`eval.yml`・`gitleaks.yml`・`ignored-tests.yml` の 4 本で、2026-11-23 の master への push では 4 本とも成功。以後の実行一覧にあるのは Dependabot の更新だけで、直近 5 回は成功 |
| 進み方 | 注意 | 最後のコミットは 2026-11-23。open の PR は 6 本で、5 本が依存の更新。open の Issue は 19 件で、対応済みに見えるものが混じる(R2・R3) |

残すか、まとめるか、archive するかの判断材料(ここでは決めない)。

- 残す材料: README はリリース種別を `reference` としている。CI は最後の push で成功していて、README・設計書・ADR 9 本がある。
- まとめる材料: 置き先の候補と移す手間は未確認。
- archive の材料: 2026-11-23 の後にコミットが無い。版はタグもリリースも無い `0.1.0`(README の記述。タグの有無は未確認)。
- 決めるのに要る事実: 今後も機能を足すのか、見本として凍結するのか。

## 改善点

### R1 Rust の mutation 採点を実際の出力で直す

- 優先: 高
- 観点: 正しさ
- 状態: 未着手
- 根拠: `run_rust_mutation` は `cargo mutants` に `--json` を付け、標準出力から `total_mutants` と `caught` を持つ行を読む。失敗終了なら読まずに 0/0 を返す。`src/scoring.rs` は総数 0 のとき mutation なしの重みを使う。#238 は、取り逃しがあると失敗終了になり、`--json` では集計が出ないと指摘している(実行での確認は未実施)
- 直し方: 先に `cargo-mutants` を入れて、全部検出する候補と取り逃す候補の出力と終了コードを記録する。指摘のとおりなら、`mutants.out` の結果ファイルを読む形に Rust で直し、取り逃しの終了コードも結果ありとして扱う
- 完了条件: 取り逃しのある候補で `mutation_total` が 1 以上になり、`mutation_caught` より大きい。実際の出力を写した入力のテストが `cargo test --lib --tests` で通る
- Issue: #238

### R2 対応が入っている Issue を確かめて閉じる

- 優先: 中
- 観点: 進み方
- 状態: 未着手
- 根拠: 次の 6 件は open だが、対応がコードにある。#269(`eval.yml` は fork の PR でコメントしない)、#270(`ci.yml` は SHA 固定)、#271(キャッシュキーに rustc の版がある)、#272(終了コードで文言を分ける)、#274(`quality.yml` が無い)、#278(名前の検証のテスト `is_valid_entry_table` が `src/pipeline/rust.rs` にある。不正な名前で実行段階が失敗になることのテストの有無は未確認)
- 直し方: 1 件ずつ本文の対応案と今のファイルを比べ、満たすものは根拠の場所を書いて閉じる。足りない点があれば、残りを本文に書き直す
- 完了条件: 6 件それぞれが、根拠付きで closed になっているか、残りの作業が本文に書かれている
- Issue: #269・#270・#271・#272・#274・#278

### R3 依存更新の PR 5 本を片づける

- 優先: 中
- 観点: 進み方
- 状態: 未着手
- 根拠: open の #348〜#352 は Dependabot の更新。#349(toml)と #350(rusqlite)はチェックが成功のまま未マージ。#348(ureq 3)・#351(wasmtime-wasi 50)・#352(wasmtime 50)は `quality / test`・`ignored-tests`・`evaluate` が失敗
- 直し方: #349 と #350 は、今の master に合わせて CI を流し直してからマージする。ureq は #318 のとおり `src/llm_client.rs` を移すか、固定するかを決める(#318 の本文の PR 番号は古く、今は #348)。wasmtime の 2 本は失敗ログを読む。版をそろえて 1 本で上げる必要があるかは未確認
- 完了条件: #348〜#352 が、マージされているか、理由を書いて閉じられている。master の CI が成功している
- Issue: #318(ureq の分だけ)
