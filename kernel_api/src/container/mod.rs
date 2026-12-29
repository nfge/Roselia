use alloc::{string::String, vec::Vec};

use x86_64::PhysAddr;

use crate::thread::ThreadId;

pub type ContainerId = u64;

pub struct Container {
    id: ContainerId,
    name: String,

    
    threads: Vec<ThreadId>
}

pub struct AdressSpace {
    pml4: PhysAddr,
}