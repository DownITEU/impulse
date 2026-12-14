package tweakforme.impulse

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageInstaller
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.widget.Toast
import androidx.core.content.ContextCompat
import androidx.core.content.IntentCompat
import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.security.DigestInputStream
import java.security.MessageDigest
import kotlin.concurrent.thread

/**
 * The app's own update: looked for once a process, installed only on the user's tap, confirmed by Android. It lives with the
 * process, so an activity remade meanwhile finds it as it was.
 */
object Updater {
    var offer: Offer? = null
        private set
    var busy = false
        private set

    /** Closed until the next start. */
    var closed = false
        private set

    /** Android's confirmation, kept for the activity in front: a start from the background is refused. */
    var confirm: Intent? = null

    private var checked = false
    private var listening = false
    private var listener: (() -> Unit)? = null
    private val main = Handler(Looper.getMainLooper())

    /** The activity's redraw, while it is started. */
    fun watch(listener: () -> Unit) {
        this.listener = listener
    }

    /** A stopping activity lets go of its own redraw only: a newer one may have taken the place. */
    fun unwatch(listener: () -> Unit) {
        if (this.listener === listener) this.listener = null
    }

    fun check() {
        if (checked) return
        checked = true
        thread(name = "update-check") {
            val found = runCatching { find() }.onFailure { Log.w(LOG, "update check: $it") }.getOrNull()
            main.post {
                offer = found
                changed()
            }
        }
    }

    fun close() {
        closed = true
        changed()
    }

    /** Downloads the offer into an install session, checked against its digest; Android then asks the user. */
    fun install(context: Context) {
        val offer = offer?.takeIf { !busy } ?: return
        val app = context.applicationContext
        if (!listening) {
            ContextCompat.registerReceiver(app, Status, IntentFilter(STATUS), ContextCompat.RECEIVER_NOT_EXPORTED)
            listening = true
        }
        busy = true
        changed()
        thread(name = "update") {
            runCatching { stage(app, offer) }.onFailure {
                Log.w(LOG, "update: $it")
                main.post { failed(app) }
            }
        }
    }

    private fun find(): Offer? {
        val installed = Version.parse(BuildConfig.VERSION_NAME) ?: return null
        val versions = Releases.newer(text("${BuildConfig.FEED}/git/matching-refs/tags/${Releases.TAG}"), installed)
        // The newest tag's release may still be building: an older published one is offered meanwhile.
        return versions.take(3).firstNotNullOfOrNull { version ->
            runCatching { Releases.offer(text("${BuildConfig.FEED}/releases/tags/${Releases.TAG}$version"), version, insecure = BuildConfig.DEBUG) }
                .getOrNull()
        }
    }

    private fun stage(app: Context, offer: Offer) {
        val installer = app.packageManager.packageInstaller
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply { setAppPackageName(app.packageName) }
        val id = installer.createSession(params)
        try {
            installer.openSession(id).use { session ->
                val digest = MessageDigest.getInstance("SHA-256")
                open(offer.url) { connection ->
                    session.openWrite("impulse.apk", 0, connection.contentLengthLong).use { out ->
                        DigestInputStream(connection.inputStream, digest).use { it.copyTo(out) }
                        session.fsync(out)
                    }
                }
                check(digest.digest().joinToString("") { "%02x".format(it) } == offer.sha256) { "the download is not the release's file" }
                // Before 12 a PendingIntent is mutable as it is; the installer adds its status to it.
                val mutable = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0
                val status = Intent(STATUS).setPackage(app.packageName)
                session.commit(PendingIntent.getBroadcast(app, id, status, mutable or PendingIntent.FLAG_UPDATE_CURRENT).intentSender)
            }
        } catch (error: Exception) {
            installer.abandonSession(id)
            throw error
        }
    }

    private object Status : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            when (intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
                PackageInstaller.STATUS_PENDING_USER_ACTION -> confirm = IntentCompat.getParcelableExtra(intent, Intent.EXTRA_INTENT, Intent::class.java)
                // Android replaces the app and ends this process.
                PackageInstaller.STATUS_SUCCESS -> return
                // The user said no: the bar is back as it was.
                PackageInstaller.STATUS_FAILURE_ABORTED -> busy = false
                else -> return failed(context)
            }
            changed()
        }
    }

    fun failed(context: Context) {
        busy = false
        Toast.makeText(context, R.string.android_app_update_failed, Toast.LENGTH_LONG).show()
        changed()
    }

    private fun changed() = listener?.invoke()

    private fun <T> open(url: String, read: (HttpURLConnection) -> T): T {
        val connection = URL(url).openConnection() as HttpURLConnection
        try {
            connection.connectTimeout = TIMEOUT
            connection.readTimeout = TIMEOUT
            connection.setRequestProperty("Accept", "application/vnd.github+json")
            check(connection.responseCode == HttpURLConnection.HTTP_OK) { "$url answered ${connection.responseCode}" }
            return read(connection)
        } finally {
            connection.disconnect()
        }
    }

    // GitHub's answers about one tag are small: a longer one is not read whole.
    private fun text(url: String) = open(url) { connection ->
        val out = ByteArrayOutputStream()
        connection.inputStream.use { input ->
            val buffer = ByteArray(8192)
            while (true) {
                val read = input.read(buffer)
                if (read < 0) break
                out.write(buffer, 0, read)
                check(out.size() <= MAX_TEXT) { "$url answered more than $MAX_TEXT bytes" }
            }
        }
        out.toString(Charsets.UTF_8.name())
    }

    private const val LOG = "Impulse"
    private const val STATUS = "tweakforme.impulse.UPDATE_STATUS"
    private const val TIMEOUT = 15_000
    private const val MAX_TEXT = 1 shl 20
}
