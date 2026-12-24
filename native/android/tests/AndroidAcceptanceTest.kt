package ai.opengod.freevpn

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.view.View
import android.view.ViewGroup
import android.webkit.WebView
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.runner.lifecycle.ActivityLifecycleMonitorRegistry
import androidx.test.runner.lifecycle.Stage
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Test
import org.junit.Assert.*
import org.junit.runner.RunWith
import org.json.JSONObject
import org.json.JSONTokener
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

@RunWith(AndroidJUnit4::class)
class AndroidAcceptanceTest {
    private fun nativeState(): JSONObject {
        val context=instrument.targetContext
        val response=context.contentResolver.call(android.net.Uri.parse("content://${context.packageName}.vpn.control/runtime"),"state",null,null)!!
        return JSONObject(response.getString("result")!!)
    }

    @Test fun releaseDistributionCertificate() {
        val context=instrument.targetContext
        val info=context.packageManager.getPackageInfo(context.packageName,android.content.pm.PackageManager.GET_SIGNING_CERTIFICATES).signingInfo!!
        fun hash(bytes:ByteArray)=java.security.MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
        assertEquals("e5da38126f673babe5125544cb749fb756ba42c26a71406819e2546e230ca75c",hash(info.apkContentsSigners.single().toByteArray()))
        assertEquals("Fresh release must not carry an obsolete certificate",1,info.signingCertificateHistory.size)
    }

    /** Android ends every network access of the main thread with an exception. A certificate check that
     *  goes looking for a revocation list, and could wait for it without end, therefore fails here. */
    @Test fun releaseCertificateCheckStaysOffline() {
        val context=instrument.targetContext
        val host="speed.cloudflare.com"
        val connection=java.net.URL("https://$host/cdn-cgi/trace").openConnection() as javax.net.ssl.HttpsURLConnection
        connection.connectTimeout=10000;connection.readTimeout=10000
        val chain=try{connection.connect();connection.serverCertificates.map{it.encoded}.toTypedArray()}finally{connection.disconnect()}
        val check=context.classLoader.loadClass("org.rustls.platformverifier.CertificateVerifier")
            .declaredMethods.single{it.name=="verifyCertificateChain"}.apply{isAccessible=true}
        var code=-1;var failure:Throwable?=null
        instrument.runOnMainSync {
            try {
                val result=check.invoke(null,context,host,"RSA",arrayOf("1.3.6.1.5.5.7.3.1"),null,System.currentTimeMillis(),chain)!!
                code=result.javaClass.getDeclaredField("code").apply{isAccessible=true}.getInt(result)
            } catch(error:java.lang.reflect.InvocationTargetException) { failure=error.cause }
        }
        assertNull("The certificate check failed: $failure",failure)
        assertEquals(0,code)
    }

    @Test fun releaseBuildIdentityAndIPCContract() {
        val context = instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        val info = rpc("get_build_info")
        assertTrue(info.toString(), info.optBoolean("ok"))
        val build = info.getJSONObject("value")
        val installedVersion=context.packageManager.getPackageInfo(context.packageName,0).versionName!!
        assertEquals(installedVersion, build.getString("version"))
        assertTrue(build.getString("buildId").startsWith("$installedVersion+"))
        assertEquals(40, build.getString("sourceCommit").length)
        assertTrue(rpc("get_snapshot").optBoolean("ok"))
        for (removed in listOf("tor_status", "get_traffic_history", "clear_logs", "run_shell")) {
            assertFalse("Unregistered command must fail: $removed", rpc(removed).optBoolean("ok"))
        }
    }

    @Test fun releasePrivateEngineProcessAndLargeRequestCancellation() {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        assertTrue(rpc("get_snapshot").optBoolean("ok"))
        val provider=context.packageManager.resolveContentProvider("${context.packageName}.vpn.control",0)!!
        assertFalse(provider.exported)
        assertEquals("${context.packageName}:vpn_engine",provider.processName)
        assertNotEquals(android.os.Process.myPid(),nativeState().getInt("enginePid"))
        assertFalse("UI must not load the protocol runtime",java.io.File("/proc/self/maps").readText().contains("libgojni.so"))
        val uri=android.net.Uri.parse("content://${context.packageName}.vpn.control/runtime")
        val config=JSONObject().put("outbounds",org.json.JSONArray().put(JSONObject()
            .put("protocol","socks").put("settings",JSONObject().put("address","192.0.2.2").put("port",1080))))
            .put("remarks","x".repeat(1200000))
        val payload=JSONObject().put("config",config.toString()).put("name","PipeFixture").put("options",JSONObject()).toString().toByteArray()
        fun send(method:String,order:Long,fd:android.os.ParcelFileDescriptor?=null):android.os.Bundle = context.contentResolver.call(uri,method,null,
            android.os.Bundle().apply { putLong("order",order); if(fd!=null)putParcelable("input",fd) })!!
        val executor=java.util.concurrent.Executors.newFixedThreadPool(2)
        try {
            // Validate a real >1 MiB request through a pipe, beyond Binder's message limit.
            val full=android.os.ParcelFileDescriptor.createPipe()
            try {
                val writing=executor.submit { android.os.ParcelFileDescriptor.AutoCloseOutputStream(full[1]).use { it.write(payload) } }
                val checked=send("validate",0,full[0])
                writing.get(10,TimeUnit.SECONDS)
                assertNull(checked.getString("error"))
            } finally { full.forEach { try { it.close() } catch(_:Exception){} } }
            // Stop must supersede a Start already waiting for the rest of its request.
            val delayed=android.os.ParcelFileDescriptor.createPipe()
            try {
                val order=android.os.SystemClock.elapsedRealtimeNanos()
                val pending=executor.submit<android.os.Bundle> { send("start",order,delayed[0]) }
                Thread.sleep(300)
                assertNull(send("stop",order+1).getString("error"))
                android.os.ParcelFileDescriptor.AutoCloseOutputStream(delayed[1]).use { it.write(payload) }
                assertEquals("E_ANDROID_SUPERSEDED",pending.get(10,TimeUnit.SECONDS).getString("error"))
                assertEquals("disconnected",nativeState().getString("state"))
            } finally { delayed.forEach { try { it.close() } catch(_:Exception){} } }
            val notificationStop=android.os.ParcelFileDescriptor.createPipe()
            try {
                val order=android.os.SystemClock.elapsedRealtimeNanos()
                val pending=executor.submit<android.os.Bundle> { send("start",order,notificationStop[0]) }
                Thread.sleep(300)
                val beforeStop=nativeState()
                val previous=beforeStop.getLong("revision")
                val service=context.packageManager.getPackageInfo(context.packageName,android.content.pm.PackageManager.GET_SERVICES)
                    .services!!.first { it.permission=="android.permission.BIND_VPN_SERVICE" }
                context.startService(android.content.Intent("ai.freevpn.engine.STOP").setComponent(android.content.ComponentName(context,service.name)))
                var afterStop = nativeState()
                for (attempt in 0 until 60) {
                    if (afterStop.getLong("revision") > previous && afterStop.getString("state") == "disconnected") break
                    Thread.sleep(50)
                    afterStop = nativeState()
                }
                assertEquals("disconnected",afterStop.getString("state"))
                assertEquals(previous + 1,afterStop.getLong("revision"))
                // Disconnecting and disconnected share one stop ticket.
                assertTrue(afterStop.getLong("emission") >= beforeStop.getLong("emission") + 2)
                android.os.ParcelFileDescriptor.AutoCloseOutputStream(notificationStop[1]).use { it.write(payload) }
                assertEquals("E_ANDROID_SUPERSEDED",pending.get(10,TimeUnit.SECONDS).getString("error"))
            } finally { notificationStop.forEach { try { it.close() } catch(_:Exception){} } }
        } finally { executor.shutdownNow() }
        val journal=java.io.File(context.filesDir,"ai-vpn-status.json")
        journal.writeText("{\"state\":\"connected\",\"generation\":1,\"statsPort\":12345}")
        assertEquals("disconnected",rpc("get_snapshot").getJSONObject("value").getString("state"))
        val repaired = JSONObject(journal.readText())
        assertEquals("disconnected",repaired.getString("state"))
        assertTrue(repaired.getLong("publication") > 0)
        assertFalse(repaired.has("statsPort"))
    }

    @Test fun releaseEngineDeathClearsConnectionWithoutLosingUi() {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(2500)
        assertTrue(rpc("set_app_language",JSONObject().put("language","zh-CN")).optBoolean("ok"))
        val before=rpc("get_snapshot").getJSONObject("value").getJSONObject("network")
        val options=JSONObject(before.toString()).put("autoReconnect",false)
        assertTrue(rpc("save_network",JSONObject().put("settings",options)).optBoolean("ok"))
        var id:String?=null
        try {
            val config="""{"protocol":"socks","settings":{"servers":[{"address":"192.0.2.2","port":1080}]}}"""
            val imported=rpc("import_config",JSONObject().put("configJson",config).put("name","EngineDeathFixture"))
            assertTrue(imported.toString(),imported.optBoolean("ok"))
            val rows=imported.getJSONObject("value").getJSONArray("profiles")
            id=rows.getJSONObject(rows.length()-1).getString("id")
            assertTrue(rpc("select_profile",JSONObject().put("id",id)).optBoolean("ok"))
            begin("connect")
            val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
            device.wait(androidx.test.uiautomator.Until.findObject(androidx.test.uiautomator.By.res("android","button1")),6000)?.click()
            assertTrue(result("connect").optBoolean("ok"))
            var state=JSONObject()
            for(attempt in 0 until 30) {
                state=rpc("get_snapshot").getJSONObject("value")
                if(state.getString("state")=="connected") break
                Thread.sleep(200)
            }
            assertEquals(state.toString(),"connected",state.getString("state"))
            val journal = java.io.File(context.filesDir, "ai-vpn-status.json")
            val live = JSONObject(journal.readText())
            val publication = live.getLong("publication")
            assertTrue(publication > 0)
            assertEquals("connected",live.getString("state"))
            assertEquals(setOf("state","generation","statsPort","publication","nonce"), live.keys().asSequence().toSet())
            assertFalse(journal.readText().contains("EngineDeathFixture"))
            assertEquals(nativeState().getLong("generation"), live.getLong("generation"))
            // Hold the original file open so its inode cannot be reused by an atomic rewrite.
            journal.inputStream().use { original ->
                val inode = android.system.Os.fstat(original.fd).st_ino
                assertEquals("connected",rpc("get_snapshot").getJSONObject("value").getString("state"))
                assertEquals(publication,JSONObject(journal.readText()).getLong("publication"))
                assertEquals("An unchanged poll must not rewrite the journal",inode,android.system.Os.stat(journal.path).st_ino)
            }
            for ((language,title) in listOf("en" to "Disconnect","zh-CN" to "断开连接")) {
                assertTrue(rpc("set_app_language",JSONObject().put("language",language)).optBoolean("ok"))
                var action=""
                for (attempt in 0 until 30) {
                    action=context.getSystemService(android.app.NotificationManager::class.java).activeNotifications
                        .firstOrNull { it.id==6137 }?.notification?.actions?.lastOrNull()?.title?.toString() ?: ""
                    if(action==title) break
                    Thread.sleep(100)
                }
                assertEquals("The active engine notification must follow the UI language",title,action)
            }
            val engine=nativeState().getInt("enginePid")
            val ui=android.os.Process.myPid()
            assertNotEquals(ui,engine)
            android.os.Process.killProcess(engine)
            Thread.sleep(2000)
            repeat(5) {
                state=rpc("get_snapshot").getJSONObject("value")
                assertNotEquals("A dead engine must not remain connected", "connected",state.getString("state"))
                Thread.sleep(300)
            }
            assertEquals(ui,android.os.Process.myPid())
            assertNotEquals(engine,nativeState().getInt("enginePid"))
            val afterDeath = JSONObject(journal.readText())
            assertTrue(afterDeath.getLong("publication") > publication)
            assertNotEquals("connected",afterDeath.getString("state"))
            assertFalse(afterDeath.has("statsPort"))
        } finally {
            rpc("disconnect")
            for(attempt in 0 until 30) {
                if(rpc("get_snapshot").getJSONObject("value").getString("state")=="disconnected") break
                Thread.sleep(100)
            }
            assertTrue(rpc("save_network",JSONObject().put("settings",before)).optBoolean("ok"))
            id?.let { rpc("remove_profile",JSONObject().put("id",it)) }
        }
    }
    private fun credentialFiles(): Map<String, java.io.File> = instrument.targetContext.dataDir
        .walkTopDown().maxDepth(5).filter { it.isFile && it.name in setOf("profiles.json","network.json") }
        .associateBy { it.name }

