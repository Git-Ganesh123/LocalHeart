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
    /// Fast memory the model can use, in GB.
    pub budget_gb: f64,
    pub tier: String,
    pub disk_free_gb: f64,
    pub os: String,
    pub arch: String,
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
    let threads = cores.saturating_sub(1).max(1);

    let apple = cfg!(all(target_os = "macos", target_arch = "aarch64"));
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

    let budget_gb = if apple {
        ram_gb * 0.70
    } else if let Some(v) = vram_gb {
        (v - 0.5).max(0.5)
    } else {
        (free_ram_gb - 2.0).max(1.0)
    };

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
        tier,
        disk_free_gb: round1(free_space(data_dir) as f64 / GB),
        os: std::env::consts::OS.into(),
        arch: std::env::consts::ARCH.into(),
    }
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
