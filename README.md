# PandaEntus
身内鯖の Discord Bot

Windows / macOS / Linux で動作します。Rust 製です ([serenity](https://github.com/serenity-rs/serenity) + [songbird](https://github.com/serenity-rs/songbird))。

必要になったみたいな機能を暇になったときに追加する

> 以前は Kotlin (JDA) で書かれていました。Kotlin 版のソースは、Git の履歴 (この README が書き換わる前のコミット) に残っています。
> 設定ファイル (config.yml / data.yml / activity.yml / pool.yml) は Kotlin 版のものをそのまま読み込めます。

# ビルドと起動
Rust (1.85 以降) と、Opus のビルドに使う `cmake` が必要です。

```sh
cargo build --release
```

できた `target/release/pandaentus` (Windows は `pandaentus.exe`) を Bot 用のフォルダに置いて起動します。
初めて起動すると `config.yml` が作られるので、`Token` と `BotOwnerList` (Bot オーナーのユーザー ID) を設定してから、もう一度起動してください。
起動スクリプトの見本は `start.sh` (Linux / macOS) と `start.bat` (Windows) です。

GitHub Actions でビルドした Linux (x86_64) 用の実行ファイルは、GitHub Releases に添付されます。

## Kotlin 版からの主な違い
- 自動アップデート (`!update`、毎日 4:00 の自動更新、`/update`) はありません。新しいバージョンを置き換えてから、`!restart now` か `/restart` で再起動してください。`start.sh` は、`pandaentus.new` があれば、起動するときに置き換えます。
- 音楽 (`!play`) は、YouTube / SoundCloud / Bandcamp などの音声を yt-dlp で取得して再生します。YouTube の OAuth や PoToken の設定 (`YouTube.OAuth2` など) は使いません。ログインが必要な動画は、`YouTube.Cookies` に cookies.txt のパスを指定してください。
- `!stop` は、再生を止めて通話から切断します。`!pause` の別名ではなくなりました。
- 停止・切断したときに、ループ再生の設定 (`!loop` / `!forceloop`) も解除します。
- 読み上げ (`!ps`) と音楽は、サーバーごとに同じ通話で一緒に使えます。読み上げている間は音楽を一時停止して、終わると続きから再開します。
- OCR (`!ocr`) は、Tesseract のコマンド (`tesseract`) を呼び出します。

# コンソールコマンド
Bot を起動したコンソール (標準入力) に入力して、操作できます。先頭の `/` はなくても構いません。

| コマンド | 内容 |
----|----
| `/help` | 使えるコマンドを表示します |
| `/restart` | Bot を再起動します |
| `/stop` | Bot を停止します (終了コード `100`) |

- `/restart` は、`Bot.Restart-Script` (既定は `start.sh` / `start.bat`) で再起動します。今の Bot が終了してから、スクリプトを実行します。
- `config.yml` の `Console.Enabled: false` で、コンソールコマンドを止められます (既定は `true`)。
- `!shutdown` と `/stop` は、終了コード `100` で終了します。systemd で動かしているときは、unit に `RestartPreventExitStatus=100` を書くと、この停止のときだけ再起動されません。
- 標準入力が使えない環境では、コンソールコマンドは使えません (起動時に 1 行、ログに出ます)。
- 1 秒間に 50 行を超える入力があったときは、Bot 自身の出力が入力に戻っているとみなして、コンソールコマンドを止めます。
- systemd で使うときは、FIFO を入力にします。`StandardInput=socket` にすると、`StandardOutput` の既定が入力と同じ FIFO になって、ログが入力に戻ってしまうので、**必ず `StandardOutput=journal` と `StandardError=journal` を指定してください。**

```ini
# pandaentus.socket
[Socket]
ListenFIFO=/run/pandaentus.fifo
SocketUser=pandaentus
SocketGroup=pandaentus
SocketMode=0620

# pandaentus.service
[Unit]
Requires=pandaentus.socket
After=pandaentus.socket
[Service]
Sockets=pandaentus.socket
StandardInput=socket
StandardOutput=journal
StandardError=journal
Restart=always
RestartPreventExitStatus=100
```

`echo /restart > /run/pandaentus.fifo` のように書き込むと、コンソールコマンドになります。結果は `journalctl -u pandaentus` に出ます。

# ログの圧縮
起動するたびに、1 日以上更新されていない古いログ (`logs/*.log`) を gzip で圧縮して、`logs/*.log.gz` にします。今日のログは圧縮しません。
圧縮したあと、展開して元の大きさと一致することを確かめてから、元のファイルを消します。同名の `.gz` がすでにあるときは飛ばします。今書き込んでいるログは、日数に関係なく圧縮しません。圧縮は起動を待たせず、別のスレッドで行います。

| config.yml | 内容 |
----|----
| `LogCompress.Enabled` | `false` で圧縮を止めます (既定は `true`) |
| `LogCompress.Days` | 何日以上前のログを圧縮するか (既定は `1`。`1` より小さい値は `1` として扱います) |

圧縮したログは、`zcat logs/2026-12-01-1.log.gz` や `zless` などで読めます。

# 外部ツール
| ツール | 使う機能 | 用意の方法 |
----|----|----
| yt-dlp | YouTube リンクのリアクション、TikTok、Instagram | 動いている OS と CPU に合ったもの (Windows x64 / arm64 / x86、Linux x64 / arm64 (glibc / musl)、macOS) を自動で `tools/` にダウンロードします。使う前に 1 日 1 回更新を確認し、新しいバージョンがあれば更新してから使います。通信は `!play` と同じ `YouTube.Proxy` を経由します |
| ffmpeg | YouTube リンクのリアクション (mp3 への変換) | Windows / Linux は自動で `tools/` にダウンロードして、定期的に更新します ([FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds))。macOS は `brew install ffmpeg` などで入れてください |
| Open JTalk | `!ps` (読み上げ) | 各自で入れて、config.yml の `OpenJTalk` (`Binary` / `Dictionary` / `VoiceDirectories` / `Charset`) を設定します |
| Tesseract | `!ocr` | 各自で入れてください (`tesseract` コマンドが PATH にあれば使います。`tessdata` フォルダが Bot のフォルダにあれば、そこの言語データを使います) |

自動ダウンロードは、config.yml の `Tools.AutoUpdate: false` で止められます。自分で用意したものを使うときは、`Tools.YtDlp.Path` と `Tools.FFmpeg.Path` を指定します。

# Command
| コマンド | 内容 | 権限 |
----|----|---- 
| !uptime | サーバーの起動時間を確認します | 全員 |
| !pool | 投票を作成します。 | 全員 |
| !profile | アカウント作成日を確認します | 全員 |
| !server | サーバー作成日を確認します | 全員 |
| !version | Bot のバージョン(ビルド日)を確認します | 全員 |
| !ojichat | おじさんになります | 全員 |
| !vanish | 通話終了時のリストから隠れます | 全員 |
| !stats | Bot の情報を表示します | 全員 |
| !icon | 指定したユーザーのアイコンを返します | 全員 |

## ネタ枠
| コマンド | 内容 | 権限 |
----|----|---- 
| !akinator | 無能です。終わらないです。 | 全員 |
| !dab | \<​o\/ | 全員 |
| !kv | 通話に参加してる状態で使ってね | 全員 |
| !textgen | 指定したテキストの画像を作成します [Cooltext](https://ja.cooltext.com/) | 全員 |

## Music Bot (不安定)
| コマンド | 内容 | 権限 |
----|----|---- 
| !play | YouTube にある音楽を再生します | 全員 |
| !loop | 再生中の音楽をリピートします | 全員 |
| !skip | 再生中の音楽をスキップします | 全員 |

## 他のコマンド
| コマンド | 内容 | 権限 |
----|----|---- 
| =x+x | 電卓です。はい。 | 全員 |
| YouTube リンク | リアクションを押すとファイルを取得します | 全員 |

## 管理者向け
| コマンド | 内容 | 権限 |
----|----|----
| !shutdown | Bot をシャットダウンさせます | 管理者 |
| !init | Bot で必要なカテゴリ、チャンネルを自動生成します | 管理者 |
| !add-vc | 指定した数だけボイスチャンネルを増やします (最大50個) | 管理者 |
| !setgame | プレイ中のゲームを設定します | 管理者 |
| !sendchat | 指定したチャンネルに Bot からメッセージを送信します | 管理者 |
| !disk | ディスクの空き状況を確認します | 管理者 |
| !free | メモリの空き状況を確認します | 管理者 |
| !emojis | サーバーに登録されている絵文字を表示します(コンソール) | 管理者 |
| !pool set | キーと値を設定します | 管理者 |
