//! `wiel_studio doctor`: deterministic JSON environment check for headless `wgpu` rendering
//! (DX12/Vulkan adapter discovery + offscreen device creation) and optional Python/CUDA sidecar.

use std::process::Command;

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct DoctorReport {
    pub ok: bool,
    pub studio_version: &'static str,
    pub gpu: GpuCheck,
    pub sidecar: SidecarCheck,
}

#[derive(Debug, Serialize)]
pub struct GpuCheck {
    pub available: bool,
    pub adapter_name: Option<String>,
    pub backend: Option<String>,
    pub device_type: Option<String>,
    pub headless_device_ok: bool,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SidecarCheck {
    pub python_available: bool,
    pub python_version: Option<String>,
    pub cuda_available: bool,
    pub nvidia_smi_gpu: Option<String>,
    pub colab_cli_available: bool,
    pub uvx_available: bool,
}

pub fn run_doctor() -> DoctorReport {
    let gpu = check_wgpu();
    let sidecar = check_sidecar();
    DoctorReport {
        ok: gpu.available && gpu.headless_device_ok,
        studio_version: env!("CARGO_PKG_VERSION"),
        gpu,
        sidecar,
    }
}

fn check_wgpu() -> GpuCheck {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::METAL,
        ..Default::default()
    });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
    }));
    let Some(adapter) = adapter else {
        return GpuCheck {
            available: false,
            adapter_name: None,
            backend: None,
            device_type: None,
            headless_device_ok: false,
            error: Some("no DX12/Vulkan/Metal adapter found".into()),
        };
    };
    let info = adapter.get_info();
    let dev = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("wiel_studio_doctor"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            memory_hints: wgpu::MemoryHints::Performance,
        },
        None,
    ));
    match dev {
        Ok((_device, _queue)) => GpuCheck {
            available: true,
            adapter_name: Some(info.name),
            backend: Some(format!("{:?}", info.backend)),
            device_type: Some(format!("{:?}", info.device_type)),
            headless_device_ok: true,
            error: None,
        },
        Err(e) => GpuCheck {
            available: true,
            adapter_name: Some(info.name),
            backend: Some(format!("{:?}", info.backend)),
            device_type: Some(format!("{:?}", info.device_type)),
            headless_device_ok: false,
            error: Some(e.to_string()),
        },
    }
}

fn check_sidecar() -> SidecarCheck {
    let mut python_version = None;
    for cmd in ["python", "python3"] {
        if let Ok(out) = Command::new(cmd).arg("--version").output() {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let alt = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let v = if !text.is_empty() { text } else { alt };
                if !v.is_empty() {
                    python_version = Some(v);
                    break;
                }
            }
        }
    }

    let nvidia_smi_gpu = Command::new("nvidia-smi")
        .args(["--query-gpu=name", "--format=csv,noheader"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().next().unwrap_or("").trim().to_string())
        .filter(|s| !s.is_empty());

    let colab_cli_available = Command::new("colab")
        .arg("--help")
        .output()
        .is_ok_and(|o| o.status.success());
    let uvx_available = Command::new("uvx")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());

    SidecarCheck {
        python_available: python_version.is_some(),
        python_version,
        cuda_available: nvidia_smi_gpu.is_some(),
        nvidia_smi_gpu,
        colab_cli_available,
        uvx_available,
    }
}
