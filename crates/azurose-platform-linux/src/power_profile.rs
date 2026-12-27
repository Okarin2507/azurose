use std::path::Path;
use std::time::Duration;

use futures_util::StreamExt;
use tokio::sync::mpsc;
use tracing::debug;
use zbus::proxy::Builder as ProxyBuilder;

pub use azurose_core::platform::{PowerProfile, RenderTier};

/// How often the CPU's own power state is read again (sysfs gives no change notification).
/// When PPD is active on D-Bus, poll less frequently to cut sysfs reads while still catching
/// TLP/auto-cpufreq overrides.
const CPU_POLL_WITH_PPD: Duration = Duration::from_secs(30);
const CPU_POLL_NO_PPD: Duration = Duration::from_secs(15);

/// Whether the CPU itself is set to save power, whoever set it (power-profiles-daemon, TLP,
/// auto-cpufreq, cpupower, a desktop applet): the ACPI platform profile is `low-power`, every
/// cpufreq policy's energy-performance preference is `power`, or (without EPP) every policy runs the
/// `powersave` governor under a driver where that means the lowest clock.
pub fn cpu_power_saving() -> bool {
    let read = |p: &Path| std::fs::read_to_string(p).ok();
    let platform = read(Path::new("/sys/firmware/acpi/platform_profile"));
    let mut epps = Vec::new();
    let mut governors = Vec::new();
    if let Ok(dir) = std::fs::read_dir("/sys/devices/system/cpu/cpufreq") {
        for policy in dir.flatten() {
            if !policy.file_name().to_string_lossy().starts_with("policy") {
                continue;
            }
            let p = policy.path();
            if let Some(epp) = read(&p.join("energy_performance_preference")) {
                epps.push(epp);
            }
            if let (Some(gov), Some(driver)) = (
                read(&p.join("scaling_governor")),
                read(&p.join("scaling_driver")),
            ) {
                governors.push((gov, driver));
            }
        }
    }
    classify_cpu(platform.as_deref(), &epps, &governors)
}

fn classify_cpu(platform: Option<&str>, epps: &[String], governors: &[(String, String)]) -> bool {
    if platform.is_some_and(|p| p.trim() == "low-power") {
        return true;
    }
    if !epps.is_empty() {
        return epps.iter().all(|e| e.trim() == "power");
    }
    // intel_pstate / amd-pstate-epp in active mode call their normal dynamic governor "powersave".
    !governors.is_empty()
        && governors.iter().all(|(gov, driver)| {
            gov.trim() == "powersave" && !matches!(driver.trim(), "intel_pstate" | "amd-pstate-epp")
        })
}

/// The system profile the app follows: power-profiles-daemon's, or power saver whenever the CPU
/// itself saves power.
fn effective(ppd: PowerProfile, cpu_saving: bool) -> PowerProfile {
    if cpu_saving {
        PowerProfile::PowerSaver
    } else {
        ppd
    }
}

/// Live monitor for the system power profile: UPower's `power-profiles-daemon`
/// (`org.freedesktop.UPower.PowerProfiles`, falling back to `net.hadess.PowerProfiles`), combined
/// with the CPU's own power state ([`cpu_power_saving`], read every few seconds). Never panics or
/// fails if PPD is absent.
pub struct PowerProfileMonitor;

