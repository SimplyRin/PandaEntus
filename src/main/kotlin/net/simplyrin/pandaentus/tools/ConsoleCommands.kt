package net.simplyrin.pandaentus.tools

import java.io.BufferedReader
import java.io.IOException
import java.io.InputStream
import java.io.InputStreamReader
import java.nio.charset.StandardCharsets

import net.simplyrin.pandaentus.PandaEntus
import net.simplyrin.pandaentus.utils.Version

/**
 * コンソール (標準入力) から入力されたコマンドを実行する。
 *
 * - /help: 使えるコマンドを表示する
 * - /update: 最新のバージョンを確認して、あれば更新して再起動する (/update check は、確認だけ)
 * - /restart: Bot を再起動する
 * - /stop: Bot を停止する (終了コード [PandaEntus.STOP_EXIT_CODE])
 *
 * 先頭の / はなくてもよい。標準入力が使えない (systemd など) ときは、何もしない。
 */
class ConsoleCommands(private val handler: Handler) {

	companion object {

		/**
		 * 1 秒間に読み込める行数の上限。これを超えるのは、人が打ったのではなく、
		 * Bot 自身の出力が標準入力に戻ってきている (systemd で StandardOutput が入力と同じになっているなど) ので、止める
		 */
		const val MAX_LINES_PER_SECOND = 50

	}

	/**
	 * コマンドの実際の処理
	 */
	interface Handler {

		/**
		 * @param checkOnly true なら、確認だけして、更新はしない
		 */
		fun update(checkOnly: Boolean)

		fun restart()

		fun stop()

	}

	/**
	 * 標準入力を読み込んで、コマンドを実行する。別のスレッドで動くので、すぐに戻る。
	 */
	fun start(input: InputStream = System.`in`) {
		val thread = Thread({ this.read(input) }, "console")
		thread.isDaemon = true
		thread.start()
	}

	private fun read(input: InputStream) {
		val reader = BufferedReader(InputStreamReader(input, StandardCharsets.UTF_8))
		var windowStart = System.currentTimeMillis()
		var count = 0
		try {
			while (true) {
				val line = reader.readLine() ?: break

				val now = System.currentTimeMillis()
				if (now - windowStart >= 1000) {
					windowStart = now
					count = 0
				}
				if (++count > MAX_LINES_PER_SECOND) {
					println("[Console] 入力が多すぎるため、コンソールコマンドを止めます。" +
						"標準出力が標準入力につながっていないか確認してください。(systemd では StandardOutput=journal を指定します)")
					return
				}

				try {
					this.execute(line)
				} catch (e: Exception) {
					println("[Console] コマンドの実行に失敗しました: $e")
				}
			}
		} catch (e: IOException) {
			// 標準入力が使えない
		}

		println("[Console] 標準入力が使えないため、コンソールコマンドは使えません。")
	}

	/**
	 * 1 行分のコマンドを実行する。
	 */
	fun execute(line: String) {
		val args = line.trim().removePrefix("/").trim().split(Regex("\\s+"))
		val name = args[0].lowercase()
		if (name.isEmpty()) {
			return
		}

		when (name) {
			"help", "?" -> this.help()
			"update" -> {
				val sub = args.getOrNull(1)?.lowercase()
				when (sub) {
					null -> this.handler.update(false)
					"check" -> this.handler.update(true)
					else -> println("[Console] 使用方法: /update [check]")
				}
			}
			"restart" -> this.handler.restart()
			"stop" -> this.handler.stop()
			else -> println("[Console] 不明なコマンドです: /$name (/help で使えるコマンドを表示します)")
		}
	}

	private fun help() {
		println("[Console] 使えるコマンド:\n" +
			"/help            このメッセージを表示します。\n" +
			"/update          最新のバージョンを確認して、新しいものがあれば更新して再起動します。\n" +
			"/update check    最新のバージョンを確認するだけで、更新はしません。\n" +
			"/restart         Bot を再起動します。\n" +
			"/stop            Bot を停止します。(終了コード ${PandaEntus.STOP_EXIT_CODE})")
	}

}

/**
 * [ConsoleCommands] の処理を、動いている Bot に対して行う。
 */
class PandaConsoleHandler(private val instance: PandaEntus) : ConsoleCommands.Handler {

	override fun update(checkOnly: Boolean) {
		if (Version.GITHUB_RUN_NUMBER.isEmpty()) {
			println("[Console] 開発者ビルドを使用しているため、アップデートを確認できません。(${Updater.RELEASES_URL})")
			return
		}

		if (!checkOnly) {
			// 新しいバージョンがあれば、更新して再起動する (毎日 4:00 の自動アップデートと同じ処理)
			this.instance.autoUpdater.check()
			return
		}

		val release = Updater.getLatestRelease()
		if (release == null) {
			println("[Console] アップデートの確認に失敗しました。(GitHub に接続できませんでした)")
			return
		}

		val latest = Updater.getRunNumber(release)
		val current = Version.GITHUB_RUN_NUMBER
		val url = release.get("html_url")?.asString.orEmpty()
		val currentNumber = current.toIntOrNull()
		val latestNumber = latest.toIntOrNull()

		println(when {
			latest.equals(current, ignoreCase = true) -> "[Console] 最新のバージョン ($current) を使用しています。"
			currentNumber != null && latestNumber != null && latestNumber < currentNumber ->
				"[Console] 使用中のバージョン ($current) のほうが、最新のリリース ($latest) より新しいです。"
			else -> "[Console] 新しいバージョンがあります。$current -> $latest (/update で更新します)\n$url"
		})
	}

	override fun restart() {
		if (!Restarter.scheduleRestart(this.instance.config)) {
			println("[Console] 再起動用のスクリプトが見つかりません。config.yml の Bot.Restart-Script を確認してください。")
			return
		}

		println("[Console] 再起動します。")
		// 終了処理 (シャットダウンフック) で、設定が保存される
		System.exit(0)
	}

	override fun stop() {
		println("[Console] 停止します。")
		System.exit(PandaEntus.STOP_EXIT_CODE)
	}

}
