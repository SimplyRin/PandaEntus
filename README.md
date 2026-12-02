# PandaEntus
身内鯖の Discord Bot

Windows / macOS / Linux で動作します。Java 25 以降が必要です。

必要になったみたいな機能を暇になったときに追加する

# 起動
`mvn clean package` でビルドして、`target/PandaEntus-1.3-jar-with-dependencies.jar` を Bot 用のフォルダに置きます。
起動スクリプトの見本は `start.sh` (Linux / macOS) と `start.bat` (Windows) です。

# 自動アップデート
GitHub Actions でビルドした jar を使っている場合、毎日 4:00 (日本時間) にアップデートを確認して、新しいバージョンがあれば更新してから自動で再起動します。
再起動は、Bot のフォルダにある起動スクリプト (`start.sh` / `start.bat`。config.yml の `Bot.Restart-Script` で変更できます) を実行して行うため、スクリプトがない場合は自動では更新しません (`!update` で手動更新できます)。
更新を始めたとき、失敗したとき、再起動して更新が完了したときは、Bot オーナー (config.yml の `BotOwnerList`) の DM に知らせます。更新がなかったときは送りません。
`!ps` の読み上げ中に再起動した場合は、再起動後に同じボイスチャンネルへ再接続します。

| config.yml | 内容 |
----|----
| `AutoUpdate.Enabled` | `false` で自動アップデートを止めます (既定は `true`) |
| `AutoUpdate.Time` | 確認する時刻 `HH:mm` (既定は `04:00`) |
| `AutoUpdate.Zone` | その時刻のタイムゾーン (既定は `Asia/Tokyo`) |

開発者ビルド (自分でビルドした jar) では動きません。

# コンソールコマンド
Bot を起動したコンソール (標準入力) に入力して、操作できます。先頭の `/` はなくても構いません。

| コマンド | 内容 |
----|----
| `/help` | 使えるコマンドを表示します |
| `/update` | 最新のバージョンを確認して、新しいものがあれば更新して再起動します (毎日 4:00 の自動アップデートと同じ処理です) |
| `/update check` | 最新のバージョンを確認するだけで、更新はしません |
| `/restart` | Bot を再起動します |
| `/stop` | Bot を停止します (終了コード `100`) |

- `/update` は、GitHub Actions でビルドした jar を使っているときだけ動きます。再起動は `Bot.Restart-Script` で行います。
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

`echo /update > /run/pandaentus.fifo` のように書き込むと、コンソールコマンドになります。結果は `journalctl -u pandaentus` に出ます。

# ログの圧縮
起動するたびに、1 日以上更新されていない古いログ (`logs/*.log`) を gzip で圧縮して、`logs/*.log.gz` にします。今日のログは圧縮しません。
圧縮したあと、展開して元の大きさと一致することを確かめてから、元のファイルを消します。同名の `.gz` がすでにあるときは飛ばします。今書き込んでいるログは、日数に関係なく圧縮しません。圧縮は RinStream (`compressOldLogs`) が行い、起動は待たせず、別のスレッドで行います。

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
| Open JTalk | `!ps` (読み上げ) | 各自で入れて、config.yml の `OpenJTalk` を設定します |
| Tesseract | `!ocr` | Windows は同梱されています。Linux / macOS は各自で入れてください |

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
| !text-gen | 指定したテキストの画像を作成します [Cooltext](https://ja.cooltext.com/) | 全員 |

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
