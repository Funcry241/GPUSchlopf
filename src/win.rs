use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};
use windows::Win32::{Graphics::Dxgi::*, System::SystemInformation::GetSystemDirectoryW};

pub fn library() -> Result<PathBuf, String> {
    let mut buf = [0u16; 512];
    // SAFETY: Die Windows-Bindung übergibt die tatsächliche Puffergröße.
    let len = unsafe { GetSystemDirectoryW(Some(&mut buf)) } as usize;
    if len == 0 || len >= buf.len() {
        return Err("Windows-Systemverzeichnis fehlt".into());
    }
    let path = PathBuf::from(OsString::from_wide(&buf[..len])).join("nvml.dll");
    if path.is_file() {
        return Ok(path);
    }
    if let Some(dir) = std::env::var_os("ProgramFiles") {
        let legacy = PathBuf::from(dir).join(r"NVIDIA Corporation\NVSMI\nvml.dll");
        if legacy.is_absolute() && legacy.is_file() {
            return Ok(legacy);
        }
    }
    Err("nvml.dll fehlt in den NVIDIA-Treiberverzeichnissen".into())
}

pub fn adapters() -> windows::core::Result<Vec<String>> {
    // SAFETY: DXGI erzeugt eine typisierte Factory. Die COM-Objekte bleiben
    // auf diesem Thread und die Bindungen verwalten Referenzen und Ausgabepuffer.
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1()? };
    let mut list = Vec::new();
    for index in 0.. {
        // SAFETY: Ein Index hinter dem letzten Gerät liefert NOT_FOUND.
        let adapter = match unsafe { factory.EnumAdapters1(index) } {
            Ok(a) => a,
            Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(e) => return Err(e),
        };
        // SAFETY: Das Interface lebt bis nach dem Aufruf.
        let desc = unsafe { adapter.GetDesc1()? };
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        let end = desc
            .Description
            .iter()
            .position(|&x| x == 0)
            .unwrap_or(desc.Description.len());
        list.push(format!(
            "{} ({} MiB dediziert)",
            String::from_utf16_lossy(&desc.Description[..end]),
            desc.DedicatedVideoMemory / 1048576
        ));
    }
    Ok(list)
}
