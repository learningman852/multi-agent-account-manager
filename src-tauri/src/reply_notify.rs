//! AI 回复完成的系统通知（Windows 原生 Toast；其他桌面平台闪烁任务栏提示）。

use crate::storage::AccountKey;
use tauri::{AppHandle, Emitter, Manager};

#[cfg_attr(not(desktop), allow(dead_code))]
pub const REPLY_NOTIFICATION_CLICK_EVENT: &str = "reply-notification-click";

#[cfg_attr(not(desktop), allow(dead_code))]
fn focus_main_and_switch(app: &AppHandle, key: &AccountKey) {
  if let Some(win) = app.get_window("main") {
    let _ = win.unminimize();
    let _ = win.show();
    let _ = win.set_focus();
  }
  let _ = app.emit(REPLY_NOTIFICATION_CLICK_EVENT, key.clone());
}

#[cfg(windows)]
pub fn show_reply_notification(app: &AppHandle, key: AccountKey, title: &str, body: &str) {
  use tauri_winrt_notification::{Sound, Toast};
  let app = app.clone();
  let title = title.to_string();
  let body = body.to_string();
  let identifier = app.config().identifier.clone();
  std::thread::spawn(move || {
    unsafe {
      let _ = windows::Win32::System::Com::CoInitializeEx(
        None,
        windows::Win32::System::Com::COINIT_MULTITHREADED,
      );
    }
    let build = |app_id: &str| {
      let app_click = app.clone();
      let key_click = key.clone();
      Toast::new(app_id)
        .title(&title)
        .text1(&body)
        .sound(Some(Sound::Default))
        .on_activated(move |_| {
          let app_main = app_click.clone();
          let key_main = key_click.clone();
          let _ = app_click.run_on_main_thread(move || {
            focus_main_and_switch(&app_main, &key_main);
          });
          Ok(())
        })
    };
    // 安装版的开始菜单快捷方式以 bundle identifier 作为 AppUserModelID；未安装（便携运行）时退回 PowerShell 的 ID
    if build(&identifier).show().is_err() {
      let _ = build(Toast::POWERSHELL_APP_ID).show();
    }
    // 保持线程一会儿，让点击回调在通知显示期间可用
    std::thread::sleep(std::time::Duration::from_secs(30));
  });
}

#[cfg(all(desktop, not(windows)))]
pub fn show_reply_notification(app: &AppHandle, _key: AccountKey, _title: &str, _body: &str) {
  if let Some(win) = app.get_window("main") {
    let _ = win.request_user_attention(Some(tauri::UserAttentionType::Informational));
  }
}
