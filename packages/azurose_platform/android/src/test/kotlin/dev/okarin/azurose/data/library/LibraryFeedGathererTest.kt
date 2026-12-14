package dev.okarin.azurose.data.library

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.azurose_bridge.RootStatusU
import uniffi.azurose_bridge.SafDocumentU

/** WP6.4: feed mapping — walked trees are Complete evidence, failed walks contribute nothing. */
class LibraryFeedGathererTest {

    private fun doc(id: String) = SafDocumentU(
        documentId = id,
        uri = "content://tree/$id",
        mtimeMs = 100L,
        size = 200L,
    )

    @Test
    fun walkedTreesBecomeCompleteRootsWithTheirDocuments() {
        val feed = LibraryFeedGatherer.buildFeed(
            files = listOf("/storage/emulated/0/Music/a.flac"),
            roots = listOf("/storage/emulated/0"),
            trees = listOf(
                SafSource.Tree("primary:Music", listOf(doc("primary:Music/a.flac"))),
                SafSource.Tree("0A1B-2C3D:Tunes", listOf(doc("0A1B-2C3D:Tunes/b.mp3"))),
            ),
        )
        assertEquals(listOf("/storage/emulated/0/Music/a.flac"), feed.files)
        assertEquals(listOf("/storage/emulated/0"), feed.roots.map { it.root })
        assertTrue(feed.roots.all { it.status == RootStatusU.COMPLETE })
        assertEquals(
            listOf("primary:Music", "0A1B-2C3D:Tunes"),
            feed.safRoots.map { it.root },
        )
        assertTrue(feed.safRoots.all { it.status == RootStatusU.COMPLETE })
        assertEquals(
            listOf("primary:Music/a.flac", "0A1B-2C3D:Tunes/b.mp3"),
            feed.safFiles.map { it.documentId },
        )
    }

    @Test
    fun failedWalksContributeNothingSoTheirTracksAreKept() {
        val feed = LibraryFeedGatherer.buildFeed(
            files = emptyList(),
            roots = emptyList(),
            trees = listOf(
                null,
                SafSource.Tree("primary:Music", listOf(doc("primary:Music/a.flac"))),
                null,
            ),
        )
        assertEquals(listOf("primary:Music"), feed.safRoots.map { it.root })
        assertEquals(1, feed.safFiles.size)
    }

    @Test
    fun noSourcesIsAnEmptyFeed() {
        val feed = LibraryFeedGatherer.buildFeed(emptyList(), emptyList(), listOf(null, null))
        assertTrue(feed.files.isEmpty() && feed.roots.isEmpty() && feed.safFiles.isEmpty() && feed.safRoots.isEmpty())
    }
}
