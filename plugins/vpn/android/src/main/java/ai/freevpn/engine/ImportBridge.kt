package ai.freevpn.engine

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.BitmapFactory
import android.net.Uri
import com.google.zxing.BinaryBitmap
import com.google.zxing.RGBLuminanceSource
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.multi.qrcode.QRCodeMultiReader
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.charset.CodingErrorAction

/** System document grants only; never request broad storage access or retain a URI grant. */
internal object ImportBridge {
    const val MAX_TEXT = 4 * 1024 * 1024
    private const val MAX_IMAGE = 24 * 1024 * 1024
    fun clipboard(activity: Activity): String {
        val clipboard = activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        val clip = clipboard.primaryClip ?: error("剪贴板没有节点文本")
        require(clip.itemCount in 1..256) { "请复制一个节点列表或订阅网址" }
        // Chrome, keyboards and share providers may expose styled text or a URI item.
        return checked((0 until clip.itemCount).joinToString("\n") {
            clip.getItemAt(it).coerceToText(activity)?.toString().orEmpty()
        })
    }
    fun write(activity: Activity, text: String) {
        val clip = ClipData.newPlainText("OpenGodAI FreeVPN", checked(text))
        if (android.os.Build.VERSION.SDK_INT >= 33) {
            clip.description.extras = android.os.PersistableBundle().apply { putBoolean("android.content.extra.IS_SENSITIVE", true) }
        }
        (activity.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(clip)
    }
    fun checked(text: String): String {
        require(text.toByteArray(Charsets.UTF_8).size <= MAX_TEXT) { "导入内容不得超过 4 MB" }
        val normalized=text.trim { it.isWhitespace() || it == '\uFEFF' || it == '\u200B' }
        require(normalized.isNotBlank()) { "导入内容为空" }
        return normalized
    }
    private fun bytes(activity: Activity, uri: Uri, limit: Int): ByteArray {
        require(uri.scheme == "content") { "请选择系统文件提供程序中的文件" }
        return activity.contentResolver.openInputStream(uri)!!.use { input ->
            val output = ByteArrayOutputStream()
            val buffer = ByteArray(8192)
            while (true) {
                val count = input.read(buffer)
                if (count < 0) break
                require(output.size() + count <= limit) { "导入文件过大" }
                output.write(buffer, 0, count)
            }
            output.toByteArray()
        }
    }
    private fun decoded(raw: ByteArray): String = Charsets.UTF_8.newDecoder().onMalformedInput(CodingErrorAction.REPORT)
        .onUnmappableCharacter(CodingErrorAction.REPORT).decode(ByteBuffer.wrap(raw)).toString()
    fun file(activity: Activity, uri: Uri): String = checked(decoded(bytes(activity, uri, MAX_TEXT)))
    fun backup(activity: Activity, uri: Uri): String = decoded(bytes(activity, uri, MAX_TEXT))
    fun name(activity: Activity, uri: Uri): String = runCatching {
        activity.contentResolver.query(uri, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { if (it.moveToFirst()) it.getString(0) else null }
    }.getOrNull().orEmpty()
    /** Written once and read back, so a provider that dropped a part cannot pass for a good backup. */
    fun save(activity: Activity, uri: Uri, text: String) {
        require(uri.scheme == "content") { "请选择系统文件提供程序中的文件" }
        val content = text.toByteArray(Charsets.UTF_8)
        try {
            activity.contentResolver.openOutputStream(uri, "wt")!!.use { it.write(content) }
            check(bytes(activity, uri, content.size).contentEquals(content))
        } catch (failure: Exception) {
            // The system created the document before it was written. Do not leave a part of a backup.
            runCatching { android.provider.DocumentsContract.deleteDocument(activity.contentResolver, uri) }
            throw failure
        }
    }
    fun qr(activity: Activity, uri: Uri): String {
        val raw = bytes(activity, uri, MAX_IMAGE)
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(raw, 0, raw.size, bounds)
        require(bounds.outWidth in 1..8192 && bounds.outHeight in 1..8192 &&
            bounds.outWidth.toLong() * bounds.outHeight <= 24000000L) { "二维码图片尺寸过大" }
        val options=BitmapFactory.Options().apply { inPreferredConfig=android.graphics.Bitmap.Config.RGB_565 }
        while(bounds.outWidth.toLong()*bounds.outHeight/(options.inSampleSize.coerceAtLeast(1).toLong()*options.inSampleSize.coerceAtLeast(1))>4000000L) {
            options.inSampleSize=options.inSampleSize.coerceAtLeast(1)*2
        }
        val bitmap = BitmapFactory.decodeByteArray(raw, 0, raw.size, options) ?: error("图片无法解码")
        try {
            val pixels = IntArray(bitmap.width * bitmap.height)
            bitmap.getPixels(pixels, 0, bitmap.width, 0, 0, bitmap.width, bitmap.height)
            val source = RGBLuminanceSource(bitmap.width, bitmap.height, pixels)
            val results = QRCodeMultiReader().decodeMultiple(BinaryBitmap(HybridBinarizer(source)))
                .map { it.text }.distinct()
            require(results.size == 1) { "图片包含多个二维码，请裁剪为一个后再导入" }
            return checked(results.single())
        } finally { bitmap.recycle() }
    }
}
