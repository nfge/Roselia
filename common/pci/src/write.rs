use kernel_api::acpi_tables::mcfg::McfgEntry;
use x86::io::{inl, outl};

use crate::read::read_ecam_address;

pub unsafe fn write_u8(
    bus: u8,
    device: u8,
    function: u8,
    offset: u8,
    value: u8,
) {
    let address = 0x8000_0000u32
        | ((bus as u32) << 16)
        | ((device as u32) << 11)
        | ((function as u32) << 8)
        | ((offset as u32) & 0xFC);

    unsafe { outl(0xCF8, address) };

    let shift = ((offset & 0x3) * 8) as u32;
    let old = unsafe { inl(0xCFC) };
    let mask = !(0xFFu32 << shift);
    let new = (old & mask) | ((value as u32) << shift);

    unsafe { outl(0xCF8, address) };
    unsafe { outl(0xCFC, new) };
}

pub unsafe fn write_u16(
    bus: u8,
    device: u8,
    function: u8,
    offset: u8,
    value: u16,
) {
    let address = 0x8000_0000u32
        | ((bus as u32) << 16)
        | ((device as u32) << 11)
        | ((function as u32) << 8)
        | ((offset as u32) & 0xFC);

    let shift = ((offset & 0x2) * 8) as u32;
    let old = unsafe {
        outl(0xCF8, address);
        inl(0xCFC)
    };

    let mask = !(0xFFFFu32 << shift);
    let new = (old & mask) | ((value as u32) << shift);

    unsafe {
        outl(0xCF8, address);
        outl(0xCFC, new);
    }
}

pub unsafe fn write_u32(
    bus: u8,
    device: u8,
    function: u8,
    offset: u8,
    value: u32,
) {
    let address = 0x8000_0000u32
        | ((bus as u32) << 16)
        | ((device as u32) << 11)
        | ((function as u32) << 8)
        | ((offset as u32) & 0xFC);

    unsafe {
        outl(0xCF8, address);
        outl(0xCFC, value);
    }
}

pub unsafe fn write_ecam_u8(
    entry: &McfgEntry,
    bus: u8,
    device: u8,
    function: u8,
    offset: u16,
    value: u8,
) {
    let addr = read_ecam_address(entry, bus, device, function, offset);

    unsafe { (addr as *mut u8).write_volatile(value) }
}

pub unsafe fn write_ecam_u16(
    entry: &McfgEntry,
    bus: u8,
    device: u8,
    function: u8,
    offset: u16,
    value: u16,
) {
    let addr = read_ecam_address(entry, bus, device, function, offset);

    unsafe { (addr as *mut u16).write_volatile(value) }
}

pub unsafe fn write_ecam_u32(
    entry: &McfgEntry,
    bus: u8,
    device: u8,
    function: u8,
    offset: u16,
    value: u32,
) {
    let addr = read_ecam_address(entry, bus, device, function, offset);

    unsafe { (addr as *mut u32).write_volatile(value) }
}