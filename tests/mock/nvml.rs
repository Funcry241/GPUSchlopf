//! Testbibliothek für CI und lokale Tests, kein Bestandteil des Programms.
#![allow(non_snake_case)]
use std::ffi::c_void;
type Device = *mut c_void;
static DEVICES: [u8; 2] = [0, 1];
fn index(h: Device) -> usize {
    usize::from(h == DEVICES[1..].as_ptr().cast_mut().cast())
}
#[no_mangle]
pub extern "C" fn nvmlInit_v2() -> u32 {
    0
}
#[no_mangle]
pub extern "C" fn nvmlShutdown() -> u32 {
    0
}
#[no_mangle]
pub extern "C" fn nvmlDeviceGetCount_v2(n: &mut u32) -> u32 {
    *n = 2;
    0
}
#[no_mangle]
pub extern "C" fn nvmlDeviceGetHandleByIndex_v2(i: u32, h: &mut Device) -> u32 {
    if i >= 2 {
        return 2;
    }
    *h = DEVICES[i as usize..].as_ptr().cast_mut().cast();
    0
}
unsafe fn text(dst: *mut u8, len: u32, s: &[u8]) -> u32 {
    if s.len() > len as usize {
        return 2;
    }
    std::ptr::copy_nonoverlapping(s.as_ptr(), dst, s.len());
    0
}
#[no_mangle]
pub unsafe extern "C" fn nvmlSystemGetDriverVersion(s: *mut u8, len: u32) -> u32 {
    text(s, len, b"TEST\0")
}
#[no_mangle]
pub unsafe extern "C" fn nvmlDeviceGetName(h: Device, s: *mut u8, len: u32) -> u32 {
    text(s, len, [b"Test A\0", b"Test B\0"][index(h)])
}
#[no_mangle]
pub unsafe extern "C" fn nvmlDeviceGetUUID(h: Device, s: *mut u8, len: u32) -> u32 {
    let id = [
        b"GPU-00000000-0000-0000-0000-00000000000a\0",
        b"GPU-00000000-0000-0000-0000-00000000000b\0",
    ];
    text(s, len, id[index(h)])
}
#[repr(C)]
pub struct Pci {
    old: [u8; 16],
    values: [u32; 5],
    bus: [u8; 32],
}
#[no_mangle]
pub extern "C" fn nvmlDeviceGetPciInfo_v3(h: Device, p: &mut Pci) -> u32 {
    p.bus[..3].copy_from_slice([b"01\0", b"02\0"][index(h)]);
    0
}
#[repr(C)]
pub struct Mem {
    version: u32,
    total: u64,
    reserved: u64,
    free: u64,
    used: u64,
}
#[no_mangle]
pub extern "C" fn nvmlDeviceGetMemoryInfo_v2(h: Device, m: &mut Mem) -> u32 {
    if m.version != (2 << 24) | 40 {
        return 25;
    }
    m.total = [8192, 24576][index(h)] << 20;
    m.used = 512 << 20;
    m.free = m.total - m.used;
    0
}
#[no_mangle]
pub extern "C" fn nvmlDeviceGetUtilizationRates(_: Device, v: &mut [u32; 2]) -> u32 {
    *v = [0, 0];
    0
}
#[no_mangle]
pub extern "C" fn nvmlDeviceGetTemperature(h: Device, _: u32, v: &mut u32) -> u32 {
    *v = 40;
    if index(h) == 1 {
        3
    } else {
        0
    }
}
macro_rules! number {
    ($name:ident,$n:expr) => {
        #[no_mangle]
        pub extern "C" fn $name(_: Device, v: &mut u32) -> u32 {
            *v = $n;
            0
        }
    };
}
number!(nvmlDeviceGetPowerUsage, 15000);
number!(nvmlDeviceGetCurrPcieLinkWidth, 8);
number!(nvmlDeviceGetMaxPcieLinkWidth, 16);
number!(nvmlDeviceGetCurrPcieLinkGeneration, 2);
number!(nvmlDeviceGetMaxPcieLinkGeneration, 3);
