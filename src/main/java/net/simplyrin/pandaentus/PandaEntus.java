package net.simplyrin.pandaentus;

import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.TimeUnit;

/**
 * Jar から Rust 版の PandaEntus を起動する。
 *
 * Jar の natives/ に入っている実行ファイルのうち、この OS・CPU 用のものを Bot のフォルダに
 * pandaentus (Windows は pandaentus.exe) として取り出して実行する。
 * 取り出すのは、実行ファイルがないときと、Jar を入れ替えたとき (中の実行ファイルが変わったとき) だけ。
 * !update で更新された実行ファイルは、Jar を入れ替えない限りそのまま使う。
 */
public final class PandaEntus {

	/** 最後に取り出した実行ファイルの SHA-256 を記録するファイル */
	private static final String STAMP = ".pandaentus-jar";

	private PandaEntus() {
	}

	public static void main(String[] args) throws Exception {
		boolean windows = os().equals("windows");
		Path bin = Paths.get(windows ? "pandaentus.exe" : "pandaentus").toAbsolutePath();
		String asset = "pandaentus-" + os() + "-" + arch() + (windows ? ".exe" : "");

		// 起動スクリプトと同じく、pandaentus.new があれば置き換える
		Path pending = bin.resolveSibling(bin.getFileName() + ".new");
		if (Files.exists(pending)) {
			Files.move(pending, bin, StandardCopyOption.REPLACE_EXISTING);
		}

		extract(asset, bin);
		if (!Files.exists(bin)) {
			System.err.println("[PandaEntus] この環境 (" + asset + ") 用の実行ファイルが Jar に入っていません。");
			System.exit(1);
		}

		List<String> command = new ArrayList<>();
		command.add(bin.toString());
		command.addAll(List.of(args));
		Process process = new ProcessBuilder(command).inheritIO().start();

		// Jar が止められたら、Bot にも終了を伝えて (Linux / macOS は SIGTERM)、保存が終わるのを待つ
		Runtime.getRuntime().addShutdownHook(new Thread(() -> {
			if (process.isAlive()) {
				process.destroy();
				try {
					process.waitFor(30, TimeUnit.SECONDS);
				} catch (InterruptedException ignored) {
				}
			}
		}));
		System.exit(process.waitFor());
	}

	/** Jar の中の実行ファイルを bin に取り出す。必要がなければ何もしない */
	private static void extract(String asset, Path bin) throws IOException {
		String hash = readResource("/natives/" + asset + ".sha256");
		if (hash == null) {
			return;
		}
		hash = hash.trim().split("\\s+")[0];
		Path stamp = bin.resolveSibling(STAMP);
		String extracted = Files.exists(stamp) ? Files.readString(stamp, StandardCharsets.UTF_8).trim() : "";
		if (Files.exists(bin) && extracted.equals(hash)) {
			return;
		}
		try (InputStream in = PandaEntus.class.getResourceAsStream("/natives/" + asset)) {
			if (in == null) {
				return;
			}
			Path temp = bin.resolveSibling(bin.getFileName() + ".jar-extract");
			Files.copy(in, temp, StandardCopyOption.REPLACE_EXISTING);
			temp.toFile().setExecutable(true);
			Files.move(temp, bin, StandardCopyOption.REPLACE_EXISTING);
		}
		Files.writeString(stamp, hash + "\n", StandardCharsets.UTF_8);
		System.out.println("[PandaEntus] " + asset + " を " + bin.getFileName() + " に取り出しました。");
	}

	private static String readResource(String name) throws IOException {
		try (InputStream in = PandaEntus.class.getResourceAsStream(name)) {
			return in == null ? null : new String(in.readAllBytes(), StandardCharsets.UTF_8);
		}
	}

	/** Rust の std::env::consts::OS と同じ名前 */
	private static String os() {
		String name = System.getProperty("os.name", "").toLowerCase(Locale.ROOT);
		if (name.startsWith("windows")) {
			return "windows";
		}
		if (name.startsWith("mac") || name.startsWith("darwin")) {
			return "macos";
		}
		return name.startsWith("linux") ? "linux" : name;
	}

	/** Rust の std::env::consts::ARCH と同じ名前 */
	private static String arch() {
		String arch = System.getProperty("os.arch", "").toLowerCase(Locale.ROOT);
		switch (arch) {
			case "amd64":
			case "x86_64":
				return "x86_64";
			case "aarch64":
			case "arm64":
				return "aarch64";
			default:
				return arch;
		}
	}
}
