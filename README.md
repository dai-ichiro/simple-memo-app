# my-memo

Rune で作ったシンプルなメモ帳アプリ。

- **タブ**: 「＋」で新しいタブ、「×」で閉じる。未保存のタブには ● が付く
- **保存**: 「保存」「名前を付けて保存」で `.txt` ファイルに保存（拡張子を省くと `.txt` を付ける）。「開く」で既存の .txt も開ける
- **折り返し**: ツールバーのスイッチで長い行の折り返しあり/なしを切り替え（なしのときは横スクロール）
- **文字サイズ**: 「A−」「A＋」で縮小/拡大、倍率表示をクリックで 100% に戻す
- **終了時の警告**: 未保存のタブを閉じる、またはウィンドウを閉じようとすると確認ダイアログを表示
- **設定の保存**: 折り返しと文字サイズは `%APPDATA%\my-memo\settings.txt`（その他の OS は `~/.my-memo/`、環境変数 `MY_MEMO_DIR` で変更可）に保存され、次回起動時も引き継ぐ。保存しなかった入力内容は引き継がない

| ショートカット | 動作 |
| --- | --- |
| Ctrl+S / Ctrl+Shift+S | 保存 / 名前を付けて保存 |
| Ctrl+O | 開く |
| Ctrl+T (Ctrl+N) / Ctrl+W | 新しいタブ / タブを閉じる |
| Ctrl++ / Ctrl+- / Ctrl+0 | 拡大 / 縮小 / 100% に戻す |

## ビルド手順

### 必要なもの

- [Git](https://git-scm.com/)
- [Rust](https://www.rust-lang.org/ja/tools/install)（`rustup` で最新の stable を入れる。edition 2024 を使うため 1.85 以上が必要）
- Windows の場合は [Visual Studio Build Tools](https://visualstudio.microsoft.com/ja/downloads/)（「C++ によるデスクトップ開発」ワークロード）。`rustup` のインストーラーが案内してくれる
- Linux の場合は *libxkbcommon-dev* が必要です。
  ```
  sudo apt install libxkbcommon-dev
  ```
  
### クローンしてビルド

```sh
git clone https://github.com/dai-ichiro/simple-memo-app.git
cd simple-memo-app
cargo build --release
```

初回は依存ライブラリ（Rune 本体を含む）を GitHub から取得してビルドするため、数分かかる。インターネット接続が必要。

ビルドが終わると、実行ファイルが次の場所にできる。

- Windows: `target\release\my-memo.exe`
- その他の OS: `target/release/my-memo`

### 実行

```sh
cargo run --release
```

または、できあがった実行ファイルを直接ダブルクリック（コマンドラインから起動）してもよい。実行ファイルは単体で動くので、好きな場所にコピーして使える。

## Develop

```sh
rune dev
```

Edit `src/view.rs` to see live updates. Struct/state or signature changes automatically trigger a rebuild and relaunch.

## Verify

```sh
rune check
cargo test
cargo run -- --snap preview.png --scene sample   # 確認ダイアログは --scene confirm
```

## Rune pin

Pinned to Rune `dev` revision `af7e2ae2b4fa`. Update `rune` and every `[patch.crates-io]` entry together, then run `rune check --pins-only`.
