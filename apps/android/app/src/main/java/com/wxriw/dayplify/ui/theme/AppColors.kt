package com.wxriw.dayplify.ui.theme

import android.content.Context
import android.content.SharedPreferences
import android.os.Build
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.core.content.edit

private const val DYNAMIC_COLORS = "dynamic_colors"
val supportsDynamicColors get() = Build.VERSION.SDK_INT >= 31

// Appearance belongs to this installation, independently of the synced workspace.
class AppColors(private val preferences: SharedPreferences) {
    var dynamic by mutableStateOf(supportsDynamicColors && preferences.getBoolean(DYNAMIC_COLORS, false))
        private set

    fun select(useDynamic: Boolean) {
        if (useDynamic == dynamic || useDynamic && !supportsDynamicColors) return
        preferences.edit { putBoolean(DYNAMIC_COLORS, useDynamic) }
        dynamic = useDynamic
    }
}

fun dayplifyColors(context: Context, dark: Boolean, dynamic: Boolean): ColorScheme {
    if (dynamic && Build.VERSION.SDK_INT >= 31) {
        return if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
    }
    return if (dark) blueDark else blueLight
}

private val todoBlue = Color(0xFF2564CF)
private val blueLight = lightColorScheme(
    primary = todoBlue, onPrimary = Color.White, surfaceTint = todoBlue,
    primaryContainer = Color(0xFFDFEBFF), onPrimaryContainer = Color(0xFF123E88),
    inversePrimary = Color(0xFFA9C7FF),
    secondary = Color(0xFF415E91), onSecondary = Color.White,
    secondaryContainer = Color(0xFFE2ECFF), onSecondaryContainer = Color(0xFF163F7E),
    tertiary = Color(0xFF006780), onTertiary = Color.White,
    tertiaryContainer = Color(0xFFCAEEFF), onTertiaryContainer = Color(0xFF004E62),
    background = Color(0xFFF5F7FC), onBackground = Color(0xFF19243B),
    surface = Color.White, onSurface = Color(0xFF19243B),
    surfaceVariant = Color(0xFFE8EDF7), onSurfaceVariant = Color(0xFF55657C),
    surfaceContainerLowest = Color.White, surfaceContainerLow = Color(0xFFF4F7FC),
    surfaceContainer = Color(0xFFEEF3FC), surfaceContainerHigh = Color(0xFFE8EFFB),
    surfaceContainerHighest = Color(0xFFE1E9F5),
    outline = Color(0xFF727F92), outlineVariant = Color(0xFFD7E0EF),
    inverseSurface = Color(0xFF263348), inverseOnSurface = Color(0xFFF3F6FF)
)

private val blueDark = darkColorScheme(
    primary = Color(0xFFA9C7FF), onPrimary = Color(0xFF002F74), surfaceTint = Color(0xFFA9C7FF),
    primaryContainer = Color(0xFF224886), onPrimaryContainer = Color(0xFFD9E7FF),
    inversePrimary = todoBlue,
    secondary = Color(0xFFB0C8F6), onSecondary = Color(0xFF14315D),
    secondaryContainer = Color(0xFF284577), onSecondaryContainer = Color(0xFFDCE8FF),
    tertiary = Color(0xFF8BD1EB), onTertiary = Color(0xFF003546),
    tertiaryContainer = Color(0xFF004E62), onTertiaryContainer = Color(0xFFCAEEFF),
    background = Color(0xFF10141B), onBackground = Color(0xFFE2E8F2),
    surface = Color(0xFF191D25), onSurface = Color(0xFFE2E8F2),
    surfaceVariant = Color(0xFF3D4658), onSurfaceVariant = Color(0xFFBBC6D9),
    surfaceContainerLowest = Color(0xFF0D1017), surfaceContainerLow = Color(0xFF121720),
    surfaceContainer = Color(0xFF202733), surfaceContainerHigh = Color(0xFF283141),
    surfaceContainerHighest = Color(0xFF323C4C),
    outline = Color(0xFF8996AC), outlineVariant = Color(0xFF404C60),
    inverseSurface = Color(0xFFE2E8F2), inverseOnSurface = Color(0xFF263348)
)
