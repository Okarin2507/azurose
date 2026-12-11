package dev.okarin.azurose.online.ytm

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class YtmLoginHelperTest {
    @Test
    fun browserUserAgentStripsWebViewMarkers() {
        val sample =
            "Mozilla/5.0 (Linux; Android 15; 25053RT47C Build/AQ3A.250101.001; wv) " +
                "AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/131.0.6778.200 Mobile Safari/537.36"
        val expected =
            "Mozilla/5.0 (Linux; Android 15; 25053RT47C Build/AQ3A.250101.001) " +
                "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.6778.200 Mobile Safari/537.36"
        assertEquals(expected, YtmLoginActivity.browserUserAgent(sample))
    }

    @Test
    fun isHttpsNavigableAllowsOnlyHttps() {
        assertTrue(YtmLoginActivity.isHttpsNavigable("https"))
        assertTrue(YtmLoginActivity.isHttpsNavigable("HTTPS"))
        assertFalse(YtmLoginActivity.isHttpsNavigable("http"))
        assertFalse(YtmLoginActivity.isHttpsNavigable("intent"))
        assertFalse(YtmLoginActivity.isHttpsNavigable("market"))
        assertFalse(YtmLoginActivity.isHttpsNavigable("vnd.youtube"))
        assertFalse(YtmLoginActivity.isHttpsNavigable(null))
    }
}
