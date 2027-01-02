//! What can this computer run?

use crate::models::{Manifest, Model};
use serde::Serialize;
use std::process::Command;

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Gpu {
    pub name: String,
    pub vram_mb: u64,
    pub nvidia: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Info {
    pub gpu: Option<Gpu>,
    pub ram_mb: u64,
    pub selected_model: Option<String>,
    /// `cuda` or `cpu`.
    pub backend: &'static str,
    pub reason: String,
}

fn output(cmd: &str, args: &[&str]) -> Option<String> {
    let mut c = Command::new(cmd);
    c.args(args);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // no console window
    let o = c.output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Output of `nvidia-smi --query-gpu=name,memory.total --format=csv,noheader,nounits`.
pub fn parse_nvidia_smi(s: &str) -> Option<Gpu> {
    s.lines()
        .filter_map(|l| {
            let (name, mb) = l.rsplit_once(',')?;
            Some(Gpu {
                name: name.trim().into(),
                vram_mb: mb.trim().parse().ok()?,
                nvidia: true,
            })
        })
        .max_by_key(|g| g.vram_mb)
}

/// Output of `reg query ... /s /v HardwareInformation.qwMemorySize` and DriverDesc.
#[cfg_attr(not(windows), allow(dead_code))]
fn parse_registry(names: &str, sizes: &str) -> Option<Gpu> {
    let values = |s: &str, kind: &str| -> Vec<(String, String)> {
        let mut key = String::new();
        s.lines()
            .filter_map(|l| {
                if l.starts_with("HKEY") {
                    key = l.trim().into();
                }
                l.split_once(kind).map(|(_, v)| (key.clone(), v.trim().to_string()))
            })
            .collect()
    };
    let sizes = values(sizes, "REG_QWORD");
    values(names, "REG_SZ")
        .into_iter()
        .filter_map(|(key, name)| {
            let hex = &sizes.iter().find(|s| s.0 == key)?.1;
            let bytes = u64::from_str_radix(hex.trim_start_matches("0x"), 16).ok()?;
            Some(Gpu {
                name,
                vram_mb: bytes >> 20,
                nvidia: false,
            })
        })
        .max_by_key(|g| g.vram_mb)
}

pub fn detect() -> Option<Gpu> {
    if let Some(g) = output("nvidia-smi", &["--query-gpu=name,memory.total", "--format=csv,noheader,nounits"])
        .as_deref()
        .and_then(parse_nvidia_smi)
    {
        return Some(g);
    }
    #[cfg(windows)]
    {
        let class = r"HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
        let q = |v: &str| output("reg", &["query", class, "/s", "/v", v]).unwrap_or_default();
        parse_registry(&q("DriverDesc"), &q("HardwareInformation.qwMemorySize"))
    }
    #[cfg(target_os = "macos")]
    {
        // Apple chips share memory between the processor and the graphics.
        let name = output("sysctl", &["-n", "machdep.cpu.brand_string"])?;
        name.contains("Apple").then(|| Gpu {
            name: name.trim().into(),
            vram_mb: ram_mb() / 2,
            nvidia: false,
        })
    }
    #[cfg(target_os = "linux")]
    {
        let cards = std::fs::read_dir("/sys/class/drm").ok()?;
        cards
            .flatten()
            .filter_map(|c| {
                let b = std::fs::read_to_string(c.path().join("device/mem_info_vram_total")).ok()?;
                Some(Gpu {
                    name: c.file_name().to_string_lossy().into(),
                    vram_mb: b.trim().parse::<u64>().ok()? >> 20,
                    nvidia: false,
                })
            })
            .max_by_key(|g| g.vram_mb)
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    None
}

pub fn ram_mb() -> u64 {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct Status {
            length: u32,
            load: u32,
            total: u64,
            rest: [u64; 6],
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GlobalMemoryStatusEx(s: *mut Status) -> i32;
        }
        let mut s = Status {
            length: size_of::<Status>() as u32,
            ..Default::default()
        };
        // SAFETY: the structure has the layout and the length the function expects.
        unsafe { GlobalMemoryStatusEx(&mut s) };
        s.total >> 20
    }
    #[cfg(target_os = "macos")]
    {
        output("sysctl", &["-n", "hw.memsize"])
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0)
            >> 20
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        text.lines()
            .find_map(|l| l.strip_prefix("MemTotal:")?.trim().strip_suffix("kB")?.trim().parse::<u64>().ok())
            .unwrap_or(0)
            >> 10
    }
}

/// The downloaded runtime only uses the processor. A CUDA build of ONNX Runtime
/// has to be pointed to with `APPAREL_STUDIO_ORT`.
pub fn cuda_runtime() -> bool {
    std::env::var_os("APPAREL_STUDIO_ORT").is_some()
}

/// The best model this version can run here. Models the licence forbids or that
/// have no working backend are never picked.
pub fn select<'a>(m: &'a Manifest, gpu: Option<&Gpu>, ram_mb: u64, cuda: bool) -> (Option<&'a Model>, bool, String) {
    let usable: Vec<&Model> = m.models.iter().filter(|m| m.blocked.is_none()).collect();
    let best = |memory: u64, need: fn(&Model) -> u64| usable.iter().copied().filter(|m| need(m) <= memory).max_by_key(|m| m.quality);
    if let Some(g) = gpu.filter(|g| g.nvidia && cuda)
        && let Some(m) = best(g.vram_mb, |m| m.vram_mb)
    {
        return (Some(m), true, format!("{} with {} MB", g.name, g.vram_mb));
    }
    match best(ram_mb, |m| m.ram_mb) {
        Some(m) => (Some(m), false, format!("runs on the processor with {ram_mb} MB of memory")),
        None => (
            None,
            false,
            format!("{ram_mb} MB of memory is not enough for any model, use parametric generation"),
        ),
    }
}

