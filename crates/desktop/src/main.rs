#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Signal hybrid-GPU drivers (NVIDIA Optimus / AMD PowerXpress) to prefer the discrete GPU.
#[cfg(windows)]
#[unsafe(no_mangle)]
#[used]
#[allow(non_upper_case_globals)]
pub static NvOptimusEnablement: u32 = 1;

#[cfg(windows)]
#[unsafe(no_mangle)]
#[used]
#[allow(non_upper_case_globals)]
pub static AmdPowerXpressRequestHighPerformance: i32 = 1;

mod close;
#[cfg(test)]
mod command_tests;
#[cfg(test)]
mod coverage_tests;
#[cfg(test)]
mod coverage_tests_v2;
mod drop;
#[cfg(feature = "e2e")]
mod e2e;
mod files;
mod jobs;
mod language_manager;
mod media_stream;
mod model_manager;
mod preferences;
mod preview_transport;
mod queue;
#[cfg(test)]
mod queue_tests;
mod recognition;
#[cfg(test)]
mod recognition_tests;
mod resume;
#[cfg(test)]
mod resume_tests;
mod runtime_manager;
mod state;
#[cfg(test)]
mod update_tests;
mod updates;
mod visual_retry;
mod wgpu_stage;

use state::Host;
use tauri::{Emitter, Manager};

#[tauri::command]
fn log_graphics_renderer(host: tauri::State<'_, Host>, renderer: String) {
    let clean: String = renderer
        .chars()
        .filter(|c| !c.is_control())
        .take(200)
        .collect();
    if !clean.trim().is_empty() {
        host.0
            .log
            .event("INFO", "GPU", &format!("WebGL renderer={clean}"));
    }
}

#[tauri::command]
fn set_unsaved(
    host: tauri::State<'_, Host>,
    dirty: bool,
    review_dirty: Option<bool>,
) -> state::Result<()> {
    use std::sync::atomic::Ordering::Release;
    let host = host.inner();
    host.0
        .extract_only_dirty
        .store(dirty && review_dirty == Some(false), Release);
    host.0.unsaved.store(dirty, Release);
    Ok(())
}

#[tauri::command]
fn restart_app(app: tauri::AppHandle, host: tauri::State<'_, Host>) -> state::Result<()> {
    let host = host.inner();
    if host.0.unsaved.load(std::sync::atomic::Ordering::Acquire) {
        return Err("Save or discard the current corrections before restarting".into());
    }
    host.0
        .log
        .event("INFO", "DESKTOP", "phase=restart-requested");
    let host = host.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = close::request_exit(app.clone(), host.clone(), true).await {
            use tauri_plugin_dialog::DialogExt;
            host.0.log.event("WARNING", "DESKTOP", &error);
            app.dialog()
                .message(error)
                .title("Restart deferred")
                .show(|_| {});
        }
    });
    Ok(())
}

const REPOSITORY_URL: &str = "https://github.com/KiaroSama/Numera-Video-Sub-Finder";

#[tauri::command]
fn open_repository() -> crate::state::Result<()> {
    #[cfg(windows)]
    {
        #[link(name = "shell32")]
        unsafe extern "system" {
            fn ShellExecuteW(
                hwnd: *mut std::ffi::c_void,
                operation: *const u16,
                file: *const u16,
                parameters: *const u16,
                directory: *const u16,
                show_cmd: i32,
            ) -> isize;
        }
        let op: Vec<u16> = "open\0".encode_utf16().collect();
        let url: Vec<u16> = format!("{REPOSITORY_URL}\0").encode_utf16().collect();
        // SAFETY: Both strings are valid NUL-terminated UTF-16 buffers kept alive during the call.
        let code = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                url.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            )
        };
        if code <= 32 {
            return Err(format!(
                "Could not open browser (ShellExecuteW code {code})"
            ));
        }
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(REPOSITORY_URL)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(REPOSITORY_URL)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn window_minimize(window: tauri::WebviewWindow) -> state::Result<()> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
fn window_toggle_maximize(window: tauri::WebviewWindow) -> state::Result<bool> {
    if window.is_maximized().map_err(|e| e.to_string())? {
        window.unmaximize().map_err(|e| e.to_string())?;
        Ok(false)
    } else {
        window.maximize().map_err(|e| e.to_string())?;
        Ok(true)
    }
}

