package ai.opengod.freevpn

import android.os.Bundle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  @androidx.annotation.Keep private external fun restoreUi()
  override fun onResume() { super.onResume(); restoreUi() }
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    onBackPressedDispatcher.addCallback(this, object : androidx.activity.OnBackPressedCallback(true) {
      override fun handleOnBackPressed() {
        val insets = androidx.core.view.ViewCompat.getRootWindowInsets(window.decorView)
        if (insets?.isVisible(androidx.core.view.WindowInsetsCompat.Type.ime()) == true) {
          androidx.core.view.WindowCompat.getInsetsController(window, window.decorView).hide(androidx.core.view.WindowInsetsCompat.Type.ime())
          return
        }
        fun findWeb(view: android.view.View): android.webkit.WebView? {
          if (view is android.webkit.WebView) return view
          if (view is android.view.ViewGroup) for (i in 0 until view.childCount) findWeb(view.getChildAt(i))?.let { return it }
          return null
        }
        val web = findWeb(window.decorView)
        if (web == null) { moveTaskToBack(true); return }
        web.evaluateJavascript("(()=>{const e=new Event('opengodai-back',{cancelable:true});window.dispatchEvent(e);return e.defaultPrevented;})()") { handled ->
          if (handled != "true") moveTaskToBack(true)
        }
      }
    })
    val content = findViewById<android.view.View>(android.R.id.content)
    androidx.core.view.ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val topTypes = androidx.core.view.WindowInsetsCompat.Type.statusBars() or androidx.core.view.WindowInsetsCompat.Type.displayCutout()
      val safe = insets.getInsets(topTypes)
      view.setPadding(safe.left, safe.top, safe.right, 0)
      androidx.core.view.WindowInsetsCompat.Builder(insets)
        .setInsets(topTypes, androidx.core.graphics.Insets.NONE).build()
    }
    androidx.core.view.ViewCompat.requestApplyInsets(content)
    androidx.core.view.WindowCompat.getInsetsController(window,window.decorView).apply {
      isAppearanceLightStatusBars = false
      isAppearanceLightNavigationBars = false
    }
  }
}
