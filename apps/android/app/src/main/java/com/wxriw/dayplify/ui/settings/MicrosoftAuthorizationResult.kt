package com.wxriw.dayplify.ui.settings

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.wxriw.dayplify.microsoft.ImportStep
import com.wxriw.dayplify.microsoft.MicrosoftPage
import com.wxriw.dayplify.R
import com.wxriw.dayplify.ui.BackPreview

@Composable
internal fun MicrosoftAuthorizationResult(page: MicrosoftPage, onClose: () -> Unit, onAction: () -> Unit) {
    val granted = page.step == ImportStep.Authorized
    val dark = isSystemInDarkTheme()
    val background = if (dark) Color(0xFF18191C) else Color.White
    val text = if (dark) Color(0xFFF2F3F6) else Color(0xFF202329)
    val secondary = if (dark) Color(0xFFB4B9C2) else Color(0xFF5B6270)
    val detail = when {
        !granted -> page.error ?: stringResource(R.string.microsoft_sign_in_failed)
        page.lists.isEmpty() -> stringResource(R.string.microsoft_empty)
        else -> stringResource(R.string.microsoft_access_detail)
    }

    Dialog(onDismissRequest = onClose, properties = DialogProperties(
        usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        val back = remember { BackPreview() }
        back.Handler(onBack = onClose)
        BoxWithConstraints(back.pageModifier.fillMaxSize().background(background).safeDrawingPadding()) {
            val compact = maxWidth <= 520.dp || maxHeight <= 480.dp
            Column(Modifier.fillMaxSize()) {
                Row(Modifier.fillMaxWidth().padding(start = if (compact) 20.dp else 30.dp,
                    end = if (compact) 8.dp else 18.dp, top = if (compact) 6.dp else 14.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    Image(painterResource(R.drawable.icon_foreground), null, Modifier.size(27.dp))
                    Text(stringResource(R.string.app_name), Modifier.weight(1f).padding(start = 7.dp),
                        color = text, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
                    IconButton(onClick = onClose) {
                        Icon(Icons.Outlined.Close, stringResource(R.string.microsoft_close), tint = secondary)
                    }
                }
                Column(Modifier.fillMaxWidth().weight(1f).verticalScroll(rememberScrollState())
                    .padding(horizontal = 24.dp).padding(top = 24.dp, bottom = 72.dp),
                    horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                    AuthorizationMark(granted, dark)
                    Spacer(Modifier.height(18.dp))
                    Text(stringResource(if (granted) R.string.microsoft_access_granted else R.string.microsoft_incomplete),
                        Modifier.semantics { heading() }, color = text, textAlign = TextAlign.Center,
                        fontSize = if (compact) 26.sp else 30.sp, lineHeight = if (compact) 35.sp else 40.sp,
                        fontWeight = FontWeight.SemiBold)
                    Spacer(Modifier.height(8.dp))
                    Text(detail, Modifier.widthIn(max = 512.dp), color = secondary, textAlign = TextAlign.Center,
                        fontSize = 16.sp, lineHeight = 25.sp)
                    Spacer(Modifier.height(28.dp))
                    Button(onClick = onAction, modifier = Modifier.widthIn(min = 132.dp).heightIn(min = 44.dp),
                        shape = RoundedCornerShape(8.dp), elevation = null, contentPadding = PaddingValues(24.dp, 8.dp),
                        colors = ButtonDefaults.buttonColors(containerColor = Color(0xFF285FDC), contentColor = Color.White)) {
                        Text(stringResource(if (page.canChooseLists) R.string.microsoft_choose_action
                            else R.string.microsoft_sign_in_again), textAlign = TextAlign.Center, fontSize = 15.sp)
                    }
                }
            }
        }
    }
}

@Composable
private fun AuthorizationMark(granted: Boolean, dark: Boolean) {
    val color = when {
        granted -> if (dark) Color(0xFF84AFFF) else Color(0xFF2862DC)
        else -> if (dark) Color(0xFFFFC06B) else Color(0xFFAD6200)
    }
    // Same 52-unit drawing as the Windows browser callback.
    Canvas(Modifier.size(52.dp)) {
        val unit = size.minDimension / 52f
        val stroke = 3 * unit
        fun point(x: Int, y: Int) = Offset(x * unit, y * unit)
        drawCircle(color, 22 * unit, style = Stroke(stroke))
        if (granted) {
            drawLine(color, point(16, 26), point(23, 33), stroke, StrokeCap.Round)
            drawLine(color, point(23, 33), point(37, 18), stroke, StrokeCap.Round)
        } else {
            drawLine(color, point(26, 15), point(26, 28), stroke, StrokeCap.Round)
            drawCircle(color, stroke / 2, point(26, 36))
        }
    }
}