#[tauri::command]
fn window_is_maximized(window: tauri::WebviewWindow) -> state::Result<bool> {
    window.is_maximized().map_err(|e| e.to_string())
}

#[tauri::command]
fn window_start_dragging(window: tauri::WebviewWindow) -> state::Result<()> {
    window.start_dragging().map_err(|e| e.to_string())
}

#[tauri::command]
fn window_close(app: tauri::AppHandle, host: tauri::State<'_, Host>) -> state::Result<()> {
    close::request(&app, host.inner());
    Ok(())
}

#[tauri::command]
fn ui_ready(
    window: tauri::WebviewWindow,
    host: tauri::State<'_, Host>,
    theme: String,
) -> state::Result<()> {
    let host = host.inner();
    host.0
        .log
        .event("INFO", "DESKTOP", "phase=ui-ready-received");
    enforce_frameless_chrome(&window, host);
    apply_window_theme(&window, host, &theme)?;
    window.show().map_err(|e| {
        host.0
            .log
            .event("ERROR", "DESKTOP", "phase=window-show-failed");
        e.to_string()
    })?;
    host.0
        .log
        .event("INFO", "DESKTOP", "phase=window-show-accepted");
    #[cfg(not(feature = "e2e"))]
    if std::env::var_os("NVSF_NO_MAXIMIZE").is_none()
        && nvsf_app::updates::preferences(&host.0.paths).is_ok_and(|p| p.start_maximized)
        && let Err(error) = window.maximize()
    {
        host.0.log.event(
            "WARNING",
            "DESKTOP",
            &format!("phase=window-maximize-failed error={error}"),
        );
    }
    enforce_frameless_chrome(&window, host);
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || updates::schedule(&app));
    Ok(())
}

fn enforce_frameless_chrome(window: &tauri::WebviewWindow, host: &Host) {
    if let Err(error) = window.set_decorations(false) {
        host.0.log.event(
            "WARNING",
            "DESKTOP",
            &format!("phase=set-decorations-false-failed error={error}"),
        );
    }
    #[cfg(windows)]
    {
        let native = window.clone();
        let log = host.0.log.clone();
        let _ = window.run_on_main_thread(move || {
            use std::{ffi::c_void, ptr};
            #[link(name = "user32")]
            unsafe extern "system" {
                fn GetWindowLongW(hwnd: *mut c_void, index: i32) -> i32;
                fn SetWindowLongW(hwnd: *mut c_void, index: i32, new_long: i32) -> i32;
                fn SetWindowPos(
                    hwnd: *mut c_void,
                    after: *mut c_void,
                    x: i32,
                    y: i32,
                    cx: i32,
                    cy: i32,
                    flags: u32,
                ) -> i32;
            }
            const GWL_STYLE: i32 = -16;
            const WS_CAPTION: i32 = 0x00C0_0000;
            const WS_THICKFRAME: i32 = 0x0004_0000;
            const WS_SYSMENU: i32 = 0x0008_0000;
            const WS_MINIMIZEBOX: i32 = 0x0002_0000;
            const WS_MAXIMIZEBOX: i32 = 0x0001_0000;
            const SWP_NOSIZE: u32 = 0x0001;
            const SWP_NOMOVE: u32 = 0x0002;
            const SWP_NOZORDER: u32 = 0x0004;
            const SWP_NOACTIVATE: u32 = 0x0010;
            const SWP_FRAMECHANGED: u32 = 0x0020;

            let Ok(hwnd) = native.hwnd() else {
                return;
            };
            let hwnd = hwnd.0;
            // SAFETY: executed on the main UI thread for a live HWND; flags keep Aero resize/snap.
            unsafe {
                let style = GetWindowLongW(hwnd, GWL_STYLE);
                let next = (style & !WS_CAPTION)
                    | WS_THICKFRAME
                    | WS_SYSMENU
                    | WS_MINIMIZEBOX
                    | WS_MAXIMIZEBOX;
                if next != style {
                    SetWindowLongW(hwnd, GWL_STYLE, next);
                    SetWindowPos(
                        hwnd,
                        ptr::null_mut(),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                    );
                    log.event("INFO", "DESKTOP", "phase=frameless-chrome-enforced");
                }
            }
        });
    }
}

