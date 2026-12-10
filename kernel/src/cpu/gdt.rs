use core::cell::UnsafeCell;

use lazy_static::lazy_static;
use x86_64::{
    VirtAddr, instructions::tables::load_tss, registers::{control::{Cr4,Cr4Flags},segmentation::{CS, DS, ES, FS, GS, SS, Segment}}, structures::{
        gdt::{Descriptor, GlobalDescriptorTable, SegmentSelector},
        tss::TaskStateSegment,
    },
};

lazy_static! {
    pub static ref GDT: (
        GlobalDescriptorTable,
        SegmentSelector,
        SegmentSelector,
        SegmentSelector,
        SegmentSelector,
        SegmentSelector
    ) = {
        let mut gdt = GlobalDescriptorTable::new();
        let code_sel = gdt.append(Descriptor::kernel_code_segment());
        let data_sel = gdt.append(Descriptor::kernel_data_segment());
        let user_data = gdt.append(Descriptor::user_data_segment());
        let user_code = gdt.append(Descriptor::user_code_segment());
        let tss_sel = gdt.append(unsafe {Descriptor::tss_segment_unchecked(TSS.as_ptr())});
        (gdt, code_sel, data_sel, user_data, user_code, tss_sel)
    };
}

pub struct TSSCell(UnsafeCell<TaskStateSegment>);
unsafe impl Sync for TSSCell {}

impl TSSCell {
    pub fn as_ptr(&self) -> *mut TaskStateSegment {
        self.0.get()
    }
}

lazy_static! {
    pub static ref TSS: TSSCell = {
        let mut tss = TaskStateSegment::new();
        tss.privilege_stack_table[0] = {
            const STACK_SIZE: usize = 4096 * 5;
            #[repr(align(16))]
            struct AlighStack([u8; STACK_SIZE]);
            static mut STACK: AlighStack = AlighStack([0; STACK_SIZE]);
            let stack_start = VirtAddr::from_ptr(&raw const STACK);
            stack_start + STACK_SIZE as u64
        };
        tss.interrupt_stack_table[0] = {
            const STACK_SIZE: usize = 4096 * 5;
            #[repr(align(16))]
            struct AlighStack([u8; STACK_SIZE]);
            static mut STACK: AlighStack = AlighStack([0; STACK_SIZE]);
            let stack_start = VirtAddr::from_ptr(&raw const STACK);
            stack_start + STACK_SIZE as u64
        };
        tss.interrupt_stack_table[1] = {
            const STACK_SIZE: usize = 4096 * 5;
            #[repr(align(16))]
            struct AlighStack([u8; STACK_SIZE]);
            static mut STACK: AlighStack = AlighStack([0; STACK_SIZE]);
            let stack_start = VirtAddr::from_ptr(&raw const STACK);
            stack_start + STACK_SIZE as u64
        };
        tss.interrupt_stack_table[2] = {
            const STACK_SIZE: usize = 4096 * 5;
            #[repr(align(16))]
            struct AlighStack([u8; STACK_SIZE]);
            static mut STACK: AlighStack = AlighStack([0; STACK_SIZE]);
            let stack_start = VirtAddr::from_ptr(&raw const STACK);
            stack_start + STACK_SIZE as u64
        };
        TSSCell(UnsafeCell::new(tss))
    };
}

pub fn init() {
    GDT.0.load();
    unsafe {
        
        Cr4::update(|cr4| {
            cr4.insert(Cr4Flags::FSGSBASE);
        });

        CS::set_reg(GDT.1);

        SS::set_reg(GDT.2);
        DS::set_reg(GDT.2);
        ES::set_reg(GDT.2);
        FS::set_reg(GDT.2);
        GS::set_reg(GDT.2);
        load_tss(GDT.5);
    }
}

pub fn set_pst(rsp: VirtAddr) {
    unsafe { (*TSS.as_ptr()).privilege_stack_table[0] = rsp }
}