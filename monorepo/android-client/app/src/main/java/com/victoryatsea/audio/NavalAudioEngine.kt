package com.victoryatsea.audio

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.tanh
import kotlin.random.Random

/**
 * Pure Kotlin Android PCM-16 procedural naval audio synthesizer (zero external sound assets required):
 * - Continuous looping gentle ocean ambience (`MODE_STATIC` infinite loop)
 * - Crisp plastic peg click on pending peg placement/undo
 * - Heavy 5-layer bomb-in-water cavitation plunge, geyser splash roar, and spray rain-back for misses
 * - Intense 5-layer waveshaped naval ordnance explosion + delayed secondary magazine blast on ship sink
 */
class NavalAudioEngine {
    companion object {
        private const val SAMPLE_RATE = 44_100
        private const val TAU = (2.0 * PI).toFloat()
    }

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private var oceanTrack: AudioTrack? = null
    private var muted: Boolean = false

    private val pegPcm: ShortArray by lazy { synthesizePegClick() }
    private val bombSplashPcm: ShortArray by lazy { synthesizeBombWaterSplash() }
    private val explosionPcm: ShortArray by lazy { synthesizeNavalExplosion(isSunk = false) }
    private val sunkExplosionPcm: ShortArray by lazy { synthesizeNavalExplosion(isSunk = true) }

    fun startOceanLoop() {
        if (oceanTrack != null) return
        scope.launch {
            val pcm = synthesizeOceanLoop(durationSecs = 5.5f)
            val track = buildStaticTrack(pcm, loop = true, gain = 0.24f)
            oceanTrack = track
            if (!muted) {
                track.play()
            }
        }
    }

    fun setMuted(isMuted: Boolean) {
        muted = isMuted
        val track = oceanTrack ?: return
        if (isMuted) {
            if (track.playState == AudioTrack.PLAYSTATE_PLAYING) track.pause()
        } else {
            if (track.playState != AudioTrack.PLAYSTATE_PLAYING) track.play()
        }
    }

    fun playPegClick() = playOneShot(pegPcm, gain = 0.45f, delayMs = 0L)

    fun playBombWaterSplash(delayMs: Long = 0L) = playOneShot(bombSplashPcm, gain = 0.88f, delayMs = delayMs)

    fun playNavalExplosion(isSunk: Boolean, delayMs: Long = 0L) = playOneShot(
        if (isSunk) sunkExplosionPcm else explosionPcm,
        gain = if (isSunk) 0.98f else 0.92f,
        delayMs = delayMs,
    )

    fun release() {
        oceanTrack?.run {
            stop()
            release()
        }
        oceanTrack = null
        scope.cancel()
    }

    private fun playOneShot(pcm: ShortArray, gain: Float, delayMs: Long) {
        if (muted) return
        scope.launch {
            if (delayMs > 0L) delay(delayMs)
            if (muted) return@launch
            val track = buildStaticTrack(pcm, loop = false, gain = gain)
            track.play()
            val durationMs = (pcm.size * 1000L) / SAMPLE_RATE + 120L
            delay(durationMs)
            runCatching {
                track.stop()
                track.release()
            }
        }
    }