    @Test fun releaseSeedCredentialUpgradeFixture() = seedCredentialUpgrade(false)
    @Test fun releaseSeedEncryptedUpgradeFixture() = seedCredentialUpgrade(true)

    private fun seedCredentialUpgrade(encrypted: Boolean) {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(4000)
        if (encrypted) {
            assertTrue(rpc("set_app_language",JSONObject().put("language","zh-CN")).optBoolean("ok"))
        }
        val config="""{"protocol":"vless","settings":{"vnext":[{"address":"192.0.2.1","port":443,"users":[{"id":"00000000-0000-4000-8000-000000000001","encryption":"none"}]}]},"streamSettings":{"security":"tls","tlsSettings":{"serverName":"example.invalid"}}}"""
        assertTrue(rpc("import_config",JSONObject().put("configJson",config).put("name","CredentialUpgradeFixture")).optBoolean("ok"))
        val network=rpc("get_snapshot").getJSONObject("value").getJSONObject("network")
        network.put("dnsServer","https://dns.invalid/query?token=synthetic-android-storage-token")
        assertTrue(rpc("save_network",JSONObject().put("settings",network)).optBoolean("ok"))
        if (encrypted) {
            assertEncryptedFixture()
        } else for(name in setOf("profiles.json","network.json")) {
            val file=credentialFiles()[name] ?: error("Missing legacy fixture file")
            assertEquals("Seed requires the original plaintext release",'{'.code.toByte(),file.readBytes().first())
        }
        assertEquals("disconnected",rpc("get_snapshot").getJSONObject("value").getString("state"))
    }

    private fun assertEncryptedFixture() {
        for(name in setOf("profiles.json","network.json")) {
            val bytes=(credentialFiles()[name] ?: error("Missing encrypted fixture file")).readBytes()
            assertArrayEquals("Encrypted format required",byteArrayOf(79,71,86,80,78,0,1,0),bytes.copyOfRange(0,8))
            assertFalse(String(bytes,Charsets.ISO_8859_1).contains("synthetic-android-storage-token"))
            assertFalse(String(bytes,Charsets.ISO_8859_1).contains("00000000-0000-4000-8000-000000000001"))
        }
    }

    @Test fun releaseVerifyCredentialUpgradeAndCapabilities() {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(4000)
        val snapshot=rpc("get_snapshot").getJSONObject("value")
        val profiles=snapshot.getJSONArray("profiles")
        assertTrue((0 until profiles.length()).any { profiles.getJSONObject(it).getString("name")=="CredentialUpgradeFixture" })
        assertEquals("https://dns.invalid/query?token=synthetic-android-storage-token",snapshot.getJSONObject("network").getString("dnsServer"))
        val caps=snapshot.getJSONObject("capabilities")
        assertTrue(caps.getBoolean("supportsTun"));assertTrue(caps.getBoolean("supportsAlwaysOn"))
        assertFalse(caps.getBoolean("supportsKillSwitch"));assertFalse(caps.getBoolean("supportsComponentUpdate"))
        assertTrue(caps.getBoolean("supportsAppUpdate"));assertFalse(caps.getBoolean("supportsStartAtLogin"))
        assertEncryptedFixture()
        navigate("连接行为")
        assertEquals("false",eval("[...document.querySelectorAll('.check-row span')].some(e=>e.textContent==='系统断网保护（macOS TUN）')"))
        assertEquals("true",eval("[...document.querySelectorAll('button')].some(e=>e.textContent==='打开系统 VPN 设置')"))
        navigate("关于与更新")
        assertEquals("true",eval("[...document.querySelectorAll('a')].some(e=>e.textContent==='获取更新')"))
        assertEquals("disconnected",rpc("get_snapshot").getJSONObject("value").getString("state"))
    }
    @Test fun releaseCompleteLegalDocuments() {
        val context=instrument.targetContext
        val privacyText=context.assets.open("legal/PRIVACY.md").bufferedReader().use{it.readText()}
        val policyDate=Regex("[0-9]{4}-[0-9]{2}-[0-9]{2}").find(privacyText)?.value ?: error("Missing policy date")
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(2500)
        val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
        for((label,count) in listOf("隐私协议" to 9,"使用条款" to 5,"开发者声明" to 4)) {
            navigate(label)
            assertEquals(count.toString(),eval("document.querySelectorAll('.privacy-page h3').length"))
            assertEquals("true",eval("document.querySelector('.privacy-page').textContent.includes('OpenGodAI@gmail.com')&&document.querySelector('.privacy-page').textContent.includes(${JSONObject.quote(policyDate)})"))
            if(label=="隐私协议")assertEquals("true",eval("(()=>{const t=document.querySelector('.privacy-page').textContent;return t.includes('Cloudflare')&&t.includes('proxycheck.io')&&t.includes('Cookie')})()"))
            else assertEquals("true",eval("document.querySelector('.privacy-page').textContent.includes('AGPL-3.0-only')"))
            device.pressBack();Thread.sleep(350)
            assertEquals("true",eval("document.querySelector('.workspace-heading h2').textContent==='关于与更新'"))
        }
    }

    @Test fun releaseRepositoryShowcase() {
        val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
        assertEquals("1",device.executeShellCommand("getprop ro.kernel.qemu").trim())
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(2500)
        val before=rpc("get_snapshot").getJSONObject("value")
        assertEquals("disconnected",before.getString("state"))
        val old=before.optString("selectedId","")
        val config="""{"protocol":"vless","settings":{"vnext":[{"address":"192.0.2.10","port":443,"users":[{"id":"00000000-0000-4000-8000-000000000099","encryption":"none"}]}]},"streamSettings":{"security":"tls","tlsSettings":{"serverName":"example.invalid"}}}"""
        val imported=rpc("import_config",JSONObject().put("configJson",config).put("name","NZL-AKL · 示例线路"))
        assertTrue(imported.toString(),imported.optBoolean("ok"))
        val profiles=imported.getJSONObject("value").getJSONArray("profiles")
        val id=profiles.getJSONObject(profiles.length()-1).getString("id")
        try {
            assertTrue(rpc("select_profile",JSONObject().put("id",id)).optBoolean("ok"))
            assertTrue(rpc("set_app_language",JSONObject().put("language","zh-CN")).optBoolean("ok"))
            eval("localStorage.setItem('ai-free-vpn.theme','dark');location.reload();true")
            Thread.sleep(4000)
            for((label,file) in listOf("连接" to "showcase-connection.png","工作台" to "showcase-workbench.png","设置" to "showcase-settings.png")) {
                navigate(label)
                Thread.sleep(800)
                assertEquals("false",eval("!!document.querySelector('[role=alert]')"))
                assertTrue(device.takeScreenshot(java.io.File(context.getExternalFilesDir(null),file)))
            }
            assertEquals("disconnected",rpc("get_snapshot").getJSONObject("value").getString("state"))
        } finally {
            rpc("remove_profile",JSONObject().put("id",id))
            if(old.isNotEmpty()&&old!="null")rpc("select_profile",JSONObject().put("id",old))
        }
    }

    @Test fun releaseMacParityControlsFlagsAndAbout() {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        navigate("关于与更新")
        assertEquals("true",eval("document.querySelector('.contact-email').textContent==='OpenGodAI@gmail.com'"))
        assertEquals("true",eval("document.querySelector('.about-facts').textContent.includes('© 2026 OpenGodAI')"))
        assertEquals("1",eval("document.querySelectorAll('a.update-link').length"))
        navigate("设置")
        assertEquals("true",eval("(()=>{const input=document.querySelector('.settings-search input');input.focus();const s=getComputedStyle(input);return s.outlineStyle==='none'&&s.boxShadow==='none'&&parseFloat(s.borderTopWidth)===0})()"))
        navigate("连接")
        assertEquals("true",eval("!!document.querySelector('#egg-off-cutout text')&&document.querySelector('#egg-off-cutout text').textContent==='OFF'"))
        assertEquals("true",eval("[...document.querySelectorAll('.header-language img')].every(i=>i.complete&&i.naturalWidth>0&&getComputedStyle(i).objectFit==='contain')"))
        val before=rpc("get_snapshot").getJSONObject("value")
        assertEquals("disconnected",before.getString("state"))
        val geometry=JSONObject(JSONTokener(eval("JSON.stringify((()=>{const b=document.querySelector('.dove-control').getBoundingClientRect(),w=document.querySelector('.workspace').getBoundingClientRect();return {x:b.x+b.width/2,y:b.y+b.height/2,tx:w.right-b.width/2-12,ty:w.bottom-b.height/2-16,ratio:devicePixelRatio}})())")).nextValue().toString())
        val offset=IntArray(2)
        val view=web();instrument.runOnMainSync { view.getLocationOnScreen(offset) }
        fun px(key:String,axis:Int)=(geometry.getDouble(key)*geometry.getDouble("ratio")+offset[axis]).toInt()
        val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
        device.swipe(px("x",0),px("y",1),px("tx",0),px("ty",1),35)
        Thread.sleep(500)
        assertEquals("true",eval("(()=>{const b=document.querySelector('.dove-control'),r=b.getBoundingClientRect(),w=document.querySelector('.workspace').getBoundingClientRect();return b.style.position==='fixed'&&r.left>=w.left&&r.right<=w.right&&r.top>=w.top&&r.bottom<=w.bottom})()"))
        val after=rpc("get_snapshot").getJSONObject("value")
        assertEquals(before.getString("state"),after.getString("state"))
        assertEquals(before.optString("selectedId"),after.optString("selectedId"))
        device.takeScreenshot(java.io.File(context.getExternalFilesDir(null),"android-mac-parity-drag.png"))
    }

