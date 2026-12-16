//! Heart health and eco mode: how hard the AI is working this computer,
//! and whether to go easy because it's on battery or running hot.

use serde::Serialize;
use std::sync::Mutex;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Vitals {
    /// "rest" (no AI loaded), "calm", "busy" or "strained".
    pub level: String,
    /// Memory the AI holds, in GB.
    pub ai_gb: f64,
    /// Share of the processor the AI uses, 0-100.
    pub cpu: f32,
    /// Memory left for everything else, in GB.
    pub free_gb: f64,
    pub on_battery: bool,
    pub battery: Option<u8>,
    pub hot: bool,
    /// Eco mode is in effect right now.
    pub eco: bool,
}

static SYS: Mutex<Option<System>> = Mutex::new(None);

/// Reads the AI's load. Call every second or two: processor use is measured
/// between calls.
pub fn read(pid: u32, pressure: u8) -> Vitals {
    let mut guard = SYS.lock().unwrap();
    let sys = guard.get_or_insert_with(System::new);
    sys.refresh_memory();
    let free_gb = sys.available_memory() as f64 / 1e9;
    let mut v = Vitals {
        free_gb: round1(free_gb),
        level: "rest".into(),
        ..Default::default()
    };
    if pid == 0 {
        return v;
    }
    let p = Pid::from_u32(pid);
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[p]),
        true,
        ProcessRefreshKind::nothing().with_memory().with_cpu(),
    );
    if let Some(proc_) = sys.process(p) {
        v.ai_gb = round1(proc_.memory() as f64 / 1e9);
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4) as f32;
        v.cpu = (proc_.cpu_usage() / cores).clamp(0.0, 100.0);
    }
    v.level = level(pressure, v.cpu, free_gb).into();
    v
}

pub fn level(pressure: u8, cpu: f32, free_gb: f64) -> &'static str {
    if pressure >= 2 || free_gb < 0.6 {
        "strained"
    } else if cpu > 35.0 || free_gb < 1.5 {
        "busy"
    } else {
        "calm"
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// (on battery, battery %, running hot)
pub fn power() -> (bool, Option<u8>, bool) {
    #[cfg(target_os = "macos")]
    {
        let run = |a: &[&str]| {
            std::process::Command::new("pmset")
                .args(a)
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                .unwrap_or_default()
        };
        let batt = run(&["-g", "batt"]);
        let therm = run(&["-g", "therm"]);
        let (on, pct) = parse_pmset_batt(&batt);
        return (on, pct, parse_pmset_therm(&therm));
    }
    #[cfg(target_os = "linux")]
    {
        return linux_power();
    }
    #[cfg(windows)]
    {
        return windows_power();
    }
    #[allow(unreachable_code)]
    (false, None, false)
}

#[allow(dead_code)]
fn parse_pmset_batt(s: &str) -> (bool, Option<u8>) {
    let on = s.contains("'Battery Power'");
    let pct = s
        .split(|c: char| c.is_whitespace() || c == ';')
        .find_map(|w| w.strip_suffix('%').and_then(|n| n.parse::<u8>().ok()));
    (on, pct)
}

#[allow(dead_code)]
fn parse_pmset_therm(s: &str) -> bool {
    // "CPU_Speed_Limit = 100" normally; lower means macOS is slowing the chip to cool it.
    s.lines()
        .filter_map(|l| l.split_once('='))
        .filter(|(k, _)| k.trim() == "CPU_Speed_Limit")
        .any(|(_, v)| v.trim().parse::<u32>().map(|n| n < 100).unwrap_or(false))
}

#[cfg(target_os = "linux")]
fn linux_power() -> (bool, Option<u8>, bool) {
    let read = |p: &std::path::Path| std::fs::read_to_string(p).unwrap_or_default();
    let mut mains = None;
    let mut pct = None;
    if let Ok(dir) = std::fs::read_dir("/sys/class/power_supply") {
        for e in dir.flatten() {
            let p = e.path();
            match read(&p.join("type")).trim() {
                "Mains" => {
                    let on = read(&p.join("online")).trim() == "1";
                    mains = Some(mains.unwrap_or(false) || on);
                }
                "Battery" => pct = read(&p.join("capacity")).trim().parse::<u8>().ok().or(pct),
                _ => {}
            }
        }
    }
    let hot = std::fs::read_dir("/sys/class/thermal")
        .map(|d| {
            d.flatten().any(|e| {
                read(&e.path().join("temp"))
                    .trim()
                    .parse::<i64>()
                    .map(|t| t >= 90_000)
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false);
    (pct.is_some() && mains == Some(false), pct, hot)
}

#[cfg(windows)]
fn windows_power() -> (bool, Option<u8>, bool) {
    #[repr(C)]
    #[derive(Default)]
    #[allow(dead_code)]
    struct Status {
        ac_line: u8,
        flags: u8,
        percent: u8,
        saver: u8,
        life: u32,
        full: u32,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemPowerStatus(s: *mut Status) -> i32;
    }
    let mut s = Status::default();
    if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
        return (false, None, false);
    }
    let pct = (s.percent <= 100).then_some(s.percent);
    // ac_line 0 = on battery; Windows' own battery saver counts as eco too.
    (s.ac_line == 0 || s.saver == 1, pct, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_mac_power() {
        let b = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=1)\t76%; discharging; 4:10 remaining present: true";
        assert_eq!(parse_pmset_batt(b), (true, Some(76)));
        let a = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=1)\t100%; charged; 0:00 remaining";
        assert_eq!(parse_pmset_batt(a), (false, Some(100)));
        assert!(!parse_pmset_therm("Note: No thermal warning level has been recorded\nNote: No performance warning level has been recorded"));
        assert!(parse_pmset_therm("CPU Power notify\n\tCPU_Scheduler_Limit \t= 100\n\tCPU_Available_CPUs \t= 8\n\tCPU_Speed_Limit \t= 70"));
    }

    #[test]
    fn levels() {
        assert_eq!(level(0, 5.0, 4.0), "calm");
        assert_eq!(level(0, 80.0, 4.0), "busy");
        assert_eq!(level(2, 5.0, 4.0), "strained");
        assert_eq!(level(0, 5.0, 0.4), "strained");
    }
}