    private fun buildStaticTrack(pcm: ShortArray, loop: Boolean, gain: Float): AudioTrack {
        val byteLen = pcm.size * 2
        val track = AudioTrack.Builder()
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_GAME)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                    .build()
            )
            .setAudioFormat(
                AudioFormat.Builder()
                    .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                    .setSampleRate(SAMPLE_RATE)
                    .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                    .build()
            )
            .setTransferMode(AudioTrack.MODE_STATIC)
            .setBufferSizeInBytes(byteLen)
            .build()

        track.write(pcm, 0, pcm.size)
        if (loop) {
            track.setLoopPoints(0, pcm.size, -1)
        }
        track.setVolume(gain)
        return track
    }

    private fun softClip(x: Float): Short {
        val shaped = (tanh((x * 1.45).toDouble()) * 0.92).toFloat().coerceIn(-1f, 1f)
        return (shaped * Short.MAX_VALUE).toInt().toShort()
    }

    private fun synthesizeOceanLoop(durationSecs: Float): ShortArray {
        val total = (SAMPLE_RATE * durationSecs).toInt()
        val raw = FloatArray(total)
        val rng = Random(0x0CEA9001)
        var lp1 = 0f
        var lp2 = 0f

        for (i in 0 until total) {
            val t = i.toFloat() / SAMPLE_RATE
            val swell = 0.55f + 0.45f * sin(TAU * t / durationSecs)
            val ripple = 0.78f + 0.22f * cos(TAU * 2f * t / durationSecs + 1.1f)
            val n = rng.nextFloat() * 2f - 1f
            lp1 += (n - lp1) * (0.015f + 0.028f * swell)
            lp2 += (lp1 - lp2) * 0.06f
            raw[i] = (lp2 * 2.4f * swell * ripple).coerceIn(-0.65f, 0.65f)
        }

        val fade = min((SAMPLE_RATE * 0.35f).toInt(), total / 4)
        for (i in 0 until fade) {
            val a = i.toFloat() / fade
            val tail = total - fade + i
            raw[i] = raw[i] * a + raw[tail] * (1f - a)
        }
        val outLen = total - fade
        return ShortArray(outLen) { (raw[it].coerceIn(-1f, 1f) * Short.MAX_VALUE).toInt().toShort() }
    }

    private fun synthesizePegClick(): ShortArray {
        val total = (SAMPLE_RATE * 0.09f).toInt()
        val rng = Random(0x50E6C11C)
        return ShortArray(total) { i ->
            val t = i.toFloat() / SAMPLE_RATE
            val env = exp(-t * 78f)
            val tone = sin(TAU * (980f - 460f * t * 8f) * t) * 0.55f
            val snap = (rng.nextFloat() * 2f - 1f) * exp(-t * 140f) * 0.45f
            softClip((tone + snap) * env * 0.85f)
        }
    }

    private fun synthesizeBombWaterSplash(): ShortArray {
        val total = (SAMPLE_RATE * 1.72f).toInt()
        val rng = Random(0xB0BB591A)
        var phaseCav = 0f
        var lpPlume = 0f
        var lpChurn = 0f
        var hpPrev = 0f

        return ShortArray(total) { i ->
            val t = i.toFloat() / SAMPLE_RATE
            val n = rng.nextFloat() * 2f - 1f

            // Layer 1: Deep cavitation thump (145 -> 38 Hz)
            val cavFreq = 38f + 107f * exp(-t * 11.5f)
            phaseCav += TAU * cavFreq / SAMPLE_RATE
            val cavitation = sin(phaseCav) * min(t / 0.008f, 1f) * exp(-t * 6.8f) * 0.78f

            // Layer 2: Crisp surface breach slap
            val hp = n - hpPrev
            hpPrev = n * 0.72f + hpPrev * 0.28f
            val slap = hp * exp(-t * 48f) * 0.58f

            // Layer 3: Massive surging water-column plume roar
            lpPlume += (n - lpPlume) * 0.14f
            val plumeEnv = if (t >= 0.035f) min((t - 0.035f) / 0.09f, 1f) * exp(-(t - 0.035f) * 2.7f) else 0f
            val plume = lpPlume * plumeEnv * 1.15f

            // Layer 4: Cascading whitewater spray rain-back
            val sprayEnv = if (t >= 0.30f) min((t - 0.30f) / 0.14f, 1f) * exp(-(t - 0.30f) * 2.4f) else 0f
            val spray = hp * sprayEnv * 0.52f

            // Layer 5: Deep underwater churn tail
            lpChurn += (n - lpChurn) * 0.025f
            val churn = lpChurn * min(t / 0.06f, 1f) * exp(-t * 1.85f) * 0.95f

            softClip(cavitation + slap + plume + spray + churn)
        }
    }

    private fun synthesizeNavalExplosion(isSunk: Boolean): ShortArray {
        val duration = if (isSunk) 2.55f else 1.85f
        val total = (SAMPLE_RATE * duration).toInt()
        val rng = Random(if (isSunk) 0x50114B00 else 0x1910510)
        var phaseSub1 = 0f
        var phaseSub2 = 0f
        var phaseSec = 0f
        var lpRoar = 0f
        var lpDebris = 0f

        return ShortArray(total) { i ->
            val t = i.toFloat() / SAMPLE_RATE
            val n = rng.nextFloat() * 2f - 1f

            // Layer 1: Supersonic shockfront crack
            val crack = n * exp(-t * 58f) * 1.35f

            // Layer 2: Dual-oscillator chest-thumping sub-bass wave
            val f1 = 24f + 141f * exp(-t * 10f)
            val f2 = 20f + 66f * exp(-t * 5.2f)
            phaseSub1 += TAU * f1 / SAMPLE_RATE
            phaseSub2 += TAU * f2 / SAMPLE_RATE
            val sub = (sin(phaseSub1) * 0.72f + sin(phaseSub2) * 0.58f) * min(t / 0.005f, 1f) * exp(-t * 3.2f)

            // Layer 3: Rolling saturated brown-noise fireball roar
            lpRoar += (n - lpRoar) * 0.055f
            val roar = tanh((lpRoar * 2.8).toDouble()).toFloat() * min(t / 0.018f, 1f) * exp(-t * 1.95f) * 0.92f

            // Layer 4: Fiery debris + metallic armor plate strike clang
            lpDebris += (n - lpDebris) * 0.24f
            val debris = (n - lpDebris) * exp(-t * 4.5f) * 0.44f
            val steel = (sin(TAU * 412f * t) * 0.45f + sin(TAU * 689f * t) * 0.35f + sin(TAU * 1124f * t) * 0.20f) *
                exp(-t * 11.5f) * 0.38f

            // Layer 5: Secondary magazine detonation + groaning steel hull collapse (ship sunk)
            val secondary = if (isSunk && t >= 0.42f) {
                val st = t - 0.42f
                phaseSec += TAU * (22f + 115f * exp(-st * 7.5f)) / SAMPLE_RATE
                val sSub = sin(phaseSec) * exp(-st * 2.1f) * 0.95f
                val sCrack = n * exp(-st * 36f) * 0.85f
                val sRoar = tanh((lpRoar * 2.4).toDouble()).toFloat() * exp(-st * 1.4f) * 0.78f
                val groan = sin(TAU * (74f - 18f * min(st, 1.5f)) * st) * exp(-st * 1.2f) * 0.28f
                sSub + sCrack + sRoar + groan
            } else {
                0f
            }

            softClip(crack + sub + roar + debris + steel + secondary)
        }
    }
}
