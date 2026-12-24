package ai.freevpn.engine

import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import com.journeyapps.barcodescanner.ScanOptions
import com.journeyapps.barcodescanner.ScanIntentResult
import org.json.JSONObject
import android.webkit.WebView
import androidx.activity.result.ActivityResult
import androidx.appcompat.app.AppCompatActivity
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.PermissionState
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.util.concurrent.Executors

@InvokeArg
class StartArgs {
    lateinit var configJson: String
    var profileName: String = "VPN"
    var networkOptions: String = "{}"
}

@InvokeArg
class TextArgs { lateinit var text: String }

@InvokeArg
class SaveArgs { lateinit var name: String; lateinit var text: String }


@InvokeArg
class BrowserArgs { lateinit var profileJson: String; lateinit var userAgent: String; var port: Int=0 }

@TauriPlugin(permissions=[Permission(strings=["android.permission.ACCESS_LOCAL_NETWORK"],alias="localNetwork")])
class VpnPlugin(initialActivity: Activity) : Plugin(initialActivity) {
    private val activity: Activity get() = app.tauri.plugin.PluginManager.activity
        ?: error("No active Android activity")
    private var pending: Invoke? = null
    private val worker = Executors.newSingleThreadExecutor()

    override fun load(webView: WebView) {
        MobileEngine.initialize(activity)
        MobileEngine.setStatusListener { json -> trigger("status", JSObject(json)) }
    }

