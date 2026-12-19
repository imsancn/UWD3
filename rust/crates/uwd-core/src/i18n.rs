use std::sync::atomic::{AtomicU8, Ordering};

/// Language preference stored in HKCU\Software\XZDDev\UWD3\Language.
/// 0 = follow system, 1 = English, 2 = Simplified Chinese.
static PREFERENCE: AtomicU8 = AtomicU8::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Zh,
}

pub fn preference() -> u8 {
    PREFERENCE.load(Ordering::Relaxed)
}

pub fn set_preference(pref: u8) {
    PREFERENCE.store(pref.min(2), Ordering::Relaxed);
}

/// Detects the Windows display language preference the same way the original
/// WinUI app did: simplified Chinese locales follow Chinese, everything else English.
pub fn system_language() -> Lang {
    let mut buf = [0u16; 85];
    let len = unsafe {
        GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32)
    };
    if len <= 1 {
        return Lang::En;
    }
    let name = String::from_utf16_lossy(&buf[..(len - 1) as usize]);
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("zh")
        && !lower.contains("hant")
        && !lower.ends_with("-tw")
        && !lower.ends_with("-hk")
        && !lower.ends_with("-mo")
    {
        Lang::Zh
    } else {
        Lang::En
    }
}

pub fn is_chinese() -> bool {
    match preference() {
        1 => false,
        2 => true,
        _ => system_language() == Lang::Zh,
    }
}

pub fn current() -> Lang {
    if is_chinese() { Lang::Zh } else { Lang::En }
}

pub fn t(key: &str) -> &'static str {
    let (en, zh) = pair(key);
    if is_chinese() { zh } else { en }
}

pub fn tf(key: &str, args: &[&str]) -> String {
    let template = t(key);
    let mut out = template.to_string();
    for (i, value) in args.iter().enumerate() {
        out = out.replace(&format!("{{{i}}}"), value);
    }
    out
}

#[link(name = "kernel32")]
extern "system" {
    fn GetUserDefaultLocaleName(lpLocaleName: *mut u16, cchLocaleName: i32) -> i32;
}