    @Test fun releaseNodeHeaderAndAppUpdates() {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(4000)
        assertTrue(rpc("get_snapshot").optBoolean("ok"))
        navigate("节点")
        val geometry=JSONObject(JSONTokener(eval("JSON.stringify((()=>{const h=document.querySelector('.sidebar-heading'),r=h.getBoundingClientRect(),s=document.querySelector('.search-box').getBoundingClientRect(),t=h.querySelector('h1').getBoundingClientRect(),a=h.querySelector('.back-button').getBoundingClientRect(),b=h.querySelector('.icon-button').getBoundingClientRect();return {searchBelow:s.top>=r.bottom,backInside:a.top>=r.top&&a.bottom<=r.bottom,addInside:b.top>=r.top&&b.bottom<=r.bottom,titleCentered:Math.abs(t.left+t.width/2-r.left-r.width/2)<2}})())")).nextValue().toString())
        assertTrue(geometry.toString(),geometry.getBoolean("searchBelow"))
        assertTrue(geometry.toString(),geometry.getBoolean("backInside"))
        assertTrue(geometry.toString(),geometry.getBoolean("addInside"))
        assertTrue(geometry.toString(),geometry.getBoolean("titleCentered"))
        val xy=IntArray(2)
        val target=web(); instrument.runOnMainSync { target.getLocationOnScreen(xy) }
        assertTrue("WebView must be below the status bar",xy[1]>0)
        val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
        device.takeScreenshot(java.io.File(context.getExternalFilesDir(null),"node-header-safe-area.png"))
        navigate("关于与更新")
        assertEquals("true",eval("!![...document.querySelectorAll('a')].find(b=>b.textContent==='获取更新'&&!b.disabled)"))
        assertEquals("true",eval("document.querySelector('.about-links').textContent.includes('获取更新')"))
        assertEquals("false",eval("!!document.querySelector('[role=alert]')"))
        device.takeScreenshot(java.io.File(context.getExternalFilesDir(null),"android-component-updates.png"))
    }
    @Test fun releaseSystemBackFollowsPageDraftAndModalNavigation() {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(2500)
        val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
        navigate("DNS 设置")
        val gestureMode=device.executeShellCommand("cmd overlay lookup android android:integer/config_navBarInteractionMode").trim()=="2"
        if(gestureMode) device.swipe(1,device.displayHeight/2,device.displayWidth/2,device.displayHeight/2,24) else device.pressBack()
        Thread.sleep(700)
        assertEquals("true",eval("document.querySelector('.workspace-heading h2').textContent==='网络设置'"))
        navigate("隧道设置")
        eval("(()=>{const s=document.querySelector('.feature-pane input[type=number]');s.value=s.value==='1440'?'1460':'1440';s.dispatchEvent(new Event('input',{bubbles:true}));return true})()")
        device.pressBack(); Thread.sleep(500)
        assertEquals("true",eval("!!document.querySelector('.confirm-dialog')"))
        device.pressBack(); Thread.sleep(400)
        assertEquals("false",eval("!!document.querySelector('.confirm-dialog')"))
        assertEquals("true",eval("document.querySelector('.workspace-heading h2').textContent==='隧道设置'"))
        device.pressBack(); Thread.sleep(300)
        eval("document.querySelector('.confirm-dialog .danger-button').click();true")
        Thread.sleep(400)
        navigate("节点")
        eval("document.querySelector('.sidebar-heading .icon-button').click();true")
        Thread.sleep(300)
        device.pressBack(); Thread.sleep(400)
        assertEquals("false",eval("!!document.querySelector('.import-dialog')"))
        assertEquals("true",eval("document.querySelector('.node-sidebar').classList.contains('mobile-visible')"))
        device.pressBack(); Thread.sleep(400)
        assertEquals("true",eval("document.querySelector('.workspace-heading h2').textContent==='连接'"))
        device.pressBack(); Thread.sleep(400)
        assertNotEquals("Root Back should background the activity",context.packageName,device.currentPackageName)
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(500)
    }

    @Test fun releasePrepareUiExitFixture() {
        val context=instrument.targetContext
        val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
        check(device.executeShellCommand("getprop ro.kernel.qemu").trim()=="1")
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(2500)
        assertTrue(rpc("set_app_language",JSONObject().put("language","zh-CN")).optBoolean("ok"))
        val initial=rpc("get_snapshot").getJSONObject("value")
        val before=initial.getJSONObject("network")
        val existing=initial.getJSONArray("profiles")
        val saved=(0 until existing.length()).map { existing.getJSONObject(it) }
            .firstOrNull { it.getString("name")=="UiExitFixture" }
        val id=if(saved!=null) saved.getString("id") else {
            val config="""{"protocol":"socks","settings":{"servers":[{"address":"192.0.2.2","port":1080}]}}"""
            val imported=rpc("import_config",JSONObject().put("configJson",config).put("name","UiExitFixture"))
            assertTrue(imported.toString(),imported.optBoolean("ok"))
            val rows=imported.getJSONObject("value").getJSONArray("profiles")
            rows.getJSONObject(rows.length()-1).getString("id")
        }
        assertTrue(rpc("select_profile",JSONObject().put("id",id)).optBoolean("ok"))
        navigate("连接")
        begin("connect")
        device.wait(androidx.test.uiautomator.Until.findObject(androidx.test.uiautomator.By.res("android","button1")),6000)?.click()
        assertTrue(result("connect").optBoolean("ok"))
        for(attempt in 0 until 30) {
            if(nativeState().getString("state")=="connected") break
            Thread.sleep(100)
        }
        val native=nativeState()
        assertEquals("connected",native.getString("state"))
        val marker=JSONObject().put("id",id).put("uiPid",android.os.Process.myPid())
            .put("enginePid",native.getInt("enginePid")).put("port",before.getInt("socksPort"))
        java.io.File(context.getExternalFilesDir(null),"ui-exit-fixture.json").writeText(marker.toString())
    }

    @Test fun releaseCleanupUiExitFixture() {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(2500)
        val file=java.io.File(context.getExternalFilesDir(null),"ui-exit-fixture.json")
        val marker=JSONObject(file.readText())
        assertTrue(rpc("disconnect").optBoolean("ok"))
        for(attempt in 0 until 30) {
            if(rpc("get_snapshot").getJSONObject("value").getString("state")=="disconnected") break
            Thread.sleep(100)
        }
        assertTrue(rpc("remove_profile",JSONObject().put("id",marker.getString("id"))).optBoolean("ok"))
        file.delete()
    }

    private var cached: WebView? = null
    private val instrument = InstrumentationRegistry.getInstrumentation()
    @org.junit.After fun stopFixtureVpn() {
        try { rpc("disconnect") } catch(_:Exception) { }
    }

