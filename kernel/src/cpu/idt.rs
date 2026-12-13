use core::{arch::naked_asm, hint::spin_loop};

use macpi::get::get_table;
use kernel_api::acpi_tables::fadt::Fadt;
use lazy_static::lazy_static;
use x86::io::{inw, outw};
use x86_64::{
    VirtAddr,
    structures::idt::{InterruptDescriptorTable, InterruptStackFrame, PageFaultErrorCode},
};

use crate::{ACPI_TABLE, cpu, func::poweroff, keyboard, log, log_info, thread::scheduler::Scheduler, timer};
use utils::serial_println;

lazy_static! {
    static ref IDT: InterruptDescriptorTable = {
        let mut idt = InterruptDescriptorTable::new();

        unsafe {
            idt[32]
                .set_handler_addr(VirtAddr::new(timer_entry as *const () as u64))
                .set_stack_index(0)
        };
        // unsafe {
        //     idt[32]
        //         .set_handler_fn(crate::timer::irq::timer_handler)
        //         .set_stack_index(0)
        // };
        unsafe {
            idt.double_fault
                .set_handler_fn(double_fault_handler)
                .set_stack_index(0)
        };
        idt.invalid_opcode.set_handler_fn(invalid_opcode_handler);
        idt.debug.set_handler_fn(debug_handler);
        idt.breakpoint.set_handler_fn(breakpoint_handler).set_privilege_level(x86_64::PrivilegeLevel::Ring3);

        unsafe {
            idt.general_protection_fault
                .set_handler_fn(gp_handler)
                .set_stack_index(1)
        };
        unsafe {
            idt.page_fault
                .set_handler_fn(pagefault_handler)
                .set_stack_index(2)
        };

        idt[33].set_handler_fn(keyboard::ps2::irq::keyboard_irq);
        idt[0xFF].set_handler_fn(spurious_handler);

        let rfadt = unsafe { get_table::<Fadt>(ACPI_TABLE.unwrap(), b"FACP").unwrap() };
        let fadt = unsafe { &*rfadt };
        idt[fadt.sci_interrupt as u8 + 32].set_handler_fn(sci_handler);

        idt[0x80].set_handler_fn(sudden_schedule);
        idt
    };
}

pub fn init_idt() {
    IDT.load();
}

extern "x86-interrupt" fn spurious_handler(_: InterruptStackFrame) {
    log_info!("Spurious");
}
// extern "x86-interrupt" fn default_handler(_:InterruptStackFrame){
//     loop {}
// }
extern "x86-interrupt" fn double_fault_handler(stack: InterruptStackFrame, _: u64) -> ! {
    serial_println!("Double fault \n{:#?}", stack);
    panic!("Double fault\n{:#?}", stack);
}
extern "x86-interrupt" fn invalid_opcode_handler(stack: InterruptStackFrame) {
    panic!("Invalid opcode\n{:#?}", stack)
}
extern "x86-interrupt" fn gp_handler(stack: InterruptStackFrame, code: u64) {
    serial_println!(
        "General Protection\nrip: {:#x}\ncs: {:#x}\nflags: {:?}\nrsp: {:#x}\nss: {:#x}\ncode: {:#x}",
        stack.instruction_pointer.as_u64(),
        stack.code_segment.0,
        stack.cpu_flags,
        stack.stack_pointer.as_u64(),
        stack.stack_segment.0,
        code
    );
    loop {
        spin_loop();
    }
}
extern "x86-interrupt" fn debug_handler(stack: InterruptStackFrame) {
    serial_println!("[Debug] {:#?}", stack);
    
}
extern "x86-interrupt" fn breakpoint_handler(_stack: InterruptStackFrame) {
    serial_println!("Reached breakpoint at {:016x} in {}", _stack.stack_pointer, _stack.code_segment.0);
    log!("Reached breakpoint at {:016x} in {}\n", _stack.stack_pointer, _stack.code_segment.0);
}

extern "x86-interrupt" fn pagefault_handler(
    stack: InterruptStackFrame,
    err_code: PageFaultErrorCode,
) {
    use x86_64::registers::control::Cr2;

    panic!(
        "Page Fault\nrip: {:#x}\ncs: {:#x}\nflags: {:?}\nrsp: {:#x}\nss: {:#x}\nerr_code: {:?}\nCr2: {:?}",
        stack.instruction_pointer.as_u64(),
        stack.code_segment.0,
        stack.cpu_flags,
        stack.stack_pointer.as_u64(),
        stack.stack_segment.0,
        err_code,
        Cr2::read()
    );
}

extern "x86-interrupt" fn sci_handler(_stack: InterruptStackFrame) {
    let fadt = unsafe { &*get_table::<Fadt>(ACPI_TABLE.unwrap(), b"FACP").unwrap() };
    let status = unsafe { inw(fadt.pm1a_event_block as u16) };
    unsafe { outw(fadt.pm1a_event_block as u16, status) };

    if status & (1 << 8) != 0 {
        unsafe { poweroff() };
    }
    cpu::apic::send_eoi();
}

#[unsafe(naked)]
unsafe extern "C" fn timer_entry() {
    naked_asm!(
        "test byte ptr [rsp + 8], 3",
        "jz 2f",
        "swapgs",
        "2:",
        "cld",

        "push rax",
        "push rbx", 
        "push rcx", 
        "push rdx",
        "push rbp", 
        "push rsi", 
        "push rdi", 
        "push r8",
        "push r9", 
        "push r10", 
        "push r11", 
        "push r12",
        "push r13", 
        "push r14", 
        "push r15",

        "mov rcx, [rip + {cur}]",
        "mov eax, 0xFFFFFFFF",
        "mov edx, 0xFFFFFFFF",
        "xsave64 [rcx]",

        "ldmxcsr [rip + {mxcsr}]",

        "mov rdi, rsp",
        "call {timer}",
        "mov rsp, rax",

        "mov rcx, [rip + {cur}]",
        "mov eax, 0xFFFFFFFF",
        "mov edx, 0xFFFFFFFF",
        "xrstor64 [rcx]",

        "pop r15", 
        "pop r14", 
        "pop r13", 
        "pop r12",
        "pop r11", 
        "pop r10", 
        "pop r9", 
        "pop r8",
        "pop rdi", 
        "pop rsi", 
        "pop rbp", 
        "pop rdx",
        "pop rcx", 
        "pop rbx", 
        "pop rax",

        "test byte ptr [rsp + 8], 3",
        "jz 3f",
        "swapgs",
        "3:",
        "iretq",

        timer = sym crate::timer::irq::timer_handler,
        cur = sym crate::cpu::xsave::CURRENT_XSAVE,
        mxcsr = sym crate::syscall::MXCSR,
    )
}

extern "x86-interrupt" fn sudden_schedule(_frame: InterruptStackFrame) {
}