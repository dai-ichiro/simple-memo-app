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
