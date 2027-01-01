use core::hash::Hash;

use alloc::{
    boxed::Box,
    collections::{BTreeMap, BTreeSet},
    string::String,
    vec::Vec,
};
use kernel_api::{container::{Container, ContainerId}, thread::ThreadState::Stopped};
use x86_64::{PhysAddr, VirtAddr, structures::paging::{PageTable, PhysFrame, Size4KiB}};

use crate::{
    CONTAINERS, KERNEL_PML4, TASK_MANAGER, lock::interruptlock::InterruptSpinLock, memory::multi_allocator::{alloc_frame, alloc_page}, thread::{kill, resume, scheduler::Scheduler, spawn, spawnin},
};

pub struct ContainerManager {
    pub containers: InterruptSpinLock<BTreeMap<ContainerId, Box<Container>>>,
}

impl ContainerManager {
    pub const fn new() -> Self {
        Self {
            containers: InterruptSpinLock::new(BTreeMap::new()),
        }
    }
    pub fn exec<F>(&self, name: String, main: F) -> ContainerId
    where 
    F: FnOnce() -> i32 + Send + 'static  {
        let mut cont = self.containers.lock();

        let id = cont
            .keys()
            .zip(1..)
            .find(|(ex, exp)| *ex != exp)
            .map(|(_, exp)| exp)
            .unwrap_or(cont.len() as u64);

        let pml4 = alloc_page().unwrap();

        let mut container = Container::new(id, name, PhysFrame::containing_address(PhysAddr::new(pml4.start_address().as_u64())), VirtAddr::zero(),unsafe {&*(PhysFrame::<Size4KiB>::containing_address(PhysAddr::new(KERNEL_PML4.load(core::sync::atomic::Ordering::Relaxed))).start_address().as_u64() as *const PageTable)});

        let main_t = spawnin(id,main, Stopped);

        container.threads.push(main_t);

        cont.insert(id, Box::new(container));

        drop(cont);

        resume(main_t);
        id
    }
}

pub fn exec<F>(name: String, main: F) -> ContainerId
    where 
    F: FnOnce() -> i32 + Send + 'static  {
    CONTAINERS.exec(name, main)
}

pub fn killc(cid:ContainerId) {
    let current = Scheduler::current_mut().and_then(|s|s.current_thread());
    let mut sekill = None;
    
    x86_64::instructions::interrupts::without_interrupts(|| {
        CONTAINERS.containers.lock().remove(&cid);
        for tid in TASK_MANAGER.threads_in(cid) {
            if Some(tid) == current {
                sekill = Some(tid);
            } else {
                kill(tid);
            }
        }
    });
    if let Some(tid) = sekill {
        kill(tid);
        loop {
            x86_64::instructions::interrupts::enable_and_hlt();
        }
    }
}

pub fn exec_box(name: String,main: Box<dyn FnOnce() -> i32 + Send + 'static>) -> ContainerId {
    exec(name, main)
}