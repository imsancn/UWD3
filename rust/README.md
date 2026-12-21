# UWD3 2.1 — Rust 原生实现

这是 Universal Watermark Disabler 3（UWD3）的 **2.1 版本**，2.x 系列使用 Rust 重写，目标是摆脱 .NET / WinUI 3 运行时，把单文件体积压到 1 MB 以内并显著降低内存占用。开发分支：`rust-2.0`。

## 技术栈

整体是 **Rust + 原生 Win32** 实现：不依赖任何第三方 UI 框架、WebView 或异步运行时，直接调用 Windows 系统 API 与系统组件。

| 层面 | 采用的技术 |
| --- | --- |
| 语言 / 工程 | Rust edition 2021，Cargo workspace（`uwd-core` 核心库 + `uwd-app` 应用层，产出 `uwd.exe` 与 `uwd-cli.exe`）；已在 Rust 1.100.1 `x86_64-pc-windows-gnu` 下验证，MSVC 工具链同样可用 |
| Win32 API 绑定 | `windows-sys` 0.59（按 feature 引入 Foundation / GDI / 窗口与消息 / Shell / 注册表 / 进程与内存 / DbgHelp / ToolHelp / 全球化等模块） |
| COM 互操作 | `windows` 0.58（`Win32_System_Com`、`Win32_System_TaskScheduler`），直接通过 `ITaskService` 注册任务计划程序登录任务，不调用 `schtasks.exe` |
| 界面（GUI） | 原生 Win32 窗口 + GDI 双缓冲自绘（Masthead、状态卡片、开关、折叠规格面板、语言选择器），支持高 DPI 缩放；无 egui / iced / Tauri / WinUI 等 UI 框架 |
| 系统托盘 | Win32 `Shell_NotifyIcon` + 隐藏消息窗口（处理 `TaskbarCreated` 重建、左键开窗、右键菜单） |
| 网络 | 自封装最小 WinHTTP HTTPS 客户端（`http.rs`），使用系统 TLS，无需 rustls / OpenSSL 等 TLS 依赖 |
| PE / 符号解析 | 自研 PE32+ 解析器（CodeView RSDS、x64 `RUNTIME_FUNCTION` / ARM64 unwind 函数表、代码锚点投票）；PDB 公共符号经系统 **DbgHelp** 枚举，结合 Microsoft Symbol Server 与 WinbIndex 邻近 Insider 构建回退 |
| 进程修补 | `VirtualProtectEx` + `WriteProcessMemory` + `FlushInstructionCache` 修补运行中的 `explorer.exe`；`ToolHelp` 枚举进程，等待句柄感知 Explorer 重启并自动重打补丁 |
| 数据序列化 / 压缩 | `serde` 1.0 + `serde_json` 1.0（解析缓存 `resolution.json` 等），`flate2` 1.1（解压下载的 PDB / 参考 DLL） |
| 自启动 | 任务计划程序 COM 登录任务（`LogonTrigger`、`InteractiveToken`、`LeastPrivilege`、优先级 3）；不可用时回退 `HKCU\...\Run` |
| 资源与打包 | Cargo 体积优化 release profile + `python scripts/package-portable.py` 向 PE 注入 `.rsrc` 段（`RT_GROUP_ICON` / `RT_ICON` 与 `VS_VERSION_INFO`） |
| 运行时依赖 | 仅 Windows 系统 DLL（KERNEL32 / USER32 / GDI32 / SHELL32 / ADVAPI32 / WINHTTP / dbghelp / ntdll / msvcrt 等），不需要 .NET、VC++ 运行库或 WebView |

### 第三方 crate 清单

| crate | 版本 | 用途 |
| --- | --- | --- |
| `windows-sys` | 0.59.0 | 主要 Win32 API 绑定（`uwd-core` 与 `uwd-app` 共用） |
| `windows` | 0.58.0 | 任务计划程序 COM 接口（`uwd-core`） |
| `serde` / `serde_json` | 1.0.230 / 1.0.157 | 解析缓存与状态 JSON 读写 |
| `flate2` | 1.1.11 | zlib/gzip 解压下载的符号与参考文件 |

> 直接依赖仅 `windows-sys`、`windows`、`serde`、`serde_json`、`flate2` 5 个 crate（其余均为其传递依赖）。`[profile.release]` 启用 `opt-level = "z"`、`lto = "fat"`、`codegen-units = 1`、`panic = "abort"`、`strip = true`，最终单文件便携版约 666 KiB。

