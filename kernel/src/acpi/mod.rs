use core::{arch::x86_64::_mm_lfence, ptr::NonNull, sync::atomic::AtomicU32};

use aacpi::{
    Handle, Handler, PhysicalMapping,
    aml::AmlError::{LibUnimplemented, MutexAcquireTimeout},
};
use alloc::{collections::BTreeMap, sync::Arc};
use jiff::SignedDuration;
use kernel_api::acpi_tables::mcfg::Mcfg;
use lock_api::RawReentrantMutex;
use macpi::get::get_table;
use pci::{
    read::{read_ecam_u8, read_ecam_u16, read_ecam_u32, read_u8, read_u16, read_u32},
    write::{write_ecam_u8, write_ecam_u16, write_ecam_u32},
};
use x86_64::instructions::port::Port;

use crate::{
    ACPI_TABLE,
    lock::{CurrentThreadId, ThreadSpinMutex, interruptlock::InterruptSpinLock},
    log_debug, log_fail,
    thread::{scheduler::SCHED_READY, thread_sleep},
    timer::{
        TICKS, TICKS_PER_SEC, TSC_FREQ,
        sleep::{sleep, spin_sleep},
    },
};

type AmlMutex = RawReentrantMutex<ThreadSpinMutex, CurrentThreadId>;

static AML_MUTEXES: InterruptSpinLock<BTreeMap<u32, Arc<AmlMutex>>> =
    InterruptSpinLock::new(BTreeMap::new());
static NEXT_MUTEX: AtomicU32 = AtomicU32::new(1);

fn get_mutex(handle: Handle) -> Option<Arc<AmlMutex>> {
    AML_MUTEXES.lock().get(&handle.0).cloned()
}

#[derive(Clone)]
pub struct AHandler;

impl Handler for AHandler {
    unsafe fn map_physical_region<T>(
        &self,
        physical_address: usize,
        size: usize,
    ) -> aacpi::PhysicalMapping<Self, T> {
        PhysicalMapping {
            handler: self.clone(),
            physical_start: physical_address,
            virtual_start: NonNull::new(physical_address as *mut _).unwrap(),
            mapped_length: size,
            region_length: size,
        }
    }
    fn unmap_physical_region<T>(_region: &PhysicalMapping<Self, T>) {}
    fn breakpoint(&self) {
        unsafe { core::arch::asm!("int 3") }
    }
    fn handle_debug(&self, _object: &aacpi::aml::object::Object) {
        log_debug!("{}", _object);
    }
    fn handle_fatal_error(&self, fatal_type: u8, fatal_code: u32, fatal_arg: u64) {
        log_fail!("Type: {fatal_type}, code: {fatal_code}, arg: {fatal_arg}");
    }
    fn nanos_since_boot(&self) -> u64 {
        let freq = TSC_FREQ.load(core::sync::atomic::Ordering::Relaxed);
        if freq == 0 {
            let hz = TICKS_PER_SEC.load(core::sync::atomic::Ordering::Relaxed);
            if hz == 0 {
                return 0;
            }
            return (TICKS.load(core::sync::atomic::Ordering::Relaxed) as u128 * 1_000_000_000 / hz as u128) as u64;
        }
        let tsc = unsafe {
            _mm_lfence();
            let t = core::arch::x86_64::_rdtsc();
            _mm_lfence();
            t
        };
        (tsc as u128 * 1_000_000_000 / freq as u128) as u64
    }
    fn read_pci_u8(&self, address: aacpi::PciAddress, offset: u16) -> u8 {
        let mcfg = unsafe { &*get_table::<Mcfg>(ACPI_TABLE.unwrap(), b"MCFG").unwrap() };
        for i in 0..unsafe { mcfg.entry_count() } {
            let entry = unsafe { mcfg.entry(i) };
            if address.segment() == entry.segment_group
                && (entry.start_bus..=entry.end_bus).contains(&address.bus())
            {
                return unsafe {
                    read_ecam_u8(
                        &entry,
                        address.bus(),
                        address.device(),
                        address.function(),
                        offset as u16,
                    )
                };
            }
        }
        0
    }
    fn read_pci_u16(&self, address: aacpi::PciAddress, offset: u16) -> u16 {
        let mcfg = unsafe { &*get_table::<Mcfg>(ACPI_TABLE.unwrap(), b"MCFG").unwrap() };
        for i in 0..unsafe { mcfg.entry_count() } {
            let entry = unsafe { mcfg.entry(i) };
            if address.segment() == entry.segment_group
                && (entry.start_bus..=entry.end_bus).contains(&address.bus())
            {
                return unsafe {
                    read_ecam_u16(
                        &entry,
                        address.bus(),
                        address.device(),
                        address.function(),
                        offset as u16,
                    )
                };
            }
        }
        0
    }
    fn read_pci_u32(&self, address: aacpi::PciAddress, offset: u16) -> u32 {
        let mcfg = unsafe { &*get_table::<Mcfg>(ACPI_TABLE.unwrap(), b"MCFG").unwrap() };
        for i in 0..unsafe { mcfg.entry_count() } {
            let entry = unsafe { mcfg.entry(i) };
            if address.segment() == entry.segment_group
                && (entry.start_bus..=entry.end_bus).contains(&address.bus())
            {
                return unsafe {
                    read_ecam_u32(
                        &entry,
                        address.bus(),
                        address.device(),
                        address.function(),
                        offset as u16,
                    )
                };
            }
        }
        0
    }
    fn write_pci_u8(&self, address: aacpi::PciAddress, offset: u16, value: u8) {
        let mcfg = unsafe { &*get_table::<Mcfg>(ACPI_TABLE.unwrap(), b"MCFG").unwrap() };
        for i in 0..unsafe { mcfg.entry_count() } {
            let entry = unsafe { mcfg.entry(i) };
            if address.segment() == entry.segment_group
                && (entry.start_bus..=entry.end_bus).contains(&address.bus())
            {
                unsafe {
                    write_ecam_u8(
                        &entry,
                        address.bus(),
                        address.device(),
                        address.function(),
                        offset as u16,
                        value,
                    )
                }
            }
        }
    }
    fn write_pci_u16(&self, address: aacpi::PciAddress, offset: u16, value: u16) {
        let mcfg = unsafe { &*get_table::<Mcfg>(ACPI_TABLE.unwrap(), b"MCFG").unwrap() };
        for i in 0..unsafe { mcfg.entry_count() } {
            let entry = unsafe { mcfg.entry(i) };
            if address.segment() == entry.segment_group
                && (entry.start_bus..=entry.end_bus).contains(&address.bus())
            {
                unsafe {
                    write_ecam_u16(
                        &entry,
                        address.bus(),
                        address.device(),
                        address.function(),
                        offset as u16,
                        value,
                    )
                }
            }
        }
    }
    fn write_pci_u32(&self, address: aacpi::PciAddress, offset: u16, value: u32) {
        let mcfg = unsafe { &*get_table::<Mcfg>(ACPI_TABLE.unwrap(), b"MCFG").unwrap() };
        for i in 0..unsafe { mcfg.entry_count() } {
            let entry = unsafe { mcfg.entry(i) };
            if address.segment() == entry.segment_group
                && (entry.start_bus..=entry.end_bus).contains(&address.bus())
            {
                unsafe {
                    write_ecam_u32(
                        &entry,
                        address.bus(),
                        address.device(),
                        address.function(),
                        offset as u16,
                        value,
                    )
                }
            }
        }
    }

