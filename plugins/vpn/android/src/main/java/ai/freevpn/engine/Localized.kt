package ai.freevpn.engine

import android.content.Context
import org.json.JSONArray

/** The native picker and VPN notification use the same nine-column catalog as Rust UI. */
internal object Localized {
    private val locales=listOf("zh-CN","zh-TW","en","fr","de","nl","es","vi","ko")
    @Volatile private var catalog:Map<String,List<String>>?=null
    @Volatile private var processLanguage:String?=null
    fun setProcessLanguage(language:String){require(language in locales);processLanguage=language}
    fun set(context:Context,language:String){require(language in locales);context.getSharedPreferences("language",Context.MODE_PRIVATE).edit().putString("language",language).apply()}
    fun text(context:Context,source:String):String{
        if(catalog==null)synchronized(this){if(catalog==null){
            val rows=JSONArray(context.assets.open("i18n.json").bufferedReader().use{it.readText()})
            catalog=(0 until rows.length()).associate{index->val row=rows.getJSONArray(index);row.getString(0) to (0 until row.length()).map{row.getString(it)}}
        }}
        val language=processLanguage?:context.getSharedPreferences("language",Context.MODE_PRIVATE).getString("language","zh-CN")
        val column=locales.indexOf(language).coerceAtLeast(0)
        return catalog?.get(source)?.get(column)?:source
    }
}
