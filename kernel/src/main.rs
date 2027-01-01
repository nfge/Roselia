#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

extern crate alloc;

mod acpi;
mod container;
mod cpu;
mod func;
mod gop;
mod keyboard;
mod linker;
mod lock;
mod logger;
mod memory;
mod module;
mod ramfs;
mod syscall;
mod terminal;
mod thread;
mod timer;
mod vfs;

// mod uart;
use crate::{
    container::{ContainerManager, exec}, func::reset, gop::{color::Color, graphics::Graphics}, lock::{CurrentThreadId, ThreadSpinMutex}, memory::{
        multi_allocator::{MultiAllocator, alloc_frames, map},
        pool_allocator::{POOL_GROW_COST, PoolAllocator},
    }, module::{MODULEIDS, export::init_exports, load_module}, ramfs::{RamFs, init_ramfs}, terminal::Terminal, thread::{scheduler::Scheduler, spawn, tmanager::TaskManager}, timer::{TSC_FREQ, sleep::spin_sleep},
};

use alloc::{boxed::Box, string::ToString, vec::Vec};
use bootinfo::{
    BootInfo,
    reset::ResetFn,
    time::OriginalGetTimeFn,
    variable::{GetVar, SetVar},
};
use core::{cell::UnsafeCell, ffi::c_void, panic::PanicInfo, sync::atomic::AtomicU64};
use kernel_api::{
    acpi_tables::mcfg::Mcfg, module::{
        Module, ModuleArgs, ModuleType,
        raw::{RawModule, RawModules},
    },
};
use lock_api::ReentrantMutex;
use macpi::get::get_table;
use uefi::{boot::MemoryType, mem::memory_map::MemoryMap};
use utils::serial_println;
use x86::io::outb;
use x86_64::{
    PhysAddr, VirtAddr,
    registers::control::Cr3,
    structures::paging::{OffsetPageTable, PageTable, PageTableFlags, PhysFrame},
};

static mut FB_PTR: Option<*mut u32> = None;
static mut RESET_FN: Option<ResetFn> = None;
static mut TIME_FN: Option<OriginalGetTimeFn> = None;
static mut SET_VAR_FN: Option<SetVar> = None;
static mut GET_VAR_FN: Option<GetVar> = None;
static mut ACPI_TABLE: Option<*const c_void> = None;

static mut TERMINAL: *mut Terminal = core::ptr::null_mut();
static mut RAMFS: *mut RamFs = core::ptr::null_mut();
static mut MULTI_ALLOCATOR: Option<MultiAllocator<'static>> = None;
static mut PAGETABLE_POOL_ALLOCATOR: Option<PoolAllocator> = None;
static KERNEL_PML4: AtomicU64 = AtomicU64::new(0);
static mut MODULES: Option<Vec<Module>> = None;

static TASK_MANAGER: TaskManager = TaskManager::new();
static CONTAINERS: ContainerManager = ContainerManager::new(); 

// static MAPPER: Mutex<Option<OffsetPageTable<'static>>> = Mutex::new(None);
static MAPPER: ReentrantMutex<
    ThreadSpinMutex,
    CurrentThreadId,
    UnsafeCell<Option<OffsetPageTable<'static>>>,
> = ReentrantMutex::new(UnsafeCell::new(None));

