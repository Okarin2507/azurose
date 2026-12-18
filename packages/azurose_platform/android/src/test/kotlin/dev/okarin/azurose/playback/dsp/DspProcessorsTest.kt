package dev.okarin.azurose.playback.dsp

import androidx.media3.common.C
import androidx.media3.common.audio.AudioProcessor
import androidx.media3.common.audio.AudioProcessor.AudioFormat
import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.azurose_bridge.PeqBandU
import uniffi.azurose_bridge.PeqFilterTypeU

/** JVM tests for the two AudioProcessors (pure ByteBuffer plumbing, no Android runtime). */
class DspProcessorsTest {

    private fun pcm16Format() = AudioFormat(48_000, 2, C.ENCODING_PCM_16BIT)

    private fun pcm16Buffer(vararg samples: Short): ByteBuffer =
        ByteBuffer.allocate(samples.size * 2).order(ByteOrder.LITTLE_ENDIAN).apply {
            samples.forEach { putShort(it) }
            flip()
        }

    private fun readPcm16(buffer: ByteBuffer): ShortArray {
        val out = ShortArray(buffer.remaining() / 2)
        val view = buffer.duplicate().order(ByteOrder.LITTLE_ENDIAN)
        view.asShortBuffer().get(out)
        return out
    }

    @Test
    fun replayGainDoublesWithClampingAtUnityBoost() {
        val processor = ReplayGainAudioProcessor()
        processor.configure(pcm16Format())
        processor.flush(AudioProcessor.StreamMetadata.DEFAULT) // sink pipeline: flush arms inputAudioFormat
        processor.gain = 2f
        processor.queueInput(pcm16Buffer(1000, -1000, 20_000, 0))
        val out = readPcm16(processor.output)
        assertArrayEquals(shortArrayOf(2000, -2000, 32767, 0), out)
    }

    @Test
    fun replayGainUnityIsPassthrough() {
        val processor = ReplayGainAudioProcessor()
        processor.configure(pcm16Format())
        processor.flush(AudioProcessor.StreamMetadata.DEFAULT) // sink pipeline: flush arms inputAudioFormat
        processor.gain = 1f
        val input = shortArrayOf(1234, -5678, 30000, -30000)
        processor.queueInput(pcm16Buffer(*input))
        assertArrayEquals(input, readPcm16(processor.output))
    }

    @Test
    fun replayGainNonFiniteOrNonPositiveGainIsUnity() {
        val processor = ReplayGainAudioProcessor()
        processor.gain = Float.NaN
        assertEquals(1f, processor.gain)
        processor.gain = 0f
        assertEquals(1f, processor.gain)
        processor.gain = -3f
        assertEquals(1f, processor.gain)
    }

    @Test
    fun parametricEqDisabledIsPassthrough() {
        val processor = ParametricEqAudioProcessor()
        processor.setConfig(PeqConfig(enabled = false))
        processor.configure(pcm16Format())
        processor.flush(AudioProcessor.StreamMetadata.DEFAULT) // sink pipeline: flush arms inputAudioFormat
        val input = shortArrayOf(1000, -1000, 5000, -5000, 0, 0)
        processor.queueInput(pcm16Buffer(*input))
        assertArrayEquals(input, readPcm16(processor.output))
    }

    @Test
    fun parametricEqEnabledBandChangesSignalButStaysFinite() {
        val processor = ParametricEqAudioProcessor()
        processor.setConfig(
            PeqConfig(
                enabled = true,
                effectivePreampDb = 0.0,
                bands = listOf(
                    PeqBandU(
                        enabled = true,
                        filterType = PeqFilterTypeU.PK,
                        freq = 1000.0,
                        gain = 6.0,
                        q = 1.0,
                    ),
                ),
            ),
        )
        processor.configure(pcm16Format())
        processor.flush(AudioProcessor.StreamMetadata.DEFAULT) // sink pipeline: flush arms inputAudioFormat
        // A 1 kHz sine (the band's centre): a peaking filter passes DC at unity gain, so a
        // constant signal would (correctly) come out unchanged.
        val input = ShortArray(480) { i ->
            (4000 * kotlin.math.sin(2 * Math.PI * 1000 * i / 48_000.0)).toInt().toShort()
        }
        processor.queueInput(pcm16Buffer(*input))
        val out = readPcm16(processor.output)
        assertEquals(input.size, out.size)
        assertTrue("a +6 dB peaking band must change the signal", !input.contentEquals(out))
        assertTrue(
            "the band centre is boosted",
            out.maxOf { kotlin.math.abs(it.toInt()) } > input.maxOf { kotlin.math.abs(it.toInt()) },
        )
        assertTrue("output stays in short range", out.all { it.toInt() in -32768..32767 })
    }

    @Test
    fun parametricEqDisabledBypassesAndReenablingRestoresFiltering() {
        val processor = ParametricEqAudioProcessor()
        val activeConfig = PeqConfig(
            enabled = true,
            effectivePreampDb = 0.0,
            bands = listOf(
                PeqBandU(
                    enabled = true,
                    filterType = PeqFilterTypeU.PK,
                    freq = 1000.0,
                    gain = 6.0,
                    q = 1.0,
                ),
            ),
        )
        val input = ShortArray(480) { i ->
            (4000 * kotlin.math.sin(2 * Math.PI * 1000 * i / 48_000.0)).toInt().toShort()
        }
        processor.configure(pcm16Format())
        processor.flush(AudioProcessor.StreamMetadata.DEFAULT)

        processor.setConfig(activeConfig)
        processor.queueInput(pcm16Buffer(*input))
        val active = readPcm16(processor.output)
        assertTrue("enabled PEQ changes samples", !input.contentEquals(active))

        // Direct USB bit-perfect mode disables the PEQ: samples must pass byte-for-byte.
        processor.setConfig(PeqConfig(enabled = false))
        processor.queueInput(pcm16Buffer(*input))
        val bypassed = readPcm16(processor.output)
        assertArrayEquals(input, bypassed)

        // Leaving bit-perfect re-enables the same profile; state was reset cleanly and the
        // filter boosts the same input identically again.
        processor.setConfig(activeConfig)
        processor.queueInput(pcm16Buffer(*input))
        val reenabled = readPcm16(processor.output)
        assertArrayEquals(active, reenabled)
    }

    @Test
    fun replayGainUnityBypassesAndBoostReengages() {
        val processor = ReplayGainAudioProcessor()
        processor.configure(pcm16Format())
        processor.flush(AudioProcessor.StreamMetadata.DEFAULT)
        val input = shortArrayOf(1000, -1000, 20_000, -20_000)

        processor.gain = 1f
        processor.queueInput(pcm16Buffer(*input))
        assertArrayEquals(input, readPcm16(processor.output))

        processor.gain = 2f
        processor.queueInput(pcm16Buffer(*input))
        assertArrayEquals(shortArrayOf(2000, -2000, 32767, -32768), readPcm16(processor.output))

        // Back to unity (direct USB or ReplayGain off): raw samples again.
        processor.gain = 1f
        processor.queueInput(pcm16Buffer(*input))
        assertArrayEquals(input, readPcm16(processor.output))
    }
}
