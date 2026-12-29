use core::{ptr::null, sync::atomic::AtomicBool};

use alloc::{boxed::Box, collections::VecDeque};
use kernel_api::thread::{KernelThreadStack, Thread, ThreadContext, ThreadId, ThreadState};
use x86_64::{
    PhysAddr, VirtAddr,
    registers::segmentation::{GS, Segment64},
    structures::paging::{PageSize, PageTableFlags, Size4KiB},
};

use crate::{
    TASK_MANAGER, cpu::{gdt::{TSS, set_pst}, xsave::CURRENT_XSAVE}, lock::interruptlock::InterruptSpinLock, memory::multi_allocator::{alloc_pages, map}, thread::{new_ctx, tmanager::TaskManager}, timer::TICKS,
};

#[repr(C)]
pub struct PerCPU {
    pub scheduler: Option<*mut Scheduler>,
    pub current_kernel_stack_top: u64,
    pub syscall_xsave: *mut u8,
}


pub const TIME_MS: u64 = 8;

pub static SCHED_READY: AtomicBool = AtomicBool::new(false);



pub struct Scheduler {
    ready: InterruptSpinLock<VecDeque<ThreadId>>,
    current: Option<ThreadId>,
    previous: Option<ThreadId>,
    pub idle: ThreadId,
    pub remaining_time: u64,
}

impl Scheduler {
    /// Create a new scheduler in current core
    pub fn new() {
        let kernel_id = TASK_MANAGER.new_id();
        let idle_id = TASK_MANAGER.new_id();

        TASK_MANAGER.push_thread(Box::new(Thread::new(
            kernel_id,
            Some(0),
            ThreadContext::default(),
            KernelThreadStack::new(0, 0, 0),
            ThreadState::Running,
        )));

        let rsp = alloc_pages(32).unwrap().as_u64();
        let top = rsp.checked_add(32 * Size4KiB::SIZE).unwrap();

        TASK_MANAGER.push_thread(Box::new(Thread::new(
            idle_id,
            Some(0),
            new_ctx(idle_loop as *const () as u64, 0, top),
            KernelThreadStack::new(rsp, 32, top),
            ThreadState::Ready,
        )));

        let p = TASK_MANAGER
            .get_mut_by_tid(kernel_id, |t| &raw mut t.xsave as *mut u8)
            .unwrap();
        CURRENT_XSAVE.store(p, core::sync::atomic::Ordering::Release);

        let base = Box::new(Self {
            ready: InterruptSpinLock::new(VecDeque::new()),
            current: Some(kernel_id),
            previous: None,
            idle: idle_id,
            remaining_time: TIME_MS,
        });
        let ptr = Box::into_raw(base);

        unsafe { GS::write_base(VirtAddr::new(Box::into_raw(Box::new(PerCPU {scheduler: Some(ptr), current_kernel_stack_top:0, syscall_xsave: core::ptr::null_mut()})) as u64)) };
        SCHED_READY.store(true, core::sync::atomic::Ordering::Relaxed);
    }
    pub fn current() -> Option<&'static Self> {
        let ptr = GS::read_base().as_u64() as *const PerCPU;
        if ptr.is_null() {
            return None;
        }
        unsafe { (*ptr).scheduler.and_then(|ptr| ptr.as_ref())}
    }
    pub fn current_mut() -> Option<&'static mut Self> {
        let ptr = GS::read_base().as_u64() as *const PerCPU;
        if ptr.is_null() {
            None
        } else {
            unsafe { (*ptr).scheduler.and_then(|ptr| ptr.as_mut()) }
        }
    }
    pub fn current_thread(&self) -> Option<ThreadId> {
        self.current
    }
    pub fn push_ready(&self, tid: ThreadId) {
        self.ready.lock().push_back(tid);
    }
    pub fn pop_ready(&self) -> Option<ThreadId> {
        self.ready.lock().pop_back()
    }
    pub fn ready_is_empty(&self) -> bool {
        self.ready.lock().is_empty()
    }
    pub fn schedule(&mut self, ctx: *mut ThreadContext) -> *mut ThreadContext {
        self.remaining_time = TIME_MS;

        let task = &TASK_MANAGER;
        let current = self.current.unwrap();
        let current_state = task.get_by_tid(self.current.unwrap(), |f| return f.state);
        let nnext = loop {
            match self.ready.lock().pop_front() {
                None => break None,
                Some(t) if task.get_by_tid(t, |t| t.state) == Some(ThreadState::Ready) => {
                    break Some(t);
                }
                Some(_) => continue,
            }
        };

        let next = match nnext {
            Some(t) => t,
            None => {
                if current_state == Some(ThreadState::Running) {
                    return ctx;
                } else {
                    self.idle
                }
            }
        };
        if next == current {
            return ctx;
        }
        task.get_mut_by_tid(self.current.unwrap(), |t| t.context = unsafe { *ctx });
        if current_state == Some(kernel_api::thread::ThreadState::Running) {
            task.get_mut_by_tid(self.current.unwrap(), |t| {
                t.state = kernel_api::thread::ThreadState::Ready
            });
        }
        let (new_ctx, new_xsave,new_syscall_xsave,kernel_stack_top) = task
            .get_mut_by_tid(next, |t| {
                t.state = ThreadState::Running;
                return (&raw mut t.context, &raw mut t.xsave as *mut u8, &raw mut t.syscall_xsave as *mut u8, t.kernel_stack.top);
            })
            .unwrap();

        set_pst(VirtAddr::new(kernel_stack_top));
        let pcpu = GS::read_base().as_u64() as *mut PerCPU;
        unsafe {
            (*pcpu).current_kernel_stack_top = kernel_stack_top as u64;
            (*pcpu).syscall_xsave = new_syscall_xsave;
        }

        self.previous = self.current;
        self.current = Some(next);
        CURRENT_XSAVE.store(new_xsave, core::sync::atomic::Ordering::Release);
        self.switch_state();
        new_ctx
    }
    pub fn switch_state(&mut self) {
        let Some(prev) = self.previous.take() else {
            return;
        };
        if prev == self.idle {
            return;
        };
        match TASK_MANAGER.get_by_tid(prev, |t| return t.state) {
            Some(ThreadState::Ready) => self.push_ready(prev),
            Some(ThreadState::Terminated) => TASK_MANAGER.push_zombie(prev),
            _ => {}
        }
    }
}

pub fn idle_loop() -> ! {
    loop {
        crate::thread::tmanager::reap();
        x86_64::instructions::interrupts::enable_and_hlt();
    }
}
