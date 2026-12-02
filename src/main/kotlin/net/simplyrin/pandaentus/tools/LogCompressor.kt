package net.simplyrin.pandaentus.tools

import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.io.IOException
import java.io.OutputStream
import java.nio.file.AtomicMoveNotSupportedException
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.nio.file.attribute.FileTime
import java.util.zip.GZIPInputStream
import java.util.zip.GZIPOutputStream

import net.simplyrin.config.Configuration

/**
 * 起動時に、古いログ (logs フォルダの *.log) を gzip で圧縮する。
 *
 * - 対象は、設定した日数 (既定は 1 日) 以上更新されていない *.log だけ。今のログと、今日のログは触らない
 * - logs フォルダの xxx.log は xxx.log.gz になる (更新日時と権限は引き継ぐ)。同名の .gz がすでにあるときは、飛ばす
 * - 圧縮したあと、展開して元の大きさと一致することを確かめてから、元のファイルを消す
 * - 起動を遅らせないように、別のスレッドで行う。途中で終了しても、元のファイルは消えない
 *
 * config.yml:
 * - LogCompress.Enabled: false で止める (既定は true)
 * - LogCompress.Days: 何日以上前のログを圧縮するか (既定は 1。1 より小さい値は 1 にする)
 */
object LogCompressor {

	private const val DEFAULT_DAYS = 1
	private const val DAY_MILLIS = 24L * 60 * 60 * 1000

	private const val LOG_SUFFIX = ".log"
	private const val GZ_SUFFIX = ".gz"
	private const val TMP_SUFFIX = ".gz.tmp"

	/**
	 * 圧縮した結果
	 *
	 * @property count 圧縮したログの数
	 * @property before 圧縮する前の合計サイズ (バイト)
	 * @property after 圧縮したあとの合計サイズ (バイト)
	 */
	data class Result(val count: Int, val before: Long, val after: Long)

	/**
	 * 設定を読み込んで (なければ既定値を入れて)、別のスレッドで古いログを圧縮する。
	 */
	@JvmStatic
	fun start(config: Configuration) {
		if (!config.contains("LogCompress.Enabled")) {
			config.set("LogCompress.Enabled", true)
		}
		if (!config.contains("LogCompress.Days")) {
			config.set("LogCompress.Days", DEFAULT_DAYS)
		}
		if (!config.getBoolean("LogCompress.Enabled", true)) {
			return
		}

		val days = config.getInt("LogCompress.Days", DEFAULT_DAYS).coerceAtLeast(1)

		val thread = Thread({
			try {
				val result = compress(File("logs"), System.currentTimeMillis() - days * DAY_MILLIS)
				if (result.count > 0) {
					println("[LogCompress] 古いログ ${result.count} 件を圧縮しました。(${format(result.before)} -> ${format(result.after)})")
				}
			} catch (e: Exception) {
				println("[LogCompress] 古いログの圧縮に失敗しました: $e")
			}
		}, "log-compressor")
		// ほかの処理 (Discord への接続など) を邪魔しないようにする
		thread.isDaemon = true
		thread.priority = Thread.MIN_PRIORITY
		thread.start()
	}

	/**
	 * [folder] にある *.log のうち、[cutoff] (エポックミリ秒) より前に更新されたものを圧縮する。
	 */
	@JvmStatic
	fun compress(folder: File, cutoff: Long): Result {
		val files = folder.listFiles() ?: return Result(0, 0, 0)

		// 前回、途中で終了して残った一時ファイルは、消す (圧縮は 1 つずつ行うので、今は使われていない)
		files.filter { it.isFile && it.name.endsWith(TMP_SUFFIX) }.forEach { it.delete() }

		var count = 0
		var before = 0L
		var after = 0L

		val targets = files
			.filter { it.isFile && it.name.endsWith(LOG_SUFFIX) && it.lastModified() < cutoff }
			.sortedBy { it.name }

		for (file in targets) {
			val gz = File(folder, file.name + GZ_SUFFIX)
			if (gz.exists()) {
				println("[LogCompress] ${gz.name} がすでにあるため、${file.name} は圧縮しません。")
				continue
			}

			try {
				val size = file.length()
				this.compressFile(file, gz)
				count++
				before += size
				after += gz.length()
			} catch (e: Exception) {
				println("[LogCompress] ${file.name} の圧縮に失敗しました: $e")
			}
		}

		return Result(count, before, after)
	}

	/**
	 * [file] を [gz] に圧縮して、確かめてから [file] を消す。失敗したら、元のファイルは残す。
	 */
	private fun compressFile(file: File, gz: File) {
		val tmp = File(gz.parentFile, file.name + TMP_SUFFIX)
		val original = file.length()
		val modified = file.lastModified()

		try {
			FileInputStream(file).use { input ->
				GZIPOutputStream(FileOutputStream(tmp)).use { output ->
					input.copyTo(output)
				}
			}

			// 展開して、元の大きさと一致することを確かめる
			val restored = GZIPInputStream(FileInputStream(tmp)).use { it.copyTo(OutputStream.nullOutputStream()) }
			if (restored != original) {
				throw IOException("展開した大きさ ($restored) が元の大きさ ($original) と違います")
			}

			// 更新日時と権限は、元のファイルのものにする
			Files.setLastModifiedTime(tmp.toPath(), FileTime.fromMillis(modified))
			try {
				Files.setPosixFilePermissions(tmp.toPath(), Files.getPosixFilePermissions(file.toPath()))
			} catch (e: UnsupportedOperationException) {
				// Windows など、権限を引き継げない環境は、そのまま
			}

			try {
				Files.move(tmp.toPath(), gz.toPath(), StandardCopyOption.ATOMIC_MOVE)
			} catch (e: AtomicMoveNotSupportedException) {
				Files.move(tmp.toPath(), gz.toPath())
			}
		} catch (e: Exception) {
			tmp.delete()
			throw e
		}

		if (!file.delete()) {
			// 消せなかった (ほかのプログラムが開いているなど) ときは、次の起動で同名の .gz があるため飛ばされる。圧縮したほうを消して、やり直せるようにする
			gz.delete()
			throw IOException("元のファイルを消せませんでした")
		}
	}

	private fun format(bytes: Long): String {
		return when {
			bytes >= 1024 * 1024 -> String.format("%.1f MB", bytes / 1024.0 / 1024.0)
			bytes >= 1024 -> String.format("%.1f KB", bytes / 1024.0)
			else -> "$bytes B"
		}
	}

}
