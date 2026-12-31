use alloc::{string::String, vec::Vec};

use x86_64::{PhysAddr, VirtAddr, structures::paging::{FrameAllocator, Mapper, OffsetPageTable, Page, PageTable, PhysFrame, RecursivePageTable, Size4KiB, mapper::MapToError}};

use crate::{keyboard::keycode::KeyCode::T, thread::ThreadId};

pub type ContainerId = u64;

pub struct Container {
    pub id: ContainerId,
    pub name: String,

    
    pub threads: Vec<ThreadId>,
    pub addrspace: AdressSpace,
}

impl Container {
    pub fn new(id: ContainerId, name: String, pml4: PhysFrame, pml4_offset: u64) -> Self {
        Self {
            id: id,
            name: name,
            threads: Vec::new(),
            addrspace: AdressSpace::new(pml4, pml4_offset),
        }
    }
}

pub struct AdressSpace {
    pml4: PhysFrame<Size4KiB>,
    offset: u64,
}

impl AdressSpace {
    pub fn new(pml4: PhysFrame<Size4KiB>, offset: u64) -> Self {
        unsafe {&mut *VirtAddr::new(pml4.start_address().as_u64()).as_mut_ptr::<PageTable>()}.zero();
        Self {
            pml4: pml4,
            offset: offset
        }
        
    }
    // pub fn map(&mut self, virt:VirtAddr, phys: PhysAddr, flags:x86_64::structures::paging::PageTableFlags ) -> Result<(), MapToError<Size4KiB>> {
    //     let table = unsafe {&mut *VirtAddr::new(self.pml4.start_address().as_u64()).as_mut_ptr::<PageTable>()};
    //     let offtable = unsafe {OffsetPageTable::new(table, VirtAddr::new(self.offset))};
        
        
    //     let page = Page::<Size4KiB>::containing_address(virt);
    //     let frame = PhysFrame::<Size4KiB>::containing_address(phys);

    //     Ok(())
    // }
}