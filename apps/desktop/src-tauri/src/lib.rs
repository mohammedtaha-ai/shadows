mod app;
mod app_paths;
mod assistant;
pub mod auth;
mod browser;
mod commands;
mod core_connection;
mod desktop_preferences;
pub mod native_login;
mod navigation;
mod open_url;
mod presence;
mod sidecar;
mod windows;

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::hide_main,
            commands::preferences::desktop_preferences,
            commands::preferences::set_desktop_preferences,
            commands::preferences::set_tray_texts,
            commands::desktop::companion_binding,
            commands::desktop::refresh_companion_appearance,
            commands::desktop::select_companion_agent,
            commands::desktop::target_companion_thread,
            commands::desktop::set_companion_previews,
            commands::desktop::navigation_snapshot,
            commands::desktop::ack_navigation,
            commands::desktop::desktop_connection,
            commands::desktop::desktop_connection_config,
            commands::desktop::save_desktop_connection,
            commands::desktop::retry_desktop_connection,
            commands::desktop::restart_desktop_connection,
            commands::desktop::found_programs,
            commands::desktop::use_found_programs,
            commands::desktop::install_adapter,
            commands::desktop::open_external,
            commands::browser::browser_open,
            commands::browser::browser_state,
            commands::browser::browser_navigate,
            commands::browser::browser_act,
            commands::browser::browser_place,
            commands::browser::browser_picture,
            commands::browser::browser_mark,
            commands::browser::browser_mark_change,
            commands::browser::browser_mark_picture,
            commands::auth_action,
            commands::cancel_login,
            commands::aylul_call,
            commands::companion::companion_state,
            commands::companion::companion_panel,
            commands::companion::answer_companion_permission,
            commands::companion::companion_send,
            commands::companion::companion_input,
            commands::companion::companion_ready,
            commands::companion::companion_failed,
            commands::companion::set_companion_visible,
            commands::companion::set_companion_paused,
            commands::companion::drag_companion,
            commands::companion::open_main_from_companion,
            commands::live::share_live_call,
            commands::live::request_live_call,
            commands::live::show_main
        ])
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            let _ = windows::open_main(app);
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        let _ = windows::open_main(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            use tauri::Manager;
            let desktop = app::DesktopApp::start(app)?;
            app.manage(desktop.clone());
            desktop.setup_windows(app)
        })
        .build(tauri::generate_context!())
        .expect("Shadows native runtime failed")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                use tauri::Manager;
                if let Some(desktop) = app.try_state::<std::sync::Arc<app::DesktopApp>>() {
                    desktop.stop();
                }
            }
        });
}
