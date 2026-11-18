package ai.opengod.freevpn

import android.os.Bundle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  @androidx.annotation.Keep private external fun restoreUi()
  override fun onResume() { super.onResume(); restoreUi() }
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    androidx.core.view.WindowCompat.getInsetsController(window,window.decorView).apply {
      isAppearanceLightStatusBars = false
      isAppearanceLightNavigationBars = false
    }
  }
}