fn apply_window_theme(
    window: &tauri::WebviewWindow,
    host: &Host,
    theme: &str,
) -> state::Result<()> {
    let theme = match theme {
        "dark" => Some(tauri::Theme::Dark),
        "light" => Some(tauri::Theme::Light),
        "system" => None,
        _ => return Err("Unknown theme; choose dark, light or system".into()),
    };
    window.set_theme(theme).map_err(|error| {
        host.0
            .log
            .event("ERROR", "DESKTOP", "phase=theme-apply-failed");
        error.to_string()
    })?;
    #[cfg(windows)]
    {
        let native = window.clone();
        let log = host.0.log.clone();
        window
            .run_on_main_thread(move || {
                if let Err(error) = refresh_titlebar(&native, theme) {
                    log.event("WARNING", "DESKTOP", &error);
                }
            })
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[cfg(windows)]
fn refresh_titlebar(
    window: &tauri::WebviewWindow,
    theme: Option<tauri::Theme>,
) -> state::Result<()> {
    use std::{ffi::c_void, ptr};
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            attribute: u32,
            value: *const c_void,
            len: u32,
        ) -> i32;
    }
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    let hwnd = window.hwnd().map_err(|error| error.to_string())?.0;
    let use_dark = i32::from(match theme {
        Some(theme) => theme == tauri::Theme::Dark,
        None => window.theme().map_err(|error| error.to_string())? == tauri::Theme::Dark,
    });
    // Avoid SWP_FRAMECHANGED/RDW_FRAME on frameless windows: those trigger Win32
    // to repaint native WS_CAPTION chrome over the custom title bar.
    // SAFETY: live window on its event thread; BOOL lives for the call.
    let applied = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            ptr::from_ref(&use_dark).cast(),
            4,
        )
    };
    if applied < 0 {
        return Err("Windows could not refresh the window border theme".into());
    }
    Ok(())
}

#[tauri::command]
async fn set_window_theme(
    window: tauri::WebviewWindow,
    host: tauri::State<'_, Host>,
    theme: String,
) -> state::Result<()> {
    apply_window_theme(&window, host.inner(), &theme)
}

#[tauri::command]
fn set_window_fullscreen(window: tauri::WebviewWindow, fullscreen: bool) -> state::Result<bool> {
    window
        .set_fullscreen(fullscreen)
        .map_err(|error| error.to_string())?;
    Ok(window.is_fullscreen().unwrap_or(fullscreen))
}

const EMBEDDED_LOGO_SVG: &[u8] = include_bytes!("../../../assets/logo.svg");

#[tauri::command]
async fn take_startup_project(
    host: tauri::State<'_, Host>,
) -> state::Result<Option<nvsf_core::Project>> {
    let host = host.inner().clone();
    state::blocking(move || {
        let path = state::lock(&host.0.startup_project)?.take();
        path.map(|path| files::open_project_file(&host, &path))
            .transpose()
    })
    .await
}

fn startup_project(
    args: impl IntoIterator<Item = std::ffi::OsString>,
) -> Option<std::path::PathBuf> {
    args.into_iter().map(std::path::PathBuf::from).find(|path| {
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("nvsf"))
            && path.is_file()
    })
}

#[cfg(test)]
#[test]
fn startup_project_selects_first_existing_nvsf_argument() {
    let root = tempfile::tempdir().unwrap();
    let missing = root.path().join("missing.nvsf");
    let directory = root.path().join("directory.nvsf");
    let unrelated = root.path().join("video.mp4");
    let first = root.path().join("پروژه with spaces.NVSF");
    let second = root.path().join("second.nvsf");
    std::fs::create_dir(&directory).unwrap();
    for path in [&unrelated, &first, &second] {
        std::fs::write(path, b"project").unwrap();
    }
    let args = [&missing, &directory, &unrelated, &first, &second];
    assert_eq!(
        startup_project(args.map(|path| path.as_os_str().to_owned())),
        Some(first)
    );
}

