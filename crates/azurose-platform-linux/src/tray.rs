use azurose_core::platform::{TrayAction, TrayToggles};

#[cfg(feature = "tray")]
mod imp {
    use ksni::TrayMethods;
    use ksni::menu::{CheckmarkItem, MenuItem, StandardItem};
    use tokio::sync::mpsc;
    use tracing::debug;

    use super::{TrayAction, TrayToggles};

    /// The app glyph (no tile) at the sizes trays ask for, as ARGB32 in network byte order.
    fn icons() -> &'static Vec<ksni::Icon> {
        static ICONS: std::sync::OnceLock<Vec<ksni::Icon>> = std::sync::OnceLock::new();
        ICONS.get_or_init(|| {
            let Ok(img) = image::load_from_memory(include_bytes!(
                "../../../packaging/linux/icons/tray-pixmap.png"
            )) else {
                return Vec::new();
            };
            [64u32, 32, 22]
                .into_iter()
                .map(|side| {
                    let small = img
                        .resize_exact(side, side, image::imageops::FilterType::Lanczos3)
                        .to_rgba8();
                    let mut data = Vec::with_capacity((side * side * 4) as usize);
                    for px in small.pixels() {
                        data.extend_from_slice(&[px[3], px[0], px[1], px[2]]);
                    }
                    ksni::Icon {
                        width: side as i32,
                        height: side as i32,
                        data,
                    }
                })
                .collect()
        })
    }

    struct AzuroseTray {
        title: String,
        toggles: TrayToggles,
        tx: mpsc::UnboundedSender<TrayAction>,
    }

    fn action(label: &str, cmd: TrayAction) -> MenuItem<AzuroseTray> {
        StandardItem {
            label: label.to_owned(),
            activate: Box::new(move |this: &mut AzuroseTray| {
                let _ = this.tx.send(cmd);
            }),
            ..Default::default()
        }
        .into()
    }

    fn checkbox(label: &str, checked: bool, cmd: TrayAction) -> MenuItem<AzuroseTray> {
        CheckmarkItem {
            label: label.to_owned(),
            checked,
            activate: Box::new(move |this: &mut AzuroseTray| {
                let _ = this.tx.send(cmd);
            }),
            ..Default::default()
        }
        .into()
    }

    impl ksni::Tray for AzuroseTray {
        fn id(&self) -> String {
            "azurose".to_owned()
        }

        fn title(&self) -> String {
            self.title.clone()
        }

        fn icon_name(&self) -> String {
            // The installer puts the symbolic glyph in the hicolor theme, so panels recolor it to
            // match; the full-colour pixmap below covers hosts that cannot find it.
            "azurose-symbolic".to_owned()
        }

        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            icons().clone()
        }

        fn activate(&mut self, _x: i32, _y: i32) {
            let _ = self.tx.send(TrayAction::ToggleWindow);
        }

        fn menu(&self) -> Vec<MenuItem<Self>> {
            let t = self.toggles;
            vec![
                action("Show Player", TrayAction::ShowWindow),
                action("Mini player (Ctrl+M)", TrayAction::ToggleMiniPlayer),
                action("Rescan library", TrayAction::RescanLibrary),
                MenuItem::Separator,
                checkbox(
                    "Minimize to tray on close",
                    t.minimize_to_tray,
                    TrayAction::ToggleMinimizeToTray,
                ),
                checkbox(
                    "Watch library folders for new files",
                    t.watch_folders,
                    TrayAction::ToggleWatchFolders,
                ),
                checkbox(
                    "Accent colour from the cover",
                    t.accent_from_cover,
                    TrayAction::ToggleAccentFromCover,
                ),
                MenuItem::Separator,
                action("Exit", TrayAction::Quit),
            ]
        }
    }

    pub struct TrayService {
        handle: ksni::Handle<AzuroseTray>,
    }

    impl TrayService {
        pub async fn start() -> Result<(Self, mpsc::UnboundedReceiver<TrayAction>), String> {
            let (tx, rx) = mpsc::unbounded_channel();
            let tray = AzuroseTray {
                title: "Azurose".to_owned(),
                toggles: TrayToggles::default(),
                tx,
            };
            let handle = tray
                .spawn()
                .await
                .map_err(|e| format!("StatusNotifierItem tray unavailable: {e}"))?;
            debug!("StatusNotifierItem tray registered");
            Ok((Self { handle }, rx))
        }

        /// The tooltip title ("Azurose — artist - title").
        pub async fn update_title(&self, title: String) {
            let _ = self.handle.update(|tray| tray.title = title).await;
        }

        pub async fn update_toggles(&self, toggles: TrayToggles) {
            let _ = self.handle.update(|tray| tray.toggles = toggles).await;
        }

        pub async fn shutdown(self) {
            let _ = self.handle.shutdown().await;
        }
    }
}

#[cfg(not(feature = "tray"))]
mod imp {
    use tokio::sync::mpsc;

    use super::{TrayAction, TrayToggles};

    pub struct TrayService;

    impl TrayService {
        pub async fn start() -> Result<(Self, mpsc::UnboundedReceiver<TrayAction>), String> {
            Err("System tray support was disabled at compile time".to_owned())
        }

        pub async fn update_title(&self, _title: String) {}

        pub async fn update_toggles(&self, _toggles: TrayToggles) {}

        pub async fn shutdown(self) {}
    }
}

pub use imp::TrayService;

#[cfg(all(test, feature = "tray"))]
mod bus_tests {
    use super::TrayService;

    #[tokio::test]
    #[ignore = "requires a StatusNotifierItem host on the session bus"]
    async fn the_tray_registers_with_a_status_notifier_host() {
        let (_service, _actions) = TrayService::start()
            .await
            .expect("the tray needs a StatusNotifierWatcher");
    }
}
