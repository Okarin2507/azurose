package dev.okarin.azurose.data.library

import android.content.Context
import android.media.AudioFormat
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.net.Uri
import android.util.Log
import java.io.File
import java.util.concurrent.CancellationException
import uniffi.azurose_bridge.R128BatchScanner
import uniffi.azurose_bridge.RgTrackMeasureU
import uniffi.azurose_bridge.TrackDetailU

data class ReplayGainScanSummary(
    val scanned: Int,
    val skipped: Int,
    val albums: Int,
)

/**
 * In-process EBU R128 / ITU-R BS.1770-4 ReplayGain 2.0 scanner (`-18.0 LUFS` target).
 *
 * Decodes local files and SAF `content://` tracks through Android's [MediaExtractor] +
 * [MediaCodec] into raw PCM (16-bit, packed 24-bit, 32-bit integer or float), feeds chunks
 * into Rust [R128BatchScanner], and hands each finished album's measures to [applyAlbum] —
 * the engine applies them (tag writes + library cache, ADR 0003 R4); the legacy
 * `applyReplayGainResults` setter that only cached into `library.json` is gone (WP6.4).
 *
 * Blocking (the plugin has no coroutines): run off the main thread, poll [shouldContinue]
 * via the scan entry point's checks between tracks.
 */
