mod activity;
mod admin;
mod apps;
mod attachments;
mod audio;
mod audit;
mod build_identity;
mod cards;
mod channel_admin;
mod chat;
mod commands;
#[cfg(test)]
mod config_tests;
mod connecting;
mod diagnostics;
mod dm;
mod emoji;
mod file_dialog;
mod games;
mod gifs;
mod input;
mod moderation_admin;
mod network_threads;
mod notifications;
mod old_name;
mod onboarding;
mod persistence;
mod profile;
mod quit;
mod reactions;
mod reader;
mod role_admin;
mod safe_write;
mod search;
#[cfg(target_os = "windows")]
mod second_start;
mod server_apps;
mod server_settings;
mod sound_maker;
mod sound_packs;
mod state;
mod stats;
mod stream;
#[cfg(test)]
mod test_support;
mod testing;
mod topics;
mod types;
mod updates;
mod upload_storage;
mod viewer;
mod viewer_gpu;
mod viewer_host;
mod views;
mod voice;
mod voice_view;
mod webhooks;

use state::AppState;
use std::sync::atomic::Ordering;
use tauri::{
    Manager, RunEvent, WindowEvent,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::TrayIconBuilder,
};
use tauri_plugin_window_state::StateFlags;

#[tauri::command]
#[allow(
    clippy::needless_pass_by_value,
    reason = "Tauri injects an owned app handle"
)]
fn current_app_link(app: tauri::AppHandle) -> Option<String> {
    use tauri_plugin_deep_link::DeepLinkExt;
    app.deep_link()
        .get_current()
        .ok()
        .flatten()?
        .into_iter()
        .find(|url| url.scheme() == "sideband" && matches!(url.host_str(), Some("pair" | "join")))
        .map(|url| url.to_string())
}

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn run() {
    let context = tauri::generate_context!();
    old_name::move_data(&context.config().identifier);
    ss_net::tls::install_default_crypto_provider();
    network_threads::install().expect("failed to start the network threads");
    let mut builder =
        tauri::Builder::default().plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_main_window(app);
        }));
    if updates::enabled() {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }
    builder = emoji::register(builder);
    builder
        .manage(updates::Pending::default())
        .manage(profile::backup::PendingBackup::default())
        .manage(profile::pairing::Pairings::default())
        .manage(viewer::Viewers::default())
        .manage(stream::Sharing::default())
        .manage(attachments::Downloads::default())
        .manage(file_dialog::Chosen::default())
        .manage(sound_maker::Jobs::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_deep_link::init())
        // Wait for the saved appearance before revealing the main window.
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_filter(|label| label == "main")
                .with_state_flags(StateFlags::all() - StateFlags::VISIBLE)
                .build(),
        )
        .invoke_handler({
            let handle = ipc_handler();
            move |invoke| {
                let message = &invoke.message;
                if apps::may_use(message.webview_ref().label(), message.command()) {
                    return handle(invoke);
                }
                invoke.resolver.reject("This window can’t use that command");
                true
            }
        })
        .setup(setup)
        .on_window_event(window_event)
        .build(context)
        .expect("failed to run Sideband desktop")
        .run(|app, event| run_event(app, &event));
}

fn run_event(app: &tauri::AppHandle, event: &RunEvent) {
    match event {
        RunEvent::Exit => quit::before_exit(app),
        // A click on the Dock icon, or opening the running app from Spotlight.
        #[cfg(target_os = "macos")]
        RunEvent::Reopen {
            has_visible_windows,
            ..
        } => {
            let hidden = app.get_webview_window("main").is_some_and(|window| {
                !window.is_visible().unwrap_or(true) && !window.is_minimized().unwrap_or(false)
            });
            if reopens_main(*has_visible_windows, hidden) {
                show_main_window(app);
            }
        }
        _ => {}
    }
}

/// Whether a reopen should bring the main window forward. A pop-out stream
/// counts as a visible window, so a hidden main window is checked separately.
/// Otherwise a visible pop-out keeps the focus it had.
#[cfg(any(target_os = "macos", test))]
fn reopens_main(any_visible: bool, main_hidden: bool) -> bool {
    main_hidden || !any_visible
}

