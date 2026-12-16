//! Looks at the computer once and turns it into a simple budget.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use sysinfo::{Disks, System};

const GB: f64 = 1_000_000_000.0;

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Hardware {
    pub ram_gb: f64,
    pub free_ram_gb: f64,
    pub cpu_name: String,
    pub threads: usize,
    pub gpu_name: Option<String>,
    pub vram_gb: Option<f64>,
    /// metal, cuda, vulkan or cpu
    pub backend: String,
    /// Memory the model may use, in GB, after leaving the system plenty of room.
    pub budget_gb: f64,
    /// Rough memory speed the AI gets, in GB/s. Words per second is about this / model size.
    pub speed_gbs: f64,
    pub tier: String,
    pub disk_free_gb: f64,
    pub os: String,
    pub arch: String,
    /// Safe mode: the AI runs on the processor only, never the graphics chip.
    #[serde(default)]
    pub safe: bool,
}

/// Safe mode is on by default for 8 GB Macs: there the graphics chip shares
/// the little memory there is, and overloading it can hang the whole screen.
pub fn safe_by_default(hw: &Hardware) -> bool {
    hw.backend == "metal" && hw.ram_gb <= 8.7
}

/// The same computer with the AI kept off the graphics chip.
pub fn into_safe(mut hw: Hardware) -> Hardware {
    if hw.backend == "cpu" {
        hw.safe = true;
        return hw;
    }
    if hw.backend == "metal" {
        // The processor alone reads memory more slowly than the graphics chip.
        hw.speed_gbs = hw.speed_gbs.min(40.0);
    } else {
        hw.budget_gb = round1(budget(hw.ram_gb, hw.free_ram_gb, false, None));
        hw.speed_gbs = 25.0;
    }
    hw.backend = "cpu".into();
    hw.safe = true;
    hw
}

pub fn probe(data_dir: &Path) -> Hardware {
    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_cpu_all();
    let ram_gb = sys.total_memory() as f64 / GB;
    let free_ram_gb = sys.available_memory() as f64 / GB;
    let cpu_name = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .unwrap_or_default();
    let cores = sys
        .physical_core_count()
        .unwrap_or_else(|| sys.cpus().len().max(2));
    let apple = cfg!(all(target_os = "macos", target_arch = "aarch64"));
    // Leave cores free so the rest of the computer stays smooth.
    // On Apple chips, only the performance cores are worth using.
    let threads = if apple {
        sysctl("hw.perflevel0.physicalcpu")
            .and_then(|v| v.parse::<usize>().ok())
            .map(|p| p.saturating_sub(1).max(1))
            .unwrap_or(3)
    } else if cores >= 6 {
        cores - 2
    } else {
        cores.saturating_sub(1).max(1)
    };
    let (mut gpu_name, mut vram_gb, mut backend) = (None, None, "cpu".to_string());

    if apple {
        gpu_name = Some(if cpu_name.is_empty() {
            "Apple Silicon".into()
        } else {
            cpu_name.clone()
        });
        backend = "metal".into();
    } else if let Some((name, vram)) = nvidia() {
        gpu_name = Some(name);
        vram_gb = Some(vram);
        backend = "cuda".into();
    } else if let Some((name, vram)) = linux_amd() {
        gpu_name = Some(name);
        vram_gb = Some(vram);
        backend = "vulkan".into();
    }

    let budget_gb = budget(ram_gb, free_ram_gb, apple, vram_gb);
    let speed_gbs = speed(&cpu_name, apple, vram_gb.is_some());

    let tier = match budget_gb {
        b if b < 6.0 => "starter",
        b if b < 10.0 => "everyday",
        b if b <= 22.0 => "power",
        _ => "workstation",
    }
    .to_string();

    Hardware {
        ram_gb: round1(ram_gb),
        free_ram_gb: round1(free_ram_gb),
        cpu_name,
        threads,
        gpu_name,
        vram_gb: vram_gb.map(round1),
        backend,
        budget_gb: round1(budget_gb),
        speed_gbs,
        tier,
        disk_free_gb: round1(free_space(data_dir) as f64 / GB),
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
        safe: false,
    }
}

