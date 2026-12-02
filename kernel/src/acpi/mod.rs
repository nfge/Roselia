// use core::{arch::x86_64::_mm_lfence, ptr::NonNull};

// use aacpi::{Handle, Handler, PhysicalMapping};
// use jiff::SignedDuration;
// use pci::read::{read_u8, read_u16, read_u32};
// use x86_64::instructions::port::Port;

// use crate::{log_debug, log_fail, thread::thread_sleep, timer::{TICKS, TICKS_PER_SEC, sleep::{sleep, spin_sleep}}};

// #[derive(Clone)]
// pub struct AHandler;

// impl Handler for AHandler {
//     unsafe fn map_physical_region<T>(&self, physical_address: usize, size: usize) -> aacpi::PhysicalMapping<Self, T> {
//         PhysicalMapping {handler: self.clone(), physical_start: physical_address, virtual_start: NonNull::new(physical_address as *mut _).unwrap(),mapped_length: size, region_length: size}
//     }
//     fn unmap_physical_region<T>(_region: &PhysicalMapping<Self, T>) {
        
//     }
//     fn breakpoint(&self) {
//         unsafe {core::arch::asm!("int 3")}
//     }
//     fn handle_debug(&self, _object: &aacpi::aml::object::Object) {
//         log_debug!("{}", _object);
//     }
//     fn handle_fatal_error(&self, fatal_type: u8, fatal_code: u32, fatal_arg: u64) {
//         log_fail!("Type: {fatal_type}, code: {fatal_code}, arg: {fatal_arg}");
//     }
//     fn nanos_since_boot(&self) -> u64 {
//         let s = TICKS.load(core::sync::atomic::Ordering::Relaxed) / TICKS_PER_SEC.load(core::sync::atomic::Ordering::Relaxed);
//         SignedDuration::from_secs(s as i64).as_nanos() as u64
//     }
//     fn read_pci_u8(&self, address: aacpi::PciAddress, offset: u16) -> u8 {
//         unsafe {read_u8(address.bus(), address.device(), address.function(), offset as u8)}
//     }
//     fn read_pci_u16(&self, address: aacpi::PciAddress, offset: u16) -> u16 {
//         unsafe {read_u16(address.bus(), address.device(), address.function(), offset as u8)}
//     }
//     fn read_pci_u32(&self, address: aacpi::PciAddress, offset: u16) -> u32 {
//         unsafe {read_u32(address.bus(), address.device(), address.function(), offset as u8)}
//     }

//     fn read_io_u8(&self, port: u16) -> u8 {
//         let mut port = Port::<u8>::new(port);
//         unsafe {port.read()}
//     }
//     fn read_io_u16(&self, port: u16) -> u16 {
//         let mut port = Port::<u16>::new(port);
//         unsafe {port.read()}
//     }
//     fn read_io_u32(&self, port: u16) -> u32 {
//         let mut port = Port::<u32>::new(port);
//         unsafe {port.read()}
//     }

//     fn read_u8(&self, address: usize) -> u8 {
//         unsafe {(address as *mut u8).read()}
//     }
//     fn read_u16(&self, address: usize) -> u16 {
//         unsafe {(address as *mut u16).read()}
//     }
//     fn read_u32(&self, address: usize) -> u32 {
//         unsafe {(address as *mut u32).read()}
//     }
//     fn read_u64(&self, address: usize) -> u64 {
//         unsafe {(address as *mut u64).read()}
//     }

//     fn write_u8(&self, address: usize, value: u8) {
//         unsafe {(address as *mut u8).write(value);}
//     }
//     fn write_u16(&self, address: usize, value: u16) {
//         unsafe {(address as *mut u16).write(value)}
//     }
//     fn write_u32(&self, address: usize, value: u32) {
//         unsafe {(address as *mut u32).write(value)}
//     }
//     fn write_u64(&self, address: usize, value: u64) {
//         unsafe {(address as *mut u64).write(value)}
//     }

//     fn sleep(&self, milliseconds: u64) {
//         thread_sleep(milliseconds);
//     }
//     fn stall(&self, microseconds: u64) {
//         spin_sleep(microseconds / 1000);
//     }

//     fn acquire(&self, mutex: Handle, timeout: u16) -> Result<(), aacpi::aml::AmlError> {
//         todo!();
//     }
//     fn create_mutex(&self) -> Handle {
//         todo!();
//     }
//     fn release(&self, mutex: Handle) {
//         todo!();
//     }

// }