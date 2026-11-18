package ai.freevpn.engine

/** Own portrait-capable scanner; CaptureManager handles Android runtime camera permission. */
class QrCaptureActivity : com.journeyapps.barcodescanner.CaptureActivity() {
    override fun initializeContent(): com.journeyapps.barcodescanner.DecoratedBarcodeView {
        return super.initializeContent().apply {
            // Keep the complete sensor image visible in portrait instead of zoom-cropping it.
            barcodeView.previewScalingStrategy = com.journeyapps.barcodescanner.camera.FitCenterStrategy()
        }
    }
}
