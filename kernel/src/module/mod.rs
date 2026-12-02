use core::{ops::Add, slice, sync::atomic::AtomicU64};

use alloc::vec::Vec;
use kernel_api::{
    elf::{
        elf64ehdr::Elf64Ehdr,
        elf64phdr::{Elf64Phdr, PF_X, PT_LOAD},
        elf64shdr::Elf64Shdr,
    },
    module::{ABI_V1, MAGIC, Module, ModuleExport, ModuleFlags, ModuleInfo, raw::RawModule},
    symbol::{KernelSymbol, SymAddr},
};

use crate::export_symbol;
use crate::{MAPPER, linker::Linker, log_fail, log_info, module::error::LoadError};
use spin::mutex::Mutex;
pub mod error;
pub mod export;

// temp
// pub static mut CURRENT_MODULE_RSP: u64 = 0;

pub const MODULEIDS: Mutex<AtomicU64> = Mutex::new(AtomicU64::new(0));

pub static KERNEL_EXPORTS: Mutex<Vec<KernelSymbol>> = Mutex::new(Vec::new());

pub unsafe fn load_module(module: &RawModule) -> Result<Module, LoadError> {
    let file =
        unsafe { slice::from_raw_parts(module.raw_ptr as *const u8, module.raw_len as usize) };
    let ehdr = unsafe { &*(file.as_ptr() as *const Elf64Ehdr) };

    let info = unsafe { read_module_info(module).unwrap() };

    if info.magic != MAGIC {
        log_fail!(
            "Failed to load module {} with {:?}\n",
            core::str::from_utf8(
                &info.name[..info
                    .name
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(info.name.len())]
            )
            .unwrap(),
            LoadError::InvalidMagic
        );
        return Err(LoadError::InvalidMagic);
    }
    if info.abi_version != ABI_V1 {
        log_fail!(
            "Failed to load module {} with {:?}\n",
            core::str::from_utf8(
                &info.name[..info
                    .name
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(info.name.len())]
            )
            .unwrap(),
            LoadError::InvalidAbiVersion
        );
        return Err(LoadError::InvalidAbiVersion);
    }

    let (symtab, strtab) = unsafe { Linker::parse_dyntab_dyntab(module).unwrap() };
    unsafe {
        match Linker::relocate_module(module, symtab, strtab) {
            Ok(_) => {}
            Err(e) => {
                log_fail!(
                    "Failed to load module {} with {:?}\n",
                    core::str::from_utf8(
                        &info.name[..info
                            .name
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(info.name.len())]
                    )
                    .unwrap(),
                    e
                );
                return Err(LoadError::RelocateError(e));
            }
        }
    };
    let guard = MAPPER.lock();
    let mapper = unsafe { (*guard.get()).as_mut().unwrap() };
    unsafe { Linker::protect_module(module, mapper) };
    let flags = ModuleFlags::from_bits(info.flags).ok_or(LoadError::InvalidFlags)?;
    let entry_addr = if flags.contains(ModuleFlags::NO_ENTRY) || ehdr.e_entry == 0 {
        None
    } else {
        Some((module.load_bias + ehdr.e_entry as i64) as u64)
    };
    if !entry_addr.is_none() {
        if !is_in_executable_segment(module, entry_addr.unwrap()) {
            log_fail!(
                "Failed to load module {} with {:?}\n",
                core::str::from_utf8(
                    &info.name[..info
                        .name
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(info.name.len())]
                )
                .unwrap(),
                LoadError::EntryNotExecutable
            );
            return Err(LoadError::EntryNotExecutable);
        }
    }
    match resolve_export_table(module) {
        Ok(_) => {
            log_info!(
                "Resolved export table in module {}\n",
                core::str::from_utf8(
                    &info.name[..info
                        .name
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(info.name.len())]
                )
                .unwrap()
            )
        }
        Err(e) => {
            log_fail!(
                "Failed to resolve export table in module {} with {:#?}\n",
                core::str::from_utf8(
                    &info.name[..info
                        .name
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(info.name.len())]
                )
                .unwrap(),
                e
            );
            return Err(LoadError::FailedToResolveExports);
        }
    }
    log_info!(
        "Successful loaded module {} 0x{:016x}\n",
        core::str::from_utf8(
            &info.name[..info
                .name
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(info.name.len())]
        )
        .unwrap(),
        module.address
    );
    Ok(Module {
        id: MODULEIDS.lock().load(core::sync::atomic::Ordering::Relaxed) as usize,
        entry_fn: if !entry_addr.is_none() {
            Some(entry_addr.unwrap() as *const ())
        } else {
            None
        },
        address: module.address,
        info,
    })
}

