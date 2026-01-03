//! # rvx-periph
//!
//! Peripheral models and SVD integration for the rvx RISC-V simulator.
//!
//! ## Included Peripheral Models
//!
//! - **UART**: Simple UART with TX/RX FIFOs and interrupt support
//! - **Timer**: Countdown timer with compare match interrupts
//! - **GPIO**: General-purpose I/O with input/output/interrupt modes
//!
//! ## SVD Integration
//!
//! The `svd` feature enables parsing of SVD files to generate peripheral
//! model skeletons. This is useful for creating models matching your
//! specific FPGA/SoC configuration.
//!
//! ## Implementing Custom Peripherals
//!
//! Implement the `rvx_core::Peripheral` trait:
//!
//! ```ignore
//! use rvx_core::{Peripheral, AccessSize, BusResult, IrqSignal, PeripheralSnapshot};
//!
//! struct MyPeripheral {
//!     // registers and state
//! }
//!
//! impl Peripheral for MyPeripheral {
//!     fn name(&self) -> &str { "MY_PERIPH" }
//!     fn address_range(&self) -> Range<u32> { 0x1000_0000..0x1000_0100 }
//!     // ... implement read, write, tick, reset, snapshot, restore
//! }
//! ```


#![deny(unsafe_code)]
#![cfg_attr(all(not(debug_assertions), not(test)), deny(clippy::all))]
#![cfg_attr(all(not(debug_assertions), not(test)), deny(clippy::pedantic))]
#![cfg_attr(all(not(debug_assertions), not(test)), deny(missing_docs))]
// Allow some pedantic lints that are too strict for this project
#![allow(clippy::module_name_repetitions)]
#![allow(clippy::must_use_candidate)]
#![allow(clippy::missing_errors_doc)]
#![allow(clippy::missing_panics_doc)]
#![allow(dead_code)]

extern crate alloc;

// Modules to be implemented
// pub mod uart;
// pub mod timer;
// pub mod gpio;
// #[cfg(feature = "svd")]
// pub mod svd;
