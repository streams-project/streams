package streams.shared

import com.google.protobuf.MessageLite
import kotlin.coroutines.resume
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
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

/**
 * Where [read] parses an answer: off the main thread. A test puts it on the thread that answers, because
 * `waitForIdle` knows nothing of another one and would look at the page before the answer reached it.
 */
var parsing: CoroutineDispatcher = Dispatchers.Default

/** A read, parsed off the main thread, or nothing when the read or the parse failed. */
suspend fun <T : MessageLite> Shell.read(path: String, parse: (ByteArray) -> T): T? =
    read(path)?.let { body -> withContext(parsing) { readOrNull { parse(body) } } }

data class HttpReply(val status: Int, val body: ByteArray)

/** A read preserving HTTP status so callers can react to 403 step-up challenges. */
suspend fun Shell.askStatus(path: String): HttpReply = suspendCancellableCoroutine { waiting ->
    ask(path) { status, body -> if (waiting.isActive) waiting.resume(HttpReply(status, body)) }
}

/** A write preserving HTTP status so callers can react to 403 step-up challenges. */
suspend fun Shell.sendStatus(method: String, path: String, body: ByteArray = ByteArray(0)): HttpReply =
    suspendCancellableCoroutine { waiting ->
        send(method, path, body) { status, answer -> if (waiting.isActive) waiting.resume(HttpReply(status, answer)) }
    }

/** The body of a change's answer, or nothing when it was refused. `body` is a message's bytes. */
suspend fun Shell.write(method: String, path: String, body: ByteArray = ByteArray(0)): ByteArray? =
    suspendCancellableCoroutine { waiting ->
        send(method, path, body) { status, answer -> if (waiting.isActive) waiting.resume(good(status, answer)) }
    }
