//! The desktop colour-scheme watcher (`org.freedesktop.appearance`).
//!
//! Split out of [`super`] so each file stays inside the size limits (§3.8).

/// Whether the desktop prefers a dark UI. "No preference" reads as dark, the app's own default.
#[cfg(feature = "portal")]
fn prefers_dark(scheme: ashpd::desktop::settings::ColorScheme) -> bool {
    !matches!(scheme, ashpd::desktop::settings::ColorScheme::PreferLight)
}

/// Follows the desktop's light/dark preference (`org.freedesktop.appearance color-scheme`): sends
/// `true` for dark, first the current value and then every change. Sends nothing when the portal is
/// missing. Returns at once; the portal is asked in the background.
#[cfg(feature = "portal")]
pub fn watch_color_scheme() -> tokio::sync::mpsc::UnboundedReceiver<bool> {
    use futures_util::StreamExt;

    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        let settings = match ashpd::desktop::settings::Settings::new().await {
            Ok(s) => s,
            Err(e) => {
                tracing::debug!(error = %e, "Settings portal unavailable");
                return;
            }
        };
        // Subscribe before the first read so no change in between is missed.
        let changes = settings.receive_color_scheme_changed().await;
        if let Ok(scheme) = settings.color_scheme().await
            && tx.send(prefers_dark(scheme)).is_err()
        {
            return;
        }
        let Ok(changes) = changes else {
            return;
        };
        let mut changes = std::pin::pin!(changes);
        loop {
            tokio::select! {
                _ = tx.closed() => break,
                next = changes.next() => match next {
                    Some(scheme) => {
                        if tx.send(prefers_dark(scheme)).is_err() {
                            break;
                        }
                    }
                    None => break,
                },
            }
        }
    });
    rx
}

/// Reads the desktop's light/dark preference before the UI starts, so the first frame already has
/// the right colors. Uses its own D-Bus connection and gives up after `timeout`.
#[cfg(feature = "portal")]
pub fn prefers_dark_blocking(timeout: std::time::Duration) -> Option<bool> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    let dark = rt.block_on(async {
        tokio::time::timeout(timeout, async {
            let conn = zbus::Connection::session().await.ok()?;
            let settings = ashpd::desktop::settings::Settings::with_connection(conn)
                .await
                .ok()?;
            settings.color_scheme().await.ok().map(prefers_dark)
        })
        .await
        .ok()
        .flatten()
    });
    rt.shutdown_background();
    dark
}

#[cfg(not(feature = "portal"))]
pub fn watch_color_scheme() -> tokio::sync::mpsc::UnboundedReceiver<bool> {
    tokio::sync::mpsc::unbounded_channel().1
}

#[cfg(not(feature = "portal"))]
pub fn prefers_dark_blocking(_timeout: std::time::Duration) -> Option<bool> {
    None
}
