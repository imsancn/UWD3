use uwd_core::i18n as loc;
use uwd_core::{diagnostics, patcher, pe, resolver, specs, startup};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = args.first().map(String::as_str).unwrap_or("help");
    startup::load_language_preference();
    let code = match command {
        "resolve" => cmd_resolve(),
        "apply" => cmd_patch(true),
        "restore" => cmd_patch(false),
        "specs" => cmd_specs(),
        "pid" => {
            match patcher::find_explorer_pid() {
                Some(pid) => {
                    println!("{pid}");
                    0
                }
                None => {
                    eprintln!("Explorer desktop process not found");
                    1
                }
            }
        }
        "net" => {
            let url = match args.get(1) {
                Some(u) => u,
                None => {
                    eprintln!("usage: uwd-cli net <url>");
                    std::process::exit(2);
                }
            };
            match uwd_core::http::get(url) {
                Ok(data) => {
                    let preview: Vec<String> = data.iter().take(8).map(|b| format!("{b:02X}")).collect();
                    println!("{} bytes, first bytes {}", data.len(), preview.join(" "));
                    0
                }
                Err(err) => {
                    eprintln!("request failed: {err}");
                    1
                }
            }
        }
        "status" => {
            println!("UWD {} ({})", uwd_core::VERSION, pe::arch_name());
            println!("shell32: {}", uwd_core::winutil::shell32_path().display());
            println!("explorer pid: {:?}", patcher::find_explorer_pid());
            println!("start with windows: {}", startup::is_enabled());
            println!("language preference: {}", loc::preference());
            println!("startup logon task registered: {}", uwd_core::task::exists());
            println!("startup task command marker: {:?}", uwd_core::registry::read_string(
                uwd_core::registry::HKCU,
                r"Software\XZDDev\UWD3",
                "StartupTaskCommand",
            ));
            println!("startup registry command: {:?}", uwd_core::registry::read_string(
                uwd_core::registry::HKCU,
                r"Software\Microsoft\Windows\CurrentVersion\Run",
                "UWD3",
            ));
            println!("log: {}", diagnostics::log_path().display());
            0
        }
        "startup-on" => match startup::set_enabled(true) {
            Ok(()) => {
                println!("start with windows: {} (logon task registered: {})", startup::is_enabled(), uwd_core::task::exists());
                0
            }
            Err(err) => {
                eprintln!("enable startup failed: {err}");
                1
            }
        },
        "startup-off" => match startup::set_enabled(false) {
            Ok(()) => {
                println!("start with windows: {} (logon task registered: {})", startup::is_enabled(), uwd_core::task::exists());
                0
            }
            Err(err) => {
                eprintln!("disable startup failed: {err}");
                1
            }
        },
        "task-xml" => match uwd_core::task::registered_xml() {
            Ok(xml) => {
                println!("{xml}");
                0
            }
            Err(err) => {
                eprintln!("{err}");
                1
            }
        },
        "task-register" => {
            let Some(exe) = args.get(1) else {
                eprintln!("usage: uwd-cli task-register <exe-path>");
                return;
            };
            match uwd_core::task::build_logon_xml(std::path::Path::new(exe))
                .and_then(|xml| uwd_core::task::register(&xml))
            {
                Ok(()) => {
                    println!("registered \\UWD3 -> {exe} --background");
                    0
                }
                Err(err) => {
                    eprintln!("task register failed: {err}");
                    1
                }
            }
        }
        "task-exists" => {
            println!("registered: {}", uwd_core::task::exists());
            0
        }
        "task-delete" => match uwd_core::task::delete() {
            Ok(()) => {
                println!("deleted \\UWD3 (registered: {})", uwd_core::task::exists());
                0
            }
            Err(err) => {
                eprintln!("task delete failed: {err}");
                1
            }
        },
        _ => {
            println!("UWD {} CLI", uwd_core::VERSION);
            println!("usage: uwd-cli <resolve|apply|restore|specs|pid|status|startup-on|startup-off|task-xml|task-register <exe>|task-delete|net <url>>");
            0
        }
    };
    std::process::exit(code);
}


fn cmd_resolve() -> i32 {
    let image_path = uwd_core::winutil::shell32_path();
    let bytes = match std::fs::read(&image_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("read shell32 failed: {e}");
            return 1;
        }
    };
    let machine = pe::machine_for_current_arch();
    let build = resolver::file_build_part(&image_path);
    let parsed = match pe::parse_image(&bytes) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("parse failed: {e}");
            return 1;
        }
    };
    let identity = pe::read_pdb_identity(&bytes, &parsed);
    println!(
        "machine=0x{:04X} peMachine=0x{:04X} imageSize=0x{:X} timestamp=0x{:08X} build={} pdb={:?}",
        machine, parsed.machine, parsed.image_size, parsed.timestamp, build, identity
    );
    let outcome = resolver::try_resolve(&image_path, &bytes, machine);
    match outcome.resolved {
        Some(r) => {
            println!("resolved: RVA=0x{:X} size=0x{:X} ({})", r.rva, r.function_size, r.resolution);
            0
        }
        None => {
            println!("not resolved: {}", outcome.diagnostic);
            1
        }
    }
}

fn cmd_patch(apply: bool) -> i32 {
    let report = if apply {
        patcher::apply_now()
    } else {
        patcher::restore_now()
    };
    println!("{:?}: {}", report.kind, report.summary());
    let detail = report.detail_text();
    if !detail.is_empty() {
        println!("{detail}");
    }
    if report.is_failure() { 1 } else { 0 }
}

fn cmd_specs() -> i32 {
    let info = specs::read();
    println!("edition: {}", info.edition);
    println!("version: {}", info.display_version);
    println!("installed: {}", info.install_date);
    println!("evaluation ends: {}", info.evaluation_end_date);
    println!("os build: {}", info.os_build);
    println!("experience: {}", info.experience_pack_version);
    println!("arch/role: {}", specs::system_architecture_role());
    0
}