class ReplayGainScanner(
    private val context: Context,
    /**
     * Receives one finished batch: its measures plus `albumMode` (WP6.4 review nit) —
     * `true` for a real album (the engine pools album gain), `false` for track-only
     * batches. The caller builds the bridge `RgAlbumJobU` from the pair.
     */
    private val applyAlbum: (measures: List<RgTrackMeasureU>, albumMode: Boolean) -> Unit,
) {
    /**
     * Scans [tracks] grouped by album (so album gain pools loudness across every track of
     * each album) and applies each completed batch incrementally via [applyAlbum].
     * `Unknown Album` tracks are track-only batches of one (core's planner semantics:
     * no pooled album gain, existing album tags untouched).
     */
    fun scanTracks(
        tracks: List<TrackDetailU>,
        shouldContinue: () -> Boolean = { true },
        onProgress: (done: Int, total: Int, currentTrack: String) -> Unit,
    ): ReplayGainScanSummary {
        if (tracks.isEmpty()) return ReplayGainScanSummary(0, 0, 0)
        var done = 0
        var scanned = 0
        var skipped = 0
        var albumsUpdated = 0

        for ((albumMode, albumTracks) in measureBatches(tracks)) {
            if (!shouldContinue()) throw CancellationException("ReplayGain scan cancelled")
            val batch = R128BatchScanner()
            try {
                val measures = ArrayList<RgTrackMeasureU>()
                for (track in albumTracks) {
                    if (!shouldContinue()) throw CancellationException("ReplayGain scan cancelled")
                    onProgress(done, tracks.size, track.title)
                    val failure = decodeIntoScanner(track, batch, shouldContinue)
                    if (failure == null) {
                        scanned++
                    } else {
                        skipped++
                        measures += RgTrackMeasureU(
                            id = track.key,
                            ok = false,
                            error = failure,
                            gainDb = 0f,
                            peak = 0f,
                            integratedLufs = 0f,
                            blockEnergies = emptyList(),
                        )
                    }
                    done++
                }
                val summary = batch.finishAlbum()
                measures += summary.tracks.map { t ->
                    RgTrackMeasureU(
                        id = t.trackId,
                        ok = true,
                        error = null,
                        gainDb = t.gainDb,
                        peak = t.peak,
                        integratedLufs = t.integratedLufs,
                        blockEnergies = t.blockEnergies,
                    )
                }
                if (measures.isNotEmpty()) {
                    applyAlbum(measures, albumMode)
                    albumsUpdated++
                }
            } finally {
                batch.destroy()
            }
        }
        onProgress(done, tracks.size, "")
        return ReplayGainScanSummary(scanned = scanned, skipped = skipped, albums = albumsUpdated)
    }

    /** Returns null on success (the track measured into [batch]), else the skip reason. */
    private fun decodeIntoScanner(
        track: TrackDetailU,
        batch: R128BatchScanner,
        shouldContinue: () -> Boolean,
    ): String? {
        val extractor = MediaExtractor()
        var codec: MediaCodec? = null
        try {
            // MediaCodec has no DSD decoder: a DSF / DFF track would only fail to decode.
            if (isDsdFile(track.filePath)) return "DSD track"
            if (track.playUri.startsWith("content://")) {
                extractor.setDataSource(context, Uri.parse(track.playUri), null)
            } else {
                val file = File(track.filePath)
                if (!file.isFile) return "file not found"
                extractor.setDataSource(file.absolutePath)
            }

            var audioTrackIdx = -1
            var format: MediaFormat? = null
            for (i in 0 until extractor.trackCount) {
                val fmt = extractor.getTrackFormat(i)
                val mime = fmt.getString(MediaFormat.KEY_MIME) ?: continue
                if (mime.startsWith("audio/")) {
                    audioTrackIdx = i
                    format = fmt
                    break
                }
            }
            if (audioTrackIdx < 0 || format == null) return "no audio track"
            val mime = format.getString(MediaFormat.KEY_MIME) ?: return "no audio track"
            extractor.selectTrack(audioTrackIdx)

            codec = MediaCodec.createDecoderByType(mime)
            codec.configure(format, null, null, 0)
            codec.start()

            val info = MediaCodec.BufferInfo()
            var inputDone = false
            var outputDone = false
            var started = false
            var pcmEncoding = AudioFormat.ENCODING_PCM_16BIT
            var sampleRate = format.getInteger(MediaFormat.KEY_SAMPLE_RATE)
            var channels = format.getInteger(MediaFormat.KEY_CHANNEL_COUNT)
            // Accumulate decoded frames into a frame-aligned ~256 KiB buffer to cut per-frame JNI calls (~32-64x).
            var pcmBuf = ByteArray(alignedBatchBytes(pcmEncoding, channels))
            var pcmLen = 0

            fun flushPcm() {
                if (pcmLen == 0) return
                val payload = if (pcmLen == pcmBuf.size) pcmBuf else pcmBuf.copyOf(pcmLen)
                when (pcmEncoding) {
                    AudioFormat.ENCODING_PCM_FLOAT -> batch.feedF32le(payload)
                    ENCODING_PCM_24BIT_PACKED -> batch.feedS24le(payload)
                    ENCODING_PCM_32BIT -> batch.feedS32le(payload)
                    else -> batch.feedS16le(payload)
                }
                pcmLen = 0
            }

            while (!outputDone) {
                if (!shouldContinue()) throw CancellationException("ReplayGain scan cancelled")
                if (!inputDone) {
                    val inIdx = codec.dequeueInputBuffer(TIMEOUT_US)
                    if (inIdx >= 0) {
                        val inBuf = codec.getInputBuffer(inIdx)
                        if (inBuf != null) {
                            val read = extractor.readSampleData(inBuf, 0)
                            if (read < 0) {
                                codec.queueInputBuffer(inIdx, 0, 0, 0L, MediaCodec.BUFFER_FLAG_END_OF_STREAM)
                                inputDone = true
                            } else {
                                val pts = extractor.sampleTime.coerceAtLeast(0L)
                                codec.queueInputBuffer(inIdx, 0, read, pts, 0)
                                extractor.advance()
                            }
                        }
                    }
                }

                val outIdx = codec.dequeueOutputBuffer(info, TIMEOUT_US)
                when {
                    outIdx == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> {
                        // Flush samples decoded under the previous format before switching encoding.
                        flushPcm()
                        val outFmt = codec.outputFormat
                        if (outFmt.containsKey(MediaFormat.KEY_SAMPLE_RATE)) {
                            sampleRate = outFmt.getInteger(MediaFormat.KEY_SAMPLE_RATE)
                        }
                        if (outFmt.containsKey(MediaFormat.KEY_CHANNEL_COUNT)) {
                            channels = outFmt.getInteger(MediaFormat.KEY_CHANNEL_COUNT)
                        }
                        pcmEncoding = if (outFmt.containsKey(MediaFormat.KEY_PCM_ENCODING)) {
                            outFmt.getInteger(MediaFormat.KEY_PCM_ENCODING)
                        } else {
                            AudioFormat.ENCODING_PCM_16BIT
                        }
                        // Fed as anything else, the samples would be misread: skip the track instead.
                        if (!isSupportedPcmEncoding(pcmEncoding)) {
                            Log.w(TAG, "R128 skipped '${track.title}': unsupported PCM encoding $pcmEncoding")
                            return "unsupported PCM encoding"
                        }
                        val nextSize = alignedBatchBytes(pcmEncoding, channels)
                        if (pcmBuf.size != nextSize) {
                            pcmBuf = ByteArray(nextSize)
                        }
                    }
                    outIdx >= 0 -> {
                        val outBuf = codec.getOutputBuffer(outIdx)
                        if (outBuf != null && info.size > 0) {
                            if (!started) {
                                batch.beginTrack(
                                    trackId = track.key,
                                    sampleRate = sampleRate.coerceAtLeast(8_000).toUInt(),
                                    channels = channels.coerceIn(1, 8).toUByte(),
                                )
                                started = true
                            }
                            outBuf.position(info.offset)
                            outBuf.limit(info.offset + info.size)
                            var remaining = info.size
                            while (remaining > 0) {
                                val space = pcmBuf.size - pcmLen
                                val take = minOf(remaining, space)
                                outBuf.get(pcmBuf, pcmLen, take)
                                pcmLen += take
                                remaining -= take
                                if (pcmLen == pcmBuf.size) {
                                    flushPcm()
                                }
                            }
                        }
                        codec.releaseOutputBuffer(outIdx, false)
                        if ((info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) {
                            outputDone = true
                        }
                    }
                }
            }

            flushPcm()
            if (!started) return "no audio decoded"
            val res = batch.finishTrack() ?: return "no loudness measured"
            Log.i(
                TAG,
                "R128 '${track.title}': ${String.format("%.2f", res.integratedLufs)} LUFS -> " +
                    "gain=${String.format("%+.2f", res.gainDb)} dB, peak=${String.format("%.4f", res.peak)}",
            )
            return null
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            Log.w(TAG, "R128 decode failed for '${track.title}' (${track.filePath}): ${e.message}")
            return e.message ?: "decode failed"
        } finally {
            runCatching { codec?.stop() }
            runCatching { codec?.release() }
            runCatching { extractor.release() }
        }
    }

    internal companion object {
        const val TAG = "AzuroseR128"
        const val TIMEOUT_US = 10_000L
        const val PCM_BATCH_BYTES = 256 * 1024

        // `AudioFormat.ENCODING_PCM_24BIT_PACKED` / `ENCODING_PCM_32BIT` (API 31; minSdk is 28):
        // decoders of hi-res FLAC/WAV may output them on Android 12+.
        const val ENCODING_PCM_24BIT_PACKED = 21
        const val ENCODING_PCM_32BIT = 22

        /** MediaCodec cannot decode DSF/DFF, so the R128 scan skips them up front. */
        internal fun isDsdFile(filePath: String): Boolean {
            val ext = filePath.substringAfterLast('/').substringAfterLast('.', "").lowercase()
            return ext == "dsf" || ext == "dff"
        }

        /** Bytes per single PCM sample for the encodings the Rust analyzer accepts. */
        internal fun bytesPerSample(encoding: Int): Int = when (encoding) {
            AudioFormat.ENCODING_PCM_FLOAT, ENCODING_PCM_32BIT -> 4
            ENCODING_PCM_24BIT_PACKED -> 3
            else -> 2
        }

        /** Largest buffer size `<= maxBytes` divisible by one multi-channel PCM frame. */
        internal fun alignedBatchBytes(
            encoding: Int,
            channels: Int,
            maxBytes: Int = PCM_BATCH_BYTES,
        ): Int {
            val frameBytes = bytesPerSample(encoding) * channels.coerceIn(1, 8)
            return (maxBytes / frameBytes) * frameBytes
        }

        /** The PCM encodings the Rust analyzer accepts, verbatim from the decode loop. */
        internal fun isSupportedPcmEncoding(encoding: Int): Boolean = encoding in SUPPORTED_PCM_ENCODINGS

        /** Album groups in first-seen order (album pooling needs every track together). */
        internal fun groupByAlbum(tracks: List<TrackDetailU>): List<List<TrackDetailU>> =
            tracks.groupBy { it.album }.values.toList()

        /** Core's unknown-album name (`azurose_core::models::UNKNOWN_ALBUM`). */
        internal const val UNKNOWN_ALBUM = "Unknown Album"

        /**
         * Measure batches as `(albumMode, tracks)`: one pooled batch per real album,
         * one single-track batch per `Unknown Album` track (track-only apply mode).
         */
        internal fun measureBatches(tracks: List<TrackDetailU>): List<Pair<Boolean, List<TrackDetailU>>> =
            groupByAlbum(tracks).flatMap { group ->
                if (group.first().album == UNKNOWN_ALBUM) {
                    group.map { false to listOf(it) }
                } else {
                    listOf(true to group)
                }
            }

        val SUPPORTED_PCM_ENCODINGS = setOf(
            AudioFormat.ENCODING_PCM_16BIT,
            AudioFormat.ENCODING_PCM_FLOAT,
            ENCODING_PCM_24BIT_PACKED,
            ENCODING_PCM_32BIT,
        )
    }
}
