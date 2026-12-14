package tweakforme.impulse

import org.json.JSONArray
import org.json.JSONObject

/** `major.minor.patch`, as a release tag and `versionName` write it. */
data class Version(val major: Int, val minor: Int, val patch: Int) : Comparable<Version> {
    override fun compareTo(other: Version) = compareValuesBy(this, other, Version::major, Version::minor, Version::patch)

    override fun toString() = "$major.$minor.$patch"

    companion object {
        // No leading zero: the tag must read back as its own name.
        private val FORM = Regex("""(0|[1-9]\d{0,2})\.(0|[1-9]\d{0,2})\.(0|[1-9]\d{0,2})""")

        fun parse(text: String): Version? = FORM.matchEntire(text)?.destructured?.let { (major, minor, patch) ->
            Version(major.toInt(), minor.toInt(), patch.toInt())
        }
    }
}

/** A release to update to: the APK's address and its SHA-256. */
data class Offer(val url: String, val sha256: String)

/** GitHub's answers about the app's releases (`android-v1.2.3` tags), read so that nothing unverified is offered. */
object Releases {
    const val TAG = "android-v"

    /** The versions a matching-refs answer tags above `installed`, newest first. */
    fun newer(refs: String, installed: Version): List<Version> {
        val tags = JSONArray(refs)
        return (0 until tags.length())
            .mapNotNull { tags.optJSONObject(it)?.optString("ref")?.removePrefix("refs/tags/$TAG")?.let(Version::parse) }
            .filter { it > installed }
            .sortedDescending()
    }

    /** A published release's APK of `version`, with a SHA-256 digest and an https address (`insecure`: http too). */
    fun offer(release: String, version: Version, insecure: Boolean = false): Offer? {
        val json = JSONObject(release)
        if (json.optBoolean("draft") || json.optBoolean("prerelease")) return null
        val assets = json.optJSONArray("assets") ?: return null
        val asset = (0 until assets.length()).mapNotNull(assets::optJSONObject).firstOrNull { it.optString("name") == "impulse-android-$version.apk" }
            ?: return null
        val sha256 = asset.optString("digest").takeIf { it.startsWith(SHA256) }?.removePrefix(SHA256)?.lowercase()
            ?.takeIf { it.length == 64 && it.all { char -> char in HEX } } ?: return null
        val url = asset.optString("browser_download_url").takeIf { it.startsWith("https://") || insecure && it.startsWith("http://") }
            ?: return null
        return Offer(url, sha256)
    }

    private const val SHA256 = "sha256:"
    private const val HEX = "0123456789abcdef"
}
