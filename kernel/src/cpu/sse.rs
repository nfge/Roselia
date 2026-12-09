use raw_cpuid::CpuId;
use x86_64::registers::{
    control::{Cr0, Cr0Flags, Cr4, Cr4Flags},
    xcontrol::{XCr0, XCr0Flags},
};

use utils::serial_println;

pub fn init_sse_and_avx() {
    let cpuid = CpuId::new();
    let feat = cpuid.get_feature_info().unwrap(); 
    if !(feat.has_sse() && feat.has_sse2() && feat.has_xsave()) {
        serial_println!("SSE/XSAVE not supported");
        return;
    }



    unsafe {
        Cr4::update(|cr4| {
            cr4.insert(Cr4Flags::OSFXSR | Cr4Flags::OSXMMEXCPT_ENABLE | Cr4Flags::OSXSAVE);
            
        });

        Cr0::update(|cr0| {
            cr0.remove(Cr0Flags::EMULATE_COPROCESSOR);
            cr0.insert(Cr0Flags::MONITOR_COPROCESSOR);
        });

        let state = cpuid.get_extended_state_info().unwrap();
        let mut xcr0 = XCr0Flags::X87 | XCr0Flags::SSE;
        if state.xcr0_supports_avx_256() {
            xcr0 |= XCr0Flags::AVX;
        }
        if state.xcr0_supports_avx512_opmask() && state.xcr0_supports_avx512_zmm_hi16() && state.xcr0_supports_avx512_zmm_hi256() {
            xcr0 |= XCr0Flags::OPMASK | XCr0Flags::ZMM_HI256 | XCr0Flags::HI16_ZMM;
        }   
        XCr0::write(xcr0);
    }
    super::xsave::init();
}
