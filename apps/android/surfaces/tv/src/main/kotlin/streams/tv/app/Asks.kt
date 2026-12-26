package streams.tv

import com.google.protobuf.MessageLite
import streams.ports.Shell
import streams.shared.read as sharedRead
import streams.shared.write as sharedWrite

/** The body of a read, or nothing when it did not work. */
suspend fun Shell.read(path: String): ByteArray? = sharedRead(path)

/** A protobuf answer, or nothing when the read or decoding failed. */
suspend fun <T : MessageLite> Shell.read(path: String, parse: (ByteArray) -> T): T? = sharedRead(path, parse)

/** The body of a change, or nothing when it was refused. */
suspend fun Shell.write(method: String, path: String, body: ByteArray): ByteArray? = sharedWrite(method, path, body)
