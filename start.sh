#!/bin/sh
# PandaEntus の起動スクリプトの見本 (Linux / macOS)。Bot のフォルダに置いて使う。
# バックグラウンドで動かす場合は、screen や systemd などからこのスクリプトを呼び出す。
cd "$(dirname "$0")" || exit 1

BIN="./pandaentus"

# 新しくビルドした実行ファイルを pandaentus.new として置いておくと、起動するときに置き換える
if [ -f "$BIN.new" ]; then
	mv -f "$BIN.new" "$BIN"
	chmod +x "$BIN"
fi

exec "$BIN"
