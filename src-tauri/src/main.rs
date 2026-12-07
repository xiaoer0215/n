#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    if let Some(directory) = option_env!("AI_HELPER_LOCAL_WEBVIEW_DIR") {
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", directory);
    }
    ai_helper_lib::run();
}
