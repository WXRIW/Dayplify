package com.wxriw.dayplify.ui.tasks

import com.wxriw.dayplify.data.Item
import com.wxriw.dayplify.data.text
import java.io.Serializable

// Keep the text and the field revision it was based on together across rotation.
internal data class TextDraft(val text: String, val revision: String?) : Serializable

internal fun Item.editText(field: String, draft: TextDraft?, text: String): TextDraft? {
    val current = fields.optString(field)
    return when {
        text == current -> null
        draft == null || draft.text == current -> TextDraft(text, heads.text(field))
        else -> draft.copy(text = text)
    }
}
