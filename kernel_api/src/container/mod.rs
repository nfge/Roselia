use alloc::{string::String, vec::Vec};

use x86_64::{PhysAddr, VirtAddr, structures::paging::{FrameAllocator, Mapper, OffsetPageTable, Page, PageTable, PageTableFlags, PhysFrame, RecursivePageTable, Size4KiB, Translate, mapper::{MapToError, UnmapError}}};

use crate::{keyboard::keycode::KeyCode::T, thread::ThreadId};

pub type ContainerId = u64;

pub struct Container {
    pub id: ContainerId,
    pub name: String,

    
    pub threads: Vec<ThreadId>,
    pub addrspace: AdressSpace,
}

impl Container {
    pub fn new(id: ContainerId, name: String, pml4: PhysFrame, pml4_offset: VirtAddr, kpagetable: &PageTable) -> Self {
        Self {
            id: id,
            name: name,
            threads: Vec::new(),
            addrspace: AdressSpace::new(pml4, pml4_offset, kpagetable),
        }
    }
}

pub struct AdressSpace {
    pub pml4: PhysFrame<Size4KiB>,
    offset: VirtAddr,
}

impl AdressSpace {
    pub fn new(pml4: PhysFrame<Size4KiB>, offset: VirtAddr, kpagetable: &PageTable) -> Self {
        let table = unsafe {&mut *(offset + pml4.start_address().as_u64()).as_mut_ptr::<PageTable>()};
        table.zero();

        for (dst, src) in table.iter_mut().zip(kpagetable.iter()) {
            *dst = src.clone();
        }
        Self {
            pml4: pml4,
            offset: offset
        }
        
    }
    pub fn map<A: FrameAllocator<Size4KiB>>(&mut self, virt: VirtAddr, phys:PhysAddr, flags: PageTableFlags, alloc: &mut A) -> Result<(), MapToError<Size4KiB>> {
        let page = Page::<Size4KiB>::containing_address(virt);
        let frame = PhysFrame::<Size4KiB>::containing_address(phys);
        unsafe {OffsetPageTable::new(&mut *(self.offset + self.pml4.start_address().as_u64()).as_mut_ptr::<PageTable>(),self.offset).map_to(page, frame, flags, alloc)?.flush();};
        Ok(())
    }
    pub fn unmap(&mut self, virt:VirtAddr) -> Result<PhysFrame, UnmapError> {
        let page = Page::<Size4KiB>::containing_address(virt);
        let (frame, flush) = unsafe {OffsetPageTable::new(&mut *(self.offset + self.pml4.start_address().as_u64()).as_mut_ptr::<PageTable>(),self.offset).unmap(page)?};
        flush.flush();
        Ok(frame)
    }
    pub fn translate(&mut self, virt: VirtAddr) -> Option<PhysAddr> {
        unsafe {OffsetPageTable::new(&mut *(self.offset + self.pml4.start_address().as_u64()).as_mut_ptr::<PageTable>(),self.offset).translate_addr(virt)}
    }
}