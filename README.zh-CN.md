# Universal Watermark Disabler 3 (UWD3)

简体中文 | [English](README.md)

<img src="Assets/UWD3Icon.png" alt="Universal Watermark Disabler 3 (UWD3) 图标" width="420" />

Universal Watermark Disabler 3（UWD3）是 Universal Watermark Disabler 系列的第三代产品。它是一款 WinUI 3 工具，用于在当前用户的资源管理器（Explorer）进程运行期间隐藏 Windows Insider 预览版水印。它会从已安装的 `shell32.dll` PDB 中解析水印例程；当 Microsoft 尚未为当前版本发布该符号时，则通过邻近的 Insider PDB 校验匹配结果。UWD3 会修补正在运行的 `explorer.exe` 进程，并监视资源管理器重启以便再次应用修改；也可以在你登录时静默启动到通知区域。

## 效果图与界面截图

![移除前 / 移除后：桌面右下角的 Insider Preview 评估副本水印消失](Assets/UWD3-Effect.png)

*效果对比：打开 **移除桌面水印** 后，桌面右下角的 Insider Preview 评估副本水印立即消失，资源管理器无需重启。*

![UWD3 在 Windows 11 Insider 版本 29728 上运行](Assets/UWD3-Screenshot.png)

*UWD3 在 Windows 11 Insider Preview 版本 29728 上的主界面。*