    @Command fun setLanguage(invoke:Invoke){
        try{
            val language=invoke.parseArgs(TextArgs::class.java).text
            Localized.set(activity,language)
            worker.execute {
                try { MobileEngine.language(language);invoke.resolve(JSObject()) }
                catch(_:Exception){invoke.reject("E_ANDROID_ENGINE_PROCESS")}
            }
        }
        catch(_:Exception){invoke.reject("不支持的语言")}
    }
    @Command fun launchBrowser(invoke:Invoke){
        try{
            check(EngineState.value["state"]=="connected")
            check(android.os.Build.VERSION.SDK_INT >= 28)
            check(androidx.webkit.WebViewFeature.isFeatureSupported(androidx.webkit.WebViewFeature.PROXY_OVERRIDE))
            check(androidx.webkit.WebViewFeature.isFeatureSupported(androidx.webkit.WebViewFeature.DOCUMENT_START_SCRIPT))
            val args=invoke.parseArgs(BrowserArgs::class.java)
            java.time.ZoneId.of(JSONObject(args.profileJson).getString("timezone"))
            require(args.profileJson.length<16384 && args.userAgent.length<1024 && args.port in 1024..65535)
            activity.sendBroadcast(Intent(VirtualBrowserActivity.CLOSE).setPackage(activity.packageName))
            activity.startActivity(Intent(activity,VirtualBrowserActivity::class.java).putExtra("profile",args.profileJson).putExtra("port",args.port).putExtra("ua",args.userAgent))
            invoke.resolve(JSObject())
        }catch(_:Exception){invoke.reject("无法打开隔离浏览器，请先连接 VPN")}
    }
    @Command fun closeBrowser(invoke:Invoke){activity.sendBroadcast(Intent(VirtualBrowserActivity.CLOSE).setPackage(activity.packageName));invoke.resolve(JSObject())}
    @Command fun openRepository(invoke: Invoke) {
        try {
            activity.startActivity(Intent(Intent.ACTION_VIEW, android.net.Uri.parse("https://github.com/opengodai/OpenGodAI-FreeVPN")))
            invoke.resolve()
        } catch (_: Exception) { invoke.reject("E_REPOSITORY_OPEN") }
    }
    @Command fun openReleases(invoke: Invoke) {
        try {
            activity.startActivity(Intent(Intent.ACTION_VIEW, android.net.Uri.parse("https://github.com/opengodai/OpenGodAI-FreeVPN/releases")))
            invoke.resolve()
        } catch (_: Exception) { invoke.reject("E_REPOSITORY_OPEN") }
    }
    @Command fun systemVpnSettings(invoke: Invoke) {
        try { activity.startActivity(Intent(android.provider.Settings.ACTION_VPN_SETTINGS)); invoke.resolve() }
        catch (_: Exception) { invoke.reject("无法打开系统 VPN 设置") }
    }
    @Command fun clipboard(invoke: Invoke) {
        val current=activity
        current.runOnUiThread {
            try { invoke.resolve(JSObject().put("text", ImportBridge.clipboard(current))) }
            catch (_: Exception) { invoke.reject("剪贴板没有节点文本或内容过大") }
        }
    }
    @Command fun writeClipboard(invoke: Invoke) {
        try { ImportBridge.write(activity, invoke.parseArgs(TextArgs::class.java).text); invoke.resolve() }
        catch (_: Exception) { invoke.reject("无法写入剪贴板") }
    }
    @Command fun pickFile(invoke: Invoke) {
        try {
            val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType("*/*").putExtra(Intent.EXTRA_MIME_TYPES, arrayOf("application/json", "text/*", "application/octet-stream"))
            startActivityForResult(invoke, intent, "fileResult")
        } catch (_: Exception) { invoke.reject("无法打开文件选择器") }
    }
    @ActivityCallback private fun fileResult(invoke: Invoke, result: ActivityResult) {
        val uri = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null) { invoke.reject("已取消文件导入"); return }
        worker.execute {
            try {
                val text = ImportBridge.file(activity, uri)
                activity.runOnUiThread { invoke.resolve(JSObject().put("text", text)) }
            } catch (_: Exception) { activity.runOnUiThread { invoke.reject("节点文件必须是不超过 4 MB 的 UTF-8 文本") } }
        }
    }
    /** A backup is written where the person wants it. Answers `saved: false` when they changed their mind. */
    @Command fun saveFile(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(SaveArgs::class.java)
            val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                .setType("application/octet-stream").putExtra(Intent.EXTRA_TITLE, args.name)
            startActivityForResult(invoke, intent, "saveResult")
        } catch (_: Exception) { invoke.reject("无法打开文件选择器") }
    }
    @ActivityCallback private fun saveResult(invoke: Invoke, result: ActivityResult) {
        val uri = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null) { invoke.resolve(JSObject().put("saved", false)); return }
        worker.execute {
            try {
                ImportBridge.save(activity, uri, invoke.parseArgs(SaveArgs::class.java).text)
                activity.runOnUiThread { invoke.resolve(JSObject().put("saved", true)) }
            } catch (_: Exception) { activity.runOnUiThread { invoke.reject("备份文件没有完整写入，请换一个位置重试") } }
        }
    }
    /** Answers without `text` when the person changed their mind. */
    @Command fun openFile(invoke: Invoke) {
        try {
            val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
            startActivityForResult(invoke, intent, "openResult")
        } catch (_: Exception) { invoke.reject("无法打开文件选择器") }
    }
    @ActivityCallback private fun openResult(invoke: Invoke, result: ActivityResult) {
        val uri = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null) { invoke.resolve(JSObject()); return }
        worker.execute {
            try {
                val chosen = JSObject().put("name", ImportBridge.name(activity, uri)).put("text", ImportBridge.backup(activity, uri))
                activity.runOnUiThread { invoke.resolve(chosen) }
            } catch (_: Exception) { activity.runOnUiThread { invoke.reject("无法读取备份文件") } }
        }
    }
    @Command fun scanQr(invoke: Invoke) {
        activity.runOnUiThread {
        AlertDialog.Builder(activity).setTitle(Localized.text(activity,"扫码连接"))
            .setItems(arrayOf(Localized.text(activity,"相机扫码"), Localized.text(activity,"选择二维码图片"))) { _, which ->
                try {
                    if (which == 0) {
                        val options = ScanOptions().setDesiredBarcodeFormats(ScanOptions.QR_CODE)
                            .setBeepEnabled(false).setOrientationLocked(false).setPrompt(Localized.text(activity,"扫码连接"))
                            .setCaptureActivity(QrCaptureActivity::class.java)
                            .addExtra(com.google.zxing.client.android.Intents.Scan.SCAN_TYPE, com.google.zxing.client.android.Intents.Scan.MIXED_SCAN)
                        startActivityForResult(invoke, options.createScanIntent(activity), "scanResult")
                    } else {
                        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("image/*")
                        startActivityForResult(invoke, intent, "qrResult")
                    }
                } catch (_: Exception) { invoke.reject("无法打开扫码器") }
            }.setOnCancelListener { invoke.reject("已取消扫码") }.show()
        }
    }
    @ActivityCallback private fun scanResult(invoke: Invoke, result: ActivityResult) {
        try {
            val text = ScanIntentResult.parseActivityResult(result.resultCode, result.data).contents
                ?: error("cancelled")
            invoke.resolve(JSObject().put("text", ImportBridge.checked(text)))
        } catch (_: Exception) { invoke.reject("已取消扫码或二维码内容无效") }
    }
    @ActivityCallback private fun qrResult(invoke: Invoke, result: ActivityResult) {
        val uri = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null) { invoke.reject("已取消扫码"); return }
        worker.execute {
            try {
                val text = ImportBridge.qr(activity, uri)
                activity.runOnUiThread { invoke.resolve(JSObject().put("text", text)) }
            } catch (_: Exception) { activity.runOnUiThread { invoke.reject("图片中没有唯一可识别的二维码，或图片尺寸过大") } }
        }
    }
    @Command fun validateConfig(invoke: Invoke) {
        val args = try { invoke.parseArgs(StartArgs::class.java) }
            catch (_: Exception) { invoke.reject("配置无效"); return }
        worker.execute {
            try {
                MobileEngine.validate(args.configJson)
                activity.runOnUiThread { invoke.resolve(JSObject()) }
            } catch (_: Exception) { activity.runOnUiThread { invoke.reject("官方 Xray 配置校验未通过") } }
        }
    }

    @Command fun start(invoke: Invoke) {

        if (pending != null) { invoke.reject("E_ANDROID_PERMISSION_PENDING"); return }
        try {
            val args=invoke.parseArgs(StartArgs::class.java)
            if(android.os.Build.VERSION.SDK_INT>=37 && needsLocalNetwork(args.configJson) && getPermissionState("localNetwork")!=PermissionState.GRANTED){
                pending=invoke
                requestPermissionForAlias("localNetwork",invoke,"localNetworkResult")
                return
            }
            val consent = MobileEngine.permissionIntent(activity)
            if (consent != null) {
                pending = invoke
                startActivityForResult(invoke, consent, "vpnPermissionResult")
            } else launch(invoke)
        } catch (_: Exception) { invoke.reject("E_ANDROID_PERMISSION"); }
    }

    private fun needsLocalNetwork(config:String):Boolean {
        fun local(address:String):Boolean {
            val parts=address.split('.').mapNotNull{it.toIntOrNull()?.takeIf{n->n in 0..255}}
            return (parts.size==4 && (parts[0]==10 || (parts[0]==172&&parts[1] in 16..31) || (parts[0]==192&&parts[1]==168) || (parts[0]==169&&parts[1]==254))) ||
                address.lowercase().let{it.contains(':')&&(it.startsWith("fc")||it.startsWith("fd")||it.startsWith("fe80:"))}
        }
        val rows=JSONObject(config).optJSONArray("outbounds")?:return false
        for(i in 0 until rows.length()){
            // The final exit is dialled by the first hop, never by this phone.
            val dialer=rows.getJSONObject(i).optJSONObject("streamSettings")?.optJSONObject("sockopt")?.optString("dialerProxy")
            if(dialer=="first-hop")continue
            val settings=rows.getJSONObject(i).optJSONObject("settings")?:continue
            if(local(settings.optString("address")))return true
            for(key in listOf("vnext","servers")){
                val servers=settings.optJSONArray(key)?:continue
                for(j in 0 until servers.length())if(local(servers.getJSONObject(j).optString("address")))return true
            }
        }
        return false
    }

    @PermissionCallback private fun localNetworkResult(invoke:Invoke){
        if(pending!==invoke)return
        pending=null
        if(getPermissionState("localNetwork")==PermissionState.GRANTED)start(invoke)
        else invoke.reject("E_ANDROID_LOCAL_NETWORK")
    }

    @ActivityCallback private fun vpnPermissionResult(invoke: Invoke, result: ActivityResult) {
        if (pending !== invoke) return // Stop cancelled this pending request.
        pending = null
        if (result.resultCode == Activity.RESULT_OK) launch(invoke)
        else invoke.reject("E_ANDROID_PERMISSION_DENIED")
    }

    private fun launch(invoke: Invoke) {
        val owner=activity.applicationContext
        worker.execute {
            try {
                val args = invoke.parseArgs(StartArgs::class.java)
                invoke.resolve(JSObject(MobileEngine.start(owner, args.configJson, args.profileName, args.networkOptions)))
            } catch (failure: Exception) { invoke.reject(failure.message?.takeIf{Regex("^E_[A-Z0-9_]{1,30}$").matches(it)}?:"E_ANDROID_START") }
        }
    }

    @Command fun stop(invoke: Invoke) {
        pending?.reject("VPN start was cancelled.")
        pending = null
        val owner=activity.applicationContext
        worker.execute {
            try { invoke.resolve(JSObject(MobileEngine.stop(owner))) }
            catch (_: Exception) { invoke.reject("Could not stop VPN.") }
        }
    }
    @Command fun status(invoke: Invoke) {
        worker.execute {
            try { invoke.resolve(JSObject(MobileEngine.status())) }
            catch (_: Exception) { invoke.resolve(JSObject(JSONObject(EngineState.value).toString())) }
        }
    }
    @Command fun appliedBypass(invoke: Invoke) {
        worker.execute {
            try { invoke.resolve(JSObject(MobileEngine.appliedBypass())) }
            catch (_: Exception) { invoke.reject("E_ANDROID_SERVICE") }
        }
    }
    @Command fun version(invoke: Invoke) {
        worker.execute {
            try {
                val version = MobileEngine.version()
                activity.runOnUiThread { invoke.resolve(JSObject().put("version", version)) }
            } catch (_: Exception) {
                activity.runOnUiThread { invoke.reject("The bundled Xray library could not be loaded.") }
            }
        }
    }
    override fun onDestroy(activity: AppCompatActivity) {
        MobileEngine.setStatusListener(null)
        pending?.reject("VPN permission activity closed.")
        pending = null
        // Plugin instances survive Activity recreation; this worker belongs to the process.
    }
}
