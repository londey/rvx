//! # rvx-core
//!
//! RISC-V instruction set simulator core providing CPU state management,
//! instruction decoding/execution, and memory bus infrastructure.
//!
//! ## Features
//!
//! - `rv32i` (default): RV32I base integer instruction set
//! - `rv32e`: RV32E embedded variant (16 registers)
//! - `ext_m`: Integer multiply/divide extension
//! - `ext_c`: Compressed instructions extension
//! - `ext_zicsr`: CSR instruction extension
//! - `trace`: Enable instruction tracing hooks
//!
//! ## Example
//!
//! ```ignore
//! use rvx_core::{Simulator, SimConfig};
//!
//! let config = SimConfig::default();
//! let mut sim = Simulator::new(config);
//! sim.load_binary(0x0000_0000, &firmware_bytes);
//! sim.run();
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

pub mod bus;
pub mod cpu;
pub mod csr;
pub mod decode;
pub mod execute;
pub mod interrupt;

// Re-export main types at crate root
pub use bus::{AccessSize, Bus, BusConfig, BusError, BusResult, Peripheral, PeripheralSnapshot};
pub use cpu::CpuState;
pub use csr::CsrFile;
pub use decode::{Instruction, decode};
pub use execute::{Exception, ExecResult};
pub use interrupt::{InterruptController, IrqSignal};
