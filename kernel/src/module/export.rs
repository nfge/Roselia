use core::{ffi::c_void};

use macpi::get::{get_ptr_table};
use pci::{check, find_by_class, find_by_id};

use crate::{ACPI_TABLE, container::{exec_box, killc}, export_symbol, logger::export::log, memory::{kalloc, kfree, multi_allocator::{alloc_pages, change_flags, free_pages, map}}, ramfs::{create_file, mkdir, read_file, write_file}, terminal::export::{kprint, kprintf, kprintfln, kprintln}, thread::{kill, spawn, spawn_box, spawnc, spawnc_box, thread_exit, thread_sleep, wait}};


pub fn init_exports() {

    export_symbol!("kprint", kprint);
    export_symbol!("kprintln", kprintln);

    export_symbol!("kprintf", kprintf);
    export_symbol!("kprintfln", kprintfln);

    export_symbol!("kalloc", kalloc);
    export_symbol!("kfree", kfree);
    export_symbol!("kmalloc", alloc_pages);
    export_symbol!("kmfree", free_pages);

    export_symbol!("map", map);
    export_symbol!("chmflags", change_flags);
    

    export_symbol!("create", create_file);
    export_symbol!("mkdir", mkdir);
    export_symbol!("read", read_file);
    export_symbol!("write", write_file);

    export_symbol!("spawn_box", spawn_box);
    export_symbol!("spawnc_box", spawnc_box);
    export_symbol!("wait", wait);
    export_symbol!("kill", kill);
    export_symbol!("thread_sleep", thread_sleep);

    export_symbol!("exec_box", exec_box);
    export_symbol!("killc", killc);

    export_symbol!("klog", log);

    export_symbol!("get_acpi_table", get_acpi_table);
    export_symbol!("get_ptr_table", get_ptr_table);
    
    export_symbol!("pci_check", check);
    export_symbol!("pci_find_by_id", find_by_id);
    export_symbol!("pci_find_by_class", find_by_class);
    export_symbol!("module_panic", module_panic);

}

pub extern "Rust" fn get_acpi_table() -> *const c_void {
    unsafe { ACPI_TABLE.unwrap() }
}

fn module_panic() -> ! {
    // unsafe {
    //     core::arch::asm!(
    //         "mov rsp, [{new_rsp}]",
    //         "sub rsp, 8",
    //         "mov eax, {status}",
    //         "ret",
    //         new_rsp = sym CURRENT_MODULE_RSP,
    //         status = const -10i32,
    //         options(noreturn)
    //     )
    // }
    thread_exit(-10);
    loop {}
}