/// (English, Simplified Chinese) string table.
pub fn pair(key: &str) -> (&'static str, &'static str) {
    match key {
        "AppName" => ("Universal Watermark Disabler 3", "Universal Watermark Disabler 3"),
        "Version" => ("UWD3 · Version {0}", "UWD3 · 版本 {0}"),
        "VersionUnknown" => ("unknown", "未知"),
        "Subtitle" => ("Reapply the desktop watermark change when Explorer restarts.", "在资源管理器重启后自动重新应用桌面水印修改。"),
        "ApplySwitchHeader" => ("Remove desktop watermark", "移除桌面水印"),
        "ApplySwitchHeaderUpper" => ("REMOVE DESKTOP WATERMARK", "移除桌面水印"),
        "KeepActiveHeader" => ("Start with Windows", "登录 Windows 后自动启动"),
        "PersistenceHint" => ("Starts hidden in the tray", "登录后静默启动到托盘"),
        "HeroRemoved" => ("Removed", "已移除"),
        "HeroRestored" => ("Restored", "已恢复"),
        "HeroApplying" => ("Applying…", "正在应用…"),
        "HeroWaiting" => ("Waiting for Explorer", "等待资源管理器"),
        "HeroFailed" => ("Not removed", "未能移除"),
        "HeroNotice" => ("Notice", "提示"),
        "Details" => ("Details", "详情"),
        "CollapseDetails" => ("Hide details", "收起"),
        "WindowsSpecsTitle" => ("Windows specifications", "Windows 规格"),
        "SpecEdition" => ("Edition", "版本"),
        "SpecVersion" => ("Version", "版本号"),
        "SpecInstalled" => ("Installed on", "安装日期"),
        "SpecEvaluation" => ("Evaluation ends", "评估到期日期"),
        "SpecOsBuild" => ("OS build", "操作系统版本"),
        "SpecExperience" => ("Experience", "功能包"),
        "FeatureExperiencePackName" => ("Windows Feature Experience Pack {0}", "Windows 功能体验包 {0}"),
        "SystemArchitectureRole" => ("{0} | {1}", "{0} | {1}"),
        "RoleAdministrator" => ("Administrator", "管理员"),
        "RoleStandardUser" => ("Standard user", "标准用户"),
        "LanguageLabel" => ("Language", "语言"),
        "LanguageSystem" => ("Follow system", "跟随系统"),
        "LanguageEnglish" => ("English", "English"),
        "LanguageChinese" => ("简体中文", "简体中文"),
        "FooterDisclaimer" => (
            "Unofficial tool, not affiliated with Microsoft. It modifies Explorer process memory to remove the Insider evaluation watermark without changing activation; Windows updates may break it or affect stability — use at your own risk.",
            "非 Microsoft 官方工具。本程序会修改资源管理器进程内存以移除预览版评估水印，不更改激活状态；Windows 更新可能导致失效或影响稳定性，使用风险自负。",
        ),
        "Credits" => (
            "UWD3 by @imsancn · Code by 大肥鱼 (DeepSeek) · Based on XZDDev's open-source WatermarkGuard code · Inspired by UWD by pr701 and UWD2 by @machineonamission",
            "UWD3 作者 @imsancn · Code by 大肥鱼（DeepSeek） · 基于 XZDDev 开源 WatermarkGuard 代码 · 灵感来自 pr701 的 UWD 与 @machineonamission 的 UWD2",
        ),
        "TrayOpen" => ("Open Universal Watermark Disabler 3", "打开 Universal Watermark Disabler 3"),
        "TrayExit" => ("Exit", "退出"),
        "TrayUninstall" => ("Uninstall Universal Watermark Disabler 3…", "卸载 Universal Watermark Disabler 3…"),
        "WindowMinimize" => ("Minimize", "最小化"),
        "WindowClose" => ("Close to tray", "关闭到托盘"),

        // Status summaries
        "StatusStarting" => ("Starting…", "正在启动…"),
        "StatusLookingForRoutine" => ("Looking for the watermark routine…", "正在查找水印例程…"),
        "StatusWatching" => ("Watching for the Explorer desktop process…", "正在监视资源管理器桌面进程…"),
        "StatusPaused" => ("Watermark removal is off. Turn on “Remove desktop watermark” to apply it again.", "去水印已关闭。打开“移除桌面水印”开关可重新应用。"),
        "StatusRestoring" => ("Restoring the desktop watermark…", "正在恢复桌面水印…"),
        "StatusRestoredSummary" => ("The desktop watermark has been restored.", "桌面水印已恢复。"),
        "StatusAlreadyRestoredSummary" => ("The desktop watermark is already in its original state.", "桌面水印已处于原始状态。"),
        "StatusRestoreFailedSummary" => ("Could not restore the desktop watermark.", "无法恢复桌面水印。"),
        "StatusExplorerRestarted" => ("Explorer restarted (PID {0}); applying the change…", "资源管理器已重启（PID {0}），正在应用修改…"),
        "StatusAppliedSummary" => ("The watermark routine was disabled for this Explorer session.", "水印例程已在当前资源管理器会话中禁用。"),
        "StatusAlreadyDisabledSummary" => ("The watermark routine is already disabled for this Explorer session.", "水印例程在当前资源管理器会话中已处于禁用状态。"),
        "StatusApplyFailedSummary" => ("Couldn't locate the watermark routine. No changes were made.", "未能定位水印例程，未进行任何更改。"),
        "StatusMonitorErrorSummary" => ("Automatic reapplication encountered an error.", "自动重新应用时出错。"),
        "StatusExplorerNotRunning" => ("Explorer is not running yet. Start or restart File Explorer, then try again.", "资源管理器尚未运行。请启动或重启文件资源管理器后重试。"),
        "StatusUnsupportedArchitecture" => ("This build supports x64 and ARM64 only (current architecture: {0}).", "此版本仅支持 x64 和 ARM64（当前架构：{0}）。"),
        "StatusExplorerExited" => ("Explorer exited before the change could be applied.", "尚未应用修改，资源管理器进程就已退出。"),
        "StatusShell32Missing" => ("Could not find shell32.dll in the Explorer process.", "在资源管理器进程中找不到 shell32.dll。"),
        "StatusUnexpectedCodeRegion" => ("The symbol resolved to an unexpected code region. No memory was changed.", "符号解析到了意外的代码区域，未更改任何内存。"),
        "StatusIconLoadFailed" => ("Could not load app icon: {0}", "无法加载应用图标：{0}"),
        "StatusSignInSettingFailed" => ("Could not update sign-in setting: {0}", "无法更新登录启动设置：{0}"),
        "StartupExecutableNotFound" => ("Could not locate the application executable.", "无法定位应用程序可执行文件。"),
        "StartupFailedCaption" => ("Universal Watermark Disabler 3 failed to start", "Universal Watermark Disabler 3 启动失败"),
        "StartupFailedMessage" => ("Universal Watermark Disabler 3 failed to start.\n\n{0}", "Universal Watermark Disabler 3 启动失败。\n\n{0}"),

        // Patcher details
        "PatcherAlreadyDisabled" => ("The watermark routine is already disabled at RVA 0x{0} for Explorer PID {1} ({2}); {3}.", "水印例程在 RVA 0x{0} 处已处于禁用状态（资源管理器 PID {1}，{2}）；{3}。"),
        "PatcherApplied" => ("Applied to Explorer (PID {0}) using {1}. The change lasts until this Explorer process exits. {2}", "已应用到资源管理器（PID {0}）。解析方式：{1}。此修改在资源管理器进程退出前持续有效。{2}"),
        "PatcherRestored" => ("Restored the original watermark routine bytes for Explorer PID {0} using {1}. {2}", "已恢复资源管理器（PID {0}）的水印例程原始字节。解析方式：{1}。{2}"),
        "PatcherAlreadyRestored" => ("The watermark routine at RVA 0x{0} for Explorer PID {1} is already original ({2}); {3}.", "水印例程在 RVA 0x{0} 处已处于原始状态（资源管理器 PID {1}，{2}）；{3}。"),
        "PatcherRestoreUnexpected" => ("The watermark routine for Explorer PID {0} contains unexpected bytes, so it was not modified. Restart Explorer to restore the watermark.", "资源管理器（PID {0}）的水印例程包含非预期的字节，未进行修改。请重启资源管理器以恢复水印。"),
        "PatcherRestoreRvaOutOfRange" => ("The resolved watermark routine address is outside the installed shell32 image.", "解析出的水印例程地址超出已安装 shell32 映像范围。"),
        "PatcherOpenExplorerFailed" => ("Could not open Explorer for this user session.", "无法打开当前用户会话的资源管理器进程。"),
        "PatcherReadRoutineFailed" => ("Could not read the watermark routine.", "无法读取水印例程。"),
        "PatcherProtectFailed" => ("Could not change the routine's memory protection.", "无法更改例程的内存保护属性。"),
        "PatcherWriteFailed" => ("Could not write the return instruction.", "无法写入返回指令。"),
        "PatcherNoChangeMade" => ("No change was made. {0}", "未进行任何更改。{0}"),
        "RefreshRequestedSentence" => ("Desktop refresh requested.", "已请求刷新桌面。"),
        "RefreshUnavailableSentence" => ("Desktop refresh could not be requested.", "无法请求刷新桌面。"),
        "RefreshRequestedClause" => ("desktop refresh requested", "已请求刷新桌面"),
        "RefreshUnavailableClause" => ("desktop refresh could not be requested", "无法请求刷新桌面"),

        // Resolver diagnostics
        "ResolverNoResolution" => ("No compatible PDB resolution was found.", "未找到兼容的 PDB 解析结果。"),
        "ResolverUnsupportedArchitecture" => ("Unsupported process architecture: {0}.", "不支持的进程架构：{0}。"),
        "ResolverArchitectureMismatch" => ("The installed shell32 architecture ({0}) does not match this app ({1}).", "已安装的 shell32 架构（{0}）与此应用（{1}）不匹配。"),
        "ResolverNoUsablePdbIdentity" => ("The installed shell32.dll has no usable PDB identity.", "已安装的 shell32.dll 没有可用的 PDB 标识。"),
        "ResolverMatchedExact" => ("matching Microsoft PDB public function (size 0x{0})", "匹配的 Microsoft PDB 公共函数（大小 0x{0}）"),
        "ResolverExactPdbMissingSymbol" => ("The installed shell32 PDB did not expose the watermark public function.", "已安装的 shell32 PDB 未公开水印公共函数。"),
        "ResolverExactPdbSymbolNotFunction" => ("The PDB symbol at RVA 0x{0} was not a function entry in the installed shell32.dll.", "RVA 0x{0} 处的 PDB 符号不是已安装 shell32.dll 中的函数入口。"),
        "ResolverNoCodeViewIdentity" => ("The installed shell32.dll has no CodeView PDB identity.", "已安装的 shell32.dll 没有 CodeView PDB 标识。"),
        "ResolverExactPdbLookupFailed" => ("The installed PDB lookup failed ({0}: {1}).", "查找已安装版本的 PDB 失败（{0}：{1}）。"),
        "ResolverNeighborIndexFailed" => ("WinbIndex lookup failed ({0}: {1}).", "查询 WinbIndex 索引失败（{0}：{1}）。"),
        "ResolverNoNeighborPassed" => ("No neighboring build passed the byte-anchor and function-size checks.", "没有任何邻近版本通过字节锚点与函数大小校验。"),
        "ResolverMatchedNeighbor" => ("validated neighboring {0} PDB public function ({1} byte anchors; function size 0x{2})", "经验证的邻近版本 {0} PDB 公共函数（{1} 个字节锚点；函数大小 0x{2}）"),
        "ResolverNeighborPdbLookupFailed" => ("Neighboring PDB lookup failed ({0}: {1}).", "查找邻近版本的 PDB 失败（{0}：{1}）。"),
        "ResolverDiagnosticJoin" => ("{0} {1}", "{0} {1}"),
        "ResolverReferenceFileTooSmall" => ("Reference file is unexpectedly small.", "参考文件异常小。"),
        "ResolverDbgHelpInitFailed" => ("DbgHelp initialization failed ({0}).", "DbgHelp 初始化失败（{0}）。"),
        "ResolverInvalidPeFile" => ("The shell32 image is not a valid PE file.", "shell32 映像不是有效的 PE 文件。"),
        "ResolverInvalidPeHeader" => ("The shell32 PE header is invalid.", "shell32 的 PE 头无效。"),
        "ResolverNotPe32Plus" => ("The shell32 image is not a PE32+ image.", "shell32 映像不是 PE32+ 映像。"),
        "ResolverInvalidSectionTable" => ("The shell32 section table is invalid.", "shell32 的节表无效。"),

        _ => ("", ""),
    }
}
