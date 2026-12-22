---
paths:
  - "android/**"
  - ".github/workflows/android.yml"
---

# android

The Android app (`tweakforme.impulse`): a WebView on the remote panel the PC serves, plus what plain HTTP cannot do: a QR scanner, the screen kept on during a run, haptics. Kotlin on Views, one activity, no Compose.

## Invariants
- The page pairs itself and keeps the cookie, which the app never reads. A scanned code only passes through to the page in the URL fragment: never kept or logged. The app remembers the PC's origin only. `CookieManager.flush()` on pause.
- One origin: other links open in the browser. The bridge `impulseShell` reaches that origin alone (`addWebMessageListener`, never `addJavascriptInterface`) and is set again when the origin changes.
- A scanned text is remote data: only `http://<private or Tailscale IPv4>:<port>/#<32 hex>` passes (`PairingTest`).
- Texts are `android-*` ids in `locales/en.ftl`; `res/values*/strings.xml` is made from them (`IMPULSE_BLESS=1 cargo test -p checks android`) and committed, so the build needs no Rust. Lint (warnings are errors) finds literal captions.
- The keystore is made once and kept (secrets `ANDROID_KEYSTORE*`, `ANDROID_KEY_*`): another one cannot update an installed APK.
- Nothing unverified is installed: an update is offered only for a published `android-v` release whose `impulse-android-<version>.apk` has a SHA-256 digest and an https address, and the download streams into the install session through that hash; a mismatch abandons the session.

## Traps
- zxing-android-embedded predates edge to edge: the scan launches our `Scanner`, never its `CaptureActivity`.
- `onPageCommitVisible` follows a failed load too (Chromium's error page): `Panel` drops it.
- On Android 17 `ACCESS_LOCAL_NETWORK` is asked before a scan or a load: an activity remade under a prompt would lose a scanned code.
- JDK 17+ for Gradle 9: a local build sets `JAVA_HOME` per process. `ANDROID_HOME` names the SDK; no `local.properties` is kept.
- The emulator's Android 17 image drew WebView pages without text (2026-12); the Android 16 one does not.
- A started activity is refused from the background: the installer's confirmation waits in `Updater` for the activity in front. `MainActivity.recreate()` after a renderer death would lose anything the activity held.
- Two debug builds update each other (same debug key): `-PappVersion=0.0.1 -PupdateFeed=http://10.0.2.2:8000` against a local copy of the two API answers and the APK. A release APK never updates a debug one.

## Decisions
- minSdk 26; WebView 111 or later (Tailwind 4), else the update screen.
- The WebView's User-Agent ends with `ImpulseApp`: the PC names a device paired through the app by it.
- An `android-v1.2.3` tag builds the signed APK (versionCode 1002003, each part under 1000) onto a release that is not latest, which Obtainium follows by the tag.
- The app updates itself only on the user's tap, through a PackageInstaller session; Android confirms each. It reads the `android-v` tags (`git/matching-refs`), never the release list: desktop releases would push its own off the first page.
