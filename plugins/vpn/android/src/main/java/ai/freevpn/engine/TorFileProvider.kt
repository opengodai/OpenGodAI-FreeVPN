package ai.freevpn.engine

/** Keeps the Tor APK cache scope separate from Tauri's host FileProvider. */
class TorFileProvider : androidx.core.content.FileProvider()
