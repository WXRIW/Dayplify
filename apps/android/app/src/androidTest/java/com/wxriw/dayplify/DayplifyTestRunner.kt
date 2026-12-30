package com.wxriw.dayplify

import android.app.Application
import android.content.Context
import android.content.Intent
import androidx.core.content.edit
import androidx.test.runner.AndroidJUnitRunner
import com.wxriw.dayplify.data.Repository
import com.wxriw.dayplify.microsoft.MicrosoftUrls
import com.wxriw.dayplify.ui.theme.AppColors
import java.io.File
import java.util.UUID

// All test data lives under a unique cache directory. Tests never bind the
// personal library, save a real credential, post a notice or touch home widgets.
class DeviceTestApp : DayplifyApp() {
    // Exercise native authorization setup without opening a browser or an account.
    @Volatile var browserState: String? = null
    override fun startActivity(intent: Intent) {
        if (intent.action == Intent.ACTION_VIEW && intent.data?.host == "login.microsoftonline.com") {
            browserState = MicrosoftUrls.authorizationState(intent.dataString.orEmpty())
            return
        }
        super.startActivity(intent)
    }

    val colorPreferences by lazy { getSharedPreferences("test-appearance", MODE_PRIVATE) }
    override val appColors by lazy {
        colorPreferences.edit { clear() }
        AppColors(colorPreferences)
    }
    val scratch by lazy { File(cacheDir, "check-" + UUID.randomUUID()) }
    var directory = "ui"
    private val profiles = mutableMapOf<String, Repository>()
    override val repository get() = profiles.getOrPut(directory) {
        Repository(this, File(scratch, directory), systemIntegration = false)
    }
}

class DayplifyTestRunner : AndroidJUnitRunner() {
    override fun newApplication(cl: ClassLoader, className: String, context: Context): Application =
        super.newApplication(cl, DeviceTestApp::class.java.name, context)
}
