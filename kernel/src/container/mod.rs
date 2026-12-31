use core::hash::Hash;

use alloc::{
    boxed::Box,
    collections::{BTreeMap, BTreeSet},
    string::String,
    vec::Vec,
};
use kernel_api::{container::{Container, ContainerId}, thread::ThreadState::Stopped};

use crate::{
    lock::interruptlock::InterruptSpinLock, memory::multi_allocator::{alloc_frame, alloc_page}, thread::{spawn, spawnin},
};

pub struct ContainerManager {
    pub containers: InterruptSpinLock<BTreeMap<ContainerId, Vec<Box<Container>>>>,
}

impl ContainerManager {
    pub const fn new() -> Self {
        Self {
            containers: InterruptSpinLock::new(BTreeMap::new()),
        }
    }
    pub fn exec(&mut self, name: String, main: fn() -> i32) -> ContainerId {
        let cont = self.containers.lock();

        let id = cont
            .keys()
            .zip(0..)
            .find(|(ex, exp)| *ex != exp)
            .map(|(_, exp)| exp)
            .unwrap_or(cont.len() as u64);

        let pml4 = alloc_frame().unwrap();

        let mut container = Container::new(id, name, pml4, 0xFFFF_FFFF);

        let main_t = spawnin(id,move || main(), Stopped);


        container.threads.push(main_t);


        id
    }
}
