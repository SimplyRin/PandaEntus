# PandaEntus
身内鯖の Discord Bot (Rust 製)

# 起動
```sh
cargo build --release
```

`target/release/pandaentus` を Bot 用のフォルダに置いて起動します。初回起動で作られる `config.yml` に `Token` と `BotOwnerList` を設定して、もう一度起動してください。
Linux (x86_64) 用の実行ファイルは、GitHub Releases にもあります。

`!ps` (読み上げ) には Open JTalk、`!ocr` には Tesseract が必要です。

# Command
| コマンド | 内容 | 権限 |
----|----|----
| !uptime | サーバーの起動時間を確認します | 全員 |
| !pool | 投票を作成します | 全員 |
| !profile | アカウント作成日を確認します | 全員 |
| !server | サーバー作成日を確認します | 全員 |
| !version | Bot のバージョン (ビルド日) を確認します | 全員 |
| !ojichat | おじさんになります | 全員 |
| !vanish | 通話終了時のリストから隠れます | 全員 |
| !stats | Bot の情報を表示します | 全員 |
| !icon | 指定したユーザーのアイコンを返します | 全員 |
| !akinator | 無能です。終わらないです | 全員 |
| !dab | \<​o\/ | 全員 |
| !kv | 通話に参加している状態で使ってね | 全員 |
| !textgen | 指定したテキストの画像を作成します | 全員 |
| !play / !loop / !skip | YouTube の音楽を再生・リピート・スキップします (不安定) | 全員 |
| =x+x | 電卓です | 全員 |
| YouTube リンク | リアクションを押すとファイルを取得します | 全員 |

## 管理者向け
| コマンド | 内容 |
----|----
| !shutdown | Bot をシャットダウンさせます |
| !init | Bot で必要なカテゴリ、チャンネルを自動生成します |
| !add-vc | 指定した数だけボイスチャンネルを増やします (最大 50 個) |
| !setgame | プレイ中のゲームを設定します |
| !sendchat | 指定したチャンネルに Bot からメッセージを送信します |
| !disk / !free | ディスク / メモリの空き状況を確認します |
| !emojis | サーバーの絵文字を表示します (コンソール) |
| !pool set | キーと値を設定します |