    private fun web(): WebView {
        var found: WebView? = null
        fun walk(view: View): WebView? {
            if (view is WebView) return view
            if (view is ViewGroup) for (i in 0 until view.childCount) walk(view.getChildAt(i))?.let { return it }
            return null
        }
        instrument.runOnMainSync {
            val activity = ActivityLifecycleMonitorRegistry.getInstance().getActivitiesInStage(Stage.RESUMED).firstOrNull()
            if (activity != null) found = walk(activity.window.decorView)
        }
        if (found != null) cached = found
        return found ?: cached ?: error("No foreground WebView")
    }
    private fun eval(script: String): String {
        val latch = CountDownLatch(1)
        var text = ""
        val target = web(); instrument.runOnMainSync { target.evaluateJavascript(script) { text = it; latch.countDown() } }
        check(latch.await(15, TimeUnit.SECONDS)) { "JavaScript timed out" }
        return text
    }
    private fun navigate(label:String) {
        val rootLabels=setOf("连接","工作台","设置")
        val settingsLabels=setOf("网络设置","分流规则","外观与语言","备份与恢复","关于与更新")
        val nestedNetwork=setOf("DNS 设置","隧道设置","连接行为")
        val path=when {
            label in rootLabels -> listOf(label)
            label in nestedNetwork -> listOf("设置","网络设置",label)
            label in setOf("隐私协议","使用条款","开发者声明") -> listOf("设置","关于与更新",label)
            label in setOf("节点","订阅") -> listOf("连接","节点与订阅",label)
            label in settingsLabels || label=="关于" -> listOf("设置",if(label=="关于") "关于与更新" else label)
            else -> listOf("工作台",label)
        }
        for((index,destination) in path.withIndex()) {
            if(index==0) eval("document.querySelector('.rail button[aria-label='+JSON.stringify(${JSONObject.quote(destination)})+']').click();true")
            else eval("[...document.querySelectorAll('.menu-row,.resource-tabs button')].find(b=>(b.querySelector('strong')?.textContent||b.textContent.trim())===${JSONObject.quote(destination)}).click();true")
            Thread.sleep(150)
        }
    }
    private fun rpc(command: String, args: JSONObject = JSONObject()): JSONObject {
        eval("window.__acceptanceResult=null;window.__TAURI_INTERNALS__.invoke(${JSONObject.quote(command)},$args).then(v=>window.__acceptanceResult={ok:true,value:v},e=>window.__acceptanceResult={ok:false,error:String(e)});true")
        return result(command)
    }
    private fun result(command:String): JSONObject {
        repeat(if(command=="run_speed_test"||command=="get_ip_info")1800 else 300) {
            val response = eval("JSON.stringify(window.__acceptanceResult)")
            val decoded = JSONTokener(response).nextValue()
            if (decoded is String && decoded != "null") return JSONObject(decoded)
            Thread.sleep(100)
        }
        error("RPC timed out: $command")
    }
    @Test fun releaseVisibleImportButtons() {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        val fixture="vless://00000000-0000-4000-8000-000000000001@192.0.2.1:443?security=tls&sni=example.invalid#AndroidVisiblePaste"
        instrument.runOnMainSync {
            (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager)
                .setPrimaryClip(ClipData.newRawUri("fixture", android.net.Uri.parse(fixture)))
        }
        navigate("节点")
        Thread.sleep(300)
        eval("document.querySelector('.sidebar-heading .icon-button').click();true")
        Thread.sleep(300)
        eval("document.querySelector('.import-methods button').click();true")
        Thread.sleep(4000)
        val screen=JSONTokener(eval("document.body.innerText")).nextValue().toString()
        assertEquals("Visible paste failed: $screen","false",eval("!!document.querySelector('.import-dialog')"))
        val profiles=rpc("get_snapshot").getJSONObject("value").getJSONArray("profiles")
        val profile=(0 until profiles.length()).map{profiles.getJSONObject(it)}.first{it.getString("name")=="AndroidVisiblePaste"}
        assertTrue(rpc("remove_profile",JSONObject().put("id",profile.getString("id"))).optBoolean("ok"))
        navigate("节点")
        Thread.sleep(300)
        eval("document.querySelector('.sidebar-heading .icon-button').click();true")
        Thread.sleep(300)
        eval("document.querySelectorAll('.import-methods button')[2].click();true")
        val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
        assertTrue("Visible scan button did not open native choices",device.wait(androidx.test.uiautomator.Until.hasObject(androidx.test.uiautomator.By.text("相机扫码")),4000))
        device.pressBack()
    }
    @Test fun releaseHomeMetricsAndCenteredImportFailure() {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        navigate("连接")
        assertEquals("Three live metrics are required","3",eval("document.querySelectorAll('.ambient-metrics>div').length"))
        assertEquals("Metrics must be download, latency, upload","下载速率|延迟|上传速率",JSONTokener(eval("[...document.querySelectorAll('.ambient-metrics>div>span')].map(e=>e.textContent).join('|')")).nextValue().toString())
        assertEquals("Language must be visible on the default phone page","true",eval("document.querySelector('.header-language .language-trigger').getBoundingClientRect().width>0"))
        assertEquals("Removed homepage sections returned","0",eval("document.querySelectorAll('.earth-inventory,.earth-legend,.intent-heading,.aura-status').length"))
        assertEquals("Disconnected control must be an egg","egg",JSONTokener(eval("document.querySelector('.dove-lifecycle').dataset.stage")).nextValue().toString())
        androidx.test.uiautomator.UiDevice.getInstance(instrument).takeScreenshot(java.io.File(context.getExternalFilesDir(null),"home-current.png"))
        eval("document.querySelector('.header-add').click();true")
        Thread.sleep(300)
        val geometry=JSONObject(JSONTokener(eval("JSON.stringify((()=>{const r=document.querySelector('.import-dialog').getBoundingClientRect();return {x:Math.abs(r.left+r.width/2-innerWidth/2),y:Math.abs(r.top+r.height/2-innerHeight/2),height:r.height,methods:document.querySelectorAll('.import-methods button').length}})())")).nextValue().toString())
        assertTrue(geometry.toString(),geometry.getDouble("x")<=2&&geometry.getDouble("y")<=2)
        assertTrue(geometry.toString(),geometry.getDouble("height")<320)
        assertEquals(3,geometry.getInt("methods"))
        instrument.runOnMainSync {
            (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager)
                .setPrimaryClip(ClipData.newPlainText("fixture","unsupported-fixture"))
        }
        eval("document.querySelector('.import-methods button').click();true")
        var failure=""
        repeat(50) {
            failure=JSONTokener(eval("document.querySelector('.import-dialog [role=alert]')?.textContent||''")).nextValue().toString()
            if(failure.isNotEmpty()) return@repeat
            Thread.sleep(100)
        }
        assertTrue("Failure must be short and readable: $failure",failure.length in 4..120&&!Regex("^E[A-Z0-9_]+$").matches(failure))
        assertFalse(failure.contains("unsupported-fixture"))
        Thread.sleep(3500) // Let Android's clipboard preview dismiss before the product screenshot.
        androidx.test.uiautomator.UiDevice.getInstance(instrument).takeScreenshot(java.io.File(context.getExternalFilesDir(null),"centered-import-failure.png"))
        eval("document.querySelector('.import-close').click();true")
    }
    @Test fun releaseNoBundledTor() {
        val context=instrument.targetContext
        val authority="${context.packageName}.tor-files"
        val tor=context.packageManager.resolveContentProvider(authority,0)
        val host=context.packageManager.resolveContentProvider("${context.packageName}.fileprovider",0)
        assertNull("Tor installer provider must be removed",tor)
        assertNotNull("Tauri provider was lost during manifest merge",host)
        assertFalse("Tor APK must not be bundled",context.assets.list("")!!.contains("tor"))
        assertFalse(context.packageManager.getPackageInfo(context.packageName,android.content.pm.PackageManager.GET_PERMISSIONS).requestedPermissions.orEmpty().contains("android.permission.REQUEST_INSTALL_PACKAGES"))
    }
    @Test fun releaseDoveIconResources() {
        val context=instrument.targetContext
        assertTrue(context.resources.getResourceName(context.applicationInfo.icon).endsWith("mipmap/ai_dove"))
        val icon=context.packageManager.getApplicationIcon(context.packageName)
        assertTrue(icon is android.graphics.drawable.AdaptiveIconDrawable)
        val bitmap=android.graphics.Bitmap.createBitmap(256,256,android.graphics.Bitmap.Config.ARGB_8888)
        icon.setBounds(0,0,256,256);icon.draw(android.graphics.Canvas(bitmap))
        assertEquals("The launcher mask was ignored",0,android.graphics.Color.alpha(bitmap.getPixel(0,0)))
        val back=android.graphics.Bitmap.createBitmap(64,64,android.graphics.Bitmap.Config.ARGB_8888)
        (icon as android.graphics.drawable.AdaptiveIconDrawable).background.apply{setBounds(0,0,64,64);draw(android.graphics.Canvas(back))}
        val surface=context.resources.getIdentifier("dove_launcher_surface","color",context.packageName)
        assertEquals(context.getColor(surface),back.getPixel(32,32))
        assertEquals("The dove stands on black",android.graphics.Color.BLACK,bitmap.getPixel(128,8))
        val foregroundBitmap=android.graphics.Bitmap.createBitmap(256,256,android.graphics.Bitmap.Config.ARGB_8888)
        icon.foreground.draw(android.graphics.Canvas(foregroundBitmap))
        val colors=IntArray(9);val hues=floatArrayOf(0f,35f,60f,90f,145f,180f,230f,275f,305f)
        var left=256;var right=0;val hsv=FloatArray(3)
        var alphaMass=0L;var alphaY=0L
        for(y in 0 until 256)for(x in 0 until 256){val p=foregroundBitmap.getPixel(x,y);if(android.graphics.Color.alpha(p)>128){left=minOf(left,x);right=maxOf(right,x);android.graphics.Color.colorToHSV(p,hsv);if(hsv[1]>.55f&&hsv[2]>.5f){for(i in hues.indices){val d=kotlin.math.abs(hsv[0]-hues[i]);if(minOf(d,360f-d)<16f)colors[i]++}}}}
        assertTrue("Dove is too small in the real launcher mask: ${right-left}",right-left>=200)
        for(y in 0 until 256)for(x in 0 until 256){val alpha=android.graphics.Color.alpha(foregroundBitmap.getPixel(x,y));alphaMass+=alpha;alphaY+=alpha.toLong()*y}
        assertTrue("Dove remains too low in the actual launcher mask: ${alphaY.toDouble()/alphaMass}",alphaY.toDouble()/alphaMass<=148)
        assertTrue("Nine colored tail branches must survive Android rendering: ${colors.toList()}",colors.all{it>5})
        java.io.File(context.getExternalFilesDir(null),"android-dove-icon.png").outputStream().use{bitmap.compress(android.graphics.Bitmap.CompressFormat.PNG,100,it)}
        java.io.File(context.getExternalFilesDir(null),"android-dove-foreground.png").outputStream().use{foregroundBitmap.compress(android.graphics.Bitmap.CompressFormat.PNG,100,it)}
        val status=context.resources.getIdentifier("ic_vpn_status","drawable",context.packageName)
        val value=android.util.TypedValue();context.resources.getValue(status,value,true)
        assertTrue("Old vector notification logo remains",value.string.toString().endsWith(".png"))
    }
    @Test fun releaseCameraFramesDecodeThroughVisibleButton() {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        val before=rpc("get_snapshot").getJSONObject("value").getJSONArray("profiles")
        val ids=(0 until before.length()).map{before.getJSONObject(it).getString("id")}.toSet()
        navigate("节点")
        Thread.sleep(300)
        eval("document.querySelector('.sidebar-heading .icon-button').click();true")
        Thread.sleep(300)
        eval("document.querySelectorAll('.import-methods button')[2].click();true")
        val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
        device.wait(androidx.test.uiautomator.Until.findObject(androidx.test.uiautomator.By.text("相机扫码")),4000)!!.click()
        device.wait(androidx.test.uiautomator.Until.findObject(androidx.test.uiautomator.By.res("com.android.permissioncontroller","permission_allow_foreground_only_button")),3000)?.click()
        Thread.sleep(8000)
        val after=rpc("get_snapshot").getJSONObject("value").getJSONArray("profiles")
        val added=(0 until after.length()).map{after.getJSONObject(it)}.filter{!ids.contains(it.getString("id"))}
        device.takeScreenshot(java.io.File(context.getExternalFilesDir(null),"camera-decode.png"))
        assertEquals("Actual camera frames were not decoded/imported: "+eval("document.body.innerText"),1,added.size)
        assertEquals("Import sheet remained open after camera decode","false",eval("!!document.querySelector('.import-dialog')"))
        assertTrue(rpc("remove_profile",JSONObject().put("id",added.single().getString("id"))).optBoolean("ok"))
    }
    @Test fun releasePhoneHierarchyAndNavigation() {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        val directory=context.getExternalFilesDir(null)!!
        val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
        for(label in listOf("连接","工作台","节点","订阅","设置","网络设置","DNS 设置","隧道设置","连接行为","分流规则","外观与语言","网络诊断","虚拟浏览器","关于")) {
            navigate(label)
            Thread.sleep(650)
            val layout=JSONObject(JSONTokener(eval("JSON.stringify((()=>{const w=document.querySelector('.node-sidebar.mobile-visible')||document.querySelector('.workspace');const heading=w.querySelector('h1,h2');const visible=[...w.querySelectorAll('h1,h2,h3')].filter(e=>e.getClientRects().length&&getComputedStyle(e).display!=='none').map(e=>e.textContent.trim());return {overflow:w.scrollWidth>w.clientWidth+1,font:parseFloat(getComputedStyle(heading).fontSize),duplicates:visible.length!==new Set(visible).size}})())")).nextValue().toString())
            assertFalse("Horizontal content overflow: $label $layout",layout.getBoolean("overflow"))
            assertFalse("Repeated visible page title: $label $layout",layout.getBoolean("duplicates"))
            assertTrue("Oversized page title: $label $layout",layout.getDouble("font")<=20)
            device.takeScreenshot(java.io.File(directory,"phone-${label.hashCode()}.png"))
        }
        eval("document.querySelector('.rail button[aria-label=\"连接\"]').click();true")
    }
    @Test fun releaseSemanticPhoneDesign() {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        eval("document.querySelector('.rail button[aria-label=\"连接\"]').click();true")
        Thread.sleep(300)
        val checks=JSONObject(JSONTokener(eval("""JSON.stringify((()=>{
            const style=e=>getComputedStyle(e), rgb=c=>c.match(/[\d.]+/g).slice(0,3).map(Number);
            const luminance=c=>rgb(c).map(v=>{v/=255;return v<=.04045?v/12.92:((v+.055)/1.055)**2.4}).reduce((n,v,i)=>n+v*[.2126,.7152,.0722][i],0);
            const workspace=document.querySelector('.workspace'), help=document.querySelector('.connection-resources .menu-value'), title=document.querySelector('.workspace-heading h2');
            const a=luminance(style(help).color),b=luminance(style(workspace).backgroundColor);
            const nav=[...document.querySelectorAll('.rail button')].filter(e=>e.getClientRects().length&&style(e).display!=='none');
            return {contrast:(Math.max(a,b)+.05)/(Math.min(a,b)+.05),distinct:style(help).color!==style(title).color,bodyFamily:style(document.body).fontFamily,numbers:style(document.querySelector('.ambient-metrics strong')).fontVariantNumeric,navCount:nav.length,targets:nav.every(e=>{const r=e.getBoundingClientRect();return r.width>=48&&r.height>=48}),gestureClearance:Math.min(...nav.map(e=>innerHeight-e.getBoundingClientRect().bottom)),logo:document.querySelector('.brand-image').getAttribute('src')};
        })())""")).nextValue().toString())
        assertTrue(checks.toString(),checks.getDouble("contrast")>=4.5)
        assertTrue(checks.toString(),checks.getBoolean("distinct"))
        assertFalse(checks.toString(),checks.getString("bodyFamily").contains("monospace"))
        // Digits of one width, so that a changing speed does not shake the line.
        assertEquals("tabular-nums",checks.getString("numbers"))
        assertEquals(4,checks.getInt("navCount"))
        assertTrue(checks.toString(),checks.getBoolean("targets"))
        assertTrue(checks.toString(),checks.getDouble("gestureClearance")>=20)
        assertEquals("/brand-dove-transparent.png",checks.getString("logo"))
    }
    @Test fun releaseCoreClipboardConfigPersistenceAndLayout() {
        val context = instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(5000)
        val initial = rpc("get_snapshot")
        assertTrue(initial.toString(), initial.optBoolean("ok"))
        assertTrue(initial.getJSONObject("value").getString("platform").startsWith("android"))
        assertTrue(initial.getJSONObject("value").getString("coreVersion").contains("26.12.22"))
        val old = initial.getJSONObject("value").getJSONArray("profiles")
        for (i in 0 until old.length()) if (old.getJSONObject(i).getString("name").startsWith("Android")) {
            rpc("remove_profile",JSONObject().put("id",old.getJSONObject(i).getString("id")))
        }
        val fixture = "vless://00000000-0000-4000-8000-000000000001@192.0.2.1:443?security=tls&sni=example.invalid#AndroidFixture"
        instrument.runOnMainSync {
            (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager)
                .setPrimaryClip(ClipData.newPlainText("fixture", fixture))
        }
        val imported = rpc("import_clipboard")
        assertTrue(imported.toString(), imported.optBoolean("ok"))
        val profiles = imported.getJSONObject("value").getJSONArray("profiles")
        assertTrue(profiles.length() > 0)
        val id = profiles.getJSONObject(profiles.length()-1).getString("id")
        val exported = rpc("get_profile_config", JSONObject().put("id", id))
        assertTrue(exported.toString(), exported.optBoolean("ok"))
        val edited = rpc("update_profile_config", JSONObject().put("id",id).put("name","Android validated")
            .put("configJson", exported.getString("value")))
        assertTrue(edited.toString(), edited.optBoolean("ok"))
        val bad = rpc("update_profile_config", JSONObject().put("id",id).put("name","invalid")
            .put("configJson","{\"protocol\":\"vless\",\"settings\":{}}"))
        assertFalse("Invalid config must not commit", bad.optBoolean("ok"))
        val grouped = rpc("batch_profiles",JSONObject().put("ids",org.json.JSONArray().put(id)).put("group","Android group").put("remove",false))
        assertTrue(grouped.toString(),grouped.optBoolean("ok"))
        val copied=rpc("export_profile",JSONObject().put("id",id).put("format","json"))
        assertTrue(copied.toString(),copied.optBoolean("ok"))
        val sources = rpc("get_subscriptions")

        assertTrue(sources.toString(), sources.optBoolean("ok"))
        val metrics = eval("JSON.stringify({width:innerWidth,scroll:document.documentElement.scrollWidth,buttons:[...document.querySelectorAll('.rail button')].filter(e=>e.getClientRects().length&&getComputedStyle(e).display!=='none').length,rail:document.querySelector('.rail').getBoundingClientRect().width})")
        val dimensions = JSONObject(JSONTokener(metrics).nextValue() as String)
        assertTrue(dimensions.toString(), dimensions.getInt("scroll") <= dimensions.getInt("width"))
        assertEquals(4, dimensions.getInt("buttons"))
        assertTrue(dimensions.toString(),dimensions.getDouble("rail")>250)
        // Real HTTP subscription server in the emulator; never contact a real node.
        val listener=java.net.ServerSocket(0,4,java.net.InetAddress.getByName("127.0.0.1"))
        val serving=Thread {
            try { while (!listener.isClosed) listener.accept().use { socket ->
                val input=socket.getInputStream().bufferedReader()
                while (input.readLine()?.isNotEmpty()==true) { }
                val body=fixture.replace("000000000001","000000000002").replace("AndroidFixture","AndroidSubscription").toByteArray()
                socket.getOutputStream().apply { write("HTTP/1.1 200 OK\r\nContent-Length: ${body.size}\r\nConnection: close\r\n\r\n".toByteArray());write(body);flush() }
            } } catch (_:Exception) { }
        }.apply { start() }
        try {
            val subscription=rpc("add_subscription",JSONObject().put("url","http://127.0.0.1:${listener.localPort}/fixture").put("name","Android subscription"))
            assertTrue(subscription.toString(),subscription.optBoolean("ok"))
            val rows=subscription.getJSONArray("value")
            val sid=rows.getJSONObject(rows.length()-1).getString("id")
            assertTrue(rows.getJSONObject(rows.length()-1).isNull("error"))
            for (cadence in listOf("daily","weekly","monthly","yearly","manual")) {
                val scheduled=rpc("set_subscription_schedule",JSONObject().put("id",sid).put("cadence",cadence))
                assertTrue(scheduled.toString(),scheduled.optBoolean("ok"))
            }
            val duplicate=rpc("add_subscription",JSONObject().put("url","http://127.0.0.1:${listener.localPort}/fixture").put("name","should not replace name"))
            assertTrue(duplicate.toString(),duplicate.optBoolean("ok"))
            val same=duplicate.getJSONArray("value")
            assertEquals(1,(0 until same.length()).count{same.getJSONObject(it).getString("id")==sid})
            assertEquals("Android subscription",(0 until same.length()).map{same.getJSONObject(it)}.first{it.getString("id")==sid}.getString("name"))
            instrument.runOnMainSync {
                (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager)
                    .setPrimaryClip(ClipData.newPlainText("subscription fixture","http://127.0.0.1:${listener.localPort}/fixture"))
            }
            val pastedAgain=rpc("import_clipboard")
            assertTrue("Repeating a subscription paste must refresh it: $pastedAgain",pastedAgain.optBoolean("ok"))
            assertTrue(rpc("refresh_subscription",JSONObject().put("id",sid)).optBoolean("ok"))
            assertTrue(rpc("remove_subscription",JSONObject().put("id",sid).put("removeNodes",true)).optBoolean("ok"))
        } finally { listener.close();serving.join(1000) }

        val removed = rpc("remove_profile",JSONObject().put("id",id))
        assertTrue(removed.toString(),removed.optBoolean("ok"))
    }    @Test fun releaseVpnConsentTunnelStatisticsAndDisconnect() {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        navigate("连接")
        val config="""{"protocol":"socks","settings":{"servers":[{"address":"192.0.2.2","port":1080}]}}"""
        val imported=rpc("import_config",JSONObject().put("configJson",config).put("name","AndroidTunnelFixture"))
        assertTrue(imported.toString(),imported.optBoolean("ok"))
        val rows=imported.getJSONObject("value").getJSONArray("profiles")
        val id=rows.getJSONObject(rows.length()-1).getString("id")
        assertTrue(rpc("select_profile",JSONObject().put("id",id)).optBoolean("ok"))
        eval("window.__acceptanceResult=null;window.__TAURI_INTERNALS__.invoke('connect',{}).then(v=>window.__acceptanceResult={ok:true,value:v},e=>window.__acceptanceResult={ok:false,error:String(e)});true")
        val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
        device.wait(androidx.test.uiautomator.Until.findObject(androidx.test.uiautomator.By.res("android","button1")),6000)?.click()
        val connected=result("connect")
        assertTrue(connected.toString(),connected.optBoolean("ok"))
        var state=JSONObject()
        repeat(30) {
            state=rpc("get_snapshot").getJSONObject("value")
            if (state.getString("state")=="connected") return@repeat
            Thread.sleep(200)
        }
        assertEquals(state.toString(),"connected",state.optString("state"))
        java.net.Socket().use { socket ->
            socket.connect(java.net.InetSocketAddress("127.0.0.1", state.getJSONObject("network").getInt("socksPort")),1000)
            socket.soTimeout=1000
            socket.getOutputStream().write(byteArrayOf(5,1,0))
            assertEquals(5,socket.getInputStream().read())
            assertEquals(0,socket.getInputStream().read())
        }
        Thread.sleep(6500)
        assertEquals("Connected control must hatch into a dove","dove",JSONTokener(eval("document.querySelector('.dove-lifecycle').dataset.stage")).nextValue().toString())
        assertEquals("Hatched dove must be visible","true",eval("Number(getComputedStyle(document.querySelector('.dove-born')).opacity)>.95"))
        val stats=rpc("get_snapshot").getJSONObject("value").getJSONObject("traffic")
        assertTrue(stats.toString(),stats.getBoolean("available"))
        val landBefore=eval("document.querySelector('.earth-land').getAttribute('d')")
        Thread.sleep(400)
        assertNotEquals("Connected globe must continue rotating",landBefore,eval("document.querySelector('.earth-land').getAttribute('d')"))
        assertFalse("Cannot edit an active profile",rpc("rename_profile",JSONObject().put("id",id).put("name","forbidden")).optBoolean("ok"))
        assertTrue(rpc("disconnect").optBoolean("ok"))
        repeat(20) { state=rpc("get_snapshot").getJSONObject("value"); if(state.getString("state")!="disconnected")Thread.sleep(100) }
        assertEquals(state.toString(),"disconnected",state.optString("state"))
        Thread.sleep(1800)
        assertEquals("Disconnected dove must return to an egg","egg",JSONTokener(eval("document.querySelector('.dove-lifecycle').dataset.stage")).nextValue().toString())
        assertTrue(rpc("remove_profile",JSONObject().put("id",id)).optBoolean("ok"))
    }
    private fun begin(command:String,args:JSONObject=JSONObject()) {
        eval("window.__acceptanceResult=null;window.__TAURI_INTERNALS__.invoke(${JSONObject.quote(command)},$args).then(v=>window.__acceptanceResult={ok:true,value:v},e=>window.__acceptanceResult={ok:false,error:String(e)});true")
    }
    @Test fun releaseManagedDnsRejectsAdsAtTunnelResolver() {
        val context = instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        val before = rpc("get_snapshot").getJSONObject("value")
        assertEquals("disconnected", before.getString("state"))
        val previous = before.getJSONObject("network")
        val old = before.optString("selectedId", "")
        var id: String? = null
        try {
            val fixture = """{"protocol":"socks","settings":{"servers":[{"address":"192.0.2.21","port":1080}]}}"""
            val imported = rpc("import_config", JSONObject().put("configJson", fixture).put("name", "ManagedDnsFixture"))
            assertTrue(imported.toString(), imported.optBoolean("ok"))
            val profiles = imported.getJSONObject("value").getJSONArray("profiles")
            id = profiles.getJSONObject(profiles.length()-1).getString("id")
            assertTrue(rpc("select_profile", JSONObject().put("id", id)).optBoolean("ok"))
            val settings = JSONObject(previous.toString())
                .put("dnsBlocking", true).put("excludeApns", false).put("routingMode", "custom")
                .put("autoReconnect", false).put("ipv6", true).put("dnsStrategy", "UseIP")
                .put("rules", org.json.JSONArray().put(JSONObject().put("name", "DNS fixture")
                    .put("domains", org.json.JSONArray().put("full:ads.example.invalid"))
                    .put("action", "block").put("enabled", true)))
            val saved = rpc("save_network", JSONObject().put("settings", settings))
            assertTrue(saved.optString("error"), saved.optBoolean("ok"))
            begin("connect")
            val device = androidx.test.uiautomator.UiDevice.getInstance(instrument)
            device.wait(androidx.test.uiautomator.Until.findObject(androidx.test.uiautomator.By.res("android","button1")),6000)?.click()
            val connected = result("connect")
            assertTrue(connected.optString("error"), connected.optBoolean("ok"))
            var state = JSONObject()
            for (attempt in 0 until 30) {
                state = rpc("get_snapshot").getJSONObject("value")
                if (state.optString("state") == "connected") break
                Thread.sleep(200)
            }
            assertEquals("connected", state.optString("state"))
            val manager = context.getSystemService(android.net.ConnectivityManager::class.java)
            val vpn = manager.allNetworks.first { manager.getNetworkCapabilities(it)
                ?.hasTransport(android.net.NetworkCapabilities.TRANSPORT_VPN) == true }
            val properties = manager.getLinkProperties(vpn)!!
            val resolver = java.net.InetAddress.getByName("172.19.0.2")
            assertTrue(properties.dnsServers.contains(resolver))
            assertTrue(properties.dnsServers.contains(java.net.InetAddress.getByName("fd66:6169:6672::2")))
            val query = java.io.ByteArrayOutputStream().apply {
                write(byteArrayOf(0x12,0x34,1,0,0,1,0,0,0,0,0,0))
                for (label in "ads.example.invalid".split('.')) {
                    write(label.length)
                    write(label.toByteArray(Charsets.US_ASCII))
                }
                write(byteArrayOf(0,0,1,0,1))
            }.toByteArray()
            java.net.DatagramSocket().use { socket ->
                vpn.bindSocket(socket)
                socket.soTimeout = 3000
                socket.connect(resolver, 53)
                socket.send(java.net.DatagramPacket(query, query.size))
                val reply = java.net.DatagramPacket(ByteArray(512), 512)
                socket.receive(reply)
                assertTrue(reply.length >= 12)
                assertEquals(3, reply.data[3].toInt() and 0x0f)
            }
        } finally {
            rpc("disconnect")
            for (attempt in 0 until 20) {
                if (rpc("get_snapshot").getJSONObject("value").optString("state") == "disconnected") break
                Thread.sleep(150)
            }
            if (id != null) rpc("remove_profile", JSONObject().put("id", id))
            if (old.isNotEmpty() && old != "null") rpc("select_profile", JSONObject().put("id", old))
            rpc("save_network", JSONObject().put("settings", previous))
        }
    }
    private fun tap(selector:androidx.test.uiautomator.BySelector):Boolean {
        val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
        repeat(10){
            device.waitForIdle(500)
            try{
                val target=device.findObject(selector)
                if(target!=null){val bounds=target.visibleBounds;device.click(bounds.centerX(),bounds.centerY());return true}
            }catch(_:androidx.test.uiautomator.StaleObjectException){}
            Thread.sleep(100)
        }
        return false
    }
    private fun pickDocument(name:String) {
        val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
        val target=if(name.endsWith(".png"))androidx.test.uiautomator.By.descStartsWith(name+",") else androidx.test.uiautomator.By.text(name)
        if(device.wait(androidx.test.uiautomator.Until.hasObject(target),2500)!=true){
            tap(androidx.test.uiautomator.By.desc("Show roots"))
            tap(androidx.test.uiautomator.By.text(if(name.endsWith(".png"))"Images" else "Downloads"))
            if(name.endsWith(".png")) {
                if(device.wait(androidx.test.uiautomator.Until.hasObject(target),1000)!=true){
                    if(!tap(androidx.test.uiautomator.By.text("Download"))) tap(androidx.test.uiautomator.By.text("Downloads"))
                }
            }
        }
        if(!tap(target)){
            val directory=instrument.targetContext.getExternalFilesDir(null)!!
            device.dumpWindowHierarchy(java.io.File(directory,"picker-debug.xml"))
            device.takeScreenshot(java.io.File(directory,"picker-debug.png"))
            error("System picker did not show $name")
        }
    }
    /** A SOCKS server on this device that keeps what it was asked for and hands every connection to `next`. */
    private class Hop(private val next:(String,java.net.Socket)->Unit):AutoCloseable {
        private val listener=java.net.ServerSocket(0,50,java.net.InetAddress.getByName("127.0.0.1"))
        val port=listener.localPort
        val asked=java.util.concurrent.CopyOnWriteArrayList<String>()
        init { Thread { while(!listener.isClosed)try{val client=listener.accept();Thread{try{serve(client)}catch(_:Exception){}finally{client.close()}}.start()}catch(_:Exception){} }.start() }
        private fun serve(client:java.net.Socket) {
            client.soTimeout=15000
            val input=java.io.DataInputStream(client.getInputStream());val output=client.getOutputStream()
            input.readByte();input.skipBytes(input.readUnsignedByte());output.write(byteArrayOf(5,0))
            input.skipBytes(3)
            val host=when(input.readUnsignedByte()){
                1 -> java.net.InetAddress.getByAddress(ByteArray(4).also(input::readFully)).hostAddress!!
                3 -> String(ByteArray(input.readUnsignedByte()).also(input::readFully))
                else -> java.net.InetAddress.getByAddress(ByteArray(16).also(input::readFully)).hostAddress!!
            }
            val target="$host:${input.readUnsignedShort()}"
            asked.add(target);output.write(byteArrayOf(5,0,0,1,127,0,0,1,0,0));output.flush()
            next(target,client)
        }
        override fun close()=listener.close()
    }
    /** A server that accepts and never answers. Without automatic reconnection the app says so and stays connected. */
    @Test fun releaseSilentLineIsNamed() {
        val context=instrument.targetContext
        val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
        assertEquals("1",device.executeShellCommand("getprop ro.kernel.qemu").trim())
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        val before=rpc("get_snapshot").getJSONObject("value")
        assertEquals("disconnected",before.getString("state"))
        assertFalse(before.getJSONObject("network").getBoolean("autoReconnect"))
        val old=before.optString("selectedId","")
        val listener=java.net.ServerSocket(0,50,java.net.InetAddress.getByName("127.0.0.1"))
        val held=java.util.concurrent.CopyOnWriteArrayList<java.net.Socket>()
        Thread { while(!listener.isClosed)try{held.add(listener.accept())}catch(_:Exception){} }.start()
        var id:String?=null
        try {
            val config="""{"protocol":"socks","settings":{"servers":[{"address":"127.0.0.1","port":${listener.localPort}}]}}"""
            val imported=rpc("import_config",JSONObject().put("configJson",config).put("name","SilentFixture"))
            assertTrue(imported.optString("error"),imported.optBoolean("ok"))
            val rows=imported.getJSONObject("value").getJSONArray("profiles")
            id=rows.getJSONObject(rows.length()-1).getString("id")
            assertTrue(rpc("select_profile",JSONObject().put("id",id)).optBoolean("ok"))
            begin("connect")
            device.wait(androidx.test.uiautomator.Until.findObject(androidx.test.uiautomator.By.res("android","button1")),4000)?.click()
            val connected=result("connect");assertTrue(connected.optString("error"),connected.optBoolean("ok"))
            var state=JSONObject()
            // One minute until the first question, then two rounds of two services.
            for(attempt in 0 until 90) {
                device.wakeUp()
                state=rpc("get_snapshot").getJSONObject("value")
                if(!state.isNull("error"))break
                Thread.sleep(2000)
            }
            assertEquals("E_ANDROID_LINE_SILENT",state.optString("error"))
            assertEquals("connected",state.optString("state"))
            navigate("连接")
            Thread.sleep(1500)
            val shown=JSONTokener(eval("document.querySelector('.error-banner')?.textContent||''")).nextValue().toString()
            assertTrue(shown,shown.contains("没有响应")||shown.contains("not responding"))
        } finally {
            rpc("disconnect")
            for(attempt in 0 until 20){if(rpc("get_snapshot").getJSONObject("value").optString("state")=="disconnected")break;Thread.sleep(150)}
            if(id!=null)rpc("remove_profile",JSONObject().put("id",id))
            if(old.isNotEmpty()&&old!="null")rpc("select_profile",JSONObject().put("id",old))
            listener.close();held.forEach{it.close()}
        }
    }
    /** Updates every subscription with the button while a connection runs. Only a change to the line in use waits. */
    @Test fun releaseSubscriptionsUpdateWhileConnected() {
        val context=instrument.targetContext
        val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
        assertEquals("1",device.executeShellCommand("getprop ro.kernel.qemu").trim())
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        val before=rpc("get_snapshot").getJSONObject("value")
        assertEquals("disconnected",before.getString("state"))
        val old=before.optString("selectedId","")
        val answer:(String,java.net.Socket)->Unit={_,client->
            val reader=client.getInputStream().bufferedReader();while(!reader.readLine().isNullOrEmpty())Unit
            client.getOutputStream().write("HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nline".toByteArray());client.getOutputStream().flush()
        }
        val near=Hop(answer);val moved=Hop(answer)
        fun line(name:String,address:String,port:Int)="""{"tag":"$name","protocol":"socks","settings":{"servers":[{"address":"$address","port":$port}]}}"""
        val lines=java.util.concurrent.atomic.AtomicReference(listOf(line("NearLine","127.0.0.1",near.port)))
        val provider=java.net.ServerSocket(0,50,java.net.InetAddress.getByName("127.0.0.1"))
        Thread { while(!provider.isClosed)try{provider.accept().use{client->
            val reader=client.getInputStream().bufferedReader();while(!reader.readLine().isNullOrEmpty())Unit
            val body="""{"outbounds":[${lines.get().joinToString(",")}]}""".toByteArray()
            client.getOutputStream().write("HTTP/1.1 200 OK\r\nContent-Length: ${body.size}\r\nConnection: close\r\n\r\n".toByteArray()+body);client.getOutputStream().flush()
        }}catch(_:Exception){} }.start()
        fun rows(value:org.json.JSONArray)=(0 until value.length()).map{value.getJSONObject(it)}
        fun nodes()=rows(rpc("get_snapshot").getJSONObject("value").getJSONArray("profiles")).filter{it.getString("group")=="LiveFixture"&&!it.optBoolean("automatic")}.map{it.getString("name")}
        fun source()=rows(rpc("get_subscriptions").getJSONArray("value")).single{it.getString("name")=="LiveFixture"}
        fun ask(port:Int):String=java.net.Socket("127.0.0.1",port).use{socket->
            socket.soTimeout=8000
            val input=java.io.DataInputStream(socket.getInputStream());val output=socket.getOutputStream();val host="site.example.invalid"
            output.write(byteArrayOf(5,1,0));input.skipBytes(2)
            output.write(byteArrayOf(5,1,0,3,host.length.toByte())+host.toByteArray()+byteArrayOf(0,80));input.skipBytes(10)
            output.write("GET / HTTP/1.1\r\nHost: $host\r\n\r\n".toByteArray())
            try{input.readBytes().toString(Charsets.UTF_8)}catch(_:Exception){""}
        }
        fun updateAll():String {
            navigate("订阅");Thread.sleep(600)
            eval("document.querySelector('.subscription-all button').click();true")
            for(attempt in 0 until 60) {
                Thread.sleep(250)
                val message=JSONTokener(eval("document.querySelector('.subscription-pane .success-message')?.textContent||''")).nextValue().toString()
                if(message.isNotEmpty())return message
            }
            return ""
        }
        var id:String?=null
        try {
            val added=rpc("add_subscription",JSONObject().put("url","http://127.0.0.1:${provider.localPort}/sub").put("name","LiveFixture"))
            assertTrue(added.toString(),added.optBoolean("ok"))
            id=source().getString("id")
            assertEquals(listOf("NearLine"),nodes())
            val chosen=rows(rpc("get_snapshot").getJSONObject("value").getJSONArray("profiles")).single{it.getString("name")=="NearLine"}.getString("id")
            assertTrue(rpc("select_profile",JSONObject().put("id",chosen)).optBoolean("ok"))
            begin("connect")
            device.wait(androidx.test.uiautomator.Until.findObject(androidx.test.uiautomator.By.res("android","button1")),4000)?.click()
            assertTrue(result("connect").optBoolean("ok"))
            var state=JSONObject()
            for(attempt in 0 until 30){state=rpc("get_snapshot").getJSONObject("value");if(state.optString("state")=="connected")break;Thread.sleep(200)}
            assertEquals("connected",state.optString("state"))
            val port=state.getJSONObject("network").getInt("socksPort")
            assertTrue(ask(port).endsWith("line"))
            val running=nativeState().getLong("generation")
            // Another line arrives; the connection goes on.
            lines.set(listOf(line("NearLine","127.0.0.1",near.port),line("FarLine","192.0.2.2",1080)))
            val updated=updateAll()
            assertTrue(updated,updated.contains("已更新")||updated.contains("updated",true))
            assertEquals(listOf("NearLine","FarLine"),nodes())
            // The line in use moves; its update waits and nothing of the source changes.
            lines.set(listOf(line("NearLine","127.0.0.1",moved.port),line("FarLine","192.0.2.2",1080),line("LastLine","192.0.2.3",1080)))
            val held=updateAll()
            assertTrue(held,held.contains("正在使用")||held.contains("in use",true))
            assertEquals(listOf("NearLine","FarLine"),nodes())
            assertTrue(source().toString(),source().isNull("error"))
            assertEquals("connected",nativeState().getString("state"))
            assertEquals("The connection must not start again",running,nativeState().getLong("generation"))
            assertTrue(ask(port).endsWith("line"))
            // One plan for all of them. After the connection the waiting update follows, and the choice with it.
            val planned=rpc("set_all_subscription_schedules",JSONObject().put("cadence","daily"))
            assertTrue(planned.toString(),rows(planned.getJSONArray("value")).all{it.getString("cadence")=="daily"&&!it.isNull("nextUpdate")})
            rpc("disconnect")
            for(attempt in 0 until 20){if(rpc("get_snapshot").getJSONObject("value").optString("state")=="disconnected")break;Thread.sleep(150)}
            assertTrue(updateAll(),nodes()==listOf("NearLine","FarLine","LastLine"))
            val after=rpc("get_snapshot").getJSONObject("value")
            assertEquals("NearLine",rows(after.getJSONArray("profiles")).single{it.getString("id")==after.getString("selectedId")}.getString("name"))
        } finally {
            rpc("disconnect")
            for(attempt in 0 until 20){if(rpc("get_snapshot").getJSONObject("value").optString("state")=="disconnected")break;Thread.sleep(150)}
            rpc("set_all_subscription_schedules",JSONObject().put("cadence","manual"))
            if(id!=null)rpc("remove_subscription",JSONObject().put("id",id).put("removeNodes",true))
            if(old.isNotEmpty()&&old!="null")rpc("select_profile",JSONObject().put("id",old))
            near.close();moved.close();provider.close()
        }
    }
    /** Traffic reaches the exit only by way of the selected node, which also looks up the exit's name. */
    @Test fun releaseFinalExitThroughTheSelectedNode() {
        val context=instrument.targetContext
        val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
        assertEquals("1",device.executeShellCommand("getprop ro.kernel.qemu").trim())
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        val before=rpc("get_snapshot").getJSONObject("value")
        assertEquals("disconnected",before.getString("state"))
        val old=before.optString("selectedId","")
        val far=Hop{_,client->
            val reader=client.getInputStream().bufferedReader();while(!reader.readLine().isNullOrEmpty())Unit
            client.getOutputStream().write("HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nexit".toByteArray());client.getOutputStream().flush()
        }
        val near=Hop{target,client->
            if(target=="exit.example.invalid:1080")java.net.Socket("127.0.0.1",far.port).use{line->
                val back=Thread{try{line.getInputStream().copyTo(client.getOutputStream())}catch(_:Exception){}finally{client.close()}}.apply{start()}
                try{client.getInputStream().copyTo(line.getOutputStream())}catch(_:Exception){}
                back.join(2000)
            }
        }
        val ids=mutableListOf<String>()
        try {
            for((name,address,port) in listOf(Triple("NearFixture","127.0.0.1",near.port),Triple("ExitFixture","exit.example.invalid",1080))) {
                val config="""{"protocol":"socks","settings":{"servers":[{"address":"$address","port":$port}]}}"""
                val imported=rpc("import_config",JSONObject().put("configJson",config).put("name",name))
                assertTrue(imported.toString(),imported.optBoolean("ok"))
                val rows=imported.getJSONObject("value").getJSONArray("profiles")
                ids.add(rows.getJSONObject(rows.length()-1).getString("id"))
            }
            assertTrue(rpc("select_profile",JSONObject().put("id",ids[0])).optBoolean("ok"))
            val chosen=rpc("set_final_exit",JSONObject().put("id",ids[1]))
            assertTrue(chosen.toString(),chosen.optBoolean("ok"))
            begin("connect")
            device.wait(androidx.test.uiautomator.Until.findObject(androidx.test.uiautomator.By.res("android","button1")),4000)?.click()
            assertTrue(result("connect").optBoolean("ok"))
            var state=JSONObject()
            for(attempt in 0 until 30){state=rpc("get_snapshot").getJSONObject("value");if(state.optString("state")=="connected")break;Thread.sleep(200)}
            assertEquals("connected",state.optString("state"))
            fun ask(host:String):String=java.net.Socket("127.0.0.1",state.getJSONObject("network").getInt("socksPort")).use{socket->
                socket.soTimeout=8000
                val input=java.io.DataInputStream(socket.getInputStream());val output=socket.getOutputStream()
                output.write(byteArrayOf(5,1,0));input.skipBytes(2)
                output.write(byteArrayOf(5,1,0,3,host.length.toByte())+host.toByteArray()+byteArrayOf(0,80));input.skipBytes(10)
                output.write("GET / HTTP/1.1\r\nHost: $host\r\n\r\n".toByteArray())
                try{input.readBytes().toString(Charsets.UTF_8)}catch(_:Exception){""}
            }
            assertTrue(ask("site.example.invalid").endsWith("exit"))
            assertTrue(far.asked.toString(),far.asked.contains("site.example.invalid:80"))
            assertFalse("The first hop saw the destination: ${near.asked}",near.asked.any{it.startsWith("site.")})
            assertTrue(near.asked.toString(),near.asked.contains("exit.example.invalid:1080"))
            // Without the exit nothing leaves through the first hop instead.
            far.close()
            assertFalse(ask("other.example.invalid").endsWith("exit"))
            assertFalse(near.asked.any{it.startsWith("other.")})
        } finally {
            rpc("disconnect")
            for(attempt in 0 until 20){if(rpc("get_snapshot").getJSONObject("value").optString("state")=="disconnected")break;Thread.sleep(150)}
            rpc("set_final_exit",JSONObject().put("id",JSONObject.NULL))
            for(id in ids)rpc("remove_profile",JSONObject().put("id",id))
            if(old.isNotEmpty()&&old!="null")rpc("select_profile",JSONObject().put("id",old))
            near.close();far.close()
        }
    }
    /** Saves an encrypted backup with the system dialog, gives up once, opens it again and puts it back. */
    @Test fun releaseBackupThroughSystemPicker() {
        val context=instrument.targetContext
        val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
        assertEquals("1",device.executeShellCommand("getprop ro.kernel.qemu").trim())
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        assertEquals("disconnected",rpc("get_snapshot").getJSONObject("value").getString("state"))
        val config="""{"protocol":"socks","settings":{"servers":[{"address":"192.0.2.77","port":1080}]}}"""
        val added=rpc("import_config",JSONObject().put("configJson",config).put("name","BackupFixture"))
        assertTrue(added.toString(),added.optBoolean("ok"))
        fun fixture():JSONObject? = rpc("get_snapshot").getJSONObject("value").getJSONArray("profiles").let{rows->
            (0 until rows.length()).map{rows.getJSONObject(it)}.firstOrNull{it.getString("name")=="BackupFixture"}}
        val secret=JSONObject().put("password","correct horse").put("theme","dark")
        val folder="/sdcard/Download"
        fun files()=device.executeShellCommand("ls $folder").lines().map{it.trim()}.filter{it.endsWith(".ogvpn")}.toSet()
        val before=files()
        val foreign=context.contentResolver.insert(android.provider.MediaStore.Downloads.EXTERNAL_CONTENT_URI,android.content.ContentValues().apply{
            put(android.provider.MediaStore.MediaColumns.DISPLAY_NAME,"not-a-backup.txt")
            put(android.provider.MediaStore.MediaColumns.MIME_TYPE,"text/plain")
            put(android.provider.MediaStore.MediaColumns.RELATIVE_PATH,"Download/")
        })!!
        try {
            // Leaving the dialog is no failure and leaves no file.
            begin("export_backup",secret)
            assertTrue(device.wait(androidx.test.uiautomator.Until.hasObject(androidx.test.uiautomator.By.res("android:id/button1")),8000))
            device.pressBack()
            if(device.hasObject(androidx.test.uiautomator.By.res("android:id/button1")))device.pressBack()
            val left=result("cancelled export");assertTrue(left.toString(),left.optBoolean("ok")&&!left.getBoolean("value"))
            assertEquals(before,files())

            begin("export_backup",secret)
            assertTrue(device.wait(androidx.test.uiautomator.Until.hasObject(androidx.test.uiautomator.By.res("android:id/button1")),8000))
            if(device.findObject(androidx.test.uiautomator.By.text("Downloads"))==null){
                tap(androidx.test.uiautomator.By.desc("Show roots"));tap(androidx.test.uiautomator.By.text("Downloads"))
            }
            assertTrue(tap(androidx.test.uiautomator.By.res("android:id/button1")))
            val saved=result("export_backup");assertTrue(saved.toString(),saved.optBoolean("ok")&&saved.getBoolean("value"))
            val name=(files()-before).single()
            assertTrue(name,name.startsWith("OpenGodAI-FreeVPN-backup-20"))
            val text=device.executeShellCommand("cat $folder/$name")
            assertTrue(text.contains("opengodai-freevpn-backup"))
            for(hidden in listOf("192.0.2.77","BackupFixture","correct horse"))assertFalse("Readable: $hidden",text.contains(hidden))

            assertTrue(rpc("remove_profile",JSONObject().put("id",fixture()!!.getString("id"))).optBoolean("ok"))
            assertNull(fixture())
            begin("open_backup");pickDocument(name)
            val opened=result("open_backup");assertEquals(opened.toString(),name,opened.optString("value"))
            assertFalse(rpc("unlock_backup",JSONObject().put("password","wrong horse")).optBoolean("ok"))
            assertFalse("Nothing may be restored before the password fits",rpc("restore_backup").optBoolean("ok"))
            val summary=rpc("unlock_backup",JSONObject().put("password","correct horse"))
            assertTrue(summary.toString(),summary.getJSONObject("value").getInt("nodes")>=1)
            assertEquals("android",summary.getJSONObject("value").getString("platform"))
            val restored=rpc("restore_backup");assertTrue(restored.toString(),restored.optBoolean("ok"))
            assertEquals("192.0.2.77",JSONObject(rpc("get_profile_config",JSONObject().put("id",fixture()!!.getString("id"))).getString("value"))
                .getJSONObject("settings").getJSONArray("servers").getJSONObject(0).getString("address"))

            // A file of another kind is told apart before a password is asked for.
            context.contentResolver.openOutputStream(foreign)!!.use{it.write("not a backup".toByteArray())}
            begin("open_backup");pickDocument("not-a-backup.txt")
            assertFalse(result("foreign file").optBoolean("ok"))
        } finally {
            context.contentResolver.delete(foreign,null,null)
            for(file in files()-before)device.executeShellCommand("rm -f $folder/$file")
            fixture()?.let{rpc("remove_profile",JSONObject().put("id",it.getString("id")))}
        }
    }
    @Test fun releaseSystemFileGalleryQrCameraCancelAndNineLanguages() {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        val content=context.contentResolver
        content.delete(android.provider.MediaStore.Downloads.EXTERNAL_CONTENT_URI,
            "_display_name LIKE ? OR _display_name LIKE ?",arrayOf("AI-Free-VPN-fixture%","AI-Free-VPN-qr%"))

        val config="""{"outbounds":[{"tag":"AndroidFileFixture","protocol":"socks","settings":{"servers":[{"address":"192.0.2.3","port":1080}]}}]}"""
        val file=content.insert(android.provider.MediaStore.Downloads.EXTERNAL_CONTENT_URI,android.content.ContentValues().apply{
            put(android.provider.MediaStore.MediaColumns.DISPLAY_NAME,"AI-Free-VPN-fixture.json")
            put(android.provider.MediaStore.MediaColumns.MIME_TYPE,"application/json")
            put(android.provider.MediaStore.MediaColumns.RELATIVE_PATH,"Download/")
        })!!
        val image=content.insert(android.provider.MediaStore.Downloads.EXTERNAL_CONTENT_URI,android.content.ContentValues().apply{
            put(android.provider.MediaStore.MediaColumns.DISPLAY_NAME,"AI-Free-VPN-qr.png")
            put(android.provider.MediaStore.MediaColumns.MIME_TYPE,"image/png")
            put(android.provider.MediaStore.MediaColumns.RELATIVE_PATH,"Download/")
        })!!
        try{
            content.openOutputStream(file)!!.use{it.write(config.toByteArray())}
            content.openOutputStream(image)!!.use{out->instrument.context.assets.open("qr.png").use{it.copyTo(out)}}
            begin("import_file");pickDocument("AI-Free-VPN-fixture.json")
            val imported=result("import_file");assertTrue(imported.toString(),imported.optBoolean("ok"))
            val fileRows=imported.getJSONObject("value").getJSONArray("profiles")
            assertTrue(rpc("remove_profile",JSONObject().put("id",fileRows.getJSONObject(fileRows.length()-1).getString("id"))).optBoolean("ok"))
            val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
            begin("import_qr")
            device.wait(androidx.test.uiautomator.Until.findObject(androidx.test.uiautomator.By.text("选择二维码图片")),4000)!!.click()
            pickDocument("AI-Free-VPN-qr.png")
            val qr=result("import_qr");assertTrue(qr.toString(),qr.optBoolean("ok"))
            val qrRows=qr.getJSONObject("value").getJSONArray("profiles")
            assertTrue(rpc("remove_profile",JSONObject().put("id",qrRows.getJSONObject(qrRows.length()-1).getString("id"))).optBoolean("ok"))
            begin("import_qr")
            assertTrue(device.wait(androidx.test.uiautomator.Until.hasObject(androidx.test.uiautomator.By.text("相机扫码")),4000))
            device.pressBack()
            val cancelled=result("scan cancel");assertFalse(cancelled.toString(),cancelled.optBoolean("ok"))
            for(language in listOf("zh-CN","zh-TW","en","fr","de","nl","es","vi","ko")){
                eval("document.querySelector('.language-trigger').click();true")
                Thread.sleep(150)
                eval("document.querySelector('[data-language='+${JSONObject.quote(language)}+']').click();true")
                Thread.sleep(400)

                assertEquals(language,rpc("get_app_language").getString("value"))
            }
            eval("document.querySelector('.language-trigger').click();true")
            Thread.sleep(150)
            eval("document.querySelector('[data-language=zh-CN]').click();true")
            Thread.sleep(400)

        }finally{content.delete(file,null,null);content.delete(image,null,null)}
    }