impl PowerProfileMonitor {
    pub async fn start() -> (PowerProfile, mpsc::UnboundedReceiver<PowerProfile>) {
        let (ppd_initial, mut ppd_rx) = Self::start_ppd().await;
        // Short-circuit sysfs reads whenever PPD already reports PowerSaver, since
        // `effective(PowerSaver, _)` is always PowerSaver.
        let mut cpu = if ppd_initial == PowerProfile::PowerSaver {
            false
        } else {
            tokio::task::spawn_blocking(cpu_power_saving)
                .await
                .unwrap_or(false)
        };
        let initial = effective(ppd_initial, cpu);
        debug!(
            profile = initial.label(),
            ppd = ppd_initial.label(),
            cpu_power_saving = cpu,
            "Power profile"
        );

        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            let mut ppd = ppd_initial;
            let mut current = initial;
            let mut ppd_open = true;
            let mut poll_period = if ppd_initial != PowerProfile::Unknown {
                CPU_POLL_WITH_PPD
            } else {
                CPU_POLL_NO_PPD
            };
            let mut poll = tokio::time::interval(poll_period);
            poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            poll.tick().await;
            loop {
                tokio::select! {
                    _ = tx.closed() => break,
                    next = ppd_rx.recv(), if ppd_open => match next {
                        Some(p) => {
                            let left_power_saver = ppd == PowerProfile::PowerSaver
                                && p != PowerProfile::PowerSaver;
                            ppd = p;
                            if left_power_saver {
                                cpu = tokio::task::spawn_blocking(cpu_power_saving)
                                    .await
                                    .unwrap_or(cpu);
                            }
                        }
                        None => {
                            ppd_open = false;
                            let was_power_saver = ppd == PowerProfile::PowerSaver;
                            ppd = PowerProfile::Unknown;
                            if was_power_saver {
                                cpu = tokio::task::spawn_blocking(cpu_power_saving)
                                    .await
                                    .unwrap_or(cpu);
                            }
                            if poll_period != CPU_POLL_NO_PPD {
                                poll_period = CPU_POLL_NO_PPD;
                                poll = tokio::time::interval(poll_period);
                                poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                                poll.tick().await;
                            }
                        }
                    },
                    _ = poll.tick() => {
                        if ppd != PowerProfile::PowerSaver {
                            cpu = tokio::task::spawn_blocking(cpu_power_saving).await.unwrap_or(cpu);
                        }
                    }
                }
                let next = effective(ppd, cpu);
                if next != current {
                    debug!(
                        profile = next.label(),
                        cpu_power_saving = cpu,
                        "Power profile changed"
                    );
                    current = next;
                    if tx.send(next).is_err() {
                        break;
                    }
                }
            }
        });
        (initial, rx)
    }

    async fn start_ppd() -> (PowerProfile, mpsc::UnboundedReceiver<PowerProfile>) {
        let (tx, rx) = mpsc::unbounded_channel();

        let Ok(conn) = zbus::Connection::system().await else {
            debug!("System D-Bus unavailable; defaulting PPD profile to Unknown");
            return (PowerProfile::Unknown, rx);
        };

        let targets = [
            (
                "org.freedesktop.UPower.PowerProfiles",
                "/org/freedesktop/UPower/PowerProfiles",
                "org.freedesktop.UPower.PowerProfiles",
            ),
            (
                "net.hadess.PowerProfiles",
                "/net/hadess/PowerProfiles",
                "net.hadess.PowerProfiles",
            ),
        ];

        for (dest, path, iface) in targets {
            let Ok(proxy) = ProxyBuilder::<'_, zbus::Proxy<'static>>::new(&conn)
                .destination(dest)
                .path(path)
                .interface(iface)
                .build()
                .await
            else {
                continue;
            };
            let Ok(raw_profile) = proxy.get_property::<String>("ActiveProfile").await else {
                continue;
            };

            let initial = PowerProfile::from_system_label(&raw_profile);
            debug!(
                profile = initial.label(),
                service = dest,
                "Connected to PowerProfilesDaemon"
            );

            tokio::spawn(async move {
                // Keep system D-Bus connection alive inside this monitor task.
                let _conn_keepalive = conn;
                let mut stream = proxy
                    .receive_property_changed::<String>("ActiveProfile")
                    .await;
                let mut current = initial;
                loop {
                    tokio::select! {
                        _ = tx.closed() => break,
                        item = stream.next() => {
                            let Some(changed) = item else {
                                break;
                            };
                            if let Ok(raw) = changed.get().await {
                                let next = PowerProfile::from_system_label(&raw);
                                if next != current {
                                    current = next;
                                    if tx.send(next).is_err() {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
            });

            return (initial, rx);
        }

        debug!("PowerProfilesDaemon service not found on system bus; falling back cleanly");
        (PowerProfile::Unknown, rx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_power_saving_classifies_the_system_state() {
        let s = |v: &[&str]| v.iter().map(|x| format!("{x}\n")).collect::<Vec<_>>();
        let g = |v: &[(&str, &str)]| {
            v.iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect::<Vec<_>>()
        };
        assert!(classify_cpu(None, &s(&["power", "power"]), &[]));
        assert!(!classify_cpu(None, &s(&["power", "balance_power"]), &[]));
        assert!(!classify_cpu(
            None,
            &s(&["performance"]),
            &g(&[("powersave", "intel_pstate")])
        ));
        assert!(classify_cpu(Some("low-power\n"), &s(&["performance"]), &[]));
        assert!(classify_cpu(
            None,
            &[],
            &g(&[("powersave", "acpi-cpufreq")])
        ));
        assert!(!classify_cpu(
            None,
            &[],
            &g(&[("schedutil", "acpi-cpufreq")])
        ));
        assert!(!classify_cpu(None, &[], &[]));
    }
}