fn is_in_executable_segment(module: &RawModule, addr: u64) -> bool {
    let file =
        unsafe { slice::from_raw_parts(module.raw_ptr as *const u8, module.raw_len as usize) };
    let ehdr = unsafe { &*(file.as_ptr() as *const Elf64Ehdr) };
    let phdrs = unsafe {
        slice::from_raw_parts(
            file.as_ptr().add(ehdr.e_phoff as usize) as *const Elf64Phdr,
            ehdr.e_phnum as usize,
        )
    };
    phdrs.iter().any(|ph| {
        ph.p_type == PT_LOAD && ph.p_flags & PF_X != 0 && {
            let start = (module.load_bias + ph.p_vaddr as i64) as u64;
            (start..start + ph.p_memsz).contains(&addr)
        }
    })
}

pub unsafe fn read_module_info(module: &RawModule) -> Option<ModuleInfo> {
    let file =
        unsafe { slice::from_raw_parts(module.raw_ptr as *const u8, module.raw_len as usize) };
    let ehdr = unsafe { &*(file.as_ptr() as *const Elf64Ehdr) };

    let shdrs = unsafe {
        core::slice::from_raw_parts(
            module.raw_ptr.add(ehdr.e_shoff) as *const Elf64Shdr,
            ehdr.e_shnum as usize,
        )
    };

    let shstrtab = &shdrs[ehdr.e_shstrndx as usize];
    let strtab: &[u8] = unsafe {
        core::slice::from_raw_parts(
            (module.raw_ptr as *const u8).add(shstrtab.sh_offset as usize),
            shstrtab.sh_size as usize,
        )
    };

    for shdr in shdrs {
        let start_name = shdr.sh_name as usize;
        let end_name = strtab[start_name..]
            .iter()
            .position(|&b| b == 0)
            .map(|x| start_name + x)
            .unwrap_or(strtab.len());
        let name = &strtab[start_name..end_name];
        if name == b".module_info" {
            let module_info_ptr =
                unsafe { (module.raw_ptr as *const u8).add(shdr.sh_offset as usize) };
            let module_info = unsafe { *(module_info_ptr as *const ModuleInfo) };
            return Some(module_info);
        }
    }
    None
}
pub fn resolve_export_table(module: &RawModule) -> Result<(), LoadError> {
    let file =
        unsafe { slice::from_raw_parts(module.raw_ptr as *const u8, module.raw_len as usize) };
    let ehdr = unsafe { &*(file.as_ptr() as *const Elf64Ehdr) };

    let shdrs = unsafe {
        core::slice::from_raw_parts(
            module.raw_ptr.add(ehdr.e_shoff) as *const Elf64Shdr,
            ehdr.e_shnum as usize,
        )
    };

    let shstrtab = &shdrs[ehdr.e_shstrndx as usize];
    let strtab: &[u8] = unsafe {
        core::slice::from_raw_parts(
            (module.raw_ptr as *const u8).add(shstrtab.sh_offset as usize),
            shstrtab.sh_size as usize,
        )
    };

    for shdr in shdrs {
        let start_name = shdr.sh_name as usize;
        let end_name = strtab[start_name..]
            .iter()
            .position(|&b| b == 0)
            .map(|x| start_name + x)
            .unwrap_or(strtab.len());
        let name = &strtab[start_name..end_name];
        if name == b".module_exports" {
            let module_exports_ptr = unsafe {
                (module.load_bias as u64 + shdr.sh_addr) as *const ModuleExport
            };
            let count = shdr.sh_size / core::mem::size_of::<ModuleExport>() as u64;
            let exports =
                unsafe { core::slice::from_raw_parts(module_exports_ptr, count as usize) };
            for export in exports {
                assert!(!export.name.is_null());
                assert!(export.nlen > 0);
                let export_name = unsafe {
                    core::str::from_utf8_unchecked(core::slice::from_raw_parts(
                        export.name,
                        export.nlen,
                    ))
                };

                export_symbol!(export_name, export.address)
            }
        }
    }
    Ok(())
}

#[macro_export]
macro_rules! export_symbol {
    ($name:expr, $addr:expr) => {{
        $crate::module::KERNEL_EXPORTS
            .lock()
            .push(kernel_api::symbol::KernelSymbol {
                name: $name,
                addr: kernel_api::symbol::SymAddr($addr as *const () as usize),
            })
    }};
}
