use crate::player::PlayerService;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct MediaSnapshot {
    pub song_id: i64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub position_ms: u64,
    pub is_playing: bool,
}

pub fn setup(app: &AppHandle, player: Arc<PlayerService>) {
    if let Err(error) = setup_tray(app, player.clone()) {
        log::warn!("failed to create system tray: {error}");
    }
    setup_media_controls(app, player);
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn setup_tray(app: &AppHandle, player: Arc<PlayerService>) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "tray_show", "显示主界面", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "tray_toggle", "播放 / 暂停", true, None::<&str>)?;
    let previous = MenuItem::with_id(app, "tray_previous", "上一首", true, None::<&str>)?;
    let next = MenuItem::with_id(app, "tray_next", "下一首", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "tray_quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &show, &separator, &toggle, &previous, &next, &separator, &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("ailocalmusic-tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("AI 本地音乐播放器")
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "tray_show" => show_main(app),
            "tray_toggle" => {
                let _ = player.toggle();
            }
            "tray_previous" => {
                let _ = player.previous();
            }
            "tray_next" => {
                let _ = player.next();
            }
            "tray_quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            let open = matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            );
            if open {
                show_main(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

#[cfg(windows)]
mod platform {
    use super::{MediaSnapshot, show_main};
    use crate::player::PlayerService;
    use souvlaki::{
        MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition,
        PlatformConfig, SeekDirection,
    };
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::sync::Arc;
    use std::time::Duration;
    use tauri::{AppHandle, Manager};

    struct MediaSlot {
        controls: MediaControls,
        song_id: Option<i64>,
    }

    thread_local! {
        static MEDIA_SLOT: RefCell<Option<MediaSlot>> = const { RefCell::new(None) };
    }

    fn seek_by(player: &PlayerService, direction: SeekDirection, amount: Duration) {
        let snapshot = player.snapshot();
        if snapshot.current_song.is_none() {
            return;
        }
        let delta = amount.as_millis() as i64;
        let target = match direction {
            SeekDirection::Forward => snapshot.position_ms as i64 + delta,
            SeekDirection::Backward => snapshot.position_ms as i64 - delta,
        }
        .max(0) as u64;
        let _ = player.seek(target);
    }

    pub fn setup(app: &AppHandle, player: Arc<PlayerService>) {
        let Some(window) = app.get_webview_window("main") else {
            return;
        };
        let hwnd = match window.hwnd() {
            Ok(hwnd) => hwnd,
            Err(error) => {
                log::warn!("cannot get HWND for media controls: {error}");
                return;
            }
        };
        let config = PlatformConfig {
            display_name: "AILocalMusic",
            dbus_name: "cn.afterloe.ailocalmusic",
            hwnd: Some(hwnd.0 as *mut c_void),
        };
        let mut controls = match MediaControls::new(config) {
            Ok(controls) => controls,
            Err(error) => {
                log::warn!("system media controls unavailable: {error}");
                return;
            }
        };
        let callback_player = player.clone();
        let callback_app = app.clone();
        if let Err(error) = controls.attach(move |event| match event {
            MediaControlEvent::Play => {
                let _ = callback_player.play();
            }
            MediaControlEvent::Pause | MediaControlEvent::Stop => {
                let _ = callback_player.pause();
            }
            MediaControlEvent::Toggle => {
                let _ = callback_player.toggle();
            }
            MediaControlEvent::Next => {
                let _ = callback_player.next();
            }
            MediaControlEvent::Previous => {
                let _ = callback_player.previous();
            }
            MediaControlEvent::Seek(direction) => {
                seek_by(&callback_player, direction, Duration::from_secs(5));
            }
            MediaControlEvent::SeekBy(direction, amount) => {
                seek_by(&callback_player, direction, amount);
            }
            MediaControlEvent::SetPosition(position) => {
                let _ = callback_player.seek(position.0.as_millis() as u64);
            }
            MediaControlEvent::SetVolume(volume) => {
                let _ = callback_player.set_volume(volume as f32);
            }
            MediaControlEvent::Raise => show_main(&callback_app),
            MediaControlEvent::Quit => callback_app.exit(0),
            _ => {}
        }) {
            log::warn!("cannot attach media control events: {error}");
            return;
        }
        MEDIA_SLOT.with(|slot| {
            *slot.borrow_mut() = Some(MediaSlot {
                controls,
                song_id: None,
            });
        });
        log::info!("Windows system media transport controls enabled");
    }

    pub fn sync(app: AppHandle, snapshot: MediaSnapshot) {
        let _ = app.run_on_main_thread(move || {
            MEDIA_SLOT.with(|slot| {
                let mut slot = slot.borrow_mut();
                let Some(slot) = slot.as_mut() else {
                    return;
                };
                if slot.song_id != Some(snapshot.song_id) {
                    let metadata = MediaMetadata {
                        title: Some(snapshot.title.as_str()),
                        album: Some(snapshot.album.as_str()),
                        artist: Some(snapshot.artist.as_str()),
                        duration: Some(Duration::from_millis(snapshot.duration_ms)),
                        ..Default::default()
                    };
                    if let Err(error) = slot.controls.set_metadata(metadata) {
                        log::warn!("failed to update media metadata: {error}");
                    }
                    slot.song_id = Some(snapshot.song_id);
                }
                let progress = Some(MediaPosition(Duration::from_millis(snapshot.position_ms)));
                let playback = if snapshot.is_playing {
                    MediaPlayback::Playing { progress }
                } else {
                    MediaPlayback::Paused { progress }
                };
                if let Err(error) = slot.controls.set_playback(playback) {
                    log::warn!("failed to update media playback state: {error}");
                }
            });
        });
    }

    pub fn clear(app: AppHandle) {
        let _ = app.run_on_main_thread(|| {
            MEDIA_SLOT.with(|slot| {
                if let Some(slot) = slot.borrow_mut().as_mut() {
                    let _ = slot.controls.set_playback(MediaPlayback::Stopped);
                    slot.song_id = None;
                }
            });
        });
    }
}

pub fn sync(app: AppHandle, snapshot: MediaSnapshot) {
    #[cfg(windows)]
    platform::sync(app, snapshot);
    #[cfg(not(windows))]
    {
        let _ = (app, snapshot);
    }
}

pub fn clear(app: AppHandle) {
    #[cfg(windows)]
    platform::clear(app);
    #[cfg(not(windows))]
    {
        let _ = app;
    }
}

#[cfg(windows)]
fn setup_media_controls(app: &AppHandle, player: Arc<PlayerService>) {
    platform::setup(app, player);
}

#[cfg(not(windows))]
fn setup_media_controls(_app: &AppHandle, _player: Arc<PlayerService>) {}
