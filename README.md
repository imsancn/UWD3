# Universal Watermark Disabler 3 (UWD3) 2.1.0

简体中文 | [English](README.en.md)

<img src="Assets/UWD3Icon.png" alt="Universal Watermark Disabler 3 (UWD3) 图标" width="420" />

Universal Watermark Disabler 3（UWD3）用于在当前用户的资源管理器（Explorer）进程运行期间隐藏 Windows Insider 预览版桌面水印。**2.1.0** 是使用 **Rust + 原生 Win32** 重写的版本：单个便携 exe 约 666 KiB，免安装、免运行时（不需要 .NET、WinUI 或 WebView），内存占用约 3.5 MB。

- 详细技术文档：[`rust/README.md`](rust/README.md)
- 更新日志：[`rust/CHANGELOG.md`](rust/CHANGELOG.md)

## 效果图与界面截图

![移除前 / 移除后：桌面右下角的 Insider Preview 评估副本水印消失](Assets/UWD3-Effect.png)

*效果对比：打开 **移除桌面水印** 后，桌面右下角的 Insider Preview 评估副本水印立即消失，资源管理器无需重启。*

![UWD3 2.1.0 主界面（Windows 11 Insider 版本 29728）](Assets/UWD3-Screenshot.png)

*UWD3 2.1.0 主界面：已移除桌面水印、登录自启动与 Windows 规格（Windows 11 专业版 Insider Preview 29728.1002）。*

## 下载与运行

- **便携版**：`UWD3-2.1.0-win-x64.exe`（682,496 字节 / 666.5 KiB）
- **SHA-256**：`4b80add89d2867a2ca7dc9f784d6c915d5b0d4d55af02fa11a170490c2b52dd0`
- 免安装、免运行时、可自由改名或移动；仅依赖 Windows 系统 DLL。
- 双击运行即可打开窗口；首次解析符号需要联网，之后使用 `%LOCALAPPDATA%\UWD3` 缓存，可离线运行。
- 关闭窗口仅隐藏到通知区域（托盘）；托盘右键菜单可打开窗口或退出。
- 首次运行默认开启 **登录 Windows 后自动启动**，通过任务计划程序登录任务 `\UWD3` 静默启动到托盘；可在界面中关闭。

> 仓库根目录的 1.x C# / WinUI 3 源码仍然保留；2.1.0 的原生实现位于 [`rust/`](rust/README.md)（开发分支 `rust-2.0`）。

## 2.1.0 主要特性

- **提前登录自启动**：使用任务计划程序登录任务 `\UWD3`（登录触发器无延迟、`InteractiveToken` + `LeastPrivilege`、优先级 3），无需管理员权限，在登录时早于 Explorer 读取 `Run` 键启动；旧 `Run\UWD3` 自动迁移并删除，任务计划程序不可用时自动回退 `Run` 键。
- **单实例接管**：启动新实例前自动结束正在运行的旧实例（先请求干净退出，1.5 秒未退出则强制结束），避免重复托盘图标与监视进程。
- **水印解析与禁用**：
  - 从已安装的 `shell32.dll` 读取 CodeView（RSDS）GUID + age，下载 Microsoft 精确 PDB，并用 DbgHelp 枚举 `CDesktopWatermark::s_DesktopBuildPaint`；
  - 精确 PDB 不可用时通过 WinbIndex 选择邻近 Insider 版本，以 24 字节代码锚点投票定位，并校验函数入口与函数大小；
  - 修补正在运行的 `explorer.exe` 内存中的水印例程（将首条指令替换为返回指令），支持实时恢复原始字节；监视资源管理器重启并自动重新应用；
  - 解析结果缓存到 `resolution.json`，与 1.x 共用 `%LOCALAPPDATA%\UWD3` 缓存。
