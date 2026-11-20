package ai.freevpn.engine

import android.content.Context

/** Application-context API: no Activity, UI callback, or exported command is needed. */
object StorageKey {
    private fun account(id: String): String {
        require(id.matches(Regex("[a-f0-9]{64}")))
        return "__configuration_v1_$id"
    }
    @JvmStatic @Synchronized fun load(context: Context, id: String): String? {
        val account = account(id)
        if (!SecretStore.invoke(context, "exists", account, "").getBoolean("exists")) return null
        return SecretStore.invoke(context, "get", account, "").getString("value")
    }
    @JvmStatic @Synchronized fun save(context: Context, id: String, value: String) {
        require(value.toByteArray().size <= 2048)
        SecretStore.invoke(context, "set", account(id), value)
    }
}
