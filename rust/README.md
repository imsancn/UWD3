# UWD3 2.0 — Rust 原生实现

这是 Universal Watermark Disabler 3（UWD3）的 **2.0 版本**，使用 Rust 重写，目标是摆脱 .NET / WinUI 3 运行时，把单文件体积压到 1 MB 以内并显著降低内存占用。开发分支：`rust-2.0`。

## 当前状态（2.0.0 开发中）

### 已实现

- **水印解析引擎**：完整移植 1.x 的算法
  - PE32+ 解析、节表映射、x64 / ARM64 运行时函数表（`RUNTIME_FUNCTION` / ARM64 unwind）函数入口与大小校验
  - 读取 `shell32.dll` CodeView（RSDS）GUID + age，从 Microsoft Symbol Server 下载精确 PDB
  - 使用 DbgHelp 枚举 PDB 公共符号 `CDesktopWatermark::s_DesktopBuildPaint`
  - 精确 PDB 失败时从 WinbIndex 选择邻近 Insider 版本，下载参考 DLL/PDB，通过 24 字节代码锚点投票重定位并校验函数大小
  - 下载文件缓存到 `%LOCALAPPDATA%\UWD3\Symbols\references`，解析结果缓存到 `resolution.json`（与 1.x 格式/路径兼容，可直接复用已有缓存）
- **进程修补**：定位 Shell 桌面资源管理器进程 → `shell32.dll` 基址 → `VirtualProtectEx` + `WriteProcessMemory` + `FlushInstructionCache` → 桌面刷新；支持实时恢复原始字节、重启资源管理器后自动重新应用
- **监视服务**：独立工作线程等待 Explorer 进程退出，断开/关闭开关实时响应，失败自动 30 秒重试
- **原生 Win32 界面**：GDI 双缓冲自绘，沿用 1.x 视觉设计（深色 Masthead、状态 Hero 卡片、开关、可折叠 Windows 规格、页脚语言选择器），支持 175% 等高分屏 DPI 缩放；任务栏/窗口使用内嵌 `UWD3.ico` 图标，页脚引用作者与项目链接可点击（默认浏览器打开）
- **系统托盘**：左键打开窗口、右键菜单（打开 / 退出）、`TaskbarCreated` 自动重建图标、登录阶段失败重试；关闭窗口仅隐藏到托盘
- **后台模式**：`--background` 不显示窗口，仅托盘 + 监视线程
- **设置与本地化**：跟随系统 / English / 简体中文，注册表 `HKCU\Software\XZDDev\UWD3` 持久化；登录启动（`Run` 键 `UWD3` + `--background`）与路径同步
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
├─ Cargo.toml                 # workspace，版本 2.0.0，体积优化 release profile
├─ Cargo.lock
└─ crates/
   ├─ uwd-core/               # 可复用工具箱底座
   │  └─ src/
   │     ├─ pe.rs             # PE 解析、CodeView、函数表、锚点匹配
   │     ├─ resolver.rs       # PDB 定位、DbgHelp、WinbIndex、下载缓存
   │     ├─ http.rs           # WinHTTP 最小 HTTPS 客户端（无 TLS 依赖）
   │     ├─ patcher.rs        # Explorer 定位、内存修补/恢复、桌面刷新、解析缓存
   │     ├─ monitor.rs        # 监视服务（线程 + 命令/事件通道）
   │     ├─ startup.rs        # 登录启动、语言偏好
   │     ├─ registry.rs       # 注册表封装
   │     ├─ specs.rs          # Windows 规格读取
   │     ├─ status.rs         # 状态模型
   │     ├─ i18n.rs           # 中英文表
   │     ├─ diagnostics.rs    # 日志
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
| `target/release/uwd.exe` | **585,216 字节（约 572 KB）** | 主程序，无运行时依赖，可自由改名 |
| `target/release/uwd-cli.exe` | **448,000 字节（约 438 KB）** | 控制台工具（解析/修补/诊断） |

`[profile.release]` 启用了 `opt-level = "z"`、`lto = "fat"`、`codegen-units = 1`、`panic = "abort"`、`strip = true`。