## 当前状态（2.1.0）

完整版本变更见 [CHANGELOG.md](CHANGELOG.md)。

### 2.1.0 更新

- **登录自启动提前到任务计划程序（Task Scheduler）登录任务**：不再由 Explorer 读取 `HKCU\...\Run` 时启动，而是注册当前用户的 `\UWD3` 登录任务：
  - 触发器 `LogonTrigger`（当前用户、无延迟），主体 `InteractiveToken` + `LeastPrivilege`（与用户桌面同一会话，不需要管理员权限或 UAC）
  - 任务优先级 `3`（高于默认 `7`），电池供电也允许启动，`ExecutionTimeLimit=PT0S` 常驻，`MultipleInstancesPolicy=IgnoreNew`
  - 登录时由任务计划程序服务直接派发任务，早于 Explorer 处理 `Run` 键；应用启动后监视器在前 20 秒每 **50 ms** 检查一次 Shell 窗口，Shell 一出现立即修补，尽量赶在桌面绘制水印之前完成
  - 升级迁移：旧的 `Run\UWD3` 值会在首次运行 2.1.0 或切换开关时自动迁移为登录任务并删除，避免重复启动；若任务计划程序不可用则自动回退到 `Run` 键
  - 通过 Windows COM（`ITaskService`）直接注册任务，不调用 `schtasks.exe`，不会被针对 `schtasks.exe` 的安全策略拦截，也不会闪控制台窗口
- **启动新实例时自动结束旧实例**：新进程创建自己的窗口前会扫描已有实例——Rust 2.x 按窗口类 `Uwd3Window` 识别（改名后的便携副本也能识别），1.x / 早期版本按进程名 `UWD3.exe`、`UWD3-*.exe` 识别。
  - 先向旧实例窗口发送私有退出消息 `WM_APP + 40`，旧实例（2.1.0 起）据此清理托盘图标、停止监视线程并正常退出；
  - 最多等待 1.5 秒，旧实例仍未退出（例如不认识该消息的 2.0.0 或 1.x）则强制结束；
  - 没有旧实例时该步骤立即返回，不影响正常启动速度。
- **启动与加载速度优化**：解析缓存校验只读 `shell32.dll` 的 PE 头 + 异常目录（约 285 KB，原为整份约 7.88 MB）；恢复水印只读目标字节；`--background` 延迟加载 GDI 字体 / 窗口图标 / Windows 规格；语言偏好只读取一次；Explorer 前 20 秒每 50 ms 轮询、竞态 100 ms 重试、符号/网络失败指数退避；日志内置 `Timing ... +N ms` 计时标记。
- **界面与打包**：任务栏/窗口使用内嵌 `UWD3.ico` 图标；页脚作者与项目引用可点击（默认浏览器打开）；便携单文件 exe 通过脚本注入图标与 `VS_VERSION_INFO` 资源。
- **版本号**：工作区 / 界面左上角 / 文件属性统一为 **2.1.0**（`FileVersion` `2.1.0.0`），便携版 `UWD3-2.1.0-win-x64.exe`。
- **实测**：
  - 自启动：`uwd-cli task-register` 可注册 `\UWD3` 并在任务计划程序中看到登录触发器/优先级/动作；`Start-ScheduledTask` 验证任务动作可正常启动（`LastTaskResult=0`）；`uwd-cli startup-on/off` 验证任务注册/删除、`Run` 值清理/恢复、`StartupTaskCommand` 标记与偏好写入；
  - 单实例接管：全新启动后台约 30–76 ms 水印就绪、可见窗口约 100 ms 内就绪；启动 2.1.0 接管 2.0.0 时旧进程 1.5 秒后被强制结束；启动 2.1.0 接管 2.1.0 时旧进程约 6 ms 干净退出（日志 `exited cleanly`）。

### 已实现

