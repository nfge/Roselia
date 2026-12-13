use core::{arch::naked_asm, mem::offset_of};

use utils::serial_println;
use x86::msr::{IA32_EFER, rdmsr, wrmsr};
use x86_64::{
    VirtAddr,
    registers::{
        model_specific::{LStar, SFMask, Star},
        rflags::RFlags,
    },
};

use crate::{cpu::gdt::GDT, thread::scheduler::PerCPU};

pub static MXCSR: u32 = 0x1F80;

pub fn init_syscall() {
    let efer = unsafe { rdmsr(IA32_EFER) };
    unsafe { wrmsr(IA32_EFER, efer | 1) };
    Star::write(GDT.4, GDT.3, GDT.1, GDT.2).unwrap();
    LStar::write(VirtAddr::new(syscall_entry as *const () as u64));

    SFMask::write(RFlags::INTERRUPT_FLAG | RFlags::DIRECTION_FLAG | RFlags::TRAP_FLAG | RFlags::ALIGNMENT_CHECK | RFlags::NESTED_TASK | RFlags::IOPL_LOW | RFlags::IOPL_HIGH);
}
#[unsafe(naked)]
pub extern "C" fn syscall_entry() {
    naked_asm!(
        "swapgs",
        "xchg rsp, qword ptr gs:[{kernel_stack}]",
        "push rax",
        "mov rax, qword ptr gs:[{kernel_stack}]",
        "push rax",
        "lea rax, [rsp + 16]",
        "mov qword ptr gs:[{kernel_stack}], rax",

        "push rbx", "push rcx", "push rdx", "push rbp",
        "push rsi", "push rdi", "push r8", "push r9",
        "push r10", "push r11", "push r12", "push r13",
        "push r14", "push r15",

        "mov rcx, qword ptr gs:[{xs}]",
        "mov eax, 0xFFFFFFFF",
        "mov edx, 0xFFFFFFFF",
        "xsave64 [rcx]",
        "ldmxcsr [rip + {mxcsr}]",

        "mov rdi, rsp",
        "call {dispatcher}",

        "mov rcx, qword ptr gs:[{xs}]",
        "mov eax, 0xFFFFFFFF",
        "mov edx, 0xFFFFFFFF",
        "xrstor64 [rcx]",

        "pop r15", "pop r14", "pop r13", "pop r12",
        "pop r11", "pop r10", "pop r9", "pop r8",
        "pop rdi", "pop rsi", "pop rbp", "pop rdx",
        "pop rcx", "pop rbx",

        "mov rax, [rsp + 8]",
        "mov rsp, [rsp]",
        "swapgs",
        "sysretq",

        kernel_stack = const offset_of!(PerCPU, current_kernel_stack_top),
        xs = const offset_of!(PerCPU, syscall_xsave),
        mxcsr = sym MXCSR,
        dispatcher = sym syscall_dispatcher,
    );
}

pub extern "C" fn syscall_dispatcher(ctx: *mut SyscallFrame) {
    let ctx = unsafe { &mut *ctx };
    let group = ctx.rax / 10;
    let func = ctx.rax % 10;
    let result = match group {
        _ => i64::MAX,
    };
    ctx.rax = result as u64;
}

#[repr(C)]
pub struct SyscallFrame {
    pub r15: u64,
    pub r14: u64,
    pub r13: u64,
    pub r12: u64,
    pub r11: u64,
    pub r10: u64,
    pub r9: u64,
    pub r8: u64,

    pub rdi: u64,
    pub rsi: u64,
    pub rbp: u64,
    pub rdx: u64,
    pub rcx: u64,
    pub rbx: u64,
    pub rsp: u64,
    pub rax: u64,
}
