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

/// 要带进 Chrome 的 Cookie
pub struct ChromeCookie {
  pub name: String,
  pub value: String,
  pub domain: String,
  pub path: String,
  pub secure: bool,
  pub http_only: bool,
  pub same_site: Option<String>,
  pub max_age_secs: Option<i64>,
}

/// 该资料目录的 Chrome 是否已在运行
fn profile_in_use(profile_dir: &Path) -> bool {
  #[cfg(windows)]
  {
    let lock = profile_dir.join("lockfile");
    lock.exists() && std::fs::remove_file(&lock).is_err()
  }
  #[cfg(not(windows))]
  {
    std::fs::symlink_metadata(profile_dir.join("SingletonLock")).is_ok()
  }
}

fn free_port() -> Option<u16> {
  std::net::TcpListener::bind("127.0.0.1:0")
    .ok()
    .and_then(|l| l.local_addr().ok())
    .map(|a| a.port())
}

fn http_get_local(port: u16, path: &str) -> Option<String> {
  use std::io::{Read, Write};
  let mut stream = std::net::TcpStream::connect_timeout(
    &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
    std::time::Duration::from_millis(500),
  )
  .ok()?;
  stream.set_read_timeout(Some(std::time::Duration::from_secs(2))).ok()?;
  let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
  stream.write_all(req.as_bytes()).ok()?;
  let mut buf = String::new();
  stream.read_to_string(&mut buf).ok()?;
  buf.split_once("\r\n\r\n").map(|(_, body)| body.to_string())
}

fn wait_browser_ws(port: u16) -> Option<String> {
  for _ in 0..60 {
    if let Some(body) = http_get_local(port, "/json/version") {
      if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
        if let Some(ws) = v.get("webSocketDebuggerUrl").and_then(|x| x.as_str()) {
          return Some(ws.to_string());
        }
      }
    }
    std::thread::sleep(std::time::Duration::from_millis(250));
  }
  None
}

type Ws = tungstenite::WebSocket<std::net::TcpStream>;

fn cdp_call(ws: &mut Ws, id: u64, method: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
  let msg = serde_json::json!({ "id": id, "method": method, "params": params });
  ws.send(tungstenite::Message::text(msg.to_string()))
    .map_err(|e| format!("CDP 发送失败: {e}"))?;
  loop {
    let m = ws.read().map_err(|e| format!("CDP 读取失败: {e}"))?;
    if let tungstenite::Message::Text(t) = m {
      let v: serde_json::Value = serde_json::from_str(t.as_str()).unwrap_or_default();
      if v.get("id").and_then(|x| x.as_u64()) == Some(id) {
        if let Some(err) = v.get("error") {
          return Err(format!("CDP {method} 失败: {err}"));
        }
        return Ok(v.get("result").cloned().unwrap_or_default());
      }
    }
  }
}