#[allow(clippy::too_many_lines, reason = "flat list of IPC commands")]
fn ipc_handler() -> impl Fn(tauri::ipc::Invoke<tauri::Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        apply_display,
        set_close_to_tray,
        apps::start_app,
        apps::ask_app,
        apps::stop_app,
        apps::app_page_ready,
        apps::app_page_answered,
        stream::screen_sources,
        stream::screen_preview,
        stream::screen_snapshot,
        stream::start_screen_share,
        stream::quality::change_share_quality,
        stream::stop_screen_share,
        stream::stop_share_sound,
        stream::privacy::share_privacy,
        stream::privacy::cancel_share_change,
        viewer::open_stream_viewer,
        viewer::playback_quality,
        viewer::presentation::viewer_sound,
        viewer::presentation::popup_playback,
        viewer::presentation::position_viewer,
        viewer::presentation::viewer_action,
        viewer::stream_viewers,
        updates::get_update_channel,
        updates::set_update_channel,
        updates::check_update,
        updates::download_update,
        updates::install_update,
        activity::activity_snapshot,
        activity::set_activity,
        activity::clear_activity,
        activity::show_activity_on,
        activity::share_games,
        activity::hide_game,
        activity::open_programs,
        activity::add_game,
        activity::remove_game,
        activity::find_game,
        notifications::notification_preferences,
        notifications::save_notification_preferences,
        notifications::test_notification,
        notifications::preview_notification_sound,
        notifications::stop_sound_preview,
        sound_packs::sound_packs,
        sound_packs::install_sound_pack,
        sound_packs::remove_sound_pack,
        sound_maker::sound_file_piece,
        sound_maker::stop_sound_file,
        sound_maker::read_sound_file,
        sound_maker::play_sound_file,
        sound_maker::sound_draft,
        sound_maker::name_sound_draft,
        sound_maker::cut_sound,
        sound_maker::clear_sound,
        sound_maker::play_draft_sound,
        sound_maker::discard_sound_draft,
        sound_maker::save_sound_draft,
        sound_maker::share_sound_draft,
        diagnostics::diagnostics_snapshot,
        diagnostics::diagnostics_history,
        diagnostics::diagnostics_selection,
        diagnostics::open_diagnostics,
        diagnostics::open_problem_report,
        diagnostics::take_problem_request,
        diagnostics::finish_problem_report,
        diagnostics::open_diagnostics_folder,
        testing::test_build_identity,
        testing::export_test_report,
        testing::save_problem_report,
        current_app_link,
        file_dialog::needs_native_picker,
        file_dialog::choose_files,
        file_dialog::read_chosen_file,
        profile::pairing::pair_start,
        profile::pairing::pair_join,
        profile::pairing::pair_update,
        profile::create_local_profile,
        profile::management::create_additional_profile,
        profile::get_local_profile,
        profile::management::local_profiles,
        profile::management::remove_local_profile,
        profile::photos::retry_profile_photo,
        profile::photos::load_member_photo,
        profile::relay::removal::remove_sync_server,
        profile::relay::removal::review_sync_copy,
        profile::relay::removal::delete_sync_copy,
        profile::get_profile_details,
        profile::selection::server_profile_choices,
        profile::selection::set_server_default,
        profile::edit_local_profile,
        profile::devices::profile_devices,
        profile::devices::remove_profile_device,
        profile::devices::retry_device_removals,
        profile::devices::remove_unrecognized_device,
        profile::relay::sync_server_list,
        profile::relay::choose_sync_server,
        profile::relay::replace::replace_sync_server,
        profile::relay::check_sync_copy,
        profile::relay::profile_sync_status,
        profile::relay::sync_profile_now,
        profile::backup::save_profile_backup,
        profile::backup::choose_profile_backup,
        profile::backup::restore_profile_backup,
        commands::connect,
        commands::approve_fingerprint,
        commands::disconnect,
        commands::get_snapshot,
        commands::send_message,
        gifs::search_gifs,
        gifs::gif_media,
        commands::create_channel,
        commands::load_history,
        chat::chat_snapshot,
        chat::chat_action,
        chat::pinned_messages,
        chat::message_context,
        chat::load_newer,
        chat::open_chat_link,
        admin::invite_page,
        moderation_admin::get_moderation_page,
        moderation_admin::get_member_devices,
        moderation_admin::remove_member_device,
        moderation_admin::delete_member,
        moderation_admin::moderate_member,
        moderation_admin::get_posting_status,
        server_settings::welcome_page,
        server_settings::get_server_settings,
        server_settings::save_server_settings,
        server_settings::upload_server_icon,
        upload_storage::get_upload_storage,
        upload_storage::upload_period,
        upload_storage::upload_files,
        upload_storage::upload_breakdown,
        upload_storage::review_uploads,
        upload_storage::apply_uploads,
        search::search_messages,
        search::recent_channels,
        role_admin::role_admin_snapshot,
        role_admin::role_admin_action,
        role_admin::role_overrides,
        role_admin::role_access,
        channel_admin::channel_admin_snapshot,
        channel_admin::room_settings_snapshot,
        channel_admin::room_admins,
        channel_admin::room_access,
        channel_admin::channel_admin_action,
        webhooks::webhook_page,
        webhooks::create_server_webhook,
        webhooks::revoke_server_webhook,
        webhooks::preview_webhook_post,
        webhooks::test_webhook_post,
        webhooks::post_waiting_group,
        topics::followed_topics,
        topics::follow_topic,
        server_apps::app_roles,
        server_apps::watch_apps,
        server_apps::watch_app,
        server_apps::unwatch_app,
        server_apps::change_app,
        server_apps::set_app_access,
        server_apps::remove_app,
        server_apps::restore_app,
        server_apps::delete_app,
        server_apps::check_app_file,
        server_apps::install_app,
        server_apps::update_app,
        server_apps::app_file,
        reader::read_picture,
        audit::audit_page,
        admin::create_server_invite,
        admin::revoke_server_invite,
        attachments::attachment_transfer,
        attachments::cancel_attachment,
        attachments::saved_attachment,
        dm::dm_action,
        dm::load_dms,
        emoji::get_emoji,
        emoji::add_emoji,
        emoji::remove_emoji,
        emoji::set_emoji_limits,
        reactions::react,
        reactions::list_reactions,
        reactions::get_reaction_limits,
        reactions::set_reaction_limits,
        onboarding::probe_server,
        onboarding::get_public_server_icon,
        onboarding::use_public_certificate,
        onboarding::remove_server,
        profile::server_password::forget_server_password,
        onboarding::reorder_servers,
        onboarding::rename_server,
        onboarding::rename_on_device,
        voice::get_server_view,
        voice::get_view_updates,
        voice::join_voice,
        voice::leave_voice,
        voice::voice_control,
        voice::member_action,
        audio::audio_environment,
        audio::settings_reset,
        audio::acknowledge_voice_activation,
        audio::save_audio,
        audio::audio_level,
        audio::test_audio,
        audio::stop_audio_test,
        stats::stats_settings,
        stats::stats_page,
        stats::stats_review,
        stats::stats_review_seen,
        stats::picture::save_stats_picture,
        stats::stats_notice,
        stats::set_stats_recording,
        stats::delete_stats,
        input::input_snapshot,
        input::save_shortcuts,
        input::suspend_shortcuts,
        input::capture_shortcut,
        input::cancel_shortcut_capture,
        input::configure_system_shortcuts,
    ]
}

