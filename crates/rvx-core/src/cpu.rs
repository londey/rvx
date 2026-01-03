//! CPU architectural state.
//!
//! This module defines the core CPU state including general-purpose registers,
//! program counter, and execution status. The state is fully serializable to
//! support time-travel debugging snapshots.

use serde::{Deserialize, Serialize};

use crate::csr::CsrFile;

/// Number of general-purpose registers.
#[cfg(not(feature = "rv32e"))]
pub const NUM_REGS: usize = 32;

/// Number of general-purpose registers (RV32E: reduced to 16).
#[cfg(feature = "rv32e")]
pub const NUM_REGS: usize = 16;

/// CPU architectural state.
///
/// Contains all state required to fully describe the CPU at any point in time.
/// Designed for efficient serialization to support snapshots.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpuState {
    /// Program counter.
    pub pc: u32,

    /// General-purpose registers x0-x31 (or x0-x15 for RV32E).
    ///
    /// Note: x0 is hardwired to zero. Writes are ignored, reads return 0.
    pub regs: [u32; NUM_REGS],

    /// Control and Status Registers.
    pub csrs: CsrFile,

    /// Cycle counter (increments each instruction).
    pub cycle_count: u64,

    /// Instructions retired counter.
    pub instret: u64,

    /// CPU is halted (EBREAK or explicit halt).
    pub halted: bool,

    /// CPU is waiting for interrupt (WFI instruction).
    pub wfi: bool,
}

impl CpuState {
    /// Create a new CPU state with the given reset vector.
    #[must_use]
    pub fn new(reset_vector: u32) -> Self {
        Self {
            pc: reset_vector,
            regs: [0; NUM_REGS],
            csrs: CsrFile::new(),
            cycle_count: 0,
            instret: 0,
            halted: false,
            wfi: false,
        }
    }

    /// Read a general-purpose register.
    ///
    /// Returns 0 for x0 regardless of any previous writes.
    #[inline]
    #[must_use]
    pub fn read_reg(&self, reg: u8) -> u32 {
        if reg == 0 {
            0
        } else {
            self.regs[reg as usize % NUM_REGS]
        }
    }

    /// Write a general-purpose register.
    ///
    /// Writes to x0 are silently ignored.
    #[inline]
    pub fn write_reg(&mut self, reg: u8, value: u32) {
        if reg != 0 {
            self.regs[reg as usize % NUM_REGS] = value;
        }
    }

    /// Reset the CPU to initial state with the given reset vector.
    pub fn reset(&mut self, reset_vector: u32) {
        self.pc = reset_vector;
        self.regs = [0; NUM_REGS];
        self.csrs.reset();
        self.cycle_count = 0;
        self.instret = 0;
        self.halted = false;
        self.wfi = false;
    }
}

impl Default for CpuState {
    fn default() -> Self {
        Self::new(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_x0_always_zero() {
        let mut cpu = CpuState::new(0);
        cpu.write_reg(0, 0xDEAD_BEEF);
        assert_eq!(cpu.read_reg(0), 0);
    }

    #[test]
    fn test_register_read_write() {
        let mut cpu = CpuState::new(0);
        cpu.write_reg(1, 42);
        assert_eq!(cpu.read_reg(1), 42);

        cpu.write_reg(31 % NUM_REGS as u8, 0x1234_5678);
        assert_eq!(cpu.read_reg(31 % NUM_REGS as u8), 0x1234_5678);
    }

    #[test]
    fn test_reset() {
        let mut cpu = CpuState::new(0x1000);
        cpu.pc = 0x2000;
        cpu.write_reg(1, 100);
        cpu.cycle_count = 500;
        cpu.halted = true;

        cpu.reset(0x3000);

        assert_eq!(cpu.pc, 0x3000);
        assert_eq!(cpu.read_reg(1), 0);
        assert_eq!(cpu.cycle_count, 0);
        assert!(!cpu.halted);
    }

    #[test]
    fn test_serialization() {
        let cpu = CpuState::new(0x8000_0000);
        let json = serde_json::to_string(&cpu).unwrap();
        let restored: CpuState = serde_json::from_str(&json).unwrap();
        assert_eq!(cpu, restored);
    }
}
