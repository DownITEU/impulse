package tweakforme.impulse

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ReleasesTest {
    private val installed = Version(1, 0, 0)
    private val sha = "ab".repeat(32)

    private fun refs(vararg tags: String) = tags.joinToString(",", "[", "]") { """{"ref": "refs/tags/$it"}""" }

    private fun release(name: String = "impulse-android-1.2.0.apk", digest: String = "sha256:$sha", url: String = "https://x/a.apk", pre: Boolean = false) =
        """{"draft": false, "prerelease": $pre, "assets": [{"name": "$name", "digest": "$digest", "browser_download_url": "$url"}]}"""

    @Test
    fun the_tags_above_the_installed_version_come_newest_first() {
        val tags = refs("android-v1.2.0", "android-v1.10.0", "android-v0.9.0", "android-v1.9.9")
        assertEquals(listOf(Version(1, 10, 0), Version(1, 9, 9), Version(1, 2, 0)), Releases.newer(tags, installed))
    }

    @Test
    fun nothing_newer_is_empty() {
        assertEquals(emptyList<Version>(), Releases.newer(refs("android-v1.0.0", "android-v0.9.0"), installed))
        assertEquals(emptyList<Version>(), Releases.newer("[]", installed))
    }

    @Test
    fun a_tag_that_is_not_a_plain_version_is_skipped() {
        val tags = refs("android-v2.0.0-pre", "android-vnext", "v9.0.0", "android-v1.02.0")
        assertEquals(emptyList<Version>(), Releases.newer(tags, installed))
    }

    @Test
    fun the_release_apk_with_its_digest_is_offered() {
        val offer = Releases.offer(release(digest = "sha256:${sha.uppercase()}"), Version(1, 2, 0))
        assertEquals(Offer("https://x/a.apk", sha), offer)
    }

    @Test
    fun nothing_unverified_is_offered() {
        val version = Version(1, 2, 0)
        assertNull(Releases.offer(release(digest = ""), version))
        assertNull(Releases.offer(release(digest = sha), version))
        assertNull(Releases.offer(release(digest = "sha256:abc"), version))
        assertNull(Releases.offer(release(url = "http://x/a.apk"), version))
        assertNull(Releases.offer(release(name = "impulse-android-1.1.0.apk"), version))
        assertNull(Releases.offer(release(pre = true), version))
    }

    @Test
    fun a_debug_feed_may_serve_over_http() {
        assertEquals("http://x/a.apk", Releases.offer(release(url = "http://x/a.apk"), Version(1, 2, 0), insecure = true)?.url)
    }
}
