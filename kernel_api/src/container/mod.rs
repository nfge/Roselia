use alloc::{string::String, vec::Vec};

use x86_64::{PhysAddr, VirtAddr, structures::paging::{OffsetPageTable, PageTable, PhysFrame, RecursivePageTable, Size4KiB, mapper::MapToError}};

use crate::thread::ThreadId;

pub type ContainerId = u64;

pub struct Container {
    pub id: ContainerId,
    pub name: String,

    
    pub threads: Vec<ThreadId>,
    pub addrspace: AdressSpace,
}

impl Container {
    pub const fn new(id: ContainerId, name: String, pml4: PhysFrame) -> Self {
        Self {
            id: id,
            name: name,
            threads: Vec::new(),
            addrspace: AdressSpace::new(pml4),
        }
    }
}

pub struct AdressSpace {
    pml4: PhysFrame,
}

impl AdressSpace {
    pub const fn new(pml4: PhysFrame) -> Self {
        Self {
            pml4: pml4,
        }
        
    }
    // pub fn map(virt:VirtAddr, phys: PhysAddr) -> Result<(), MapToError<Size4KiB>> {
    //     Ok(())
    // }
}