## 免安装独立运行 exe（Portable）

```bash
cd rust
python scripts/package-portable.py
```

脚本会先执行 `cargo build --release --bin uwd`，然后向 PE 注入 `.rsrc` 资源段：
- `RT_GROUP_ICON` / `RT_ICON`：内嵌 `Assets/UWD3.ico` 的全部 7 个尺寸（16–256 px），资源管理器、任务栏、快捷方式与 Alt+Tab 均显示 UWD3 图标
- `VS_VERSION_INFO`：`ProductName` = Universal Watermark Disabler 3、`FileVersion` = 2.0.0.0、`CompanyName` = imsancn、`LegalCopyright` = AGPL-3.0 · UWD3 by @imsancn 等文件属性

输出：

| 文件 | 大小（实测） | 说明 |
| --- | ---: | --- |
| `rust/dist/UWD3-2.0.0-win-x64.exe` | **664,064 字节（648.5 KiB）** | 单个 exe，免安装、免运行时、可自由改名/移动 |
| `rust/dist/SHA256SUMS.txt` | — | 对应 SHA-256 校验值 |

实测：仅复制该 exe 到空目录即可运行；窗口、任务栏与托盘图标、页脚超链接、开关与规格展开均正常；文件属性版本信息与图标可被系统正确读取。运行时只依赖 Windows 系统 DLL（KERNEL32/USER32/GDI32/SHELL32/ADVAPI32/WINHTTP/dbghelp/ntdll/msvcrt 及 api-ms-win-core-synch/bcryptprimitives），不需要 .NET、VC++ 运行库或 WebView。

> 说明：开发过程中尝试过 Inno Setup 安装包方案，按用户最新要求改为只交付免安装独立 exe；安装器/卸载器仍保留在后续路线图中。

## 运行

```powershell
.\target\release\uwd.exe                # 打开窗口（首次运行默认开启登录启动）
.\target\release\uwd.exe --background   # 静默启动到托盘（登录启动使用）
.\target\release\uwd.exe --no-startup   # 开发/测试：不写入登录启动注册表
```

CLI 工具：

```powershell
uwd-cli resolve   # 仅解析 shell32.dll 并输出 RVA/解析方式（不修改进程）
uwd-cli specs     # 输出 Windows 规格
uwd-cli status    # 输出架构、Explorer PID、启动项、注册表命令等
uwd-cli apply     # 对当前桌面 Explorer 应用水印移除
uwd-cli restore   # 恢复当前桌面 Explorer 的水印
uwd-cli net <url> # WinHTTP 下载诊断
```

## 实测资源占用

在 Windows 11 Pro Insider Preview 29728.1002（x64，200% 缩放）上的 Release 构建：

| 指标 | 1.2.0（C# / WinUI 3） | 2.0（Rust / Win32） |
| --- | ---: | ---: |
| 单文件体积 | 67.5 MB（精简后） | **0.57 MB** |
| 可见窗口工作集 | 约 210 MB | 约 20 MB（大部分为共享系统 DLL） |
| 可见窗口私有内存 | 约 125 MB | **约 3.5 MB** |
| 后台模式工作集 / 私有内存 | — | 约 15.5 MB / **约 3.0 MB** |
| 线程数 | 18–29 | **2** |

实测功能：`resolve` 命中精确 PDB `RVA 0x7AD20`（大小 `0xA0D`）；开关切换实时恢复/重新应用（日志 `Restored` / `Applied`）；`--background` 隐藏启动、托盘点击显示、关闭隐藏到托盘；中英文界面布局、Windows 规格展开均正常。

## 兼容性说明

- 继续使用 `%LOCALAPPDATA%\UWD3\` 与 `HKCU\Software\XZDDev\UWD3`，可与 1.x 共享符号缓存、解析缓存和设置；日志单独写入 `logs\uwd-2.0.log`。
- 与 1.x 不同，`uwd.exe` 不依赖 WinUI PRI 资源文件，重命名 exe 不会导致启动失败。
- 仍有 x64 与 ARM64 两套目标，按本机 Rust target 编译；不支持 x86。
