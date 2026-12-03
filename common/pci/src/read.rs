use x86::io::{inl, outl};

use kernel_api::{acpi_tables::mcfg::McfgEntry, pci::PciHeader};

pub unsafe fn read_header(addr: u64) -> PciHeader {
    unsafe { (addr as *const PciHeader).read_volatile() }
}

pub fn read_ecam_address(
    entry: &McfgEntry,
    bus: u8,
    device: u8,
    function: u8,
    offset: u16,
) -> u64 {
    entry.base_address
        + (((bus - entry.start_bus) as u64) << 20)
        + ((device as u64) << 15)
        + ((function as u64) << 12)
        + offset as u64
}

pub unsafe fn read_header_legacy(bus: u8, device: u8, function: u8) -> PciHeader {
    PciHeader {
        vendor_id: unsafe { read_u16(bus, device, function, 0x00) },
        device_id: unsafe { read_u16(bus, device, function, 0x02) },
        command: unsafe { read_u16(bus, device, function, 0x04) },
        status: unsafe { read_u16(bus, device, function, 0x06) },
        revision_id: unsafe { read_u8(bus, device, function, 0x08) },
        prog_if: unsafe { read_u8(bus, device, function, 0x09) },
        subclass: unsafe { read_u8(bus, device, function, 0x0A) },
        class_code: unsafe { read_u8(bus, device, function, 0x0B) },
        cache_line_size: unsafe { read_u8(bus, device, function, 0x0C) },
        latency_timer: unsafe { read_u8(bus, device, function, 0x0D) },
        header_type: unsafe { read_u8(bus, device, function, 0x0E) },
        bist: unsafe { read_u8(bus, device, function, 0x0F) },
        bar0: unsafe { read_u32(bus, device, function, 0x10) },
        bar1: unsafe { read_u32(bus, device, function, 0x14) },
        bar2: unsafe { read_u32(bus, device, function, 0x18) },
        bar3: unsafe { read_u32(bus, device, function, 0x1C) },
        bar4: unsafe { read_u32(bus, device, function, 0x20) },
        bar5: unsafe { read_u32(bus, device, function, 0x24) },
    }
}

pub unsafe fn read_u32(bus: u8, device: u8, function: u8, offset: u8) -> u32 {
    let address = 0x8000_0000u32
        | ((bus as u32) << 16)
        | ((device as u32) << 11)
        | ((function as u32) << 8)
        | ((offset as u32) & 0xFC);

    unsafe { outl(0xCF8, address) };
    unsafe { inl(0xCFC) }
}

pub unsafe fn read_u16(bus: u8, device: u8, function: u8, offset: u8) -> u16 {
    let value = unsafe { read_u32(bus, device, function, offset & !0x3) };

    let shift = ((offset & 0x2) * 8) as u32;
    ((value >> shift) & 0xFFFF) as u16
}

pub unsafe fn read_u8(bus: u8, device: u8, function: u8, offset: u8) -> u8 {
    let value = unsafe { read_u32(bus, device, function, offset & !0x3) };

    let shift = ((offset & 0x3) * 8) as u32;
    ((value >> shift) & 0xFF) as u8
}

pub unsafe fn read_ecam_u32(
    entry: &McfgEntry,
    bus: u8,
    device: u8,
    function: u8,
    offset: u16,
) -> u32 {
    let addr = entry.base_address
        + (((bus - entry.start_bus) as u64) << 20)
        + ((device as u64) << 15)
        + ((function as u64) << 12)
        + offset as u64;

    unsafe { (addr as *const u32).read_volatile() }
}
pub unsafe fn read_ecam_u16(entry: &McfgEntry, bus: u8, device: u8, function: u8, offset: u16) -> u16 {
    let value = unsafe {
        read_ecam_u32(entry, bus, device, function, offset & !0x3)
    };

    let shift = ((offset & 0x2) * 8) as u32;
    ((value >> shift) & 0xFFFF) as u16
}

pub unsafe fn read_ecam_u8(entry: &McfgEntry, bus: u8, device: u8, function: u8, offset: u16) -> u8 {
    let value = unsafe {
        read_ecam_u32(entry, bus, device, function, offset & !0x3)
    };

    let shift = ((offset & 0x3) * 8) as u32;
    ((value >> shift) & 0xFF) as u8
}