package ai.opengod.freevpn

import android.os.Bundle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  @androidx.annotation.Keep private external fun restoreUi()
  override fun onResume() { super.onResume(); restoreUi() }
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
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