- **水印解析引擎**：完整移植 1.x 的算法
  - PE32+ 解析、节表映射、x64 / ARM64 运行时函数表（`RUNTIME_FUNCTION` / ARM64 unwind）函数入口与大小校验
  - 读取 `shell32.dll` CodeView（RSDS）GUID + age，从 Microsoft Symbol Server 下载精确 PDB
  - 使用 DbgHelp 枚举 PDB 公共符号 `CDesktopWatermark::s_DesktopBuildPaint`
  - 精确 PDB 失败时从 WinbIndex 选择邻近 Insider 版本，下载参考 DLL/PDB，通过 24 字节代码锚点投票重定位并校验函数大小
  - 下载文件缓存到 `%LOCALAPPDATA%\UWD3\Symbols\references`，解析结果缓存到 `resolution.json`（与 1.x 格式/路径兼容，可直接复用已有缓存）
- **进程修补**：定位 Shell 桌面资源管理器进程 → `shell32.dll` 基址 → `VirtualProtectEx` + `WriteProcessMemory` + `FlushInstructionCache` → 桌面刷新；支持实时恢复原始字节、重启资源管理器后自动重新应用
- **监视服务**：独立工作线程等待 Explorer 进程退出，断开/关闭开关实时响应；Explorer 未就绪时前 20 秒每 50 ms 轮询，竞态类失败 100 ms 重试（20 次后 500 ms），符号/网络类失败 2 s 起指数退避
- **原生 Win32 界面**：GDI 双缓冲自绘，沿用 1.x 视觉设计（深色 Masthead、状态 Hero 卡片、开关、可折叠 Windows 规格、页脚语言选择器），支持 175% 等高分屏 DPI 缩放；任务栏/窗口使用内嵌 `UWD3.ico` 图标，页脚引用作者与项目链接可点击（默认浏览器打开）
- **系统托盘**：左键打开窗口、右键菜单（打开 / 退出）、`TaskbarCreated` 自动重建图标、登录阶段失败重试；关闭窗口仅隐藏到托盘
- **后台模式**：`--background` 不显示窗口，仅托盘 + 监视线程
- **单实例接管**：启动新实例前自动结束仍在运行的旧实例（先请求干净退出，1.5 秒超时后强制结束），避免重复托盘图标与多份监视进程
- **设置与本地化**：跟随系统 / English / 简体中文，注册表 `HKCU\Software\XZDDev\UWD3` 持久化；登录启动使用任务计划程序 `\UWD3` 登录任务（`--background`），自动从旧 `Run` 键迁移并同步路径，任务计划不可用时回退 `Run` 键
- **Windows 规格**：版本、版本号、安装日期、评估到期日期、OS Build、架构/角色（与 1.x 一致）
- **诊断日志**：`%LOCALAPPDATA%\UWD3\logs\uwd-2.0.log`

### 尚未迁移（后续迭代）

- 内置卸载器与托盘「卸载」菜单
- svsvc 激活水印 Beta 功能
- Windows 功能体验包版本读取（目前显示 `—`）
- 安装器 / 发布打包脚本 / 自动更新
- 完整移植 1.x 的全部诊断文案与边界提示（核心路径已本地化）

## 目录结构

```
rust/
├─ Cargo.toml                 # workspace，版本 2.1.0，体积优化 release profile
├─ Cargo.lock
└─ crates/
   ├─ uwd-core/               # 可复用工具箱底座
   │  └─ src/
   │     ├─ pe.rs             # PE 解析、CodeView、函数表、锚点匹配
   │     ├─ resolver.rs       # PDB 定位、DbgHelp、WinbIndex、下载缓存
   │     ├─ http.rs           # WinHTTP 最小 HTTPS 客户端（无 TLS 依赖）
   │     ├─ patcher.rs        # Explorer 定位、内存修补/恢复、桌面刷新、解析缓存
   │     ├─ monitor.rs        # 监视服务（线程 + 命令/事件通道）
   │     ├─ startup.rs        # 登录启动（任务计划程序登录任务 + 旧 Run 回退）、语言偏好
   │     ├─ task.rs           # 任务计划程序 COM 封装与登录任务 XML
   │     ├─ registry.rs       # 注册表封装
   │     ├─ specs.rs          # Windows 规格读取
   │     ├─ status.rs         # 状态模型
   │     ├─ i18n.rs           # 中英文表
   │     ├─ diagnostics.rs    # 日志
   │     ├─ instance.rs       # 单实例接管：结束旧实例（干净退出 / 强制结束）
   │     ├─ dynlib.rs         # 动态加载 version/winbrand 等系统 DLL
   │     └─ winutil.rs        # 路径 / 宽字符串工具
   └─ uwd-app/
      └─ src/
         ├─ main.rs           # uwd.exe 入口（GUI 子系统）
         ├─ gui.rs            # Win32 界面 + 托盘 + 交互
         ├─ assets.rs         # 内嵌 UWD3.ico
         └─ bin/uwd-cli.rs    # uwd-cli.exe 控制台工具
```

