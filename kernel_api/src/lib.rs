#![no_main]
#![no_std]
#![allow(warnings)]
#![feature(decl_macro)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod elf;
pub mod acpi_tables;
pub mod pci;
pub mod time;
pub mod keyboard;

#[cfg(feature = "module_api")]
pub mod module;

#[cfg(feature = "module_exports")]
pub mod exports;

#[cfg(feature = "alloc")]
pub mod thread;

#[cfg(feature = "alloc")]
pub mod container;

pub mod symbol;
pub mod ramfs;
pub mod logger;