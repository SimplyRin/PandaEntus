# PandaEntus
身内鯖の Discord Bot (Rust 製)

# 起動
```sh
cargo build --release
```

`target/release/pandaentus` を Bot 用のフォルダに置いて起動します。初回起動で作られる `config.yml` に `Token` と `BotOwnerList` を設定して、もう一度起動してください。
Linux (x86_64) 用の実行ファイルは、GitHub Releases にもあります。

Java (17 以降) があれば、GitHub Releases の `PandaEntus-1.3-jar-with-dependencies.jar` を `java -jar` で起動することもできます。自分で Jar を作るときは `./build-jar.sh` を実行します。

`!ps` (読み上げ) には Open JTalk、`!ocr` には Tesseract が必要です。

# Command
| コマンド | 内容 |
----|----
| !uptime | 起動時間 |
| !pool | 投票を作成 |
| !profile | アカウント作成日 |
| !server | サーバー作成日 |
| !version | Bot のバージョン |
| !stats | Bot の情報 |
| !icon | ユーザーのアイコン |
| !ojichat | おじさんになる |
| !vanish | 通話終了時のリストから隠れる |
| !played | ゲームのプレイ時間・ランキング |
| !akinator | アキネイター |
| !dab | \<​o\/ |
| !kv | 通話で読み上げ |
| !dict | 読み上げの辞書 |
| !textgen | テキストの画像を作成 |
| !play / !loop / !skip | 音楽の再生 / リピート / スキップ |
| =x+x | 電卓 |
| YouTube リンク | リアクションでファイルを取得 |

## 管理者向け
| コマンド | 内容 |
----|----
| !shutdown | Bot を停止 |
| !update | 最新バージョンに更新 |
| !init | カテゴリ・チャンネルを作成 |
| !add-vc | ボイスチャンネルを追加 (最大 50) |
| !setgame | プレイ中のゲームを設定 |
| !sendchat | チャンネルにメッセージを送信 |
| !disk / !free | ディスク / メモリの空き |
| !emojis | サーバーの絵文字を表示 |
| !pool set | キーと値を設定 |
