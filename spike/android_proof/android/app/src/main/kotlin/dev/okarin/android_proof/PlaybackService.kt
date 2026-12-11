package dev.okarin.android_proof

import android.content.Intent
import android.os.Handler
import android.os.Looper
import android.util.Log
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.ForwardingPlayer
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import uniffi.rust_lib_android_proof.PlaybackBackend
import uniffi.rust_lib_android_proof.engineInstance
import uniffi.rust_lib_android_proof.mediaAction
import uniffi.rust_lib_android_proof.registerBackend
import uniffi.rust_lib_android_proof.reportPlaying
import uniffi.rust_lib_android_proof.unregisterBackend

/**
 * WP1.4: ExoPlayer lives here and outlives the Activity and the Flutter engine. It never decides
 * anything: transport commands (UI, notification, headset, Bluetooth) go to the Rust engine, and
 * the engine calls back through [PlaybackBackend].
 */
class PlaybackService : MediaSessionService(), PlaybackBackend {
    private lateinit var player: ExoPlayer
    private var session: MediaSession? = null
    private val main = Handler(Looper.getMainLooper())

    override fun onCreate() {
        super.onCreate()
        player = ExoPlayer.Builder(this)
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(C.USAGE_MEDIA)
                    .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
                    .build(),
                true,
            )
            .setHandleAudioBecomingNoisy(true)
            .build()
        player.addListener(object : Player.Listener {
            override fun onPlaybackStateChanged(state: Int) {
                if (state == Player.STATE_ENDED) mediaAction("ended")
            }

            override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
                // The intended play state in both directions (focus loss, becoming noisy, and
                // our own play/pause). Rust ignores a report that matches its state, so a quick
                // pause-then-play cannot leave it stuck on "paused".
                reportPlaying(playWhenReady)
            }
        })
        // Every transport command the session receives is routed to Rust instead of ExoPlayer.
        val routed = object : ForwardingPlayer(player) {
            override fun getAvailableCommands(): Player.Commands =
                super.getAvailableCommands().buildUpon()
                    .addAll(
                        Player.COMMAND_SEEK_TO_NEXT,
                        Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM,
                        Player.COMMAND_SEEK_TO_PREVIOUS,
                        Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM,
                    )
                    .build()

            override fun isCommandAvailable(command: Int): Boolean =
                availableCommands.contains(command)

            override fun play() = route("play")
            override fun pause() = route("pause")
            override fun seekToNext() = route("next")
            override fun seekToNextMediaItem() = route("next")
            override fun seekToPrevious() = route("prev")
            override fun seekToPreviousMediaItem() = route("prev")
        }
        session = MediaSession.Builder(this, routed).build()
        registerBackend(this)
        Log.i(TAG, "service created; engine instance (Kotlin view) = 0x${engineInstance().toString(16)}")
    }

    private fun route(action: String) {
        Log.i(TAG, "session command -> Rust: $action")
        mediaAction(action)
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? = session

    // ---- PlaybackBackend (called by Rust, any thread) ----

    override fun load(uri: String, title: String, play: Boolean) {
        main.post {
            Log.i(TAG, "Rust -> load $title (play=$play)")
            player.setMediaItem(
                MediaItem.Builder()
                    .setUri(uri)
                    .setMediaMetadata(
                        MediaMetadata.Builder().setTitle(title).setArtist("Azurose WP1.4").build(),
                    )
                    .build(),
            )
            player.prepare()
            player.playWhenReady = play
        }
    }

    override fun setPlaying(playing: Boolean) {
        main.post {
            Log.i(TAG, "Rust -> setPlaying $playing")
            if (playing) player.play() else player.pause()
        }
    }

    override fun onTaskRemoved(rootIntent: Intent?) {
        // Keep playing when the task is swiped away (test a); stop only when idle.
        if (!player.playWhenReady || player.mediaItemCount == 0) stopSelf()
    }

    override fun onDestroy() {
        unregisterBackend()
        session?.run {
            player.release()
            release()
        }
        session = null
        super.onDestroy()
    }

    companion object {
        const val TAG = "AzuroseProof"
    }
}