- **原生 Win32 界面与托盘**：GDI 双缓冲自绘，支持高 DPI；中英文界面（跟随系统 / English / 简体中文）；Windows 规格展开；页脚作者与项目引用可点击；任务栏与窗口使用内嵌 `UWD3.ico` 图标。
- **启动与加载优化**：解析缓存校验只读 `shell32.dll` 的 PE 头 + 异常目录（约 285 KB，原约 7.9 MB）；恢复水印只读目标字节；`--background` 延迟加载界面资源；登录后前 20 秒每 50 ms 检测 Shell 并快速重试。

### 性能与资源占用（本机 Release 实测）

| 指标 | 2.1.0 |
| --- | ---: |
| 便携单文件 | 666.5 KiB |
| 可见窗口私有内存 | 约 3.5 MB |
| `--background` 私有内存 | 约 3.0 MB |
| 线程数 | 2 |
| 后台启动 → 水印就绪（热缓存） | 约 30 ms |

## 从源码构建

要求：Windows 10（内部版本 20041）或更高版本，x64 或 ARM64（不支持 x86），Rust stable。

```powershell
cd rust
cargo test -p uwd-core
cargo build --release
python scripts/package-portable.py
```

输出：`rust/target/release/uwd.exe`、`uwd-cli.exe`，便携版位于 `rust/dist/UWD3-2.1.0-win-x64.exe`（含图标与版本资源）。构建细节、技术栈与 crate 清单见 [`rust/README.md`](rust/README.md)。

### 命令行工具

```powershell
uwd-cli resolve       # 解析 shell32.dll 并输出水印 RVA（不修改进程）
uwd-cli apply/restore # 应用 / 恢复当前 Explorer 的水印
uwd-cli specs         # 输出 Windows 规格
uwd-cli status        # 查看版本、Explorer PID、启动项等
uwd-cli startup-on / startup-off   # 启用 / 关闭登录自启动
uwd-cli task-xml / task-register <exe> / task-delete / task-exists   # 登录任务诊断
uwd-cli net <url>     # WinHTTP 下载诊断
```

## 兼容性与限制

- 仅作用于当前用户的 `explorer.exe` 进程内存，不修改磁盘上的 `shell32.dll`，不会激活 Windows 或绕过许可。
- 水印例程是未公开的 Windows 内部机制，Windows 更新或 Insider 版本变化可能导致解析失败或需要重新下载符号；不会安装系统服务，也不会请求提权。
- 2.1.0 尚未迁移 1.x 的内置卸载器、svsvc 等附加功能；完整说明见 [`rust/README.md`](rust/README.md)。
- 最近实测环境：Windows 11 专业版 Insider Preview `29728.1002`（x64）。

## 免责声明

UWD3 是独立非官方工具，**与 Microsoft Corporation 无关联，未获其赞助或认可**。Microsoft、Windows、Windows Insider Preview 及相关标记是 Microsoft Corporation 的商标。本软件会修改当前用户资源管理器进程的运行时内存，未公开的内部机制可能随 Windows 更新变化；软件按“原样”提供，不附带任何形式的担保，使用风险自负。请遵守适用的 Microsoft 许可条款和当地法律；移除评估水印不授予任何许可权利。

## 致谢与许可

- **UWD3 作者与维护**：[imsancn](https://github.com/imsancn)；代码由 大肥鱼（DeepSeek）编写与协助
- **开源代码基础**：XZDDev 的 [WatermarkGuard](https://github.com/XZDDev/WatermarkGuard)
- **系列先前工作**：pr701 的 [Universal Watermark Disabler](https://github.com/pr701/universal-watermark-disabler)、@machineonamission 的 [Universal Watermark Disabler 2](https://github.com/machineonamission/uwd2)
- **符号与外部数据**：Microsoft Symbol Server、[WinbIndex](https://winbindex.m417z.com)（m417z）
- **2.1.0 运行时组件**：Rust 标准库；`windows-sys` 0.59、`windows` 0.58（任务计划程序 COM）；`serde` / `serde_json`；`flate2`；Windows 系统组件 WinHTTP / DbgHelp / GDI
- 本项目采用 [GNU Affero General Public License v3.0](LICENSE)；分发衍生版本时请保留上游署名与适用许可条款。
