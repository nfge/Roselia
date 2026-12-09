use core::sync::atomic::{AtomicPtr, AtomicUsize};

use kernel_api::thread::xsave::{XSAVE_SIZE, XSave};
use raw_cpuid::CpuId;

pub static CURRENT_XSAVE: AtomicPtr<u8> = AtomicPtr::new(core::ptr::null_mut());

static mut KERNEL_BOOT: XSave = XSave::new();

pub fn init() {
    let size = CpuId::new().get_extended_state_info().unwrap().xsave_area_size_enabled_features() as usize;
    assert!(size <= XSAVE_SIZE);
    CURRENT_XSAVE.store(&raw mut KERNEL_BOOT as *mut u8, core::sync::atomic::Ordering::Release);
}

