package dev.okarin.android_proof

import android.content.ComponentName
import android.os.Bundle
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import com.google.common.util.concurrent.ListenableFuture
import io.flutter.embedding.android.FlutterActivity

class MainActivity : FlutterActivity() {
    private var controller: ListenableFuture<MediaController>? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        // P1 memory probe: make the system create the external files dir with the app's owner, so a
        // library pushed there with adb (lib/albums.json + lib/covers) is readable by the app.
        getExternalFilesDir(null)
        super.onCreate(savedInstanceState)
    }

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
