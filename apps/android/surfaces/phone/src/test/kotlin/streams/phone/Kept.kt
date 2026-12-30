package streams.phone

import contract.v1.DownloadCard
import contract.v1.DownloadState
import contract.v1.DownloadView
import contract.v1.DownloadsView
import contract.v1.EpisodeRef
import contract.v1.TransferFile
import contract.v1.TransferState
import streams.ports.Downloads
import streams.ports.Storage
import streams.ports.titleKey

/** A place to keep files that keeps none: a screen only asks it how much room there is. */
internal class Room(private val said: Storage = Storage(1_640_000_000, 32_000_000_000, 128_000_000_000)) : Downloads {
    override fun listen(say: (String, TransferState, Long?) -> Unit) = Unit
    override fun start(key: String, file: TransferFile) = error("a screen never moves a file itself")
    override fun pause(key: String) = error("a screen never moves a file itself")
    override fun remove(key: String) = error("a screen never removes a file itself")
    override fun ready(key: String): String? = null
    override fun storage(): Storage = said
}

/** One line of the list as the core sends it. */
internal fun kept(
    title: String, name: String, state: DownloadState, episode: Pair<Int, Int>? = null, episodeName: String? = null,
    image: String? = null, minutes: Int = 0, bytes: Long = 0, total: Long? = null,
): DownloadView = DownloadView.newBuilder().apply {
    val which = episode?.let { EpisodeRef.newBuilder().setSeason(it.first).setEpisode(it.second).build() }
    key = "u1/p1\n$title\n${which?.season ?: ""}\n${which?.episode ?: ""}"
    this.title = requireNotNull(titleKey(title))
    which?.let(::setEpisode)
    card = DownloadCard.newBuilder().setName(name).apply {
        episodeName?.let(::setEpisodeName); image?.let(::setImage); if (minutes > 0) runtimeMin = minutes
    }.build()
    this.state = state
    this.bytes = bytes
    total?.let(::setTotalBytes)
}.build()

internal fun list(vararg items: DownloadView, wifiOnly: Boolean = true): DownloadsView =
    DownloadsView.newBuilder().addAllItems(items.toList()).setWifiOnly(wifiOnly).build()