/// Native zoom also adjusts the logical viewport for dialogs, media queries
/// and hit testing. A system theme leaves the window under OS control.
#[tauri::command]
#[allow(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command arguments by value"
)]
fn apply_display(
    window: tauri::WebviewWindow,
    theme: Option<tauri::Theme>,
    size: u8,
    reveal: bool,
) -> Result<(), String> {
    if !matches!(size, 90 | 100 | 110 | 125) {
        return Err("Unsupported display size".into());
    }
    let theme_result = window.set_theme(theme);
    let zoom = f64::from(size) / 100.0;
    let zoom_result = window.set_zoom(zoom);
    // The narrowest layout is as wide as in tauri.conf.json, at any text size.
    let min_result = window.set_min_size(Some(tauri::LogicalSize::new(380.0 * zoom, 600.0)));
    // A platform appearance error must never leave the app invisible.
    if reveal {
        window.show().map_err(|e| e.to_string())?;
    }
    theme_result
        .and(zoom_result)
        .and(min_result)
        .map_err(|e| e.to_string())
}

/// The window tells its saved choice at launch and after each change.
#[tauri::command]
#[allow(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command arguments by value"
)]
fn set_close_to_tray(state: tauri::State<'_, AppState>, enabled: bool) {
    state.close_to_tray.store(enabled, Ordering::Relaxed);
}

