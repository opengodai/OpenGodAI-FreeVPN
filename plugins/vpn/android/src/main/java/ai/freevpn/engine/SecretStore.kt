package ai.freevpn.engine

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import java.security.MessageDigest
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import org.json.JSONObject

/** Per-install, non-exportable Android Keystore key; only authenticated ciphertext is on disk. */
internal object SecretStore {
    private const val ALIAS = "ai.freevpn.panapi.v1"
    private fun file(context: Context, account: String): java.io.File {
        require(account.length <= 8192)
        val digest = MessageDigest.getInstance("SHA-256").digest(account.toByteArray()).joinToString("") { "%02x".format(it) }
        val directory = java.io.File(context.noBackupFilesDir, "secrets")
        check(directory.isDirectory || directory.mkdirs())
        return java.io.File(directory, digest)
    }
    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply {
            init(KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setRandomizedEncryptionRequired(true).build())
        }.generateKey()
    }
    @Synchronized fun invoke(context: Context, operation: String, account: String, value: String): JSONObject {
        val file = file(context, account)
        when (operation) {
            "exists" -> return JSONObject().put("exists", file.isFile)
            "delete" -> { check(!file.exists() || file.delete()); return JSONObject() }
            "set" -> {
                require(value.isNotBlank() && value.toByteArray().size <= (if (account == "__vpn_session") 18*1024*1024 else 8192) && value.none { it.isISOControl() })
                val cipher = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key()); updateAAD(account.toByteArray()) }
                val encoded = JSONObject().put("iv", Base64.encodeToString(cipher.iv, Base64.NO_WRAP))
                    .put("data", Base64.encodeToString(cipher.doFinal(value.toByteArray()), Base64.NO_WRAP)).toString()
                val atomic = android.util.AtomicFile(file)
                val stream = atomic.startWrite()
                try { stream.write(encoded.toByteArray()); atomic.finishWrite(stream) }
                catch (error: Exception) { atomic.failWrite(stream); throw error }
                return JSONObject()
            }
            "get" -> {
                require(file.length() in 1..(if (account == "__vpn_session") 26*1024*1024 else 32768))
                val encoded = JSONObject(file.readText())
                val cipher = Cipher.getInstance("AES/GCM/NoPadding").apply {
                    init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, Base64.decode(encoded.getString("iv"), Base64.NO_WRAP)))
                    updateAAD(account.toByteArray())
                }
                return JSONObject().put("value", String(cipher.doFinal(Base64.decode(encoded.getString("data"),Base64.NO_WRAP)),Charsets.UTF_8))
            }
            else -> error("Unknown secret operation")
        }
    }
}
