package com.wxriw.dayplify.ui.tasks

import androidx.compose.ui.geometry.Size
import org.junit.Assert.*
import org.junit.Test

class MyDayBackgroundTest {
    private val photo = Size(1672f, 941f)

    @Test fun lighthouseStaysAboveTheListWithOrWithoutInsets() {
        for (bar in listOf(Size(384f, 164f), Size(384f, 203f), Size(320f, 238f), Size(600f, 164f))) {
            val crop = myDayPhotoBounds(bar, photo, 24f)
            // The roof and foot of the lighthouse in my_day_cape.png.
            val roof = crop.top + crop.height * 430 / photo.height
            val foot = crop.top + crop.height * 600 / photo.height
            assertTrue("Lighthouse out of view at $bar", roof > 0 && foot < bar.height)
            assertEquals(bar.width * .75f, crop.left + crop.width * .75f, .01f)
        }
    }

    @Test fun cropCoversBothCornersAndCentersTheLightInShortWindows() {
        for (width in listOf(320f, 384f, 560f, 840f, 1200f)) {
            val bar = Size(width, 64f)
            val crop = myDayPhotoBounds(bar, photo, 24f)
            assertTrue(crop.left <= .01f && crop.right >= bar.width - .01f)
            assertTrue(crop.top <= .01f && crop.bottom >= bar.height + 24 - .01f)
            assertEquals(photo.width / photo.height, crop.width / crop.height, .001f)
            assertEquals(bar.height / 2, crop.center.y, .01f)
        }
    }
}