## 构建

环境要求：Windows 10 20041+（x64 或 ARM64）、Rust stable。当前在 **Rust 1.100.1 `x86_64-pc-windows-gnu`** 下验证通过，无需安装 MSVC Build Tools；MSVC 工具链同样可用。

```bash
cd rust
cargo test -p uwd-core
cargo build --release
```

产物：

| 文件 | 大小（实测） | 说明 |
| --- | ---: | --- |
| `target/release/uwd.exe` | **603,648 字节（约 590 KB）** | 主程序，无运行时依赖，可自由改名 |
| `target/release/uwd-cli.exe` | **464,896 字节（约 454 KB）** | 控制台工具（解析/修补/诊断） |

`[profile.release]` 启用了 `opt-level = "z"`、`lto = "fat"`、`codegen-units = 1`、`panic = "abort"`、`strip = true`。

## 免安装独立运行 exe（Portable）

```bash
cd rust
python scripts/package-portable.py
```

脚本会先执行 `cargo build --release --bin uwd`，然后向 PE 注入 `.rsrc` 资源段：
- `RT_GROUP_ICON` / `RT_ICON`：内嵌 `Assets/UWD3.ico` 的全部 7 个尺寸（16–256 px），资源管理器、任务栏、快捷方式与 Alt+Tab 均显示 UWD3 图标
- `VS_VERSION_INFO`：`ProductName` = Universal Watermark Disabler 3、`FileVersion` = 2.1.0.0、`CompanyName` = imsancn、`LegalCopyright` = AGPL-3.0 · UWD3 by @imsancn 等文件属性

输出：

| 文件 | 大小（实测） | 说明 |
| --- | ---: | --- |
| `rust/dist/UWD3-2.1.0-win-x64.exe` | **682,496 字节（666.5 KiB）** | 单个 exe，免安装、免运行时、可自由改名/移动 |
| `rust/dist/SHA256SUMS.txt` | — | 对应 SHA-256 校验值 |

实测：仅复制该 exe 到空目录即可运行；窗口（左上角显示 `v2.1.0`）、任务栏与托盘图标、页脚超链接、开关与规格展开均正常；文件属性版本信息与图标可被系统正确读取。运行时只依赖 Windows 系统 DLL（KERNEL32/USER32/GDI32/SHELL32/ADVAPI32/WINHTTP/dbghelp/ntdll/msvcrt 及 api-ms-win-core-synch/bcryptprimitives），不需要 .NET、VC++ 运行库或 WebView。

> 说明：开发过程中尝试过 Inno Setup 安装包方案，按用户最新要求改为只交付免安装独立 exe；安装器/卸载器仍保留在后续路线图中。

## 启动顺序与加载速度优化

- **自启动顺序提前（2.1.0）**：登录启动从 `HKCU\...\Run` 迁移到任务计划程序登录任务 `\UWD3`（登录触发器无延迟、优先级 3、`InteractiveToken`）。任务计划程序服务在用户登录时直接派发任务，早于 Explorer 加载后读取 `Run` 键；应用在 Shell 窗口出现后 ≤50 ms 内即可检测到并应用修补。
- **解析缓存快速校验**：`resolution.json` 有效时只读取 `shell32.dll` 的 PE 头 + 异常目录（约 285 KB，单次打开文件），不再每次启动读取整份 7.88 MB DLL；仅在缓存缺失/失效时才读取完整映像走 PDB 解析。
- **恢复水印只读目标字节**：关闭开关恢复时按 RVA 只读取原始指令所在位置（1–4 字节），不再读取整份 DLL。
- **后台启动延迟加载界面资源**：`--background` 登录启动不再创建 GDI 字体、窗口大图标和 Windows 规格，等到首次显示窗口（托盘点击/双击）时才初始化。
- **减少重复系统调用**：语言偏好只从注册表读取一次。
- **登录阶段 Explorer 轮询/重试**：启动前 20 秒每 50 ms 检测一次桌面窗口（之后 1 s）；Explorer 竞态类失败每 100 ms 重试（20 次后 500 ms）；符号/网络类失败采用 2 s → 4 s → 8 s → 16 s → 30 s 退避，不再固定等 30 秒。
- **内置计时日志**：启动阶段写入 `Timing ...: +N ms`（`%LOCALAPPDATA%\UWD3\logs\uwd-2.0.log`），方便排查登录启动耗时。

