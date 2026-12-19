using Microsoft.Win32;
using System.Globalization;

namespace UWD3;

internal enum AppLanguage
{
    System,
    English,
    SimplifiedChinese
}

/// <summary>Runtime string table so the UI can follow the Windows display language or a saved preference.</summary>
internal static class Loc
{
    private const string SettingsPath = @"Software\XZDDev\UWD3";
    private const string LanguageValueName = "Language";
    private const string EnglishSetting = "en-US";
    private const string ChineseSetting = "zh-CN";

    private static readonly Dictionary<string, string> English = new(StringComparer.Ordinal)
    {
        ["AppName"] = "Universal Watermark Disabler 3",
        ["HeaderIconName"] = "Universal Watermark Disabler 3 icon",
        ["Subtitle"] = "Reapply the desktop watermark change when Explorer restarts.",
        ["CurrentStatus"] = "Current status",
        ["ApplySwitchHeader"] = "Remove desktop watermark",
        ["OpenInsiderSettings"] = "Open Insider settings",
        ["OpenActivationSettings"] = "Open Activation settings",
        ["KeepActiveHeader"] = "Start with Windows",
        ["StartMinimizedHeader"] = "Start minimized to system tray",
        ["HeroRemoved"] = "Removed",
        ["HeroRestored"] = "Restored",
        ["HeroApplying"] = "Applying…",
        ["HeroWaiting"] = "Waiting for Explorer",
        ["HeroFailed"] = "Not removed",
        ["HeroNotice"] = "Notice",
        ["PersistenceHint"] = "Starts hidden in the tray",
        ["Details"] = "Details",
        ["CollapseDetails"] = "Hide details",
        ["FooterDisclaimer"] = "Unofficial tool, not affiliated with Microsoft. It modifies Explorer process memory to remove the Insider evaluation watermark without changing activation; Windows updates may break it or affect stability — use at your own risk.",
        ["Credits"] = "UWD3 by @imsancn · Code by 大肥鱼 (DeepSeek) · Based on XZDDev's open-source WatermarkGuard code · Inspired by UWD by pr701 and UWD2 by @machineonamission",
        ["ToggleOn"] = "On",
        ["ToggleOff"] = "Off",
        ["BetaCardTitle"] = "Windows activation watermark · Beta",
        ["BetaCardDescription"] = "This beta changes the Spot Verifier (svsvc) service startup setting, which may affect Windows system protection or restore tasks. It does not activate Windows or unlock paid features. A Windows update may reset the setting. Test at your own risk.",
        ["SetSvsvcDisabled"] = "Set svsvc to Disabled (beta)",
        ["RestorePreviousSetting"] = "Restore previous setting",
        ["CaveatTitle"] = "Preview build caveat",
        ["CaveatMessage"] = "The Insider watermark change patches Explorer's live process memory. The optional activation watermark beta changes the svsvc registry setting. Neither activates Windows or unlocks paid features.",
        ["FooterNote"] = "Universal Watermark Disabler 3 checks shell32's matching PDB first, then a validated nearby Insider PDB if needed. Keep the tray app running to reapply the change after Explorer restarts.",
        ["Version"] = "UWD3 · Version {0}",
        ["VersionUnknown"] = "unknown",
        ["CreatedBy"] = "Created by",
        ["InspiredBy"] = "Inspired by",
        ["WindowsSpecsTitle"] = "Windows specifications",
        ["SpecEdition"] = "Edition",
        ["SpecVersion"] = "Version",
        ["SpecInstalled"] = "Installed on",
        ["SpecEvaluation"] = "Evaluation ends",
        ["SpecOsBuild"] = "OS build",
        ["SpecExperience"] = "Experience",
        ["FeatureExperiencePackName"] = "Windows Feature Experience Pack {0}",
        ["SystemArchitectureRole"] = "{0} | {1}",
        ["RoleAdministrator"] = "Administrator",
        ["RoleStandardUser"] = "Standard user",
        ["LanguageLabel"] = "Language",
        ["LanguageSystem"] = "Follow system",
        ["LanguageEnglish"] = "English",
        ["LanguageChinese"] = "简体中文",
        ["TrayOpen"] = "Open Universal Watermark Disabler 3",
        ["TrayExit"] = "Exit",
        ["TrayUninstall"] = "Uninstall Universal Watermark Disabler 3…",
        ["UninstallConfirmTitle"] = "Uninstall Universal Watermark Disabler 3?",
        ["UninstallConfirmMessage"] = "This removes Universal Watermark Disabler 3's settings, cached symbol data, and sign-in entry, and deletes only the app files after exit (unrelated files in the installation folder are kept). File Explorer will restart so the desktop watermark is restored, which closes open File Explorer windows. If the beta svsvc activation-watermark setting was used, its original value is restored and Windows must be restarted for that change to take effect.\n\nContinue?",
        ["UninstallErrorTitle"] = "Uninstall failed",
        ["UninstallErrorContent"] = "Could not finish uninstalling Universal Watermark Disabler 3:\n\n{0}",
        ["UninstallSvsvcRestoreFailed"] = "Could not restore the saved svsvc startup setting, so uninstall was cancelled. Restore it in Universal Watermark Disabler 3 first, or run the app as administrator and try again.\n\n{0}",
        ["UninstallHelperStartFailed"] = "Could not start the cleanup helper, so program files could not be scheduled for removal. Close Universal Watermark Disabler 3 and delete the installation folder manually.\n\n{0}",
        ["UninstallRegistryDeleteFailed"] = "Could not remove the settings key HKCU\\{0}: {1}",
        ["UninstallInstallDirectoryMissing"] = "Could not determine the installation directory.",
        ["UninstallRefusingRootDirectory"] = "Refusing to remove a drive root directory.",
        ["UninstallRequiresElevation"] = "The installation folder is not writable by the current user, so uninstall was cancelled. Run Universal Watermark Disabler 3 as administrator and try again.\n\n{0}",
        ["UninstallUnexpectedItems"] = "The installation folder contains files that are not part of Universal Watermark Disabler 3, so uninstall was cancelled:\n\n{0}\n\nInstallation folder: {1}\nMove those files out, then try again.",
        ["UninstallPayloadManifestMissing"] = "The installation folder has no UWD3.payload.txt file, so the uninstaller cannot verify which files belong to the app. Reinstall the current version and uninstall again, or remove the folder manually.",
        ["UninstallPayloadManifestInvalid"] = "The installation folder's payload manifest is invalid: {0}",
        ["UninstallPayloadManifestIncomplete"] = "The payload manifest does not list the Universal Watermark Disabler 3 executable and assembly.",
        ["UninstallReparsePoint"] = "Refusing to uninstall through a symbolic link or junction: {0}",
        ["UninstallOtherInstancesRunning"] = "Other Universal Watermark Disabler 3 instances are still running from this installation and could not be stopped: {0}",
        ["UninstallSvsvcRestoreInvalid"] = "The saved svsvc startup value ({0}) is invalid, so uninstall was cancelled.",
        ["UninstallSvsvcRestoreStateChanged"] = "The current svsvc startup value is {0}, but the saved value is {1}, so uninstall was cancelled to avoid overwriting another change. Restore the setting in Universal Watermark Disabler 3 first.",
        ["SvsvcInvalidStartValue"] = "The svsvc startup value must be 2 (Automatic), 3 (Manual), or 4 (Disabled).",
        ["TrayIconLoadFailed"] = "Could not load the tray icon.",
        ["TrayCallbackRegisterFailed"] = "Could not register the notification icon callback.",
        ["TrayIconAddFailed"] = "Could not add the notification area icon.",
        ["StartupExecutableNotFound"] = "Could not locate the application executable.",
        ["StartupFailedCaption"] = "Universal Watermark Disabler 3 failed to start",
        ["StartupFailedMessage"] = "Universal Watermark Disabler 3 failed to start.\n\n{0}",
        ["StartupErrorLocation"] = "XAML location: line {0}, position {1}",
        ["StatusStarting"] = "Starting…",
        ["StatusLookingForRoutine"] = "Looking for the watermark routine…",
        ["StatusWatching"] = "Watching for the Explorer desktop process…",
        ["StatusPaused"] = "Watermark removal is off. Turn on “Remove desktop watermark” to apply it again.",
        ["StatusRestoring"] = "Restoring the desktop watermark…",
        ["StatusRestoredSummary"] = "The desktop watermark has been restored.",
        ["StatusAlreadyRestoredSummary"] = "The desktop watermark is already in its original state.",
        ["StatusRestoreFailedSummary"] = "Could not restore the desktop watermark.",
        ["StatusExplorerRestarted"] = "Explorer restarted (PID {0}); applying the change…",
        ["StatusAppliedSummary"] = "The watermark routine was disabled for this Explorer session.",
        ["StatusAlreadyDisabledSummary"] = "The watermark routine is already disabled for this Explorer session.",
        ["StatusApplyFailedSummary"] = "Couldn't locate the watermark routine. No changes were made.",
        ["StatusMonitorErrorSummary"] = "Automatic reapplication encountered an error.",
        ["StatusExplorerNotRunning"] = "Explorer is not running yet. Start or restart File Explorer, then try again.",
        ["StatusUnsupportedArchitecture"] = "This build supports x64 and ARM64 only (current architecture: {0}).",
        ["StatusExplorerExited"] = "Explorer exited before the change could be applied.",
        ["StatusShell32Missing"] = "Could not find shell32.dll in the Explorer process.",
        ["StatusUnexpectedCodeRegion"] = "The symbol resolved to an unexpected code region. No memory was changed.",
        ["StatusIconLoadFailed"] = "Could not load app icon: {0}",
        ["StatusSignInSettingFailed"] = "Could not update sign-in setting: {0}",
        ["StatusStartMinimizedSettingFailed"] = "Could not update start-minimized setting: {0}",
        ["BetaDialogTitle"] = "Enable beta watermark workaround?",
        ["BetaDialogContent"] = "This sets the svsvc service startup value to Disabled. svsvc is the Spot Verifier service, and disabling it may affect Windows system protection or restore tasks. Universal Watermark Disabler 3 does not activate Windows or unlock paid features. Continue only if you understand and accept the risk.",
        ["BetaDialogPrimary"] = "Disable service",
        ["BetaDialogCancel"] = "Cancel",
        ["SvsvcCurrent"] = "Current svsvc Start value: {0}. The saved restore value is {1}.",
        ["SvsvcSavedAvailable"] = "available",
        ["SvsvcSavedNotSet"] = "not set",
        ["SvsvcDisabled"] = "svsvc startup is set to Disabled. Restart Windows for the change to take effect.",
        ["SvsvcRestored"] = "Restored the saved svsvc startup value ({0}). Restart Windows for the change to take effect.",
        ["SvsvcNoSavedValue"] = "There is no saved svsvc startup value to restore.",
        ["SvsvcReadFailed"] = "Could not read the svsvc setting: {0}",
        ["SvsvcChangeFailed"] = "Could not change the svsvc setting: {0}",
        ["SvsvcRestoreFailed"] = "Could not restore the svsvc setting: {0}",
        ["SvsvcKeyNotFound"] = "The svsvc service registry key was not found.",
        ["SvsvcStartValueNotFound"] = "The svsvc Start value was not found.",
        ["SettingsKeyOpenFailed"] = "Could not open Universal Watermark Disabler 3's per-user settings key.",
        ["ElevatedCommandStartFailed"] = "Could not start the elevated registry command.",
        ["ElevatedCommandExitCode"] = "The elevated registry command failed with exit code {0}.",
        ["PatcherAlreadyDisabled"] = "The watermark routine is already disabled at RVA 0x{0:X} for Explorer PID {1} ({2}); {3}.",
        ["PatcherApplied"] = "Applied to Explorer (PID {0}) using {1}. The change lasts until this Explorer process exits. {2}",
        ["PatcherRestored"] = "Restored the original watermark routine bytes for Explorer PID {0} using {1}. {2}",
        ["PatcherAlreadyRestored"] = "The watermark routine at RVA 0x{0:X} for Explorer PID {1} is already original ({2}); {3}.",
        ["PatcherRestoreUnexpected"] = "The watermark routine for Explorer PID {0} contains unexpected bytes, so it was not modified. Restart Explorer to restore the watermark.",
        ["PatcherRestoreRvaOutOfRange"] = "The resolved watermark routine address is outside the installed shell32 image.",
        ["PatcherOpenExplorerFailed"] = "Could not open Explorer for this user session.",
        ["PatcherReadRoutineFailed"] = "Could not read the watermark routine.",
        ["PatcherProtectFailed"] = "Could not change the routine's memory protection.",
        ["PatcherWriteFailed"] = "Could not write the return instruction.",
        ["PatcherNoChangeMade"] = "No change was made. {0}",
        ["RefreshRequestedSentence"] = "Desktop refresh requested.",
        ["RefreshUnavailableSentence"] = "Desktop refresh could not be requested.",
        ["RefreshRequestedClause"] = "desktop refresh requested",
        ["RefreshUnavailableClause"] = "desktop refresh could not be requested",
        ["ResolverNoResolution"] = "No compatible PDB resolution was found.",
        ["ResolverUnsupportedArchitecture"] = "Unsupported process architecture: {0}.",
        ["ResolverArchitectureMismatch"] = "The installed shell32 architecture (0x{0:X4}) does not match this app (0x{1:X4}).",
        ["ResolverNoUsablePdbIdentity"] = "The installed shell32.dll has no usable PDB identity.",
        ["ResolverMatchedExact"] = "matching Microsoft PDB public function (size 0x{0:X})",
        ["ResolverExactPdbMissingSymbol"] = "The installed shell32 PDB did not expose the watermark public function.",
        ["ResolverExactPdbSymbolNotFunction"] = "The PDB symbol at RVA 0x{0:X} was not a function entry in the installed shell32.dll.",
        ["ResolverNoCodeViewIdentity"] = "The installed shell32.dll has no CodeView PDB identity.",
        ["ResolverExactPdbLookupFailed"] = "The installed PDB lookup failed ({0}: {1}).",
        ["ResolverNoNeighborPassed"] = "No neighboring build passed the byte-anchor and function-size checks.",
        ["ResolverMatchedNeighbor"] = "validated neighboring {0} PDB public function ({1} byte anchors; function size 0x{2:X})",
        ["ResolverNeighborPdbLookupFailed"] = "Neighboring PDB lookup failed ({0}: {1}).",
        ["ResolverNeighborIndexFailed"] = "The neighboring-build index lookup failed ({0}: {1}).",
        ["ResolverDiagnosticJoin"] = "{0} {1}",
        ["ResolverReferenceFileTooSmall"] = "Reference file is unexpectedly small.",
        ["ResolverDbgHelpInitFailed"] = "DbgHelp initialization failed ({0}).",
        ["ResolverInvalidPeFile"] = "The shell32 image is not a valid PE file.",
        ["ResolverInvalidPeHeader"] = "The shell32 PE header is invalid.",
        ["ResolverNotPe32Plus"] = "The shell32 image is not a PE32+ image.",
        ["ResolverInvalidSectionTable"] = "The shell32 section table is invalid."
    };

