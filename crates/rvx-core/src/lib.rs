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
// Allow lints that are pervasive in simulator code
#![allow(clippy::cast_possible_truncation)] // Pervasive in 32-bit simulator
#![allow(clippy::cast_sign_loss)] // Pervasive in 32-bit simulator
#![allow(clippy::cast_possible_wrap)] // Pervasive in 32-bit simulator
#![allow(clippy::cast_lossless)] // u8 as u32 is fine, .into() is verbose
#![allow(clippy::unreadable_literal)] // RISC-V opcode patterns match spec
// Temporarily allow during development - should be addressed
#![allow(clippy::missing_const_for_fn)] // TODO: add const systematically
#![allow(clippy::missing_errors_doc)] // TODO: document error conditions
#![allow(clippy::missing_panics_doc)] // TODO: document panic conditions
#![allow(missing_docs)] // TODO: add documentation
#![allow(dead_code)] // Work in progress

pub mod bus;
pub mod cpu;
pub mod csr;
pub mod decode;
pub mod execute;
pub mod interrupt;

// Re-export main types at crate root
pub use bus::{
    AccessSize, Bus, BusConfig, BusError, BusResult, IrqSignal, Peripheral, PeripheralSnapshot,
};
pub use cpu::CpuState;
pub use csr::CsrFile;
pub use decode::{Instruction, decode};
pub use execute::{Exception, ExecResult, execute};
pub use interrupt::InterruptController;
