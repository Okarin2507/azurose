package dev.okarin.azurose.data.library

import org.junit.Assert.assertEquals
import org.junit.Test

/** WP6.4: volume roots are the "missing" evidence for MediaStore tracks — pin the cutting. */
class MediaStoreSourceTest {

    @Test
    fun rootsAreCutAtTheAndroidSegment() {
        assertEquals(
            listOf("/storage/emulated/0", "/storage/1234-ABCD"),
            MediaStoreSource.volumeRootsFromPaths(
                listOf(
                    "/storage/emulated/0/Android/data/dev.okarin.azurose/files",
                    "/storage/1234-ABCD/Android/data/dev.okarin.azurose/files",
                ),
            ),
        )
    }

    @Test
    fun nullsForeignPathsAndDuplicatesCollapse() {
        assertEquals(
            listOf("/storage/emulated/0"),
            MediaStoreSource.volumeRootsFromPaths(
                listOf(
                    null,
                    "/storage/emulated/0/Android/data/a/files",
                    "/storage/emulated/0/Android/data/b/files",
                    "/data/user/0/dev.okarin.azurose/files",
                    "relative/path",
                ),
            ),
        )
    }

    @Test
    fun emptyInputIsEmpty() {
        assertEquals(emptyList<String>(), MediaStoreSource.volumeRootsFromPaths(emptyList()))
        assertEquals(emptyList<String>(), MediaStoreSource.volumeRootsFromPaths(listOf(null, null)))
    }
}
