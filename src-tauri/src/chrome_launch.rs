//! 为每个账号启动一个独立资料目录的真 Chrome，用于 Muse from Meta 等需要完整 Chrome 的插件。

use std::path::{Path, PathBuf};

/// Muse from Meta 在 Chrome 网上应用店的地址（扩展 ID jnakhhjmpmoohbjgfccbccfoifnmbdjd）
pub const MUSE_EXTENSION_STORE_URL: &str =
  "https://chromewebstore.google.com/detail/muse-from-meta/jnakhhjmpmoohbjgfccbccfoifnmbdjd";

fn find_chrome() -> Option<PathBuf> {
  let mut candidates: Vec<PathBuf> = Vec::new();
  #[cfg(windows)]
  {
    for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA", "ProgramW6432"] {
      if let Ok(base) = std::env::var(var) {
        candidates.push(Path::new(&base).join("Google\\Chrome\\Application\\chrome.exe"));
      }
    }
  }
  #[cfg(target_os = "macos")]
  {
    candidates.push(PathBuf::from(
      "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    ));
    if let Ok(home) = std::env::var("HOME") {
      candidates.push(
        Path::new(&home).join("Applications/Google Chrome.app/Contents/MacOS/Google Chrome"),
      );
    }
  }
  #[cfg(all(unix, not(target_os = "macos")))]
  {
    for p in [
      "/usr/bin/google-chrome",
      "/usr/bin/google-chrome-stable",
      "/opt/google/chrome/chrome",
    ] {
      candidates.push(PathBuf::from(p));
    }
  }
  candidates.into_iter().find(|p| p.is_file())
}

/// 启动独立 Chrome。首次（资料目录不存在）会多开一个插件安装页。
pub fn launch_account_chrome(
  profile_dir: &Path,
  entry_url: &str,
  proxy: Option<&url::Url>,
  open_extension_page: bool,
) -> Result<bool, String> {
  let chrome = find_chrome().ok_or_else(|| {
    "没找到 Google Chrome，请先安装 Chrome（137 或更新版本）".to_string()
  })?;
  let first_run = !profile_dir.exists();
  std::fs::create_dir_all(profile_dir).map_err(|e| format!("创建 Chrome 资料目录失败: {e}"))?;

  let mut cmd = std::process::Command::new(&chrome);
  cmd.arg(format!("--user-data-dir={}", profile_dir.display()));
  cmd.arg("--no-first-run");
  cmd.arg("--no-default-browser-check");
  if let Some(p) = proxy {
    let host = p.host_str().unwrap_or_default();
    let port = p.port_or_known_default().unwrap_or(80);
    cmd.arg(format!("--proxy-server={}://{}:{}", p.scheme(), host, port));
  }
  cmd.arg("--new-window");
  cmd.arg(entry_url);
  if first_run && open_extension_page {
    cmd.arg(MUSE_EXTENSION_STORE_URL);
  }
  #[cfg(windows)]
  {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    cmd.creation_flags(DETACHED_PROCESS);
  }
  cmd
    .stdin(std::process::Stdio::null())
    .stdout(std::process::Stdio::null())
    .stderr(std::process::Stdio::null())
    .spawn()
    .map_err(|e| format!("启动 Chrome 失败: {e}"))?;
  Ok(first_run)
}
