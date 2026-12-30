package com.wxriw.dayplify

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import com.wxriw.dayplify.microsoft.MicrosoftSignIn

class MicrosoftRedirectActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val url = intent.takeIf { it.action == Intent.ACTION_VIEW }?.dataString
        intent = Intent()
        if (url != null && MicrosoftSignIn.receive(url)) {
            // Bring the existing workspace forward with no link, extras or action.
            startActivity(Intent(this, MainActivity::class.java).addFlags(
                Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP))
        }
        finish()
    }
}