    private static readonly Dictionary<string, string> SimplifiedChinese = new(StringComparer.Ordinal)
    {
        ["AppName"] = "Universal Watermark Disabler 3",
        ["HeaderIconName"] = "Universal Watermark Disabler 3 图标",
        ["Subtitle"] = "在资源管理器重启后自动重新应用桌面水印修改。",
        ["CurrentStatus"] = "当前状态",
        ["ApplySwitchHeader"] = "移除桌面水印",
        ["OpenInsiderSettings"] = "打开 Insider 设置",
        ["OpenActivationSettings"] = "打开激活设置",
        ["KeepActiveHeader"] = "登录 Windows 后自动启动",
        ["StartMinimizedHeader"] = "启动时最小化到系统托盘",
        ["HeroRemoved"] = "已移除",
        ["HeroRestored"] = "已恢复",
        ["HeroApplying"] = "正在应用…",
        ["HeroWaiting"] = "等待资源管理器",
        ["HeroFailed"] = "未能移除",
        ["HeroNotice"] = "提示",
        ["PersistenceHint"] = "登录后静默启动到托盘",
        ["Details"] = "详情",
        ["CollapseDetails"] = "收起",
        ["FooterDisclaimer"] = "非 Microsoft 官方工具。本程序会修改资源管理器进程内存以移除预览版评估水印，不更改激活状态；Windows 更新可能导致失效或影响稳定性，使用风险自负。",
        ["Credits"] = "UWD3 作者 @imsancn · Code by 大肥鱼（DeepSeek） · 基于 XZDDev 开源 WatermarkGuard 代码 · 灵感来自 pr701 的 UWD 与 @machineonamission 的 UWD2",
        ["ToggleOn"] = "开",
        ["ToggleOff"] = "关",
        ["BetaCardTitle"] = "Windows 激活水印 · Beta",
        ["BetaCardDescription"] = "此 Beta 功能会更改 Spot Verifier（svsvc）服务的启动设置，可能影响 Windows 系统保护或还原任务。它不会激活 Windows，也不会解锁付费功能。Windows 更新可能会重置该设置。请自行承担测试风险。",
        ["SetSvsvcDisabled"] = "将 svsvc 设为“已禁用”（Beta）",
        ["RestorePreviousSetting"] = "恢复之前的设置",
        ["CaveatTitle"] = "预览版构建注意事项",
        ["CaveatMessage"] = "Insider 水印修改通过修补资源管理器（Explorer）的实时进程内存实现。可选的激活水印 Beta 功能会更改 svsvc 注册表设置。两者都不会激活 Windows，也不会解锁付费功能。",
        ["FooterNote"] = "Universal Watermark Disabler 3 会先检查 shell32 的匹配 PDB，如有需要，再验证邻近的 Insider PDB。请保持托盘应用运行，以便在资源管理器重启后重新应用修改。",
        ["Version"] = "UWD3 · 版本 {0}",
        ["VersionUnknown"] = "未知",
        ["CreatedBy"] = "作者",
        ["InspiredBy"] = "灵感来自",
        ["WindowsSpecsTitle"] = "Windows 规格",
        ["SpecEdition"] = "版本",
        ["SpecVersion"] = "版本号",
        ["SpecInstalled"] = "安装日期",
        ["SpecEvaluation"] = "评估到期日期",
        ["SpecOsBuild"] = "操作系统版本",
        ["SpecExperience"] = "功能包",
        ["FeatureExperiencePackName"] = "Windows 功能体验包 {0}",
        ["SystemArchitectureRole"] = "{0} | {1}",
        ["RoleAdministrator"] = "管理员",
        ["RoleStandardUser"] = "标准用户",
        ["LanguageLabel"] = "语言",
        ["LanguageSystem"] = "跟随系统",
        ["LanguageEnglish"] = "English",
        ["LanguageChinese"] = "简体中文",
        ["TrayOpen"] = "打开 Universal Watermark Disabler 3",
        ["TrayExit"] = "退出",
        ["TrayUninstall"] = "卸载 Universal Watermark Disabler 3…",
        ["UninstallConfirmTitle"] = "卸载 Universal Watermark Disabler 3？",
        ["UninstallConfirmMessage"] = "将删除 Universal Watermark Disabler 3 的设置、符号缓存和登录启动项，并在退出后仅删除属于本应用的文件（安装目录中无关的文件会保留）。资源管理器（Explorer）会重启以恢复桌面水印，当前打开的文件夹窗口会关闭。如果曾启用 svsvc 激活水印测试功能，将恢复其原始启动设置，该设置需要重启 Windows 后生效。\n\n是否继续？",
        ["UninstallErrorTitle"] = "卸载失败",
        ["UninstallErrorContent"] = "无法完成卸载 Universal Watermark Disabler 3：\n\n{0}",
        ["UninstallSvsvcRestoreFailed"] = "无法恢复已保存的 svsvc 启动设置，卸载已取消。请先在 Universal Watermark Disabler 3 中恢复，或尝试以管理员身份运行后重试。\n\n{0}",
        ["UninstallHelperStartFailed"] = "无法启动清理辅助进程，未能安排删除程序文件。请手动关闭 Universal Watermark Disabler 3 并删除安装文件夹。\n\n{0}",
        ["UninstallRegistryDeleteFailed"] = "无法删除设置注册表项 HKCU\\{0}：{1}",
        ["UninstallInstallDirectoryMissing"] = "无法确定安装目录。",
        ["UninstallRefusingRootDirectory"] = "拒绝删除驱动器根目录。",
        ["UninstallRequiresElevation"] = "当前用户无法写入安装目录，卸载已取消。请以管理员身份运行 Universal Watermark Disabler 3 后重试。\n\n{0}",
        ["UninstallUnexpectedItems"] = "安装目录中包含不属于 Universal Watermark Disabler 3 的文件，卸载已取消：\n\n{0}\n\n安装目录：{1}\n请将这些文件移出后重试。",
        ["UninstallPayloadManifestMissing"] = "安装目录缺少 UWD3.payload.txt，无法校验哪些文件属于本应用。请重新安装当前版本后再卸载，或手动删除该文件夹。",
        ["UninstallPayloadManifestInvalid"] = "安装目录中的载荷清单无效：{0}",
        ["UninstallPayloadManifestIncomplete"] = "载荷清单中缺少 Universal Watermark Disabler 3 的可执行文件或程序集。",
        ["UninstallReparsePoint"] = "拒绝通过符号链接或目录联接执行卸载：{0}",
        ["UninstallOtherInstancesRunning"] = "此安装目录仍有其他 Universal Watermark Disabler 3 实例正在运行且无法结束：{0}",
        ["UninstallSvsvcRestoreInvalid"] = "已保存的 svsvc 启动值（{0}）无效，卸载已取消。",
        ["UninstallSvsvcRestoreStateChanged"] = "当前 svsvc 启动值为 {0}，已保存值为 {1}，为避免覆盖其他更改，卸载已取消。请先在 Universal Watermark Disabler 3 中恢复该设置。",
        ["SvsvcInvalidStartValue"] = "svsvc 启动值只能是 2（自动）、3（手动）或 4（已禁用）。",
        ["TrayIconLoadFailed"] = "无法加载托盘图标。",
        ["TrayCallbackRegisterFailed"] = "无法注册通知图标回调。",
        ["TrayIconAddFailed"] = "无法添加通知区域图标。",
        ["StartupExecutableNotFound"] = "无法定位应用程序可执行文件。",
        ["StartupFailedCaption"] = "Universal Watermark Disabler 3 启动失败",
        ["StartupFailedMessage"] = "Universal Watermark Disabler 3 启动失败。\n\n{0}",
        ["StartupErrorLocation"] = "XAML 位置：第 {0} 行，第 {1} 个字符",
        ["StatusStarting"] = "正在启动…",
        ["StatusLookingForRoutine"] = "正在查找水印例程…",
        ["StatusWatching"] = "正在监视资源管理器桌面进程…",
        ["StatusPaused"] = "去水印已关闭。打开“移除桌面水印”开关可重新应用。",
        ["StatusRestoring"] = "正在恢复桌面水印…",
        ["StatusRestoredSummary"] = "桌面水印已恢复。",
        ["StatusAlreadyRestoredSummary"] = "桌面水印已处于原始状态。",
        ["StatusRestoreFailedSummary"] = "无法恢复桌面水印。",
        ["StatusExplorerRestarted"] = "资源管理器已重启（PID {0}），正在应用修改…",
        ["StatusAppliedSummary"] = "水印例程已在当前资源管理器会话中禁用。",
        ["StatusAlreadyDisabledSummary"] = "水印例程在当前资源管理器会话中已处于禁用状态。",
        ["StatusApplyFailedSummary"] = "未能定位水印例程，未进行任何更改。",
        ["StatusMonitorErrorSummary"] = "自动重新应用时出错。",
        ["StatusExplorerNotRunning"] = "资源管理器尚未运行。请启动或重启文件资源管理器后重试。",
        ["StatusUnsupportedArchitecture"] = "此版本仅支持 x64 和 ARM64（当前架构：{0}）。",
        ["StatusExplorerExited"] = "尚未应用修改，资源管理器进程就已退出。",
        ["StatusShell32Missing"] = "在资源管理器进程中找不到 shell32.dll。",
        ["StatusUnexpectedCodeRegion"] = "符号解析到了意外的代码区域，未更改任何内存。",
        ["StatusIconLoadFailed"] = "无法加载应用图标：{0}",
        ["StatusSignInSettingFailed"] = "无法更新登录启动设置：{0}",
        ["StatusStartMinimizedSettingFailed"] = "无法更新启动时最小化设置：{0}",
        ["BetaDialogTitle"] = "启用 Beta 水印变通方案？",
        ["BetaDialogContent"] = "此操作会将 svsvc 服务的启动值设为“已禁用”。svsvc 是 Spot Verifier 服务，禁用后可能影响 Windows 系统保护或还原任务。Universal Watermark Disabler 3 不会激活 Windows，也不会解锁付费功能。仅在您理解并接受此风险的情况下继续。",
        ["BetaDialogPrimary"] = "禁用服务",
        ["BetaDialogCancel"] = "取消",
        ["SvsvcCurrent"] = "当前 svsvc Start 值：{0}。保存的恢复值：{1}。",
        ["SvsvcSavedAvailable"] = "可用",
        ["SvsvcSavedNotSet"] = "未设置",
        ["SvsvcDisabled"] = "svsvc 启动类型已设为“已禁用”。需要重启 Windows 才能生效。",
        ["SvsvcRestored"] = "已恢复保存的 svsvc 启动值（{0}）。需要重启 Windows 才能生效。",
        ["SvsvcNoSavedValue"] = "没有可恢复的已保存 svsvc 启动值。",
        ["SvsvcReadFailed"] = "无法读取 svsvc 设置：{0}",
        ["SvsvcChangeFailed"] = "无法更改 svsvc 设置：{0}",
        ["SvsvcRestoreFailed"] = "无法恢复 svsvc 设置：{0}",
        ["SvsvcKeyNotFound"] = "未找到 svsvc 服务注册表项。",
        ["SvsvcStartValueNotFound"] = "未找到 svsvc 的 Start 值。",
        ["SettingsKeyOpenFailed"] = "无法打开 Universal Watermark Disabler 3 的用户设置注册表项。",
        ["ElevatedCommandStartFailed"] = "无法启动提权的注册表命令。",
        ["ElevatedCommandExitCode"] = "提权的注册表命令失败，退出代码为 {0}。",
        ["PatcherAlreadyDisabled"] = "水印例程在 RVA 0x{0:X} 处已处于禁用状态（资源管理器 PID {1}，{2}）；{3}。",
        ["PatcherApplied"] = "已应用到资源管理器（PID {0}）。解析方式：{1}。此修改在资源管理器进程退出前持续有效。{2}",
        ["PatcherRestored"] = "已恢复资源管理器（PID {0}）的水印例程原始字节。解析方式：{1}。{2}",
        ["PatcherAlreadyRestored"] = "水印例程在 RVA 0x{0:X} 处已处于原始状态（资源管理器 PID {1}，{2}）；{3}。",
        ["PatcherRestoreUnexpected"] = "资源管理器（PID {0}）的水印例程包含非预期的字节，未进行修改。请重启资源管理器以恢复水印。",
        ["PatcherRestoreRvaOutOfRange"] = "解析出的水印例程地址超出已安装 shell32 映像范围。",
        ["PatcherOpenExplorerFailed"] = "无法打开当前用户会话的资源管理器进程。",
        ["PatcherReadRoutineFailed"] = "无法读取水印例程。",
        ["PatcherProtectFailed"] = "无法更改例程的内存保护属性。",
        ["PatcherWriteFailed"] = "无法写入返回指令。",
        ["PatcherNoChangeMade"] = "未进行任何更改。{0}",
        ["RefreshRequestedSentence"] = "已请求刷新桌面。",
        ["RefreshUnavailableSentence"] = "无法请求刷新桌面。",
        ["RefreshRequestedClause"] = "已请求刷新桌面",
        ["RefreshUnavailableClause"] = "无法请求刷新桌面",
        ["ResolverNoResolution"] = "未找到兼容的 PDB 解析结果。",
        ["ResolverUnsupportedArchitecture"] = "不支持的进程架构：{0}。",
        ["ResolverArchitectureMismatch"] = "已安装的 shell32 架构（0x{0:X4}）与此应用（0x{1:X4}）不匹配。",
        ["ResolverNoUsablePdbIdentity"] = "已安装的 shell32.dll 没有可用的 PDB 标识。",
        ["ResolverMatchedExact"] = "匹配的 Microsoft PDB 公共函数（大小 0x{0:X}）",
        ["ResolverExactPdbMissingSymbol"] = "已安装的 shell32 PDB 未公开水印公共函数。",
        ["ResolverExactPdbSymbolNotFunction"] = "RVA 0x{0:X} 处的 PDB 符号不是已安装 shell32.dll 中的函数入口。",
        ["ResolverNoCodeViewIdentity"] = "已安装的 shell32.dll 没有 CodeView PDB 标识。",
        ["ResolverExactPdbLookupFailed"] = "查找已安装版本的 PDB 失败（{0}：{1}）。",
        ["ResolverNoNeighborPassed"] = "没有任何邻近版本通过字节锚点与函数大小校验。",
        ["ResolverMatchedNeighbor"] = "经验证的邻近版本 {0} PDB 公共函数（{1} 个字节锚点；函数大小 0x{2:X}）",
        ["ResolverNeighborPdbLookupFailed"] = "查找邻近版本的 PDB 失败（{0}：{1}）。",
        ["ResolverNeighborIndexFailed"] = "查找邻近版本索引失败（{0}：{1}）。",
        ["ResolverDiagnosticJoin"] = "{0}{1}",
        ["ResolverReferenceFileTooSmall"] = "参考文件异常小。",
        ["ResolverDbgHelpInitFailed"] = "DbgHelp 初始化失败（{0}）。",
        ["ResolverInvalidPeFile"] = "shell32 映像不是有效的 PE 文件。",
        ["ResolverInvalidPeHeader"] = "shell32 的 PE 头无效。",
        ["ResolverNotPe32Plus"] = "shell32 映像不是 PE32+ 映像。",
        ["ResolverInvalidSectionTable"] = "shell32 的节表无效。"
    };

