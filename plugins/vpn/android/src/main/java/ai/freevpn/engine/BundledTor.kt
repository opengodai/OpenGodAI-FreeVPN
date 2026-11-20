package ai.freevpn.engine

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.FileProvider
import org.json.JSONObject
import java.io.File
import java.security.MessageDigest

/** Unmodified official APK, verified during staging; validate its digest again before install. */
internal object BundledTor {
    private const val PACKAGE="org.torproject.torbrowser"
    private fun manifest(a:Activity):JSONObject?=try{a.assets.open("tor/manifest.json").bufferedReader().use{JSONObject(it.readText())}}catch(_:Exception){null}
    private fun digest(bytes:ByteArray)=MessageDigest.getInstance("SHA-256").digest(bytes).joinToString(""){"%02x".format(it)}
    @Suppress("DEPRECATION")
    fun status(a:Activity):JSONObject {
        val m=manifest(a)
        val installed=try {
            val flags=if(Build.VERSION.SDK_INT>=28)PackageManager.GET_SIGNING_CERTIFICATES else PackageManager.GET_SIGNATURES
            val p=a.packageManager.getPackageInfo(PACKAGE,flags)
            val signatures=if(Build.VERSION.SDK_INT>=28)p.signingInfo?.apkContentsSigners else p.signatures
            m!=null && signatures?.any{digest(it.toByteArray())==m.getString("apkSignerSha256")}==true
        }catch(_:Exception){false}
        return JSONObject().put("installed",installed).put("bundled",m!=null).put("version",m?.optString("version")?:"").put("browser","Tor Browser")
    }
    fun install(a:Activity):String {
        val m=manifest(a)?:error("官方 Tor Browser 内置包缺失")
        if(Build.VERSION.SDK_INT>=26 && !a.packageManager.canRequestPackageInstalls()) {
            a.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,Uri.parse("package:${a.packageName}")))
            return "请在系统中允许安装内置 Tor Browser，然后返回再次启用"
        }
        val directory=File(a.cacheDir,"tor").apply{mkdirs()}
        val apk=File(directory,"tor-browser.apk")
        a.assets.open("tor/tor-browser.apk").use{source->apk.outputStream().use{source.copyTo(it)}}
        val hash=MessageDigest.getInstance("SHA-256")
        apk.inputStream().use{input->val block=ByteArray(65536);while(true){val n=input.read(block);if(n<0)break;hash.update(block,0,n)}}
        check(hash.digest().joinToString(""){"%02x".format(it)}==m.getString("sha256")){"内置 Tor Browser 校验失败"}
        val uri=FileProvider.getUriForFile(a,"${a.packageName}.tor-files",apk)
        a.startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(uri,"application/vnd.android.package-archive").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
        return "已打开官方 Tor Browser 系统安装确认"
    }
}