    @Test fun releaseSubscriptionBackToConnection() {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        val before=rpc("get_snapshot").getJSONObject("value")
        navigate("订阅")
        assertEquals("连接",JSONTokener(eval("document.querySelector('.rail button[aria-current=page]').textContent")).nextValue().toString())
        assertEquals("Subscriptions need one back entry","1",eval("document.querySelectorAll('.workspace-heading .back-button').length"))
        eval("document.querySelector('.workspace-heading .back-button').click();true")
        Thread.sleep(300)
        assertEquals("connect",JSONTokener(eval("document.querySelector('.app-shell').dataset.page")).nextValue().toString())
        val after=rpc("get_snapshot").getJSONObject("value")
        assertEquals(before.optString("selectedId"),after.optString("selectedId"))
        assertEquals(before.optString("state"),after.optString("state"))
        navigate("工作台")
        assertEquals("false",eval("[...document.querySelectorAll('.workbench-page .menu-row strong')].some(e=>e.textContent==='节点'||e.textContent==='订阅')"))
        navigate("设置")
        assertEquals("0",eval("document.querySelectorAll('.settings-menu .language-setting').length"))
        eval("const q=document.querySelector('.settings-search input');q.value='DNS';q.dispatchEvent(new Event('input',{bubbles:true}));true")
        Thread.sleep(250)
        eval("document.querySelector('.settings-menu [data-destination=dns]').click();true")
        Thread.sleep(250)
        assertEquals("dns",JSONTokener(eval("document.querySelector('.app-shell').dataset.page")).nextValue().toString())
        eval("document.querySelector('.workspace-heading .back-button').click();true")
        Thread.sleep(250)
        assertEquals("settings",JSONTokener(eval("document.querySelector('.app-shell').dataset.page")).nextValue().toString())
        assertEquals("DNS",JSONTokener(eval("document.querySelector('.settings-search input').value")).nextValue().toString())
    }
    @Test fun releaseNoAiSurfacesOrCommands() {
        val context=instrument.targetContext
        assertEquals("OpenGodAI FreeVPN",context.packageManager.getApplicationLabel(context.applicationInfo).toString())
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        for(label in listOf("连接","工作台","设置")) {
            navigate(label)
            assertEquals("AI surface must be removed","0",eval("document.querySelectorAll('.intent-dock,.intent-thread,.ai-pane,.ai-config').length"))
            assertEquals("AI menu must be removed","false",eval("[...document.querySelectorAll('.menu-row strong')].some(e=>/AI 助手|AI 设置/.test(e.textContent))"))
        }
        for(command in listOf("get_ai_settings","get_ai_models","run_ai","save_ai_settings","use_local_panapi")) {
            val response=rpc(command)
            assertFalse("Removed AI command remains callable: $command",response.optBoolean("ok"))
        }
        navigate("连接")
    }
    private fun independentTrace(port:Int):String {
        val proxy=java.net.Proxy(java.net.Proxy.Type.SOCKS,java.net.InetSocketAddress("127.0.0.1",port))
        val socket=java.net.Socket(proxy)
        socket.connect(java.net.InetSocketAddress.createUnresolved("speed.cloudflare.com",443),10000)
        socket.soTimeout=15000
        val tls=(javax.net.ssl.SSLSocketFactory.getDefault() as javax.net.ssl.SSLSocketFactory)
            .createSocket(socket,"speed.cloudflare.com",443,true) as javax.net.ssl.SSLSocket
        tls.use{
            tls.soTimeout=15000
            tls.sslParameters=tls.sslParameters.apply{endpointIdentificationAlgorithm="HTTPS";serverNames=listOf(javax.net.ssl.SNIHostName("speed.cloudflare.com"))}
            tls.startHandshake()
            tls.getOutputStream().write("GET /cdn-cgi/trace HTTP/1.1\r\nHost: speed.cloudflare.com\r\nConnection: close\r\n\r\n".toByteArray())
            val input=tls.getInputStream().bufferedReader();var found:String?=null
            repeat(200){val line=input.readLine()?:return found?:error("No IP in independent trace");if(line.startsWith("ip="))found=line.substring(3)}
            return found?:error("No IP in independent trace")
        }
    }
    @Test fun releaseOnlyAklAndIadLiveNodeAcceptance() {
        val context=instrument.targetContext
        context.startActivity(context.packageManager.getLaunchIntentForPackage(context.packageName)!!)
        Thread.sleep(3000)
        val descriptor=instrument.uiAutomation.executeShellCommand("cat /data/local/tmp/ai-free-vpn-nodecheck.json")
        val config=android.os.ParcelFileDescriptor.AutoCloseInputStream(descriptor).bufferedReader().use{it.readText()}
        val outbounds=JSONObject(config).getJSONArray("outbounds")
        assertEquals(2,outbounds.length())
        assertTrue((0 until outbounds.length()).all{outbounds.getJSONObject(it).getString("tag").let{n->n.contains("AKL")||n.contains("IAD")}})
        var snapshot=rpc("get_snapshot").getJSONObject("value")
        val savedNetwork=JSONObject(snapshot.getJSONObject("network").toString())
        assertTrue(rpc("save_network",JSONObject().put("settings",JSONObject(savedNetwork.toString()).put("logLevel","none"))).optBoolean("ok"))
        val existing=snapshot.getJSONArray("profiles")
        for(i in 0 until existing.length()){
            val p=existing.getJSONObject(i)
            if(p.getString("name").contains("AKL")||p.getString("name").contains("IAD")) rpc("remove_profile",JSONObject().put("id",p.getString("id")))
        }
        val imported=rpc("import_config",JSONObject().put("configJson",config).put("name",""))
        assertTrue("Private node import failed",imported.optBoolean("ok"))
        val profiles=imported.getJSONObject("value").getJSONArray("profiles")
        val report=org.json.JSONArray()
        for(code in listOf("AKL","IAD")){
            val profile=(0 until profiles.length()).map{profiles.getJSONObject(it)}.first{it.getString("name").contains(code)}
            val record=JSONObject().put("node",code)
            var stage="SELECT"
            try{
                assertTrue(rpc("select_profile",JSONObject().put("id",profile.getString("id"))).optBoolean("ok"))
                stage="CONNECT";begin("connect")
                val device=androidx.test.uiautomator.UiDevice.getInstance(instrument)
                device.wait(androidx.test.uiautomator.Until.findObject(androidx.test.uiautomator.By.res("com.android.permissioncontroller","permission_allow_button")),1500)?.click()
                device.wait(androidx.test.uiautomator.Until.findObject(androidx.test.uiautomator.By.res("android","button1")),2000)?.click()
                assertTrue(result("connect").optBoolean("ok"))
                var active=false
                repeat(50){snapshot=rpc("get_snapshot").getJSONObject("value");if(snapshot.getString("state")=="connected")active=true else Thread.sleep(200)}
                assertTrue("TUN did not start",active)
                stage="RUST_HTTPS_TRACE"
                val ip=rpc("get_ip_info")
                assertTrue(ip.toString(),ip.optBoolean("ok"))
                record.put("ip",ip.getJSONObject("value"))
                stage="INDEPENDENT_TLS_TRACE"
                record.put("independentTlsTraceIp",independentTrace(snapshot.getJSONObject("network").getInt("socksPort")))
                stage="SPEED"
                val speed=rpc("run_speed_test",JSONObject().put("sizeMb",5))
                assertTrue(speed.toString(),speed.optBoolean("ok"))
                record.put("speed",speed.getJSONObject("value"))
                Thread.sleep(1500)
                record.put("traffic",rpc("get_snapshot").getJSONObject("value").getJSONObject("traffic"))
                record.put("passed",true)
            }catch(error:Throwable){record.put("passed",false).put("stage",stage).put("type",error.javaClass.simpleName).put("error",error.message?:"Node acceptance failed")}
            finally{
                rpc("disconnect")
                repeat(20){snapshot=rpc("get_snapshot").getJSONObject("value");if(snapshot.getString("state")!="disconnected")Thread.sleep(100)}
            }
            report.put(record)
            instrument.sendStatus(2,android.os.Bundle().apply{putString("nodeResult",record.toString())})
        }
        java.io.File(context.getExternalFilesDir(null),"node-acceptance.json").writeText(JSONObject().put("testedNodes",report).put("otherNodesTested",false).toString(2))
        assertTrue(rpc("save_network",JSONObject().put("settings",savedNetwork)).optBoolean("ok"))
        assertTrue("AKL/IAD node acceptance reported a failure",(0 until report.length()).all{report.getJSONObject(it).optBoolean("passed")})
    }
    @Test fun releaseEmulatorUdpCarrierProbe() {
        val descriptor=instrument.uiAutomation.executeShellCommand("cat /data/local/tmp/ai-free-vpn-carrier.json")
        val carrier=JSONObject(android.os.ParcelFileDescriptor.AutoCloseInputStream(descriptor).bufferedReader().use{it.readText()})
        java.net.DatagramSocket().use{socket->
            socket.soTimeout=2500
            val bytes="AI-Free-VPN-UDP-Probe".toByteArray()
            socket.send(java.net.DatagramPacket(bytes,bytes.size,java.net.InetAddress.getByName("10.0.2.2"),carrier.getInt("probePort")))
            val response=java.net.DatagramPacket(ByteArray(128),128);socket.receive(response)
            assertEquals(String(bytes),String(response.data,0,response.length))
        }
    }

}
