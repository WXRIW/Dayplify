package com.wxriw.dayplify.ui

import androidx.activity.BackEventCompat
import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch

/** A gesture belongs to the page or window where it started. Only completion can navigate. */
@Stable
internal class BackPreview {
    private val progress = Animatable(0f)
    private var direction by mutableFloatStateOf(1f)
    val visible by derivedStateOf { progress.value > 0f }

    // Read progress in the layer, so dragging does not recompose the list or the editor each frame.
    val pageModifier = Modifier.graphicsLayer {
        val amount = progress.value
        scaleX = 1f - 0.1f * amount
        scaleY = scaleX
        translationX = direction * minOf(size.width * 0.08f, 36.dp.toPx()) * amount
        clip = amount > 0f
        if (clip) shape = RoundedCornerShape(28.dp * amount)
        // Keep foreground text legible while dragging. Crossfade only once the user commits.
        alpha = ((1f - amount) * 4f).coerceAtMost(1f)
    }

    val overlayModifier = Modifier.graphicsLayer {
        val amount = progress.value
        scaleX = 1f - 0.12f * amount
        scaleY = scaleX
        alpha = 1f - amount * amount
    }

    @Composable
    fun Handler(enabled: Boolean = true, blocked: Boolean = false, confirm: Boolean = false, onBack: () -> Unit) {
        val scope = rememberCoroutineScope()
        val current by rememberUpdatedState(this)
        val allowed by rememberUpdatedState(enabled && !blocked)
        val needsConfirmation by rememberUpdatedState(confirm)
        val commit by rememberUpdatedState(onBack)
        PredictiveBackHandler(enabled = enabled) { events ->
            try {
                events.collect { event ->
                    if (current === this && allowed) {
                        direction = if (event.swipeEdge == BackEventCompat.EDGE_RIGHT) -1f else 1f
                        // Reserve the final fade for release. A draft stays in place for confirmation.
                        progress.snapTo(event.progress.coerceIn(0f, 1f) * if (needsConfirmation) 0.3f else 0.75f)
                    }
                }
                // Button and keyboard Back have no progress events.
                if (visible) {
                    val leave = allowed && !needsConfirmation && current === this
                    progress.animateTo(if (leave) 1f else 0f, tween(110))
                }
                if (current === this && allowed) commit()
                progress.snapTo(0f)
            } catch (cancelled: CancellationException) {
                scope.launch { progress.animateTo(0f, tween(160)) }
                throw cancelled
            }
        }
    }
}
