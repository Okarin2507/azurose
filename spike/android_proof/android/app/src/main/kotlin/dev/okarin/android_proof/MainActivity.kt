package dev.okarin.android_proof

import android.content.ComponentName
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import io.flutter.embedding.android.FlutterActivity

class MainActivity : FlutterActivity() {
    private var controller: ListenableFuture<MediaController>? = null

    override fun onStart() {
        super.onStart()
        // Binding a controller creates the service (and registers the Rust backend) before the
        // first play; media3 promotes it to a foreground service once playback starts.
        val token = SessionToken(this, ComponentName(this, PlaybackService::class.java))
        controller = MediaController.Builder(this, token).buildAsync()
    }

    override fun onStop() {
        controller?.let { MediaController.releaseFuture(it) }
        controller = null
        super.onStop()
    }
}