fn inject_and_open(port: u16, cookies: &[ChromeCookie], urls: &[String]) -> Result<(), String> {
  let ws_url = wait_browser_ws(port).ok_or_else(|| "Chrome 调试端口未就绪".to_string())?;
  let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
  let stream = std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(2))
    .map_err(|e| format!("连接 Chrome 失败: {e}"))?;
  stream.set_read_timeout(Some(std::time::Duration::from_secs(10))).ok();
  let (mut ws, _) = tungstenite::client(ws_url.as_str(), stream)
    .map_err(|e| format!("连接 Chrome 失败: {e}"))?;

  let now = std::time::SystemTime::now()
    .duration_since(std::time::UNIX_EPOCH)
    .map(|d| d.as_secs() as i64)
    .unwrap_or(0);
  let list: Vec<serde_json::Value> = cookies
    .iter()
    .map(|c| {
      let mut o = serde_json::json!({
        "name": c.name, "value": c.value, "domain": c.domain, "path": c.path,
        "secure": c.secure, "httpOnly": c.http_only,
      });
      if let Some(ss) = c.same_site.as_deref() {
        let v = match ss { "strict" => "Strict", "none" => "None", _ => "Lax" };
        o["sameSite"] = serde_json::json!(v);
        if v == "None" { o["secure"] = serde_json::json!(true); }
      }
      if let Some(age) = c.max_age_secs {
        o["expires"] = serde_json::json!(now + age);
      }
      o
    })
    .collect();
  let mut id = 1;
  if !list.is_empty() {
    cdp_call(&mut ws, id, "Storage.setCookies", serde_json::json!({ "cookies": list }))?;
    id += 1;
  }
  let targets = cdp_call(&mut ws, id, "Target.getTargets", serde_json::json!({}))?;
  id += 1;
  let blank: Vec<String> = targets
    .get("targetInfos")
    .and_then(|x| x.as_array())
    .map(|arr| {
      arr.iter()
        .filter(|t| t.get("type").and_then(|x| x.as_str()) == Some("page"))
        .filter_map(|t| t.get("targetId").and_then(|x| x.as_str()).map(str::to_string))
        .collect()
    })
    .unwrap_or_default();
  for url in urls {
    cdp_call(&mut ws, id, "Target.createTarget", serde_json::json!({ "url": url }))?;
    id += 1;
  }
  for t in blank {
    let _ = cdp_call(&mut ws, id, "Target.closeTarget", serde_json::json!({ "targetId": t }));
    id += 1;
  }
  let _ = ws.close(None);
  Ok(())
}

/// 启动独立 Chrome，带上叠号里该账号的 Cookie。返回是否首次创建资料目录。
pub fn launch_account_chrome(
  profile_dir: &Path,
  entry_url: &str,
  proxy: Option<&url::Url>,
  open_extension_page: bool,
  cookies: Vec<ChromeCookie>,
) -> Result<bool, String> {
  let chrome = find_chrome().ok_or_else(|| {
    "没找到 Google Chrome，请先安装 Chrome（137 或更新版本）".to_string()
  })?;
  let first_run = !profile_dir.exists();
  std::fs::create_dir_all(profile_dir).map_err(|e| format!("创建 Chrome 资料目录失败: {e}"))?;

  let mut urls = vec![entry_url.to_string()];
  if first_run && open_extension_page {
    urls.push(MUSE_EXTENSION_STORE_URL.to_string());
  }
  // 已在运行：交给已有实例打开即可（登录状态已在里面）
  let running = profile_in_use(profile_dir);
  let port = if running || cookies.is_empty() { None } else { free_port() };

  let mut cmd = std::process::Command::new(&chrome);
  cmd.arg(format!("--user-data-dir={}", profile_dir.display()));
  cmd.arg("--no-first-run");
  cmd.arg("--no-default-browser-check");
  if let Some(p) = proxy {
    let host = p.host_str().unwrap_or_default();
    let port = p.port_or_known_default().unwrap_or(80);
    cmd.arg(format!("--proxy-server={}://{}:{}", p.scheme(), host, port));
  }
  if let Some(port) = port {
    cmd.arg(format!("--remote-debugging-port={port}"));
    cmd.arg("--remote-allow-origins=http://127.0.0.1");
    cmd.arg("about:blank");
  } else {
    cmd.arg("--new-window");
    for u in &urls {
      cmd.arg(u);
    }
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

  if let Some(port) = port {
    if let Err(err) = inject_and_open(port, &cookies, &urls) {
      // 注入失败也别让用户对着空白页：用普通方式再开一次目标页
      let mut retry = std::process::Command::new(&chrome);
      retry.arg(format!("--user-data-dir={}", profile_dir.display()));
      for u in &urls {
        retry.arg(u);
      }
      let _ = retry.spawn();
      return Err(format!("已打开 Chrome，但没能带上登录状态：{err}"));
    }
  }
  Ok(first_run)
}