/// Memory the model may use, in GB.
pub fn budget(ram_gb: f64, free_ram_gb: f64, apple: bool, vram_gb: Option<f64>) -> f64 {
    // Room kept for the system and everyday apps (browser, music, chat apps).
    let reserve = (ram_gb * 0.35).max(4.5);
    if apple {
        // Unified memory: the model shares it with everything else.
        (ram_gb - reserve).min(ram_gb * 0.6).max(1.0)
    } else if let Some(v) = vram_gb {
        // The screen needs some graphics memory too.
        (v - 1.0).max(0.5)
    } else {
        (ram_gb - reserve).min(free_ram_gb - 1.5).max(1.0)
    }
}

/// Rough memory speed the AI gets, in GB/s.
pub fn speed(cpu_name: &str, apple: bool, gpu: bool) -> f64 {
    if apple {
        let n = cpu_name.to_lowercase();
        // Real figures are higher (M2 ~100, Pro ~150-200); kept low to be safe.
        if n.contains("ultra") {
            600.0
        } else if n.contains("max") {
            300.0
        } else if n.contains("pro") {
            150.0
        } else {
            85.0
        }
    } else if gpu {
        200.0
    } else {
        25.0
    }
}

fn sysctl(key: &str) -> Option<String> {
    let out = quiet("sysctl").args(["-n", key]).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// How squeezed memory is right now: 0 fine, 1 tight, 2 critical.
pub fn pressure() -> u8 {
    if cfg!(target_os = "macos") {
        // 1 normal, 2 warning, 4 critical.
        return match sysctl("kern.memorystatus_vm_pressure_level").as_deref() {
            Some("4") => 2,
            Some("2") => 1,
            _ => 0,
        };
    }
    let mut sys = System::new();
    sys.refresh_memory();
    let total = sys.total_memory().max(1) as f64;
    let avail = sys.available_memory() as f64;
    if avail < total * 0.04 || avail < 350e6 {
        2
    } else if avail < total * 0.10 {
        1
    } else {
        0
    }
}

/// Swap in use, in MB. Fast growth means the computer is starting to struggle.
pub fn swap_used_mb() -> u64 {
    let mut sys = System::new();
    sys.refresh_memory();
    sys.used_swap() / 1_000_000
}

/// Memory free right now in GB (on Macs this counts memory the system can hand back).
pub fn available_gb() -> f64 {
    let mut sys = System::new();
    sys.refresh_memory();
    sys.available_memory() as f64 / GB
}

/// Free bytes on the disk that holds `path`.
pub fn free_space(path: &Path) -> u64 {
    let disks = Disks::new_with_refreshed_list();
    let target = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    // Windows writes canonical paths as \\?\C:\..., which never matches "C:\".
    let target = match target.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(s) => PathBuf::from(s),
        None => target,
    };
    disks
        .list()
        .iter()
        .filter(|d| target.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| d.available_space())
        .unwrap_or(0)
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

pub fn quiet(cmd: &str) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(cmd);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

fn nvidia() -> Option<(String, f64)> {
    let out = quiet("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().next()?;
    let (name, mib) = line.rsplit_once(',')?;
    let mib: f64 = mib.trim().parse().ok()?;
    Some((name.trim().to_string(), mib * 1_048_576.0 / GB))
}

fn linux_amd() -> Option<(String, f64)> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let mut best: Option<(String, f64)> = None;
    for entry in std::fs::read_dir("/sys/class/drm").ok()?.flatten() {
        let dev = entry.path().join("device");
        let vendor = std::fs::read_to_string(dev.join("vendor")).unwrap_or_default();
        if vendor.trim() != "0x1002" {
            continue;
        }
        let Ok(v) = std::fs::read_to_string(dev.join("mem_info_vram_total")) else {
            continue;
        };
        let Ok(bytes) = v.trim().parse::<f64>() else {
            continue;
        };
        let gb = bytes / GB;
        if gb > best.as_ref().map(|b| b.1).unwrap_or(0.0) {
            best = Some(("AMD Radeon".into(), gb));
        }
    }
    best.filter(|b| b.1 >= 2.0)
}