#[unsafe(no_mangle)]
pub extern "sysv64" fn kernel_main(boot_ptr: *const BootInfo) -> ! {
    let info = unsafe { &*boot_ptr };
    unsafe {
        FB_PTR = Some(info.gop.framebuffer_ptr as *mut u32);
        RESET_FN = Some(core::mem::transmute(info.reset));
        TIME_FN = Some(core::mem::transmute(info.time));
        SET_VAR_FN = Some(core::mem::transmute(info.set_var));
        GET_VAR_FN = Some(core::mem::transmute(info.get_var));
        ACPI_TABLE = Some(info.acpi_table_ptr);
    };
    cpu::gdt::init();
    cpu::idt::init_idt();
    x86_64::instructions::interrupts::disable();
    cpu::pic::disable_pic();
    cpu::apic::init_apic();
    cpu::apic::init_x2apic();
    cpu::apic::init_ioapic();
    cpu::apic::init_lapic();
    cpu::sse::init_sse_and_avx();
    TSC_FREQ.store(
        timer::calibrate_tsc(),
        core::sync::atomic::Ordering::Relaxed,
    );
    x86_64::instructions::interrupts::enable();
    timer::calibrate();
    syscall::init_syscall();
    unsafe {
        MULTI_ALLOCATOR = Some(MultiAllocator::new(&info.memory_map));
        if let Some(allocator) = &mut *core::ptr::addr_of_mut!(MULTI_ALLOCATOR) {
            allocator.init(
                info,
                &info.kernel_info,
                RawModules {
                    ptr: info.modules.ptr,
                    count: info.modules.count,
                },
            );
        }
    }
    x86_64::instructions::interrupts::without_interrupts(|| {
        let addr = alloc_frames(1024).unwrap();
        let mut allocator = PoolAllocator::new(addr.as_u64(), 1024, 0);

        let pml4_frame =
            PhysFrame::containing_address(PhysAddr::new(allocator.alloc_frames(1).unwrap()));
        
        KERNEL_PML4.store(pml4_frame.start_address().as_u64(), core::sync::atomic::Ordering::Relaxed);

        allocator.set_reserved(POOL_GROW_COST);

        unsafe {
            PAGETABLE_POOL_ALLOCATOR = Some(allocator);
        }

        let pml4_virt = VirtAddr::new(0 + pml4_frame.start_address().as_u64());
        let pml4: &mut PageTable = unsafe { &mut *pml4_virt.as_mut_ptr() };
        pml4.zero();

        let mapper = unsafe { OffsetPageTable::new(pml4, VirtAddr::new(0)) };

        unsafe { *MAPPER.lock().get() = Some(mapper) };

        let _ = map(
            addr,
            VirtAddr::new(addr.as_u64()),
            1024,
            PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
        )
        .unwrap();
        let _ = map(
            PhysAddr::new(info.kernel_info.stack_info.stack_ptr.as_ptr() as u64),
            VirtAddr::new(info.kernel_info.stack_info.stack_ptr.as_ptr() as u64),
            info.kernel_info.stack_info.stack_pages,
            PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
        )
        .unwrap();
        let _ = map(
            PhysAddr::new(
                info.kernel_info
                    .stack_info
                    .stack_ptr
                    .as_ptr()
                    .wrapping_sub(4096) as u64,
            ),
            VirtAddr::new(
                info.kernel_info
                    .stack_info
                    .stack_ptr
                    .as_ptr()
                    .wrapping_sub(4096) as u64,
            ),
            1,
            PageTableFlags::PRESENT,
        )
        .unwrap();
        let _ = map(
            PhysAddr::new(info as *const BootInfo as u64),
            VirtAddr::new(info as *const BootInfo as u64),
            core::mem::size_of::<BootInfo>().div_ceil(4096),
            PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
        )
        .unwrap();
        let _ = map(
            PhysAddr::new(info.kernel_info.start_address as u64),
            VirtAddr::new(info.kernel_info.start_address as u64),
            info.kernel_info.pages,
            PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
        )
        .unwrap();
        if let Some(allocator) = unsafe { &*core::ptr::addr_of_mut!(MULTI_ALLOCATOR) } {
            let _ = map(
                PhysAddr::new(allocator.bitmap.bitmap_start as u64),
                VirtAddr::new(allocator.bitmap.bitmap_start as u64),
                allocator.bitmap.bitmap_pages,
                PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
            )
            .unwrap();
        }
        if info.modules.count != 0 {
            let modules_bytes = info.modules.count * core::mem::size_of::<RawModule>();
            let modules_pages = modules_bytes.div_ceil(4096);
            let _ = map(
                PhysAddr::new(info.modules.ptr as u64),
                VirtAddr::new(info.modules.ptr as u64),
                modules_pages,
                PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
            )
            .unwrap();
            for i in 0..info.modules.count {
                let module = unsafe { &*info.modules.ptr.add(i) };
                let raw_pages = (module.raw_len as usize).div_ceil(4096);
                let _ = map(
                    PhysAddr::new(module.raw_ptr),
                    VirtAddr::new(module.raw_ptr),
                    raw_pages,
                    PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
                )
                .unwrap();

                let image_pages = (module.len as usize).div_ceil(4096);
                let _ = map(
                    PhysAddr::new(module.base),
                    VirtAddr::new(module.base),
                    image_pages,
                    PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
                )
                .unwrap();
            }
        }
        let _ = map(
            PhysAddr::new(info.gop.framebuffer_ptr as u64),
            VirtAddr::new(info.gop.framebuffer_ptr as u64),
            info.gop.size.div_ceil(4096),
            PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
        )
        .unwrap();
        let _ = map(
            PhysAddr::new(info.memory_map.buffer().as_ptr() as u64),
            VirtAddr::new(info.memory_map.buffer().as_ptr() as u64),
            info.memory_map.buffer().len().div_ceil(4096),
            PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
        )
        .unwrap();
        for entry in info.memory_map.entries() {
            if entry.ty == MemoryType::ACPI_RECLAIM || entry.ty == MemoryType::ACPI_NON_VOLATILE {
                map(
                    PhysAddr::new(entry.phys_start),
                    VirtAddr::new(entry.phys_start),
                    entry.page_count as usize,
                    PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
                )
                .unwrap();
            }
            if entry.ty == MemoryType::MMIO
                || entry.ty == MemoryType::MMIO_PORT_SPACE
                || entry.ty == MemoryType::PAL_CODE
            {
                map(
                    PhysAddr::new(entry.phys_start),
                    VirtAddr::new(entry.phys_start),
                    entry.page_count as usize,
                    PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
                )
                .unwrap();
            }
            if entry.ty == MemoryType::RUNTIME_SERVICES_CODE
                || entry.ty == MemoryType::RUNTIME_SERVICES_DATA
            {
                let _ = map(
                    PhysAddr::new(entry.phys_start),
                    VirtAddr::new(entry.phys_start),
                    entry.page_count as usize,
                    PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
                )
                .unwrap();
            }
            if entry.ty == MemoryType::LOADER_DATA || entry.ty == MemoryType::LOADER_CODE {
                let _ = map(
                    PhysAddr::new(entry.phys_start),
                    VirtAddr::new(entry.phys_start),
                    entry.page_count as usize,
                    PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
                )
                .unwrap();
            }
        }
        let mcfg_raw = unsafe { get_table::<Mcfg>(ACPI_TABLE.unwrap(), b"MCFG") }.unwrap();
        let mcfg = unsafe { &*mcfg_raw };
        for i in unsafe { 0..mcfg.entry_count() } {
            let entry = unsafe { mcfg.entry(i) };
            let bus_count = entry.end_bus as u64 - entry.start_bus as u64 + 1;

            let pages = (bus_count * 0x100000) / 0x1000;

            map(
                PhysAddr::new(entry.base_address),
                VirtAddr::new(entry.base_address),
                pages as usize,
                PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
            )
            .unwrap();
        }
        unsafe { Cr3::write(pml4_frame, Cr3::read().1) };
        if cfg!(debug_assertions) {
            serial_println!("Cr3 load successful");
        }
    });

    memory::init_heap();
    unsafe {
        RAMFS = Box::into_raw(Box::new(RamFs::new()));
    }
    init_ramfs();
    init_exports();

    unsafe {
        Scheduler::new();
        MODULES = Some(Vec::new());
    }
    if info.modules.count != 0 {
        let raw_modules =
            unsafe { core::slice::from_raw_parts(info.modules.ptr, info.modules.count) };
        for rawmodule in raw_modules {
            let module = unsafe {
                match load_module(&rawmodule) {
                    Ok(m) => m,
                    Err(_) => {
                        continue;
                    }
                }
            };
            MODULEIDS
                .lock()
                .fetch_add(1, core::sync::atomic::Ordering::Relaxed);
            unsafe {
                if module.info.mtype == ModuleType::Driver {
                    let init: extern "C" fn() -> i32 =
                        core::mem::transmute(module.entry_fn.unwrap());
                    let _ = spawn(move || init());
                }
                if let Some(modules) = &mut *core::ptr::addr_of_mut!(MODULES) {
                    modules.push(module);
                }
            }
        }
    }
    unsafe {
        TERMINAL = Box::into_raw(Box::new(Terminal::new(
            Graphics::new(info.gop.framebuffer_ptr, info.gop.mode_info),
            0,
            0,
            1,
            Color::White,
        )));
    }
    unsafe {
        if !TERMINAL.is_null() {
            (*TERMINAL).flush_screen();
            fn terminal_thread() -> i32 {
                if let Some(term) = unsafe { TERMINAL.as_mut() } {
                    term.run();
                    return 0;
                } else {
                    return 1;
                }
            }
            let _id = spawn(terminal_thread);
        }
    }
    crate::thread::thread_exit(0);
    loop {
        x86_64::instructions::hlt();
    }
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    serial_println!("Kernel Panic: {}", _info);
    if !cfg!(debug_assertions) {
        kprintln!("Kernel Panic: {}", _info);
    }
    spin_sleep(3000);
    unsafe {
        x86_64::instructions::interrupts::without_interrupts(|| {
            reset();

            outb(0xCF9, 0x09);

            core::arch::asm!("lidt [{zero}]", zero = in(reg) &0u64);
            core::arch::asm!("int3");
        })
    }
}