    fn read_io_u8(&self, port: u16) -> u8 {
        let mut port = Port::<u8>::new(port);
        unsafe { port.read() }
    }
    fn read_io_u16(&self, port: u16) -> u16 {
        let mut port = Port::<u16>::new(port);
        unsafe { port.read() }
    }
    fn read_io_u32(&self, port: u16) -> u32 {
        let mut port = Port::<u32>::new(port);
        unsafe { port.read() }
    }
    fn write_io_u8(&self, port: u16, value: u8) {
        let mut port = Port::<u8>::new(port);
        unsafe {
            port.write(value);
        }
    }
    fn write_io_u16(&self, port: u16, value: u16) {
        let mut port = Port::<u16>::new(port);
        unsafe {
            port.write(value);
        }
    }
    fn write_io_u32(&self, port: u16, value: u32) {
        let mut port = Port::<u32>::new(port);
        unsafe {
            port.write(value);
        }
    }

    fn read_u8(&self, address: usize) -> u8 {
        unsafe { (address as *mut u8).read_volatile() }
    }
    fn read_u16(&self, address: usize) -> u16 {
        unsafe { (address as *mut u16).read_volatile() }
    }
    fn read_u32(&self, address: usize) -> u32 {
        unsafe { (address as *mut u32).read_volatile() }
    }
    fn read_u64(&self, address: usize) -> u64 {
        unsafe { (address as *mut u64).read_volatile() }
    }

    fn write_u8(&self, address: usize, value: u8) {
        unsafe {
            (address as *mut u8).write_volatile(value);
        }
    }
    fn write_u16(&self, address: usize, value: u16) {
        unsafe { (address as *mut u16).write_volatile(value) }
    }
    fn write_u32(&self, address: usize, value: u32) {
        unsafe { (address as *mut u32).write_volatile(value) }
    }
    fn write_u64(&self, address: usize, value: u64) {
        unsafe { (address as *mut u64).write_volatile(value) }
    }

    fn sleep(&self, milliseconds: u64) {
        if SCHED_READY.load(core::sync::atomic::Ordering::Relaxed) {
            thread_sleep(milliseconds);
        } else {
            spin_sleep(milliseconds)
        }
    }
    fn stall(&self, microseconds: u64) {
        let c = microseconds as u128 * TSC_FREQ.load(core::sync::atomic::Ordering::Relaxed) as u128
            / 1_000_000;
        let start = unsafe { core::arch::x86_64::_rdtsc() };
        while (unsafe { core::arch::x86_64::_rdtsc() } - start) as u128 <= c {
            core::hint::spin_loop();
        }
    }

    fn create_mutex(&self) -> Handle {
        let id = NEXT_MUTEX.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        AML_MUTEXES.lock().insert(id, Arc::new(AmlMutex::INIT));
        Handle(id)
    }
    fn acquire(&self, mutex: Handle, timeout: u16) -> Result<(), aacpi::aml::AmlError> {
        let mux = get_mutex(mutex).ok_or(LibUnimplemented)?;
        let time = self.nanos_since_boot() + timeout as u64 * 1_000_000;
        while !mux.try_lock() {
            if timeout == 0 || (timeout != 0xFFFF && self.nanos_since_boot() >= time) {
                return Err(MutexAcquireTimeout);
            }
            self.sleep(1);
        }
        Ok(())
    }
    fn release(&self, mutex: Handle) {
        if let Some(mux) = get_mutex(mutex) {
            if mux.is_owned_by_current_thread() {
                unsafe {
                    mux.unlock();
                }
            }
        }
    }
}
