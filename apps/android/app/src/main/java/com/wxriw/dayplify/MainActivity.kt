package com.wxriw.dayplify

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.SystemBarStyle
import androidx.activity.viewModels
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import com.wxriw.dayplify.ui.Dayplify
import com.wxriw.dayplify.ui.DayViewModel
import com.wxriw.dayplify.ui.theme.dayplifyColors
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    private val vm by viewModels<DayViewModel>()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) vm.receive(intent)
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) { vm.foreground() }
        }
        setContent {
            val dark = isSystemInDarkTheme()
            val colors = dayplifyColors(this, dark, vm.appColors.dynamic)
            MaterialTheme(colorScheme = colors) {
                val snapshot by vm.repo.data.collectAsStateWithLifecycle()
                // Drop drafts, search text, navigation and file pickers together.
                key(snapshot?.profile, snapshot?.owner?.visit) {
                    Dayplify(vm, snapshot) { onImage ->
                        enableEdgeToEdge(
                            statusBarStyle = if (dark || onImage) SystemBarStyle.dark(0) else SystemBarStyle.light(0, 0)
                        )
                    }
                }
            }
        }
    }

    override fun onStop() {
        if (!isChangingConfigurations) vm.microsoft.onBackground()
        super.onStop()
    }

    override fun onResume() {
        super.onResume()
        vm.microsoft.onForeground()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        vm.receive(intent)
    }
}