    static Loc()
    {
#if DEBUG
        ValidateTables();
#endif
        LoadPreference();
        Apply();
    }

    public static AppLanguage Preference { get; private set; } = AppLanguage.System;

    public static bool IsChinese { get; private set; }

    public static string T(string key)
    {
        var table = IsChinese ? SimplifiedChinese : English;
        if (table.TryGetValue(key, out var value)) return value;
        return English.TryGetValue(key, out var fallback) ? fallback : key;
    }

    public static string F(string key, params object?[] args) =>
        string.Format(CultureInfo.CurrentCulture, T(key), args);

    public static void SetPreference(AppLanguage language)
    {
        if (Preference == language) return;
        Preference = language;
        SavePreference(language);
        Apply();
    }

    private static void Apply() => IsChinese = Preference switch
    {
        AppLanguage.English => false,
        AppLanguage.SimplifiedChinese => true,
        _ => IsSimplifiedChinese(CultureInfo.CurrentUICulture)
    };

    private static bool IsSimplifiedChinese(CultureInfo culture)
    {
        var name = string.IsNullOrEmpty(culture.Name) ? culture.TwoLetterISOLanguageName : culture.Name;
        if (!name.StartsWith("zh", StringComparison.OrdinalIgnoreCase)) return false;
        if (name.Contains("Hant", StringComparison.OrdinalIgnoreCase)) return false;
        return !name.EndsWith("-TW", StringComparison.OrdinalIgnoreCase) &&
               !name.EndsWith("-HK", StringComparison.OrdinalIgnoreCase) &&
               !name.EndsWith("-MO", StringComparison.OrdinalIgnoreCase);
    }

