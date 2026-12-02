//! Collect system specifications with the standard library only.

use std::process::Command;

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

/// Return the system specification block.
pub fn summary() -> String {
    format!(
        "System Specs\n\
         OS / Arch: {} / {}\n\
         CPU: {}\n\
         Logical Cores: {}\n\
         Total RAM: {}\n\
         Profile: release\n\
         Rustc: {}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        cpu_name(),
        logical_cores(),
        total_ram(),
        rustc_version(),
    )
}

/// Print the system specification block.
pub fn print() {
    println!("{}", summary());
    println!();
}

/// Return the logical core count, or `1` when the count is unavailable.
pub fn logical_cores() -> usize {
    std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
}

fn cpu_name() -> String {
    let name = match std::env::consts::OS {
        "linux" => linux_cpu(),
        "macos" => command_output("sysctl", &["-n", "machdep.cpu.brand_string"]),
        "windows" => windows_cpu(),
        _ => None,
    };
    name.unwrap_or_else(|| "unknown".to_owned())
}

fn total_ram() -> String {
    let bytes = match std::env::consts::OS {
        "linux" => linux_ram(),
        "macos" => command_output("sysctl", &["-n", "hw.memsize"])
            .and_then(|value| value.parse::<u64>().ok()),
        "windows" => windows_ram(),
        _ => None,
    };
    bytes.map_or_else(
        || "unknown".to_owned(),
        |value| format!("{:.1} GiB", value as f64 / GIB),
    )
}

fn linux_cpu() -> Option<String> {
    let text = std::fs::read_to_string("/proc/cpuinfo").ok()?;
    keyed(&text, "model name", ':')
}

fn linux_ram() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text.lines().find(|line| line.starts_with("MemTotal:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib.saturating_mul(1024))
}

fn windows_cpu() -> Option<String> {
    wmic_value("cpu", "Name").or_else(|| powershell("(Get-CimInstance Win32_Processor).Name"))
}

fn windows_ram() -> Option<u64> {
    wmic_value("ComputerSystem", "TotalPhysicalMemory")
        .and_then(|value| value.parse::<u64>().ok())
        .or_else(|| {
            powershell("(Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory")
                .and_then(|value| value.parse::<u64>().ok())
        })
}

fn wmic_value(class: &str, property: &str) -> Option<String> {
    let text = command_output("wmic", &[class, "get", property, "/value"])?;
    keyed(&text, property, '=')
}

fn powershell(script: &str) -> Option<String> {
    command_output("powershell", &["-NoProfile", "-Command", script])
}

fn rustc_version() -> String {
    command_output("rustc", &["--version"]).unwrap_or_else(|| "unknown".to_owned())
}

fn command_output(program: &str, arguments: &[&str]) -> Option<String> {
    let output = Command::new(program).args(arguments).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if text.is_empty() { None } else { Some(text) }
}

fn keyed(text: &str, key: &str, separator: char) -> Option<String> {
    text.lines().find_map(|line| {
        let (name, value) = line.split_once(separator)?;
        (name.trim() == key).then(|| value.trim().to_owned())
    })
}
