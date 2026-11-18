package ai.freevpn.engine

import android.app.Activity
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.graphics.Color
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.view.inputmethod.EditorInfo
import android.webkit.WebView
import android.webkit.WebViewClient
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.widget.LinearLayout
import android.widget.EditText
import android.widget.Button
import android.widget.TextView
import androidx.webkit.ProxyConfig
import androidx.webkit.ProxyController
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import org.json.JSONObject
import java.util.concurrent.Executors

/** No Tauri bridge, no file/content access, separate WebView data directory and process. */
class VirtualBrowserActivity: Activity() {
    private var web: WebView?=null
    private val worker=Executors.newSingleThreadScheduledExecutor()
    private val main=Handler(Looper.getMainLooper())
    private val receiver=object:BroadcastReceiver(){override fun onReceive(context:Context,intent:Intent){finish()}}
    override fun onCreate(savedInstanceState:Bundle?) {
        super.onCreate(savedInstanceState)
        if(android.os.Build.VERSION.SDK_INT<28){finish();return}
        WebView.setDataDirectorySuffix("ai-free-vpn-virtual")
        val layout=LinearLayout(this).apply{orientation=LinearLayout.VERTICAL;setBackgroundColor(Color.BLACK)}
        setContentView(layout)
        try {
            check(WebViewFeature.isFeatureSupported(WebViewFeature.PROXY_OVERRIDE))
            check(WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT))
            val profile=JSONObject(intent.getStringExtra("profile")!!)
            val port=intent.getIntExtra("port",0); require(port in 1024..65535)
            val controls=LinearLayout(this)
            val address=EditText(this).apply{setTextColor(Color.GREEN);setSingleLine(true);hint="https://";setHintTextColor(Color.YELLOW);inputType=android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_VARIATION_URI;imeOptions=EditorInfo.IME_ACTION_GO}
            controls.addView(address,LinearLayout.LayoutParams(0,LinearLayout.LayoutParams.WRAP_CONTENT,1f))
            val close=Button(this).apply{text="×";setTextColor(Color.RED);setOnClickListener{finish()}}
            controls.addView(close,LinearLayout.LayoutParams(60,LinearLayout.LayoutParams.WRAP_CONTENT))
            layout.addView(controls)
            val view=WebView(this);web=view
            layout.addView(view,LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT,0,1f))
            view.settings.apply{javaScriptEnabled=true;domStorageEnabled=true;allowFileAccess=false;allowContentAccess=false;setSupportMultipleWindows(false);javaScriptCanOpenWindowsAutomatically=false;mixedContentMode=android.webkit.WebSettings.MIXED_CONTENT_NEVER_ALLOW;userAgentString=intent.getStringExtra("ua");useWideViewPort=true;loadWithOverviewMode=true;setGeolocationEnabled(false)}
            android.webkit.CookieManager.getInstance().setAcceptThirdPartyCookies(view,false)
            view.webViewClient=object:WebViewClient(){
                override fun shouldOverrideUrlLoading(v:WebView,r:WebResourceRequest):Boolean= r.url.scheme !in listOf("https","http","about")
                override fun shouldInterceptRequest(v:WebView,r:WebResourceRequest):WebResourceResponse?=
                    if(r.url.scheme in listOf("https","http","about","data"))null else WebResourceResponse("text/plain","UTF-8",java.io.ByteArrayInputStream(ByteArray(0)))
            }
            // Pure browser declarations; no changes to hardware or the Android system location.
            val script="""(()=>{const p=$profile;const def=(o,k,v)=>{try{Object.defineProperty(o,k,{get:()=>v,configurable:true})}catch(e){}};
              def(navigator,'language',p.locale);def(navigator,'languages',[p.locale]);
              def(navigator,'platform',({windows:'Win32',macos:'MacIntel',ios:'iPhone',android:'Linux armv8l',linux:'Linux x86_64'})[p.os]);
              def(screen,'width',p.width);def(screen,'height',p.height);def(screen,'availWidth',p.width);def(screen,'availHeight',p.height);def(window,'devicePixelRatio',p.scale);
              const D=Intl.DateTimeFormat;Intl.DateTimeFormat=new Proxy(D,{construct(t,a){const options=Object.assign({},a[1]);if(!options.timeZone)options.timeZone=p.timezone;return Reflect.construct(t,[a[0]||p.locale,options])},apply(t,that,a){const options=Object.assign({},a[1]);if(!options.timeZone)options.timeZone=p.timezone;return Reflect.apply(t,that,[a[0]||p.locale,options])}});
              const position=()=>({coords:{latitude:p.latitude,longitude:p.longitude,accuracy:30,altitude:null,altitudeAccuracy:null,heading:null,speed:null},timestamp:Date.now()});
              const geo={getCurrentPosition(ok,fail){if(p.locationEnabled)setTimeout(()=>ok(position()),0);else if(fail)setTimeout(()=>fail({code:1,message:'Location disabled'}),0)},watchPosition(ok,fail){this.getCurrentPosition(ok,fail);return 1},clearWatch(){}};
              def(navigator,'geolocation',geo);
            })();"""
            WebViewCompat.addDocumentStartJavaScript(view,script,setOf("*"))
            val proxy=ProxyConfig.Builder().addProxyRule("socks://127.0.0.1:$port").removeImplicitRules().build()
            ProxyController.getInstance().setProxyOverride(proxy,{r->runOnUiThread(r)}){
                address.setOnEditorActionListener{_,action,_->if(action==EditorInfo.IME_ACTION_GO){val url=address.text.toString();val uri=android.net.Uri.parse(url);if(uri.scheme in listOf("http","https"))view.loadUrl(url);true}else false}
                view.loadDataWithBaseURL("https://ai-free-vpn.invalid/","<html><body style='background:#000;color:#00ff41;font:16px monospace;padding:30px'>OpenGodAI FreeVPN<br><br>Isolated browser · ${android.text.TextUtils.htmlEncode(profile.optString("model"))}<br>Enter an HTTPS address above.</body></html>","text/html","UTF-8",null)
            }
            if(android.os.Build.VERSION.SDK_INT>=33)registerReceiver(receiver,IntentFilter(CLOSE),Context.RECEIVER_NOT_EXPORTED) else registerReceiver(receiver,IntentFilter(CLOSE))
            worker.scheduleWithFixedDelay({try{java.net.Socket().use{it.connect(java.net.InetSocketAddress("127.0.0.1",port),500)}}catch(_:Exception){main.post{finish()}}},1,1,java.util.concurrent.TimeUnit.SECONDS)
        } catch(_:Exception){layout.removeAllViews();layout.addView(TextView(this).apply{setTextColor(Color.YELLOW);text="This Android WebView cannot provide an isolated virtual session. Update Android System WebView."})}
    }
    override fun onDestroy(){
        worker.shutdownNow();try{unregisterReceiver(receiver)}catch(_:Exception){}
        web?.apply{stopLoading();clearHistory();clearCache(true);destroy()};web=null
        android.webkit.CookieManager.getInstance().removeAllCookies(null)
        android.webkit.WebStorage.getInstance().deleteAllData()
        super.onDestroy()
    }
    companion object{const val CLOSE="ai.opengod.freevpn.CLOSE_VIRTUAL"}
}
