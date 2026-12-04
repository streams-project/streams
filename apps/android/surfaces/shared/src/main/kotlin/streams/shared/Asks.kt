package streams.shared

import com.google.protobuf.MessageLite
import kotlin.coroutines.resume
import kotlinx.coroutines.suspendCancellableCoroutine
import streams.ports.Shell
import streams.ports.readOrNull

private fun good(status: Int, body: ByteArray) = if (status in 200..299) body else null

/**
 * The body of a read, or nothing when it did not work. It is on the core's wire, protobuf
 * (decision 82): read it with the generated class's `parseFrom`, or use [read] with a parser.
 */
suspend fun Shell.read(path: String): ByteArray? = suspendCancellableCoroutine { waiting ->
    ask(path) { status, body -> if (waiting.isActive) waiting.resume(good(status, body)) }
}

/** A read, as the message `parse` makes of it, or nothing when the read or the parse failed. */
suspend fun <T : MessageLite> Shell.read(path: String, parse: (ByteArray) -> T): T? =
    read(path)?.let { body -> readOrNull { parse(body) } }

/** The body of a change's answer, or nothing when it was refused. `body` is a message's bytes. */
suspend fun Shell.write(method: String, path: String, body: ByteArray = ByteArray(0)): ByteArray? =
    suspendCancellableCoroutine { waiting ->
        send(method, path, body) { status, answer -> if (waiting.isActive) waiting.resume(good(status, answer)) }
    }
