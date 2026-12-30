#!/bin/sh
# Rust 版を起動する Jar (target/jar/PandaEntus-1.3-jar-with-dependencies.jar) を作る。
# この環境用の実行ファイルをビルドして入れる。ほかの OS・CPU 用の実行ファイルも入れるときは、
# GitHub Releases の pandaentus-<OS>-<CPU> と .sha256 を target/natives に置いてから実行する。
set -eu
cd "$(dirname "$0")"

cargo build --release

os=$(uname -s)
case "$os" in
	Linux) os=linux ;;
	Darwin) os=macos ;;
	*) echo "この OS ($os) では使えません。" >&2; exit 1 ;;
esac
arch=$(uname -m)
case "$arch" in
	arm64) arch=aarch64 ;;
	amd64) arch=x86_64 ;;
esac
name="pandaentus-$os-$arch"

mkdir -p target/natives
cp target/release/pandaentus "target/natives/$name"
(cd target/natives && if command -v sha256sum >/dev/null; then sha256sum "$name"; else shasum -a 256 "$name"; fi > "$name.sha256")

mvn -B -q package
ls -l target/jar/PandaEntus-1.3-jar-with-dependencies.jar