本机 Release 实测（Windows 11 29728，200% DPI，热缓存）：

| 场景 | 优化前 | 优化后 |
| --- | ---: | ---: |
| 后台启动 → 水印就绪 | 约 50–59 ms | **约 30 ms** |
| 后台常驻初始化（`resident init`） | 约 39 ms | **约 14–19 ms** |
| 可见窗口 UI 就绪 | — | **约 21–26 ms** |
| 托盘点击 → 窗口可见 | — | **约 10 ms** |
| 重启后首次校验读取 `shell32.dll` | 7,877,816 字节 | **约 285 KB（仅头+异常目录）** |

> 冷启动时磁盘缓存未预热，I/O 从 ~7.9 MB 降到 ~0.3 MB 的收益会更明显；实际毫秒数随机器负载与 Windows 版本波动。

## 运行

```powershell
.\target\release\uwd.exe                # 打开窗口（首次运行默认开启登录启动）
.\target\release\uwd.exe --background   # 静默启动到托盘（登录启动使用）
.\target\release\uwd.exe --no-startup   # 开发/测试：不写入登录启动注册表
```

> 如果已有 UWD3 实例在运行（包括改名后的 2.x 便携版或 1.x），直接启动新实例即可：新实例会自动结束旧实例后接管，无需先手动退出。

CLI 工具：

```powershell
uwd-cli resolve   # 仅解析 shell32.dll 并输出 RVA/解析方式（不修改进程）
uwd-cli specs     # 输出 Windows 规格
uwd-cli status    # 输出架构、Explorer PID、启动项、注册表命令等
uwd-cli apply     # 对当前桌面 Explorer 应用水印移除
uwd-cli restore   # 恢复当前桌面 Explorer 的水印
uwd-cli startup-on / startup-off  # 启用/关闭登录自启动（任务计划程序登录任务）
uwd-cli task-xml  # 查看已注册的 \UWD3 任务 XML
uwd-cli task-register <exe> / task-delete / task-exists  # 任务注册/删除/查询诊断
uwd-cli net <url> # WinHTTP 下载诊断
```

## 实测资源占用

在 Windows 11 Pro Insider Preview 29728.1002（x64，200% 缩放）上的 Release 构建：

| 指标 | 1.2.0（C# / WinUI 3） | 2.1（Rust / Win32） |
| --- | ---: | ---: |
| 单文件体积 | 67.5 MB（精简后） | **0.59 MB** |
| 可见窗口工作集 | 约 210 MB | 约 20 MB（大部分为共享系统 DLL） |
| 可见窗口私有内存 | 约 125 MB | **约 3.5 MB** |
| 后台模式工作集 / 私有内存 | — | 约 15.5 MB / **约 3.0 MB** |
| 线程数 | 18–29 | **2** |

实测功能：`resolve` 命中精确 PDB `RVA 0x7AD20`（大小 `0xA0D`）；开关切换实时恢复/重新应用（日志 `Restored` / `Applied`）；`--background` 隐藏启动、托盘点击显示、关闭隐藏到托盘；中英文界面布局、Windows 规格展开均正常。

## 兼容性说明

- 继续使用 `%LOCALAPPDATA%\UWD3\` 与 `HKCU\Software\XZDDev\UWD3`，可与 1.x 共享符号缓存、解析缓存和设置；日志仍写入 `logs\uwd-2.0.log`（保持路径兼容）。
- 登录自启动现在由任务计划程序任务 `\UWD3` 管理（同时保留旧 `Run\UWD3` 的检测与失败回退）；任务计划程序不可用时自动回退到 `Run` 键，功能不受影响。
- 在任务计划程序中手动删除 `\UWD3` 会让自启动失效，可在应用内关闭再打开开关重新注册。
- 与 1.x 不同，`uwd.exe` 不依赖 WinUI PRI 资源文件，重命名 exe 不会导致启动失败。
- 仍有 x64 与 ARM64 两套目标，按本机 Rust target 编译；不支持 x86。