    private static void LoadPreference()
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(SettingsPath, writable: false);
            Preference = key?.GetValue(LanguageValueName) switch
            {
                string value when value.Equals(EnglishSetting, StringComparison.OrdinalIgnoreCase) => AppLanguage.English,
                string value when value.Equals(ChineseSetting, StringComparison.OrdinalIgnoreCase) => AppLanguage.SimplifiedChinese,
                _ => AppLanguage.System
            };
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or System.Security.SecurityException)
        {
            Preference = AppLanguage.System;
        }
    }

    private static void SavePreference(AppLanguage language)
    {
        try
        {
            using var key = Registry.CurrentUser.CreateSubKey(SettingsPath, writable: true);
            if (key is null) return;
            if (language == AppLanguage.System)
                key.DeleteValue(LanguageValueName, throwOnMissingValue: false);
            else
                key.SetValue(LanguageValueName, language == AppLanguage.SimplifiedChinese ? ChineseSetting : EnglishSetting,
                    RegistryValueKind.String);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or System.Security.SecurityException)
        {
            // Failing to persist the preference should not prevent switching the UI language.
        }
    }

#if DEBUG
    private static void ValidateTables()
    {
        if (English.Count != SimplifiedChinese.Count || English.Keys.Any(key => !SimplifiedChinese.ContainsKey(key)))
            throw new InvalidOperationException("Localization tables are out of sync.");
    }
#endif
}