pub fn info(m: &Manifest) -> Info {
    let (gpu, ram_mb) = (detect(), ram_mb());
    let (model, cuda, reason) = select(m, gpu.as_ref(), ram_mb, cuda_runtime());
    Info {
        selected_model: model.map(|m| m.id.clone()),
        backend: if cuda { "cuda" } else { "cpu" },
        gpu,
        ram_mb,
        reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_nvidia_smi_and_the_registry() {
        let g = parse_nvidia_smi("NVIDIA GeForce GTX 1650, 4096\nNVIDIA GeForce RTX 4090, 24564\n").unwrap();
        assert_eq!((g.name.as_str(), g.vram_mb), ("NVIDIA GeForce RTX 4090", 24564));
        assert_eq!(parse_nvidia_smi("NVIDIA-SMI has failed"), None);
        let names = "HKEY_A\\0000\n    DriverDesc    REG_SZ    Radeon RX 7800\n\nHKEY_A\\0001\n    DriverDesc    REG_SZ    Basic";
        let sizes = "HKEY_A\\0000\n    HardwareInformation.qwMemorySize    REG_QWORD    0x400000000\n";
        assert_eq!(
            parse_registry(names, sizes).unwrap(),
            Gpu {
                name: "Radeon RX 7800".into(),
                vram_mb: 16384,
                nvidia: false
            }
        );
    }

    #[test]
    fn picks_a_model_that_can_run() {
        let m = Manifest::builtin();
        let gpu = |vram_mb| Gpu {
            name: "x".into(),
            vram_mb,
            nvidia: true,
        };
        let pick = |g: Option<&Gpu>, ram| {
            let (m, cuda, _) = select(&m, g, ram, true);
            (m.map(|m| m.id.as_str()).unwrap_or("-").to_string(), cuda)
        };
        assert_eq!(pick(Some(&gpu(24000)), 32000), ("triposr".into(), true));
        assert_eq!(pick(Some(&gpu(1000)), 6000), ("triposr-int8".into(), false));
        assert_eq!(pick(None, 16000), ("triposr".into(), false));
        assert_eq!(pick(None, 1000), ("-".into(), false));
        assert!(!select(&m, Some(&gpu(24000)), 32000, false).1);
        assert!(ram_mb() > 500);
    }
}
