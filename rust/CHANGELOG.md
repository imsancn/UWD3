# UWD3 2.x 更新日志

本文件记录 Universal Watermark Disabler 3 的 Rust 原生实现（2.x 系列）的版本变更。
格式参考 Keep a Changelog，版本号遵循语义化版本。

## [2.1.0] - 2026-12-21

### 新增

- **提前登录自启动（任务计划程序登录任务）**
  - 自启动方式由 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\UWD3` 迁移为当前用户的任务计划程序登录任务 `\UWD3`：`LogonTrigger` 登录触发器（当前用户、无延迟）、`InteractiveToken`、`LeastPrivilege`（无需管理员权限或 UAC），任务优先级 `3`（默认 `7`），允许电池供电启动，`ExecutionTimeLimit=PT0S` 常驻，`MultipleInstancesPolicy=IgnoreNew`。
  - 登录时由任务计划程序服务直接派发，早于 Explorer 处理 `Run` 键；应用启动后在前 20 秒每 50 ms 检查一次 Shell 窗口，Shell 出现后尽快应用修补。
  - 通过 Windows COM（`ITaskService`）直接注册任务，不调用 `schtasks.exe`，不受针对 `schtasks.exe` 的安全策略拦截，也不会闪控制台窗口。
  - 自动迁移旧 `Run\UWD3` 并删除以避免重复启动；任务计划程序不可用时自动回退到 `Run` 键。
  - CLI 新增 `startup-on` / `startup-off` / `task-xml` / `task-register <exe>` / `task-delete` / `task-exists`。
- **单实例接管**
  - 启动新实例前自动结束仍在运行的旧实例：按窗口类 `Uwd3Window` 识别 Rust 2.x（含改名后的便携副本），按进程名 `UWD3.exe` / `UWD3-*.exe` / `uwd.exe` 识别 1.x 与旧构建。
  - 先向旧实例窗口发送私有退出消息 `WM_APP + 40`，请求清理托盘图标、停止监视线程并正常退出；1.5 秒未退出则强制结束。
  - 实测：2.1.0 接管 2.1.0 约 6 ms 干净退出；接管 2.0.0 / 1.x 约 1.5 秒后强制结束；无旧实例时无额外开销。
- **免安装便携单文件**
  - 新增 `rust/scripts/package-portable.py`：构建后向 PE 注入 `.rsrc` 资源段，包含 `RT_GROUP_ICON` / `RT_ICON`（`Assets/UWD3.ico` 全部 7 个尺寸，16–256 px）与 `VS_VERSION_INFO` 版本信息。
  - 单 exe 免安装、免运行时、可自由改名/移动；输出 `rust/dist/UWD3-2.1.0-win-x64.exe`。

### 优化

- **重启后启动与加载速度**
  - 解析缓存 `resolution.json` 有效时只读取 `shell32.dll` 的 PE 头 + 异常目录（约 285 KB，原为整份约 7.88 MB），仅在缓存失效时全量读取。
  - 恢复水印仅读取目标 RVA 处的原始指令字节（1–4 字节），不再读取整份 DLL。
  - `--background` 后台启动延迟加载 GDI 字体、窗口大图标与 Windows 规格，直到首次显示窗口时才初始化。
  - 语言偏好只从注册表读取一次；后台启动不再提前查询任务计划程序 COM 状态。
  - 登录阶段 Explorer 未就绪时前 20 秒每 50 ms 轮询（原 250 ms）；竞态类失败前 20 次每 100 ms 重试、随后 500 ms；符号/网络类失败采用 2 s → 4 s → 8 s → 16 s → 30 s 指数退避。
  - 新增启动计时日志：`Timing resident init / window UI ready / watermark ready: +N ms`。
- **界面**
  - 任务栏、Alt+Tab 与窗口图标改用内嵌 `UWD3.ico`（48 / 16 px），不再显示系统默认图标。
  - 页脚作者与项目引用改为可点击超链接（`@imsancn`、XZDDev/WatermarkGuard、pr701/UWD、@machineonamission/UWD2），悬停高亮并显示手型光标，点击用默认浏览器打开。

### 其他

- 补全 `.gitignore` 对 Rust CLI 源码 `rust/crates/uwd-app/src/bin/uwd-cli.rs` 的例外规则，CLI 源码纳入版本库。
- CLI `status` / 帮助输出版本号不再硬编码，统一读取包版本。

### 构建与发布

- 版本号：`2.1.0`（界面左上角显示 `v2.1.0`，PE `FileVersion` / `ProductVersion` 为 `2.1.0.0`）。
- 便携版：`UWD3-2.1.0-win-x64.exe`，**682,496 字节（666.5 KiB）**。
- SHA-256：`4b80add89d2867a2ca7dc9f784d6c915d5b0d4d55af02fa11a170490c2b52dd0`。
- 构建环境：Rust 1.100.1 `x86_64-pc-windows-gnu`；`opt-level = "z"` + fat LTO + `panic = "abort"` + `strip = true`；`cargo test -p uwd-core` 通过（2 个测试）。
- 运行时仅依赖 Windows 系统 DLL，无需 .NET、VC++ 运行库或 WebView；与 1.x 共用 `%LOCALAPPDATA%\UWD3` 与 `HKCU\Software\XZDDev\UWD3`，日志写入 `logs\uwd-2.0.log`。

## [2.0.0] - 2026-12-19

首个 Rust 原生实现版本（`rust-2.0` 分支），完整移植 1.x 核心能力：

### 新增

- PE32+ 解析、CodeView RSDS 标识、x64 `RUNTIME_FUNCTION` / ARM64 unwind 函数表函数入口与大小校验。
- Microsoft Symbol Server 精确 PDB 解析（DbgHelp 枚举 `CDesktopWatermark::s_DesktopBuildPaint`），以及 WinbIndex 邻近 Insider 版本 24 字节代码锚点投票回退。
- Explorer 进程定位、`shell32.dll` 基址与内存修补/恢复（`VirtualProtectEx` / `WriteProcessMemory` / `FlushInstructionCache`）、桌面刷新、Explorer 重启后自动重新应用。
- `resolution.json` 解析缓存与符号缓存，兼容复用 1.x 数据目录。
- 原生 Win32 GDI 双缓冲界面、系统托盘（打开 / 退出、`TaskbarCreated` 自动重建、关闭窗口隐藏到托盘）、`--background` 静默模式。
- 简体中文 / English 界面与注册表语言偏好、Windows 规格读取、诊断日志。
- `uwd-cli.exe` 控制台诊断工具（`resolve` / `apply` / `restore` / `specs` / `pid` / `status` / `net`）。
- 登录启动注册表 `Run\UWD3`（2.1.0 起改为任务计划程序登录任务）。

### 初始指标

- `uwd.exe` 约 569 KB；可见窗口私有内存约 3.5 MB，`--background` 约 3.0 MB；2 个线程。
