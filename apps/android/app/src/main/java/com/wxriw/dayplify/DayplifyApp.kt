package com.wxriw.dayplify

import android.app.Application
import android.content.Context
import com.wxriw.dayplify.data.Repository
import com.wxriw.dayplify.ui.theme.AppColors

open class DayplifyApp : Application() {
    open val repository by lazy { Repository(this) }
    open val appColors by lazy { AppColors(getSharedPreferences("appearance", MODE_PRIVATE)) }
}

val Context.repository get() = (applicationContext as DayplifyApp).repository
val Context.appColors get() = (applicationContext as DayplifyApp).appColors
