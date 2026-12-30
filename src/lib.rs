//! YIP desktop YouTube client built on Tauri 2, native webviews, and `adblock-rust`.

mod app_data;
mod blocker;
mod browser;
mod commands;
mod download;
mod layout;
mod pip;
mod platform;
mod setup;
mod shell;
mod state;
mod theme;

use std::sync::Arc;

use state::AppState;

pub type ManagedState = Arc<AppState>;

pub fn run() {
    let state = AppState::new(true);

    tauri::Builder::default()
        .manage(Arc::clone(&state))
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::nav_back,
            commands::nav_forward,
            commands::nav_reload,
            commands::nav_home,
            commands::set_panel,
            commands::toggle_panel,
            commands::toggle_theme,
            commands::set_theme_mode,
            commands::set_blocking_mode,
            commands::refresh_filters,
            commands::toggle_pip,
            commands::set_auto_pip,
            commands::pip_maximize,
            commands::pip_prev_video,
            commands::pip_next_video,
            commands::pip_key,
            commands::start_drag,
            commands::start_resize,
            commands::toggle_fullscreen,
            commands::window_minimize,
            commands::window_toggle_maximize,
            commands::downloads::start_download,
            commands::downloads::retry_download,
            commands::downloads::dismiss_download_error,
            commands::downloads::remove_history_item,
            commands::downloads::delete_downloaded_file,
            commands::downloads::pause_download,
            commands::downloads::resume_download,
            commands::downloads::cancel_download,
            commands::downloads::probe_video_sizes,
            commands::downloads::set_auto_fetch_sizes,
            commands::downloads::choose_download_folder,
            commands::downloads::install_downloader,
            commands::downloads::install_hd,
            commands::downloads::open_path,
            commands::downloads::reveal_path,
            commands::open_data_folder,
            commands::clear_youtube_data,
            commands::open_external_link,
            commands::stay_in_app,
        ])
        .setup(move |app| setup::setup_app(app, Arc::clone(&state)))
        .run(tauri::generate_context!())
        .expect("error while running YIP");
}
