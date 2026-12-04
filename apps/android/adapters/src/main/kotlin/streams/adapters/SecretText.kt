package streams.adapters

import java.util.Base64

/**
 * How a secret's bytes are held in preferences, which hold only text. A value written here carries
 * the marker and its bytes in base64. A value with no marker was written by a build that kept text
 * (the JSON session, the hex device key) and reads back as its UTF-8 bytes, so a device that moves
 * to the protobuf core keeps its session (decision 82). Kept JSON starts with `{` and a device key
 * is hex, so neither can start with the marker.
 */
object SecretText {
    const val MARK = "b64:"

    fun write(value: ByteArray): String = MARK + Base64.getEncoder().encodeToString(value)

    fun read(held: String): ByteArray =
        if (held.startsWith(MARK)) {
            Base64.getDecoder().decode(held.substring(MARK.length))
        } else {
            held.toByteArray()
        }
}