/// App state, background tasks, the app menu and the tray.
fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "windows")]
    second_start::accept(&app.config().identifier);
    let state = AppState::open(&app.path().app_data_dir()?)?;
    profile::management::resume_cleanup(&state);
    if let Ok(folder) = app.path().app_log_dir() {
        state.diagnostics.restore(&folder);
    }
    app.manage(state);
    apps::init(app.handle());
    // macOS dispatches URL opens to the running app without a second
    // process. The main window may be minimized or hidden in the tray.
    #[cfg(target_os = "macos")]
    {
        use tauri_plugin_deep_link::DeepLinkExt;
        let handle = app.handle().clone();
        app.deep_link()
            .on_open_url(move |_| show_main_window(&handle));
    }
    views::watch_directory(app.handle().clone());
    input::init(app.handle());
    notifications::init(app.handle());
    tauri::async_runtime::spawn(activity::watch(app.handle().clone()));
    tauri::async_runtime::spawn(profile::relay::watch(app.handle().clone()));
    tauri::async_runtime::spawn(voice::watch(app.handle().clone()));
    tauri::async_runtime::spawn(diagnostics::watch(app.handle().clone()));
    tauri::async_runtime::spawn(stats::watch(app.handle().clone()));
    tauri::async_runtime::spawn(stats::text::watch(app.handle().clone()));
    let about = PredefinedMenuItem::about(
        app,
        Some("About this test build"),
        Some(build_identity::about()),
    )?;
    let app_menu = Menu::default(app.handle())?;
    let diagnostics = MenuItem::with_id(app, "diagnostics", "Diagnostics", true, None::<&str>)?;
    app_menu.append(&Submenu::with_items(
        app,
        "Build",
        true,
        &[&about, &diagnostics],
    )?)?;
    app.set_menu(app_menu)?;
    app.on_menu_event(|app, event| {
        if event.id.as_ref() == "diagnostics" {
            // Webview creation must not block the menu callback on Windows.
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if diagnostics::open_diagnostics(app).await.is_err() {
                    eprintln!("Could not open Diagnostics");
                }
            });
        }
    });
    let show = MenuItem::with_id(app, "show", "Show Sideband", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let mute = CheckMenuItem::with_id(app, "mute", "Mute microphone", false, false, None::<&str>)?;
    let deafen = CheckMenuItem::with_id(app, "deafen", "Deafen", false, false, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &mute, &deafen, &about, &quit])?;
    app.manage(input::TrayControls { mute, deafen });
    let mut tray = TrayIconBuilder::new()
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "mute" => input::toggle(app, false),
            "deafen" => input::toggle(app, true),
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// Whether `event` on window `label` should recheck global input access.
fn rechecks_input(label: &str, event: &WindowEvent) -> bool {
    label == "main" && matches!(event, WindowEvent::Focused(true))
}

/// Closing the main window hides it to the tray, or quits when that is off.
/// Focusing it rechecks global input access (Input Monitoring on macOS).
fn window_event(window: &tauri::Window, event: &WindowEvent) {
    if rechecks_input(window.label(), event) {
        input::recheck(window.app_handle());
    }
    if let WindowEvent::CloseRequested { api, .. } = event
        && window.label() == "main"
    {
        api.prevent_close();
        // Also before a quit, which can take a moment to leave the servers.
        let _ = window.hide();
        let state = window.state::<AppState>();
        if !state.close_to_tray.load(Ordering::Relaxed) {
            // Destroying the window would leave the app running behind a pop-out.
            window.app_handle().exit(0);
        }
    }
    if window.label() == "main" && matches!(event, WindowEvent::Destroyed) {
        apps::close(window.app_handle());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focusing_the_main_window_rechecks_input_access() {
        assert!(rechecks_input("main", &WindowEvent::Focused(true)));
        assert!(!rechecks_input("main", &WindowEvent::Focused(false)));
        assert!(!rechecks_input("viewer-1", &WindowEvent::Focused(true)));
    }

    #[test]
    fn reopening_shows_a_hidden_main_window_even_beside_a_pop_out() {
        assert!(reopens_main(false, true));
        assert!(reopens_main(true, true), "a pop-out stream is visible");
        assert!(reopens_main(false, false), "the main window is minimized");
        assert!(!reopens_main(true, false));
    }
}