作者 [@imsancn](https://github.com/imsancn) · 代码由 大肥鱼（DeepSeek）编写

UWD3 基于 XZDDev 的开源项目 WatermarkGuard 代码库构建，并延续了 pr701 的 [Universal Watermark Disabler](https://github.com/pr701/universal-watermark-disabler) 与 @machineonamission 的 [Universal Watermark Disabler 2](https://github.com/machineonamission/uwd2) 的工作。完整致谢、参考资料以及 Windows 修改免责声明见本文档末尾。

## 用户使用说明

1. 从 [GitHub Releases](https://github.com/imsancn/WatermarkGuard/releases/latest) 下载最新版 UWD3。
2. 运行 `UWD3.exe`（单文件版本），或解压便携版压缩包后运行其中的 `UWD3.exe`。请保留可执行文件名 `UWD3.exe`：重命名会导致 WinUI 资源查找失败。单文件版本选择 x64 运行时；如需 ARM64，请从源码构建。
3. 启动 UWD3。首次使用时需要联网获取匹配的或邻近的 Microsoft PDB，必要时还需获取参考 `shell32.dll`；这些文件缓存在 `%LOCALAPPDATA%\UWD3\Symbols`。
4. 让应用驻留在通知区域以监视资源管理器。关闭窗口会将其最小化到托盘；在托盘菜单中选择 **退出** 才会停止。
5. 主界面只显示核心控件。保持 **移除桌面水印** 开启，可立即应用修改，并在资源管理器每次重启后自动重新应用。关闭该开关会在当前资源管理器中恢复原始水印，而无需重启资源管理器。**登录 Windows 后自动启动** 在首次运行时默认开启，因此 UWD3 会在登录时静默启动到托盘；如果你更希望手动启动，可在开关中将其关闭。两项设置都仅作用于当前 Windows 账户。每次启动时，登录启动项会自动同步为当前运行的可执行文件路径，因此移动、重命名或替换 `UWD3.exe` 后重新运行一次即可。
6. 页脚提供语言选择器（跟随系统、English 或简体中文）以及简短的致谢信息。
7. **Windows 规格** 折叠在 **详情** 之后。展开后可查看与“设置 → 系统 → 关于”相同的值（版本、版本号、安装日期、评估到期日期、操作系统版本、功能体验包以及体系结构）。

关闭再重新打开 **移除桌面水印** 会对当前资源管理器进程重试。邻近版本匹配只有在多个代码锚点共同指向同一候选、且该候选是函数入口并与 PDB 参考函数大小相同时才会被接受。资源管理器或 Windows 更新可能会改变内部例程。

## UWD3 如何解析并禁用桌面水印

UWD3 延续了该系列的核心思路：在 `shell32.dll` 中定位 `CDesktopWatermark::s_DesktopBuildPaint`，并将正在运行的资源管理器进程中该例程的第一条指令替换为返回指令。UWD2 通过 DbgHelp 获取 PDB 标识，下载对应的精确 PDB，并读取其公共函数符号，然后缓存得到的 RVA 供后续运行使用。参见 [UWD2 概览](https://github.com/machineonamission/uwd2)、[符号解析器](https://github.com/machineonamission/uwd2/blob/master/src/parse_pdb.rs) 与 [注入器](https://github.com/machineonamission/uwd2/blob/master/src/inject.rs)。

UWD3 在这一共享核心之外增加了以下步骤：

- **定位桌面的资源管理器进程。** 它向 Windows 查询 Shell 桌面窗口，并修补拥有该窗口的进程，以避免选中可能只是在托管文件资源管理器窗口的其他 `explorer.exe`。
- **直接读取已安装 DLL 的 PDB 标识。** 它从已安装的 `shell32.dll` 中提取 CodeView GUID 与 age，下载对应的精确 Microsoft PDB，并查找精确的绘制函数。在可用之前，该 RVA 还必须是已安装映像运行时函数表中的一个函数入口。
- **回退到邻近的 Insider PDB。** 如果精确 PDB 不可用或缺少该符号，UWD3 会从 WinbIndex 选择一个较早的同架构 Insider `shell32.dll`，下载其 DLL 与 PDB，并将该 PDB 中的绘制函数作为参考。UWD2 没有邻近版本回退机制，因此当 Microsoft 符号服务器尚未发布当前 PDB 时可能失效。
- **重定位并校验参考函数。** 该回退机制在参考函数中采样 24 字节代码锚点，并对它们在已安装 DLL 中的位置进行投票。只有在匹配强且无歧义时才会接受，随后校验该地址是函数入口，且已安装函数大小与参考完全一致。UWD2 直接使用精确 PDB 给出的 RVA，不会从其他版本重定位函数体。
- **支持 x64 与 ARM64。** UWD3 使用对应架构的返回指令，并在校验函数入口与函数大小时解析相应的运行时函数表格式。UWD2 的 README 记录了对 x86 系列的支持，并排除了 ARM 设备。
- **保护内存写入。** 在修改资源管理器内存之前，UWD3 会先将目标页面设为可写，写入返回指令，刷新指令缓存，再恢复原有页面保护。UWD2 则直接通过 `WriteProcessMemory` 写入返回指令。
- **跟踪资源管理器重启。** UWD3 会监视桌面资源管理器进程的重启并重新应用修改；当关闭应用内开关时，也会实时恢复例程的原始字节。
- **内置卸载程序。** UWD3 附带经过校验的卸载程序以及每用户设置清理功能。

精确 PDB 与邻近参考文件缓存于 `%LOCALAPPDATA%\UWD3\Symbols`。如果两条符号解析路径都未能给出经过校验的函数，UWD3 会报告失败，并且不会修改资源管理器内存。

## 性能与资源占用

- **无空闲轮询。** 监视器等待 Shell `explorer.exe` 的进程句柄（`WaitForExitAsync`），而不是每两秒调用一次 `GetShellWindow`；空闲唤醒降为每 15 秒一次的安全复查，且不产生内存分配。
- **按已安装的 `shell32.dll` 缓存解析得到的 RVA。** 资源管理器重启与开关切换会跳过 16 MB 的 DLL 读取、PDB 解析与网络检查；缓存以 DLL 的长度和时间戳为键，在 Windows 更新后会自动刷新。
- **隐藏登录启动不会创建 WinUI 窗口。** `--background` 仅运行原生隐藏窗口、托盘图标和监视器；只有当你从托盘打开窗口时才会创建 WinUI 可视化树，从而降低常见自动启动场景下的常驻内存。
- **小尺寸图标解码。** 页眉图像按 128 px 解码，而非完整的 1024 px 源图。
- **独立的离线缓存。** 符号文件复用自 `%LOCALAPPDATA%\UWD3\Symbols`；当前版本解析完成后无需联网。

## 卸载

UWD3 自带卸载程序。右键单击托盘图标并选择 **卸载 Universal Watermark Disabler 3…**，或运行：

```powershell
UWD3.exe --uninstall
UWD3.exe --uninstall --silent --restart-explorer
```

卸载程序会停止来自同一安装目录的其他运行实例，移除登录启动项、每用户设置和缓存的符号，并在退出后仅删除属于 UWD3 的文件。如果较早的 beta 版本保存过 `svsvc` 启动值，卸载程序会在适当时恢复它。对于单文件版本，只会删除 `UWD3.exe`（及其临时解压目录），同一文件夹中的无关文件会被保留。文件夹部署包含 `UWD3.payload.txt`；如果存在未知文件，卸载程序会停止而不会删除它们。安装目录不可写的安装需要以管理员身份运行才能卸载。

交互式卸载会重启资源管理器，使桌面水印立即恢复；已打开的文件资源管理器窗口会被关闭。`--silent` 会跳过确认对话框；在静默模式下，只有同时传入 `--restart-explorer` 时才会重启资源管理器（或者由安装器重启资源管理器/重启 Windows）。

## 贡献者环境搭建

### 环境要求

- Windows 10 版本 2004（内部版本 19041）或更高版本。
- Visual Studio 2022 并安装 **WinUI 应用程序开发** 工作负载，或 .NET 10 SDK 以及 Windows App SDK / WinUI 3 工具链。
- x64 或 ARM64 目标架构。不支持 x86。

### 构建与运行

1. 克隆或下载本仓库。
2. 在 Visual Studio 中打开 `UWD3.slnx`，还原 NuGet 包，并选择 x64 或 ARM64 目标。
3. 生成并运行 `UWD3` 项目。

项目目标框架为 `net10.0-windows10.0.19041.0`。它使用 WinUI 3 和原生通知区域图标，不依赖 Windows Forms 或 WPF。项目文件将应用图标指向 `Assets/UWD3.ico`；PNG 版本用于应用界面和本 README。

## 行为与限制

- UWD3 是 pr701 的 [Universal Watermark Disabler](https://github.com/pr701/universal-watermark-disabler) 与 @machineonamission 的 [Universal Watermark Disabler 2](https://github.com/machineonamission/uwd2) 的继任者。它依赖未公开的 Windows 内部机制，因此兼容性取决于 Windows 版本。
- 对资源管理器的水印补丁不会修改 `shell32.dll`，也不会激活 Windows。
- 修改作用于当前用户 `explorer.exe` 的可执行内存；它不会安装服务，也不会请求提权。不兼容的 Windows 更新可能导致符号解析失败，或使资源管理器不稳定。
- **登录 Windows 后自动启动** 在首次运行时默认启用，会向当前用户的 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 键写入带 `--background` 的 `UWD3`；关闭该开关会移除该项，并在 `HKCU\Software\XZDDev\UWD3` 中记住该选择。
- 当需要获取或刷新符号时需要联网。缓存的 PDB、参考映像与已校验的水印 RVA（`resolution.json`）保存在 `%LOCALAPPDATA%\UWD3\Symbols`，因此后续登录启动无需联网或重新解析 PDB。
- 登录启动时通知区域可能尚未就绪：托盘图标会自动重试并在任务栏重建后重新注册，托盘失败不会阻止水印监视器启动。
- 诊断日志位于 `%LOCALAPPDATA%\UWD3\logs\uwd3.log`，记录启动模式、水印 RVA 解析/缓存、监视状态变化与托盘/启动项异常，便于排查登录后未生效的问题。
- 当前支持范围为 x64 与 ARM64；不支持 x86。
- 最近一次测试环境为 Windows 11 专业版 Insider Preview 版本 `29728.1002.rs_prerelease.261210-1517`（x64）。

## 免责声明

UWD3 是独立的非官方工具，**与 Microsoft Corporation 无关联，未获其赞助或认可**。Microsoft、Windows、Windows Insider Preview 及相关标记是 Microsoft Corporation 的商标。你有责任遵守适用的 Microsoft 许可条款和当地法律。

- **它会改变 Windows 资源管理器的运行时行为。** UWD3 会在当前用户 `explorer.exe` 进程内的 `shell32.dll` 内存副本中写入返回指令。它不会修改磁盘上的 `shell32.dll`、Windows 激活状态、许可证或系统服务，也不会激活 Windows 或解锁付费功能。移除评估水印不授予任何许可权利。
- **未公开的内部机制可能随时变化。** 水印例程并非公开的 Windows API。Windows 更新、Insider 版本、安全软件或组织策略都可能改变它；补丁可能失效、符号解析失败，或导致资源管理器不稳定。使用风险自负。
- **不提供任何担保。** 在 GNU Affero General Public License v3.0 允许的最大范围内，本软件按“原样”提供，不附带任何形式的担保。
- **第三方数据。** 符号查找使用 Microsoft 公共符号服务器以及 m417z 的 WinbIndex 数据；其可用性与准确性不作保证。

## 致谢与参考资料

### UWD3 作者与代码

- **imsancn** — 项目作者与维护者，GitHub [@imsancn](https://github.com/imsancn)
- **大肥鱼（DeepSeek）** — 代码与实现协助（“Code by 大肥鱼 (DeepSeek)”）

### 开源代码参考

- **WatermarkGuard**，作者 **XZDDev** — 原开源 WatermarkGuard 项目（`github.com/XZDDev/WatermarkGuard`）。UWD3 在该代码库基础上演进：其 WinUI 3 外壳、资源管理器水印修补器、PDB 解析管线、托盘集成与内置卸载程序均源自或改编自 XZDDev 的开源实现，并在此基础上加入了 UWD3 品牌、本地化、实时恢复、资源占用优化与界面重构。原项目采用 AGPL-3.0 许可，其署名与许可条款予以保留。

### 系列与先前工作

- **Universal Watermark Disabler (UWD)**，作者 **pr701** — [github.com/pr701/universal-watermark-disabler](https://github.com/pr701/universal-watermark-disabler)。系列第一代工具，也是本系列核心思路的来源：在 `shell32.dll` 中定位 `CDesktopWatermark::s_DesktopBuildPaint`，并通过替换运行中的资源管理器进程中该例程的入口指令来禁用桌面水印。
- **Universal Watermark Disabler 2 (UWD2)**，作者 **machineonamission**（@machineonamission）— [github.com/machineonamission/uwd2](https://github.com/machineonamission/uwd2)。第二代方法的参考：通过 DbgHelp 读取 CodeView PDB 标识，从下载的 PDB 中解析公共函数符号，并修补运行中的资源管理器进程。记录共享方法时参考的具体文件：[README 概览](https://github.com/machineonamission/uwd2)、[符号解析器 `src/parse_pdb.rs`](https://github.com/machineonamission/uwd2/blob/master/src/parse_pdb.rs) 与 [注入器 `src/inject.rs`](https://github.com/machineonamission/uwd2/blob/master/src/inject.rs)。UWD2 采用 AGPL-3.0 许可。
- UWD3 是使用 C# / .NET 与 WinUI 3 的独立第三代实现。它不包含 UWD 或 UWD2 的源文件；深墨色圆形徽标与橙色角标图标是 UWD3 延续该系列视觉风格的原创美术。

### 符号与外部数据

- **Microsoft Symbol Server** — `https://msdl.microsoft.com/download/symbols/`。用于下载 Microsoft 公共 PDB 与参考 `shell32.dll` 映像以进行符号解析。Microsoft、Windows 及相关标记是 Microsoft Corporation 的商标；UWD3 与 Microsoft 无关联，也未获其认可。
- **WinbIndex**，作者 **m417z** — [winbindex.m417z.com](https://winbindex.m417z.com) · [github.com/m417z/winbindex](https://github.com/m417z/winbindex)。在精确 PDB 尚未发布水印符号时，用于定位邻近的同架构 Insider `shell32.dll` 版本。

### 运行时与界面组件

- **.NET 10** 运行时与自包含发布 — MIT 许可，.NET Foundation / Microsoft。
- **Windows App SDK / WinUI 3** — MIT 许可，Microsoft。
- **Windows SDK / DbgHelp** — PDB 符号枚举与 Windows API 互操作，Microsoft。
- 界面文字渲染使用 Segoe UI、Microsoft YaHei 与 Consolas 系统字体；未捆绑任何第三方字体文件。

如果致谢有遗漏或不准确之处，请提交 issue，我们会及时更正。

## 许可与署名

本项目采用 GNU Affero General Public License v3.0 许可；参见 [`LICENSE`](LICENSE)。UWD3 是 Universal Watermark Disabler 系列的第三代，基于 pr701 的 [Universal Watermark Disabler](https://github.com/pr701/universal-watermark-disabler) 与 @machineonamission 的 [Universal Watermark Disabler 2](https://github.com/machineonamission/uwd2) 构建。UWD2 同样采用 AGPL-3.0 许可。分发衍生版本时请保留上游署名与适用的许可条款，并在发布版本时附上对应源代码。
