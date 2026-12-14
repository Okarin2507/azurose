//! The folder picker's typed failure and its classification (WP5.13 review).
//!
//! Split out of [`super`] so each file stays inside the size limits (§3.8).

/// Why opening the folder picker failed, classified for the caller (WP5.13
/// review): only a missing portal counts as *unavailable* — retrying cannot
/// work — while every other failure (a transient `Other` response, no
/// response, a portal `Failed`) stays retryable. Classifying by the typed
/// ashpd/zbus error, never by message text, because nearly every portal
/// error message contains the word "portal".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderPickError {
    message: String,
    unavailable: bool,
}

impl FolderPickError {
    /// The portal frontend, its D-Bus service or interface is missing, or
    /// portal support was compiled out.
    pub fn is_unavailable(&self) -> bool {
        self.unavailable
    }

    pub(crate) fn unavailable(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            unavailable: true,
        }
    }

    pub(crate) fn failed(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            unavailable: false,
        }
    }
}

impl std::fmt::Display for FolderPickError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for FolderPickError {}

/// The compiled-out failure: no portal support in this build, so unavailable.
/// Used by the compiled-out `pick_music_folders` and by the tests below.
#[allow(dead_code)]
pub(crate) fn folder_pick_error_portal_compiled_out() -> FolderPickError {
    FolderPickError::unavailable("XDG Desktop Portal support was disabled at compile time")
}

/// Whether a zbus failure means the service or the interface is missing
/// (`ServiceUnknown` / `NameHasNoOwner` / `UnknownInterface`).
#[cfg(feature = "portal")]
fn zbus_service_or_interface_missing(error: &zbus::Error) -> bool {
    matches!(
        error,
        zbus::Error::FDO(fdo)
            if matches!(
                **fdo,
                zbus::fdo::Error::ServiceUnknown(_)
                    | zbus::fdo::Error::NameHasNoOwner(_)
                    | zbus::fdo::Error::UnknownInterface(_)
            )
    )
}

/// The one classification for folder-picker failures (WP5.13 review):
/// unavailable only for `PortalNotFound`, a portal `NotFound`, a missing
/// D-Bus service/interface (directly or wrapped by the portal), or the
/// compiled-out build. Everything else — notably the transient
/// `Response(Other)` and `NoResponse` — is a retryable failure.
#[cfg(feature = "portal")]
pub(crate) fn folder_pick_unavailable(error: &ashpd::Error) -> bool {
    match error {
        ashpd::Error::PortalNotFound(_) => true,
        ashpd::Error::Portal(ashpd::PortalError::NotFound(_)) => true,
        ashpd::Error::Portal(ashpd::PortalError::ZBus(zbus_error)) => {
            zbus_service_or_interface_missing(zbus_error)
        }
        ashpd::Error::Zbus(zbus_error) => zbus_service_or_interface_missing(zbus_error),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiled_out_picker_is_unavailable() {
        assert!(folder_pick_error_portal_compiled_out().is_unavailable());
    }

    #[cfg(feature = "portal")]
    #[test]
    fn folder_pick_classification_by_error_type() {
        use ashpd::desktop::ResponseError;

        fn fdo(error: zbus::fdo::Error) -> ashpd::Error {
            ashpd::Error::Zbus(zbus::Error::FDO(Box::new(error)))
        }

        // Unavailable: no frontend, portal NotFound, missing service/interface.
        let interface: zbus::names::OwnedInterfaceName =
            "org.freedesktop.portal.FileChooser".try_into().unwrap();
        assert!(folder_pick_unavailable(&ashpd::Error::PortalNotFound(
            interface
        )));
        assert!(folder_pick_unavailable(&ashpd::Error::Portal(
            ashpd::PortalError::NotFound("no backend".to_owned())
        )));
        assert!(folder_pick_unavailable(&fdo(zbus::fdo::Error::ServiceUnknown(
            "org.freedesktop.portal.Desktop".to_owned()
        ))));
        assert!(folder_pick_unavailable(&fdo(zbus::fdo::Error::NameHasNoOwner(
            "org.freedesktop.portal.Desktop".to_owned()
        ))));
        assert!(folder_pick_unavailable(&fdo(zbus::fdo::Error::UnknownInterface(
            "org.freedesktop.portal.FileChooser".to_owned()
        ))));
        assert!(folder_pick_unavailable(&ashpd::Error::Portal(
            ashpd::PortalError::ZBus(zbus::Error::FDO(Box::new(
                zbus::fdo::Error::ServiceUnknown("org.freedesktop.portal.Desktop".to_owned())
            )))
        )));

        // Retryable: transient/other failures whose messages also say
        // "portal" must NOT classify as unavailable (WP5.13 re-review).
        assert!(!folder_pick_unavailable(&ashpd::Error::Response(
            ResponseError::Other
        )));
        assert!(!folder_pick_unavailable(&ashpd::Error::NoResponse));
        assert!(!folder_pick_unavailable(&ashpd::Error::Portal(
            ashpd::PortalError::Failed("something failed".to_owned())
        )));
        assert!(!folder_pick_unavailable(&ashpd::Error::Portal(
            ashpd::PortalError::NotAllowed("caller is not authorized".to_owned())
        )));
        assert!(!folder_pick_unavailable(&fdo(zbus::fdo::Error::Failed(
            "a generic failure".to_owned()
        ))));
        assert!(!folder_pick_unavailable(&fdo(zbus::fdo::Error::Timeout(
            "timed out".to_owned()
        ))));
        assert!(!folder_pick_unavailable(&ashpd::Error::RequiresVersion(
            4, 3
        )));
    }
}
