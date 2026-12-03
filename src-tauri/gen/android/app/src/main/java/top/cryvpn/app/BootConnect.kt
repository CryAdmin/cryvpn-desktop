package top.cryvpn.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.net.VpnService
import android.os.Build

/**
 * «Подключаться при включении»: телефон загрузился — поднимаем туннель с
 * прошлым сервером, как плитка в шторке, без окна приложения.
 *
 * Молча ничего не делаем, если галка снята, согласия на VPN нет (или его
 * забрало другое VPN-приложение) или подключений ещё не было.
 */
class BootConnectReceiver : BroadcastReceiver() {
  companion object {
    private const val PREFS = "cryvpn_boot"
    private const val KEY_ON = "on"

    fun set(context: Context, on: Boolean) {
      context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putBoolean(KEY_ON, on).apply()
    }

    fun enabled(context: Context): Boolean =
      context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(KEY_ON, false)
  }

  override fun onReceive(context: Context, intent: Intent) {
    if (intent.action != Intent.ACTION_BOOT_COMPLETED) return
    val app = context.applicationContext
    if (!enabled(app)) return
    if (VpnService.prepare(app) != null || !CryVpnService.canStartLast(app)) return
    try {
      val start = Intent(app, CryVpnService::class.java).setAction(CryVpnService.ACTION_START_LAST)
      if (Build.VERSION.SDK_INT >= 26) app.startForegroundService(start) else app.startService(start)
    } catch (e: Exception) {
      // Система не дала запустить службу — подключатся вручную.
    }
  }
}
