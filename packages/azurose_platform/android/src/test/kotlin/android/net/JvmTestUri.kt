package android.net

import android.os.Parcel

/**
 * Minimal [Uri] implementation for pure JVM unit tests where `Uri.parse` is stubbed by Android's
 * test runner (`isReturnDefaultValues = true`) and `Uri()` is package-private.
 */
internal class JvmTestUri(private val raw: String) : Uri() {
    override fun toString(): String = raw
    override fun isHierarchical(): Boolean = true
    override fun isRelative(): Boolean = false
    override fun getScheme(): String = raw.substringBefore("://")
    override fun getSchemeSpecificPart(): String = raw.substringAfter(':')
    override fun getEncodedSchemeSpecificPart(): String = getSchemeSpecificPart()
    override fun getAuthority(): String = raw.substringAfter("://").substringBefore('/')
    override fun getEncodedAuthority(): String = getAuthority()
    override fun getUserInfo(): String? = null
    override fun getEncodedUserInfo(): String? = null
    override fun getHost(): String = getAuthority().substringBefore(':')
    override fun getPort(): Int = getAuthority().substringAfter(':', "-1").toInt()
    override fun getPath(): String = "/" + raw.substringAfter("://").substringAfter('/', "")
    override fun getEncodedPath(): String = getPath()
    override fun getQuery(): String? = null
    override fun getEncodedQuery(): String? = null
    override fun getFragment(): String? = null
    override fun getEncodedFragment(): String? = null
    override fun getPathSegments(): MutableList<String> = mutableListOf()
    override fun getLastPathSegment(): String? = null
    override fun buildUpon(): Builder = throw UnsupportedOperationException()
    override fun describeContents(): Int = 0
    override fun writeToParcel(dest: Parcel, flags: Int) = Unit
}
