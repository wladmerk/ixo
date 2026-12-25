//! The desktop's light/dark preference, for the "system" theme.
//! Linux reads it from the XDG desktop portal; elsewhere "system" stays dark.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static PREFERS_LIGHT: AtomicBool = AtomicBool::new(false);
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Whether a configured theme name resolves to a light interface right now.
pub fn is_light(theme: &str) -> bool {
    if theme.eq_ignore_ascii_case("system") {
        PREFERS_LIGHT.load(Ordering::Relaxed)
    } else {
        theme.eq_ignore_ascii_case("light")
    }
}

/// Bumped each time the desktop switches between light and dark.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

/// Reads the preference and follows later changes on a background thread.
/// Waits briefly for the first answer so the window opens in the right colors.
#[cfg(target_os = "linux")]
pub fn watch() {
    use ashpd::desktop::settings::{ColorScheme, Settings};
    use iced::futures::StreamExt;

    fn store(scheme: ColorScheme) {
        let light = scheme != ColorScheme::PreferDark;
        if PREFERS_LIGHT.swap(light, Ordering::Relaxed) != light {
            GENERATION.fetch_add(1, Ordering::Release);
        }
    }

    let (first_tx, first_rx) = std::sync::mpsc::channel::<()>();
    let spawned = std::thread::Builder::new()
        .name("ixo-system-theme".into())
        .spawn(move || {
            pollster::block_on(async move {
                let Ok(settings) = Settings::new().await else {
                    return;
                };
                // Subscribe before reading so a change in between is not lost.
                let changes = settings.receive_color_scheme_changed().await;
                if let Ok(scheme) = settings.color_scheme().await {
                    store(scheme);
                }
                let _ = first_tx.send(());
                if let Ok(mut changes) = changes {
                    while let Some(scheme) = changes.next().await {
                        store(scheme);
                    }
                }
            })
        });
    if spawned.is_ok() {
        let _ = first_rx.recv_timeout(std::time::Duration::from_millis(500));
    }
}

#[cfg(not(target_os = "linux"))]
pub fn watch() {}