fn main() {
    std::hint::black_box(EMBEDDED_LOGO_SVG);
    let started = std::time::Instant::now();
    eprintln!(
        "[INFO] [DESKTOP] phase=paths-start pid={}",
        std::process::id()
    );
    let paths = match nvsf_app::Paths::new(None) {
        Ok(paths) => paths,
        Err(e) => {
            eprintln!("Unable to initialize writable application data: {e}");
            std::process::exit(1);
        }
    };
    let log = nvsf_app::logging::Log::new(&paths, "nvsf-desktop");
    log.event(
        "INFO",
        "DESKTOP",
        &format!(
            "phase=paths-ready elapsed_ms={} pid={}",
            started.elapsed().as_millis(),
            std::process::id()
        ),
    );
    let setup_log = log.clone();
    let page_log = log.clone();
    let startup_project = startup_project(std::env::args_os().skip(1));
    let builder = tauri::Builder::default()
        .register_asynchronous_uri_scheme_protocol("nvsf-media", |ctx, request, responder| {
            let host = ctx
                .app_handle()
                .try_state::<Host>()
                .map(|state| state.inner().clone());
            tauri::async_runtime::spawn_blocking(move || {
                let response = host.as_ref().map_or_else(
                    || media_stream::unavailable(tauri::http::StatusCode::SERVICE_UNAVAILABLE),
                    |host| media_stream::handle(host, request),
                );
                responder.respond(response);
            });
        })
        .on_page_load(move |_webview, payload| {
            let phase = match payload.event() {
                tauri::webview::PageLoadEvent::Started => "phase=page-load-started",
                tauri::webview::PageLoadEvent::Finished => "phase=page-load-finished",
            };
            page_log.event("INFO", "DESKTOP", phase);
        })
        .setup(move |app| {
            setup_log.event("INFO", "DESKTOP", "phase=setup-entered");
            let mut paths = paths.clone();
            if std::env::var_os("NVSF_RUNTIME_ROOT").is_none()
                && let Ok(resources) = app.path().resource_dir()
            {
                paths.use_bundled_runtimes(&resources.join("runtimes"))?;
            }
            // Portable packages retain sibling/managed runtime resolution;
            // doctor still validates the selected runtime files.
            let startup_prefs = nvsf_app::updates::preferences(&paths).unwrap_or_default();
            nvsf_app::gpu_paths::sync_app_gpu_preferences(
                startup_prefs.prefer_high_performance_gpu,
            );
            let host = Host::new(paths, setup_log.clone());
            *state::lock(&host.0.startup_project)? = startup_project;
            if !app.manage(host.0.project_files.clone()) || !app.manage(host) {
                return Err("Native workspace state was already managed".into());
            }
            #[cfg(feature = "e2e")]
            eprintln!(
                "[unix_ms={}] [INFO] [DESKTOP] phase=host-managed pid={}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis(),
                std::process::id()
            );
            setup_log.event("INFO", "DESKTOP", "phase=host-managed");
            if let Some(window) = app.get_webview_window("main") {
                window.set_title(&format!(
                    "Numera Video Sub Finder (v{})",
                    env!("CARGO_PKG_VERSION")
                ))?;
                if let Some(host) = app.try_state::<Host>() {
                    enforce_frameless_chrome(&window, host.inner());
                }
                let stage = wgpu_stage::WgpuStage::attach(&window, &setup_log);
                let _ = app.manage(stage);
            } else {
                let _ = app.manage(wgpu_stage::WgpuStage::disabled("no-main-window"));
            }
            Ok(())
        })
        .manage(close::CloseSession::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build());
    #[cfg(feature = "e2e")]
    let builder = builder.plugin(tauri_plugin_webdriver::init());
    macro_rules! commands {
        ($($extra:path),* $(,)?) => { tauri::generate_handler![
            ui_ready,
            window_minimize,
            window_toggle_maximize,
            window_is_maximized,
            window_start_dragging,
            window_close,
            set_window_theme,
            set_window_fullscreen,
            files::bind_project_source,
            set_unsaved,
            restart_app,
            close::confirm_close,
            updates::update_status,
            updates::check_updates,
            updates::set_update_checks,
            updates::download_update,
            updates::install_update,
            updates::cancel_update,
            updates::save_update,
            files::pick_source,
            drop::accept_dropped_paths,
            files::choose_output,
            files::preview_frame,
            preview_transport::preview_transport,
            preview_transport::preview_thumbnail,
            files::preview_initial_frame,
            jobs::start_job,
            queue::queue_list,
            queue::queue_add,
            queue::queue_remove,
            queue::queue_regrant,
            queue::queue_start,
            resume::pick_checkpoint,
            jobs::job_status,
            jobs::control_job,
            files::current_project,
            files::replace_project,
            files::save_project,
            files::save_project_as,
            files::export_project,
            files::pick_project,
            take_startup_project,
            files::list_history,
            files::open_history,
            jobs::model_catalog,
            language_manager::language_catalog,
            language_manager::install_language,
            language_manager::import_language,
            language_manager::export_language,
            language_manager::remove_language,
            preferences::get_preferences,
            preferences::save_preferences,
            preferences::pick_folder,
            preferences::clear_cache,
            open_repository,
            model_manager::install_models,
            model_manager::cancel_model_install,
            model_manager::import_model,
            model_manager::export_model,
            jobs::doctor,
            runtime_manager::repair_runtimes,
            log_graphics_renderer,
            wgpu_stage::wgpu_status,
            wgpu_stage::sync_wgpu_viewport,
            wgpu_stage::clear_wgpu_frame,
            preview_transport::preview_transport_wgpu,
            recognition::suggest_regions,
            recognition::recognize_cue,
            recognition::cue_evidence,
            visual_retry::install_visual_retry,
            visual_retry::cancel_visual_retry,
            visual_retry::propose_visual_retry,
            $($extra),*
        ] };
    }
    #[cfg(feature = "e2e")]
    let builder = builder.invoke_handler(commands![
        e2e::e2e_fixture,
        e2e::e2e_drop_fixture,
        e2e::e2e_save_edits,
        e2e::e2e_focus,
        e2e::e2e_close_probe,
        e2e::e2e_request_close,
    ]);
    #[cfg(not(feature = "e2e"))]
    let builder = builder.invoke_handler(commands![]);
    log.event("INFO", "DESKTOP", "phase=native-build-started");
    let context = tauri::generate_context!();
    log.event("INFO", "DESKTOP", "phase=native-context-ready");
    let app = match builder.build(context) {
        Ok(app) => app,
        Err(error) => {
            log.event("ERROR", "DESKTOP", "phase=native-build-failed");
            eprintln!("Native desktop initialization failed: {error}");
            std::process::exit(1);
        }
    };
    log.event("INFO", "DESKTOP", "phase=native-build-returned");
    app.run(move |app, event| {
        // Tauri manages Host in setup during Ready, after Builder::build returns.
        let Some(shutdown) = app.try_state::<Host>().map(|state| state.inner().clone()) else {
            return;
        };
        match event {
            tauri::RunEvent::ExitRequested { api, .. } => {
                if !shutdown
                    .0
                    .exit_approved
                    .load(std::sync::atomic::Ordering::Acquire)
                {
                    api.prevent_exit();
                    close::request(app, &shutdown);
                }
            }
            tauri::RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::CloseRequested { api, .. },
                ..
            } if label == "main" => {
                shutdown
                    .0
                    .log
                    .event("INFO", "DESKTOP", "phase=native-close-received");
                api.prevent_close();
                close::request(app, &shutdown);
            }
            tauri::RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::DragDrop(drop_event),
                ..
            } if label == "main" => match drop_event {
                tauri::DragDropEvent::Enter { .. } | tauri::DragDropEvent::Over { .. } => {
                    let _ = app.emit("nvsf://drag-state", true);
                }
                tauri::DragDropEvent::Leave => {
                    let _ = app.emit("nvsf://drag-state", false);
                }
                tauri::DragDropEvent::Drop { paths, .. } => {
                    let _ = app.emit("nvsf://drag-state", false);
                    if let Err(error) = drop::publish_native_drop(app, &shutdown, paths) {
                        shutdown.0.log.event("ERROR", "DROP", &error);
                    }
                }
                _ => {}
            },
            tauri::RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::Resized(size),
                ..
            } if label == "main" => {
                if let Some(stage) = app.try_state::<wgpu_stage::WgpuStage>() {
                    stage.resize(size.width, size.height);
                }
            }
            tauri::RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::Destroyed,
                ..
            } if label == "main" => {
                if let Some(stage) = app.try_state::<wgpu_stage::WgpuStage>() {
                    stage.shutdown();
                }
            }
            tauri::RunEvent::Exit => {
                if let Some(stage) = app.try_state::<wgpu_stage::WgpuStage>() {
                    stage.shutdown();
                }
                if let Some(host) = app.try_state::<Host>() {
                    host.inner()
                        .0
                        .log
                        .event("INFO", "DESKTOP", "Native event loop exited");
                }
            }
            _ => {}
        }
    });
}
