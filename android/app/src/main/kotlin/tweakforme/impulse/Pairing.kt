package tweakforme.impulse

/** A scanned pairing link: the panel's origin and the one-time code the page pairs with. */
data class Pairing(val origin: String, val code: String) {
    companion object {
        // The QR's link: the PC's IPv4 LAN address (`remote::address::lan`), its port, 16 random bytes in hex.
        private val LINK = Regex("""http://(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3}):(\d{1,5})/#([0-9a-f]{32})""")

        /** The scanned text if it is Impulse's link to a private address: it is remote data. */
        fun parse(text: String): Pairing? {
            val parts = LINK.matchEntire(text.trim())?.groupValues?.drop(1) ?: return null
            val ip = parts.take(4).map(String::toInt)
            val port = parts[4].toInt()
            if (ip.any { it > 255 } || port !in 1..65_535 || !private(ip)) return null
            return Pairing("http://${ip.joinToString(".")}:$port", parts[5])
        }

        // The ranges the server listens on (Tailscale's 100.64.0.0/10 too), less loopback: the phone's own is not the PC.
        private fun private(ip: List<Int>) = when (ip[0]) {
            10 -> true
            100 -> ip[1] in 64..127
            172 -> ip[1] in 16..31
            192 -> ip[1] == 168
            169 -> ip[1] == 254
            else -> false
        }
    }
}
