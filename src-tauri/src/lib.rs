use tauri::Manager;

mod accio;
mod account_keys;
mod api_endpoints;
mod external_api;
mod provider_native_draft;
mod provider_claude_editor;
mod api_address_probe;
mod api_test;
mod app_paths;
mod auth;
mod auth_browser;
mod claude;
mod codex;
mod codex_editor;
mod codex_overrides;
mod remembered_login;
mod desktop_settings;
mod environments;
mod error;
mod feedback;
mod installer_download;
mod model_fetch;
mod native_locale;
mod network;
mod process_manager;
mod tool_registry;
mod tool_terminal;
mod tools;
mod tool_minimax;
mod tool_grok;
mod tool_copilot;
mod tool_desktop_gateway;
mod tool_config_io;
mod website_import;
mod tool_env;
mod tool_zcode;
mod tool_deepseek;
mod tool_probe;
mod updater;
mod workbuddy;
mod workbuddy_probe;

#[tauri::command]
async fn tool_cli_available(tool_id: String) -> Result<bool, String> {
    tokio::task::spawn_blocking(move || tool_terminal::available(&tool_id)).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn launch_tool_cli(tool_id: String) -> Result<(), String> {
    api_endpoints::validate_workspace(if tool_id == "claude_code" { "claude" } else { &tool_id }).await?;
    tokio::task::spawn_blocking(move || tool_terminal::launch(&tool_id)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_app_paths() -> app_paths::AppPathsConfig {
    app_paths::load_app_paths()
}

#[tauri::command]
fn get_tool_catalog() -> Vec<tool_registry::ToolMetadata> {
    tool_registry::catalog().to_vec()
}

#[tauri::command]
fn get_tool_config(tool_id: String) -> Result<tools::ToolConfigState, String> {
    tools::get_config(&tool_id)
}

#[tauri::command]
async fn test_tool_config(payload: tools::ToolConfigPayload) -> Result<tool_probe::ProbeResult, String> {
    tool_probe::test(payload).await
}

#[tauri::command]
async fn fetch_tool_models(payload: tools::ToolConfigPayload) -> Result<Vec<model_fetch::FetchedModel>, String> {
    let (payload, key) = tokio::task::spawn_blocking(move || {
        let key = tools::model_list_key(&payload)?;
        Ok::<_, String>((payload, key))
    }).await.map_err(|_| "读取模型凭据任务失败")??;
    external_api::require_saved(&payload.base_url,&key).await?;
    model_fetch::fetch_models_for(&payload.tool_id, &payload.base_url, &key).await
}

#[tauri::command]
async fn save_tool_config(payload: tools::ToolConfigPayload) -> Result<(), String> {
    external_api::require_saved(&payload.base_url,&tools::probe_key(&payload)?).await?;
    tokio::task::spawn_blocking(move || tools::save_config(payload))
        .await
        .map_err(|e| format!("配置任务执行异常: {e}"))?
}

#[tauri::command]
fn save_app_paths(config: app_paths::AppPathsConfig) -> Result<(), error::AppError> {
    app_paths::save_app_paths(&config)
}

#[tauri::command]
fn detect_app_path(app_type: String) -> Result<app_paths::DetectedPathInfo, String> {
    match app_type.as_str() {
        "claude" => Ok(app_paths::detect_claude_cli_path()),
        "codex" => Ok(app_paths::detect_codex_cli_path()),
        "chatgpt" => Ok(app_paths::detect_chatgpt_client_path()),
        "workbuddy" => Ok(app_paths::detect_workbuddy_client_path()),
        "acciowork" => Ok(app_paths::detect_accio_client_path()),
        _ => Err(format!("未知应用类型: {}", app_type)),
    }
}

#[tauri::command]
fn detect_all_app_paths() -> Vec<app_paths::DetectedPathInfo> {
    app_paths::detect_all_app_paths()
}

#[tauri::command]
fn browse_app_path(app_type: String) -> Result<Option<String>, String> {
    app_paths::browse_path_dialog(&app_type)
}

#[tauri::command]
fn check_app_process_status(app_type: String) -> bool {
    app_paths::is_target_running(&app_type)
}

#[tauri::command]
async fn restart_target_app(
    app_type: String,
    custom_path: Option<String>,
) -> Result<String, String> {
    api_endpoints::validate_workspace(&app_type).await?;
    tokio::task::spawn_blocking(move || {
        process_manager::restart_target_app(&app_type, custom_path.as_deref())
    })
    .await
    .map_err(|e| format!("进程任务执行异常: {}", e))?
}

#[tauri::command]
async fn execute_in_terminal(command: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || process_manager::execute_in_terminal(&command))
        .await
        .map_err(|e| format!("终端启动异常: {}", e))?
}

#[tauri::command]
async fn launch_app(app_type: String, custom_path: Option<String>) -> Result<String, String> {
    api_endpoints::validate_workspace(&app_type).await?;
    if app_type == "acciowork" && !accio::is_bridge_running() {
        let config = accio::config::load_accio_config();
        accio::start_bridge(Some(config.bridge_port)).await?;
    }
    tokio::task::spawn_blocking(move || {
        process_manager::launch_app(&app_type, custom_path.as_deref())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn fetch_latest_installer_info(
    app_type: String,
) -> Result<installer_download::AppInstallerInfo, String> {
    installer_download::fetch_latest_installer_info(&app_type).await
}

#[tauri::command]
async fn download_installer_file(
    app_type: String,
    on_event: tauri::ipc::Channel<installer_download::AppDownloadEvent>,
) -> Result<String, String> {
    installer_download::download_installer_file(app_type, on_event).await
}

#[tauri::command]
async fn run_installer_file(file_path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || installer_download::run_installer_file(file_path))
        .await
        .map_err(|e| format!("执行安装程序异常: {}", e))?
}

#[tauri::command]
async fn show_file_in_folder(file_path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || installer_download::show_file_in_folder(file_path))
        .await
        .map_err(|e| format!("定位文件异常: {}", e))?
}

#[tauri::command]
async fn open_system_uri(uri: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || installer_download::open_system_uri(uri))
        .await
        .map_err(|e| format!("调起系统协议异常: {}", e))?
}

#[tauri::command]
async fn get_codex_config() -> Result<codex::CodexConfig, error::AppError> {
    let mut c=codex::get_codex_config()?;
    if !c.api_key.is_empty() && api_endpoints::require_builtin(&c.base_url,&c.api_key).await.is_err(){c.api_key.clear();}
    Ok(c)
}

#[tauri::command]
async fn set_codex_config(
    url: String,
    api_key: String,
    model: Option<String>,
) -> Result<(), error::AppError> {
    api_endpoints::require_builtin(&url, &api_key)
        .await
        .map_err(error::AppError::Other)?;
    codex::set_codex_config(url, api_key, model)
}

#[tauri::command]
async fn get_claude_config() -> Result<claude::ClaudeConfig, error::AppError> {
    let mut c=claude::get_claude_config()?;
    if !c.api_key.is_empty() && api_endpoints::require_builtin(&c.base_url,&c.api_key).await.is_err(){c.api_key.clear();}
    Ok(c)
}

#[tauri::command]
async fn set_claude_config(
    url: String,
    api_key: String,
    model: Option<String>,
) -> Result<(), error::AppError> {
    api_endpoints::require_builtin(&url, &api_key)
        .await
        .map_err(error::AppError::Other)?;
    claude::set_claude_config(url, api_key, model)
}

#[tauri::command]
async fn get_workbuddy_config() -> Result<workbuddy::WorkbuddyUIConfig, error::AppError> {
    let mut c=workbuddy::get_workbuddy_config()?;
    if !c.api_key.is_empty() && api_endpoints::require_builtin(&c.base_url,&c.api_key).await.is_err(){c.api_key.clear();}
    for entry in &mut c.configured_models {
        if let Some(key)=&entry.api_key {
            let url=entry.url.trim_end_matches('/').strip_suffix("/chat/completions").unwrap_or(&entry.url);
            if api_endpoints::require_builtin(url,key).await.is_err(){entry.api_key=None;}
        }
    }
    Ok(c)
}

#[tauri::command]
async fn set_workbuddy_config(
    payload: workbuddy::WorkbuddySavePayload,
) -> Result<(), error::AppError> {
    api_endpoints::require_builtin(&payload.url, &payload.api_key)
        .await
        .map_err(error::AppError::Other)?;
    workbuddy::set_workbuddy_config(payload)
}

#[tauri::command]
fn delete_workbuddy_model(
    model_id: String,
) -> Result<Vec<workbuddy::WorkbuddyModelEntry>, error::AppError> {
    workbuddy::delete_workbuddy_model(model_id)
}

#[tauri::command]
async fn check_for_updates() -> Result<updater::UpdateInfo, String> {
    updater::check_for_updates().await
}

#[tauri::command]
async fn download_and_install_update(
    version: String,
    on_event: tauri::ipc::Channel<updater::UpdateDownloadEvent>,
) -> Result<(), String> {
    updater::download_and_install_update(version, on_event).await
}

#[tauri::command]
async fn check_bob_api_network() -> network::NetworkStatus {
    network::check_bob_api_network().await
}

#[tauri::command]
async fn test_codex_config(url: String, api_key: String, model: String) -> api_test::ApiTestResult {
    api_test::test_codex_config(url, api_key, model).await
}

#[tauri::command]
async fn test_claude_config(
    url: String,
    api_key: String,
    model: String,
) -> api_test::ApiTestResult {
    api_test::test_claude_config(url, api_key, model).await
}

#[tauri::command]
async fn test_codex_stream(
    url: String,
    api_key: String,
    model: String,
    on_event: tauri::ipc::Channel<api_test::TestStreamEvent>,
) -> api_test::ApiTestResult {
    api_test::test_codex_stream(url, api_key, model, on_event).await
}

#[tauri::command]
async fn test_claude_stream(
    url: String,
    api_key: String,
    model: String,
    on_event: tauri::ipc::Channel<api_test::TestStreamEvent>,
) -> api_test::ApiTestResult {
    api_test::test_claude_stream(url, api_key, model, on_event).await
}

#[tauri::command]
async fn test_workbuddy_stream(
    url: String,
    api_key: String,
    model: String,
    on_event: tauri::ipc::Channel<api_test::TestStreamEvent>,
) -> api_test::ApiTestResult {
    api_test::test_workbuddy_stream(url, api_key, model, on_event).await
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct AccioBridgeStatus {
    pub is_running: bool,
    pub port: Option<u16>,
}

#[tauri::command]
async fn get_accio_config() -> accio::AccioUIConfig {
    let running = accio::is_bridge_running();
    let port = accio::get_bridge_port();
    let mut c=accio::get_accio_ui_config(running,port);
    if !c.api_key.is_empty() && api_endpoints::require_builtin(&c.base_url,&c.api_key).await.is_err(){c.api_key.clear();}
    c
}

#[tauri::command]
async fn set_accio_config(config: accio::AccioConfig) -> Result<(), error::AppError> {
    api_endpoints::require_builtin(&config.base_url, &config.api_key)
        .await
        .map_err(error::AppError::Other)?;
    accio::save_accio_config(&config)
}

#[tauri::command]
async fn start_accio_bridge(port: Option<u16>) -> Result<u16, String> {
    accio::start_bridge(port).await
}

#[tauri::command]
async fn stop_accio_bridge() -> Result<(), String> {
    accio::stop_bridge().await
}

#[tauri::command]
fn get_accio_bridge_status() -> AccioBridgeStatus {
    AccioBridgeStatus {
        is_running: accio::is_bridge_running(),
        port: accio::get_bridge_port(),
    }
}

#[tauri::command]
async fn test_accio_stream(
    url: String,
    api_key: String,
    model: String,
    on_event: tauri::ipc::Channel<api_test::TestStreamEvent>,
) -> api_test::ApiTestResult {
    api_test::test_accio_stream(url, api_key, model, on_event).await
}

#[tauri::command]
async fn fetch_codex_models(
    url: String,
    api_key: String,
) -> Result<Vec<model_fetch::FetchedModel>, String> {
    model_fetch::fetch_models(&url, &api_key).await
}

#[tauri::command]
async fn fetch_claude_models(
    url: String,
    api_key: String,
) -> Result<Vec<model_fetch::FetchedModel>, String> {
    model_fetch::fetch_models_for("claude", &url, &api_key).await
}

#[tauri::command]
async fn fetch_workspace_models(
    agent: String,
    url: String,
    api_key: String,
) -> Result<Vec<model_fetch::FetchedModel>, String> {
    if !["codex", "claude", "workbuddy", "acciowork"].contains(&agent.as_str()) {
        return Err("Unknown workspace".into());
    }
    model_fetch::fetch_models_for(&agent, &url, &api_key).await
}

#[tauri::command]
async fn open_url(url: String) -> Result<(), String> {
    let trimmed = url.trim().to_string();
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        return Err("Only http and https URLs are allowed".to_string());
    }
    tokio::task::spawn_blocking(move || opener::open(&trimmed).map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn open_config_file(path: String) -> Result<(), String> {
    let trimmed = path.trim().to_string();
    if trimmed.is_empty() {
        return Err("配置文件路径为空".to_string());
    }

    let expanded_path = if trimmed.starts_with("~/") || trimmed.starts_with("~\\") {
        if let Some(home) = dirs::home_dir() {
            home.join(&trimmed[2..])
        } else {
            std::path::PathBuf::from(&trimmed)
        }
    } else if trimmed == "~" {
        dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from(&trimmed))
    } else {
        std::path::PathBuf::from(&trimmed)
    };

    if !expanded_path.exists() {
        return Err(format!("配置文件不存在: {}", expanded_path.display()));
    }

    tokio::task::spawn_blocking(move || match opener::open(&expanded_path) {
        Ok(()) => Ok(()),
        Err(open_err) => {
            log::warn!(
                "opener::open 失败 ({:?})，尝试系统后备方案打开: {}",
                open_err,
                expanded_path.display()
            );

            #[cfg(target_os = "windows")]
            {
                if std::process::Command::new("notepad.exe")
                    .arg(&expanded_path)
                    .spawn()
                    .is_ok()
                {
                    return Ok(());
                }
                if std::process::Command::new("explorer.exe")
                    .arg(format!("/select,{}", expanded_path.display()))
                    .spawn()
                    .is_ok()
                {
                    return Ok(());
                }
            }

            #[cfg(target_os = "macos")]
            {
                if std::process::Command::new("open")
                    .arg("-t")
                    .arg(&expanded_path)
                    .spawn()
                    .is_ok()
                {
                    return Ok(());
                }
            }

            #[cfg(target_os = "linux")]
            {
                if std::process::Command::new("xdg-open")
                    .arg(&expanded_path)
                    .spawn()
                    .is_ok()
                {
                    return Ok(());
                }
            }

            Err(format!("无法打开配置文件: {}", open_err))
        }
    })
    .await
    .map_err(|e| format!("打开配置文件任务执行异常: {}", e))?
}

#[tauri::command]
async fn get_site_status() -> Result<auth::SiteStatus, String> {
    auth::get_site_status().await
}

#[tauri::command]
async fn get_encryption_key() -> Result<auth::EncryptionKeyData, String> {
    auth::get_encryption_key().await
}

#[tauri::command]
async fn generate_captcha() -> Result<auth::CaptchaGenerateData, String> {
    auth::generate_captcha().await
}

#[tauri::command]
async fn verify_captcha(captcha_id: String, x: i32, y: i32) -> Result<(), String> {
    auth::verify_captcha(captcha_id, x, y).await
}

#[tauri::command]
async fn login_account(payload: auth::LoginPayload) -> Result<auth::LoginResult, String> {
    auth::login(payload).await
}

#[tauri::command]
async fn login_2fa(flow_token: String, code: String) -> Result<auth::LoginSuccessData, String> {
    auth::login_2fa(flow_token, code).await
}

#[tauri::command]
async fn get_auth_state() -> auth::CurrentAuthState {
    auth::get_auth_state().await
}

#[tauri::command]
async fn refresh_auth_session() -> Result<auth::LoginSuccessData, String> {
    auth::refresh_session().await
}

#[tauri::command]
async fn logout_account() -> Result<(), String> {
    auth::logout().await
}

#[tauri::command]
async fn get_user_tokens() -> Result<Vec<auth::TokenItem>, String> {
    auth::get_user_tokens().await
}

#[tauri::command]
async fn get_token_key(token_id: i64, password: Option<String>) -> Result<String, String> {
    auth::get_token_key(token_id, password, false).await
}

#[tauri::command]
async fn rotate_user_token_key(token_id: i64, confirmed: bool) -> Result<String, String> {
    if !confirmed { return Err("TOKEN_KEY_FAILED".into()); }
    auth::get_token_key(token_id, None, true).await
}

#[tauri::command]
async fn create_user_token(name: String, group: Option<String>, policy: Option<String>) -> Result<auth::TokenItem, String> {
    auth::create_user_token(name, group, policy).await
}

#[tauri::command]
async fn update_user_token_group(
    token_id: i64,
    new_group: String,
) -> Result<auth::TokenItem, String> {
    auth::update_user_token_group(token_id, new_group).await
}

#[tauri::command]
async fn set_selected_token(token_id: Option<i64>, token_name: Option<String>) {
    auth::set_selected_token(token_id, token_name).await
}

#[tauri::command]
async fn apply_api_key_to_agents(
    api_key: String,
    targets: Vec<String>,
) -> Result<std::collections::HashMap<String, bool>, String> {
    auth::apply_api_key_to_agents(api_key, targets).await
}

#[tauri::command]
async fn get_channel_group_overview(
    hours: Option<u32>,
) -> Result<auth::ChannelGroupOverviewResult, String> {
    auth::get_channel_group_overview(hours).await
}

#[tauri::command]
async fn get_user_wallet() -> Result<auth::UserWalletInfo, String> {
    auth::get_user_wallet().await
}

fn setup_tray(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    use tauri::menu::{MenuBuilder, MenuItemBuilder, PredefinedMenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let labels = native_locale::catalog("en")?;
    let show_item =
        MenuItemBuilder::with_id("show", native_locale::text(&labels, "tray.show")?).build(app)?;
    let hide_item =
        MenuItemBuilder::with_id("hide", native_locale::text(&labels, "tray.hide")?).build(app)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let quit_item =
        MenuItemBuilder::with_id("quit", native_locale::text(&labels, "tray.quit")?).build(app)?;

    let menu = MenuBuilder::new(app)
        .items(&[&show_item, &hide_item, &sep1, &quit_item])
        .build()?;

    if let Some(icon) = app.default_window_icon().cloned() {
        let _tray = TrayIconBuilder::with_id("main-tray")
            .icon(icon)
            .menu(&menu)
            .show_menu_on_left_click(cfg!(not(target_os = "windows")))
            .tooltip(native_locale::text(&labels, "tray.tooltip")?)
            .on_menu_event(|app, event| match event.id.as_ref() {
                "show" => {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.unminimize();
                        let _ = window.set_focus();
                    }
                }
                "hide" => {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.hide();
                    }
                }
                "quit" => {
                    app.exit(0);
                }
                _ => {}
            })
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    let app = tray.app_handle();
                    if let Some(window) = app.get_webview_window("main") {
                        if window.is_visible().unwrap_or(false) {
                            let _ = window.hide();
                        } else {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                }
            })
            .build(app)?;
    }

    app.manage(native_locale::TrayLocaleItems {
        show: show_item,
        hide: hide_item,
        quit: quit_item,
    });
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin({
            let logger = tauri_plugin_log::Builder::default();
            match option_env!("AI_HELPER_LOCAL_LOG_DIR") {
                Some(path) => logger.targets([tauri_plugin_log::Target::new(
                    tauri_plugin_log::TargetKind::Folder { path: path.into(), file_name: None },
                )]).build(),
                None => logger.build(),
            }
        })
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::default().build())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_deep_link::init())
        .setup(|app| {
            use tauri_plugin_deep_link::DeepLinkExt;
            let handle = app.handle().clone();
            app.manage(website_import::PendingState::default());
            app.deep_link().on_open_url(move |event| {
                for url in event.urls() {
                    if url.scheme() == "ai-helper" {
                        let _ = website_import::receive(&handle, url.as_str());
                    }
                }
            });
            if let Ok(Some(urls)) = app.deep_link().get_current() {
                for url in urls {
                    if url.scheme() == "ai-helper" {
                        let _ = website_import::receive(app.handle(), url.as_str());
                    }
                }
            }
            app.manage(desktop_settings::SettingsState(std::sync::Mutex::new(
                desktop_settings::load(app.handle()),
            )));
            if let Err(e) = setup_tray(app) {
                log::warn!("初始化系统托盘失败: {}", e);
            }

            if let Some(window) = app.get_webview_window("main") {
                #[cfg(target_os = "windows")]
                {
                    let _ = window.set_decorations(false);
                    let _ = window.set_shadow(true);
                }
                let _ = window.show();
                #[cfg(all(debug_assertions, dev))]
                window.open_devtools();
            }

            // 启动时自动恢复 Bridge (若开启了 auto_start_bridge 且配置了 API Key)
            let accio_cfg = accio::config::load_accio_config();
            if accio_cfg.auto_start_bridge && !accio_cfg.api_key.trim().is_empty() {
                log::info!("正在自动拉起 Accio Work Bridge 网关...");
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = accio::start_bridge(Some(accio_cfg.bridge_port)).await {
                        log::error!("自启动 Accio Bridge 异常: {}", e);
                    }
                });
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let close_to_tray = window
                    .state::<desktop_settings::SettingsState>()
                    .0
                    .lock()
                    .map(|s| s.close_to_tray)
                    .unwrap_or(true);
                if close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    window.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            environments::config_fingerprints,
            desktop_settings::get_desktop_settings,
            desktop_settings::save_desktop_settings,
            native_locale::set_native_locale,
            feedback::send_feishu_feedback,
            website_import::get_pending_website_import,
            website_import::complete_pending_website_import,
            website_import::confirm_website_import,
            get_codex_config,
            get_tool_catalog,
            external_api::external_api_action,
            external_api::external_api_selection,
            provider_native_draft::codex_provider_draft,
            provider_native_draft::codex_provider_unpack,
            provider_claude_editor::claude_provider_snapshot,
            api_address_probe::measure_api_address,
            codex_editor::codex_native_editor,
            codex_editor::codex_edit_fields,
            get_tool_config,
            save_tool_config,
            test_tool_config,
            fetch_tool_models,
            set_codex_config,
            get_claude_config,
            set_claude_config,
            get_workbuddy_config,
            set_workbuddy_config,
            delete_workbuddy_model,
            check_for_updates,
            download_and_install_update,
            check_bob_api_network,
            test_codex_config,
            test_claude_config,
            test_codex_stream,
            test_claude_stream,
            test_workbuddy_stream,
            get_accio_config,
            set_accio_config,
            start_accio_bridge,
            stop_accio_bridge,
            get_accio_bridge_status,
            test_accio_stream,
            fetch_codex_models,
            fetch_claude_models,
            fetch_workspace_models,
            launch_app,
            open_url,
            open_config_file,
            get_app_paths,
            save_app_paths,
            detect_app_path,
            detect_all_app_paths,
            browse_app_path,
            check_app_process_status,
            tool_cli_available,
            launch_tool_cli,
            restart_target_app,
            execute_in_terminal,
            fetch_latest_installer_info,
            download_installer_file,
            run_installer_file,
            show_file_in_folder,
            open_system_uri,
            get_site_status,
            get_encryption_key,
            generate_captcha,
            verify_captcha,
            login_account,
            login_2fa,
            remembered_login::remembered_login_accounts,
            remembered_login::remember_login_account,
            remembered_login::forget_login_account,
            remembered_login::login_remembered_account,
            get_auth_state,
            refresh_auth_session,
            logout_account,
            get_user_tokens,
            get_token_key,
            rotate_user_token_key,
            create_user_token,
            update_user_token_group,
            set_selected_token,
            apply_api_key_to_agents,
            get_channel_group_overview,
            get_user_wallet,
            auth::get_topup_info,
            auth::get_pricing_catalog,
            auth::get_usage_logs,
            auth::get_wallet_bills,
            auth::get_ticket_list,
            auth::get_ticket_detail,
            auth::create_ticket,
            auth::reply_ticket,
            auth::close_ticket,
            auth::mark_ticket_read,
            auth::get_ticket_summary,
            auth::upload_ticket_image,
            auth::register_account,
            auth::send_account_email,
            auth::get_security_overview,
            auth::get_password_verification,
            auth::change_account_password,
            auth::revoke_account_sessions,
            auth::oauth_authorize,
            account_keys::get_site_notice,
            account_keys::list_account_keys,
            account_keys::get_account_key,
            account_keys::get_key_groups,
            account_keys::save_account_key,
            account_keys::set_account_key_status,
            account_keys::delete_account_key,
            auth::request_topup_payment,
            auth::calculate_topup_amount,
            auth::open_payment_form,
            auth::open_payment_window,
        ])
        .build(tauri::generate_context!())
        .expect("error while building ai-helper")
        .run(|_app_handle, _event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                if let Some(window) = _app_handle.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        });
}
