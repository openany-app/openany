package de.openany.app

import android.content.Context
import android.provider.Settings

/**
 * Der Gerätename des Systems (Einstellungen → Über das Telefon →
 * Gerätename) für `systemname.rs`: Hat niemand in openany einen Namen
 * eingetragen, heißt das Gerät so.
 */
object Systemname {
  @Volatile var kontext: Context? = null

  init {
    System.loadLibrary("openany_app_lib")
    anmelden()
  }

  @JvmStatic private external fun anmelden()

  fun bereit() {}

  /** Leer, wenn das System keinen nennt. Manche Hersteller führen ihn unter System statt Global. */
  @JvmStatic fun name(): String {
    val k = kontext ?: return ""
    return try {
      Settings.Global.getString(k.contentResolver, "device_name")?.takeIf { it.isNotBlank() }
        ?: Settings.System.getString(k.contentResolver, "device_name")
        ?: ""
    } catch (e: Exception) {
      ""
    }
  }
}
