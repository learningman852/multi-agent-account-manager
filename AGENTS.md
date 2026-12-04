# AGENTS.md — 叠号（multi-agent-account-manager）learningman852 fork

> 给接手的编码代理（Codex 等）看的说明。本仓库是 [ldjx7/multi-agent-account-manager](https://github.com/ldjx7/multi-agent-account-manager) 的 fork，2026-11-28 起在 Hark 里开发，2026-12-04 起改在 Codex 里继续。
> ⚠️ 本仓库是**公开**仓库（GitHub fork），不要提交任何密钥、账号、Cookie。

## 项目目标
「叠号」是 Tauri 2 跨平台 AI 助手多账号隔离与快速切换工具（Muse · Meta、Hark、Cue、小豆、外部 API/CLI Agent）。这个 fork 的目的：在跟进上游的同时加上 fork 主人自己要的功能，并让软件内「更新」从本 fork 的 Release 拉取。

## 当前进度（v0.4.3，2026-12-04）
- `main` 已合并上游 v0.4.2（提交 8247095「merge: 合并上游 v0.4.2，版本 0.4.3」），并发布 Release v0.4.3（Windows）。
- fork 目前**保留**的自有改动：
  1. 账号页里的站外链接（含新标签页打开的）交给**系统默认浏览器**打开；本站内跳转、登录弹窗不受影响；只响应当前正在看的账号（后台保活账号不弹浏览器）。iOS 也已做（站外链接跳系统浏览器）。
  2. 软件内更新源指向本 fork：`src-tauri/src/updater.rs` 里的 `https://github.com/learningman852/multi-agent-account-manager/releases/latest/download/latest.json` 等。
- fork 曾自己做过、合并上游时**改用上游实现**的：账号栏收起/展开（Ctrl+B）、下载列表按钮、AI 回复完成系统通知（上游 0.4.x 都有了）。
- **已按用户要求删除**：每个 Muse 号的「专属 Chrome」（CDP 注入 Cookie 打开 Muse from Meta 插件）功能——不要再加回。
- 分支：`main`（当前开发线）；`feat/sidebar-collapse-external-links`（与 main 同一提交，历史分支）。

## 技术栈
- 前端：TypeScript + Vite（`src/main.ts` 约 1.3 万行，`src/i18n.ts` + `src/locales/` 中英文）。
- 后端：Rust + Tauri 2（`src-tauri/src/`：`session_manager.rs` 最大，`platform.rs`、各平台协议 `protocol_*.rs`、`updater.rs`、`storage.rs`、`proxy_bridge.rs`、`singbox_sidecar.rs` 等）。
- 自带插件 `src-tauri/plugins/account-session`（Android/iOS 原生部分）。
- `relay-worker/`：Cloudflare Worker（wrangler）。
- sing-box sidecar 由 `scripts/fetch-sing-box.mjs` 在 CI 里下载到 `src-tauri/binaries`（不入库）。

## 目录结构
```
src/                 前端（main.ts、styles.css、types.ts、i18n）
src-tauri/           Rust 后端、tauri*.conf.json、icons、nsis、capabilities、plugins
scripts/             build-ios-ipa.sh、fetch-sing-box.mjs、sync-android-resources.mjs
relay-worker/        Cloudflare Worker
docs/screenshots/    README 截图
.github/workflows/release.yml   打包与发版（Build installers）
```

## 构建 / 运行
```bash
npm ci
npm run tauri dev          # 本地调试（需 Rust stable + 各平台 Tauri 依赖；Windows 需 WebView2）
npm run build              # 只编前端：tsc && vite build
```
- 版本号要同时改：`package.json`、`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`（目前都是 0.4.3）。
- **发版（用户实际使用的方式）**：Actions →「Build installers」→ Run workflow，`windows_only=true`（默认）、`publish_release=true`、`android_variant=release`，会构建 Windows NSIS 安装包并发布 Release + `latest.json`，用户在软件里点「更新」即可升级。推 `v*` tag 也会触发全平台构建。
- iOS：勾 `include_ios` 出未签名 IPA（`account-manager-ios-unsigned.ipa`），用户用 Sideloadly + 免费 Apple ID 自签（7 天到期重签）。
- **需自行配置**：Android 正式签名用仓库 Secrets `ANDROID_KEYSTORE_BASE64 / ANDROID_KEYSTORE_PASSWORD / ANDROID_KEY_ALIAS / ANDROID_KEY_PASSWORD`；Tauri 更新签名私钥（若启用）也放 Secrets。keystore、`.env`、`*.p12` 已在 .gitignore 里，不要提交。
- `src-tauri/target`、`node_modules`、`dist` 不入库（本地 target 有约 4 GB）。

## 同步上游
```bash
git remote add upstream https://github.com/ldjx7/multi-agent-account-manager.git
git fetch upstream
git checkout -b merge-upstream-x.y.z && git merge upstream/main
```
上游改动大时冲突多（0.4.2 合并时 12 个文件冲突）。原则：上游已有的功能用上游版；保留「站外链接走系统浏览器」和「更新源指向本 fork」；不要恢复专属 Chrome。合并后版本号在上游基础上 +0.0.1。

## 未完成事项 / 已知问题
- 用户只用 **Windows**（「目前只弄 window 的就行」）；iOS 偶尔出包自签。macOS / Android 不需要主动维护。
- 注意：开着「同代理仅保活当前账号」时，切走的号页面会被关，收不到该号的回复通知。
- 当前没有待做的新功能需求。

## 用户偏好
- 改完直接发一版 Windows Release，让用户在软件里点「更新」，不要让用户手动下载安装（首次装除外）。
- 每次说明要短：版本号 + 改了什么 + 怎么用。
- 用户只给很短的指令和截图，期待端到端完成。
- 回复用简体中文。
