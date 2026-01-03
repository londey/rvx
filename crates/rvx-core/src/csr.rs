//! Control and Status Registers (CSRs).
//!
//! Implements the machine-mode CSRs required for interrupt handling and
//! basic system control. Follows RISC-V Privileged Specification.

use serde::{Deserialize, Serialize};

/// CSR addresses for machine mode.
pub mod addr {
    // Machine Information Registers
    pub const MVENDORID: u16 = 0xF11;
    pub const MARCHID: u16 = 0xF12;
    pub const MIMPID: u16 = 0xF13;
    pub const MHARTID: u16 = 0xF14;

    // Machine Trap Setup
    pub const MSTATUS: u16 = 0x300;
    pub const MISA: u16 = 0x301;
    pub const MIE: u16 = 0x304;
    pub const MTVEC: u16 = 0x305;

    // Machine Trap Handling
    pub const MSCRATCH: u16 = 0x340;
    pub const MEPC: u16 = 0x341;
    pub const MCAUSE: u16 = 0x342;
    pub const MTVAL: u16 = 0x343;
    pub const MIP: u16 = 0x344;

    // Machine Counters
    pub const MCYCLE: u16 = 0xB00;
    pub const MINSTRET: u16 = 0xB02;
    pub const MCYCLEH: u16 = 0xB80;
    pub const MINSTRETH: u16 = 0xB82;

    // Unprivileged Counters (read-only shadows)
    pub const CYCLE: u16 = 0xC00;
    pub const INSTRET: u16 = 0xC02;
    pub const CYCLEH: u16 = 0xC80;
    pub const INSTRETH: u16 = 0xC82;
}

/// MSTATUS bit positions.
pub mod mstatus {
    pub const MIE: u32 = 1 << 3; // Machine Interrupt Enable
    pub const MPIE: u32 = 1 << 7; // Machine Previous Interrupt Enable
    pub const MPP_MASK: u32 = 0x3 << 11; // Machine Previous Privilege
    pub const MPP_M: u32 = 0x3 << 11; // M-mode
}

/// MIE/MIP bit positions.
pub mod mie_mip {
    pub const MSIE: u32 = 1 << 3; // Machine Software Interrupt
    pub const MTIE: u32 = 1 << 7; // Machine Timer Interrupt
    pub const MEIE: u32 = 1 << 11; // Machine External Interrupt
}

/// MCAUSE exception codes.
pub mod mcause {
    // Interrupts (bit 31 set)
    pub const INTERRUPT: u32 = 1 << 31;
    pub const MSI: u32 = INTERRUPT | 3; // Machine Software Interrupt
    pub const MTI: u32 = INTERRUPT | 7; // Machine Timer Interrupt
    pub const MEI: u32 = INTERRUPT | 11; // Machine External Interrupt

    // Exceptions (bit 31 clear)
    pub const INSTRUCTION_MISALIGNED: u32 = 0;
    pub const INSTRUCTION_ACCESS_FAULT: u32 = 1;
    pub const ILLEGAL_INSTRUCTION: u32 = 2;
    pub const BREAKPOINT: u32 = 3;
    pub const LOAD_MISALIGNED: u32 = 4;
    pub const LOAD_ACCESS_FAULT: u32 = 5;
    pub const STORE_MISALIGNED: u32 = 6;
    pub const STORE_ACCESS_FAULT: u32 = 7;
    pub const ECALL_M: u32 = 11; // Environment call from M-mode
}

/// Control and Status Register file.
///
/// Contains all machine-mode CSRs. Only M-mode is supported (no S/U modes).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsrFile {
    // Machine Trap Setup
    /// Machine status register.
    pub mstatus: u32,
    /// Machine interrupt enable.
    pub mie: u32,
    /// Machine trap vector base address.
    pub mtvec: u32,

    // Machine Trap Handling
    /// Machine scratch register.
    pub mscratch: u32,
    /// Machine exception program counter.
    pub mepc: u32,
    /// Machine cause register.
    pub mcause: u32,
    /// Machine trap value register.
    pub mtval: u32,
    /// Machine interrupt pending.
    pub mip: u32,
}

impl CsrFile {
    /// Create a new CSR file with reset values.
    #[must_use]
    pub fn new() -> Self {
        Self {
            mstatus: 0,
            mie: 0,
            mtvec: 0,
            mscratch: 0,
            mepc: 0,
            mcause: 0,
            mtval: 0,
            mip: 0,
        }
    }

    /// Reset CSRs to initial values.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Read a CSR by address.
    ///
    /// Returns `None` for unimplemented CSRs.
    #[must_use]
    pub fn read(&self, addr: u16, cycle: u64, instret: u64) -> Option<u32> {
        match addr {
            // Machine Information (read-only, hardcoded)
            addr::MVENDORID => Some(0), // Non-commercial
            addr::MARCHID => Some(0),
            addr::MIMPID => Some(0),
            addr::MHARTID => Some(0), // Single hart

            // Machine ISA (read-only)
            addr::MISA => Some(self.misa()),

            // Machine Trap Setup
            addr::MSTATUS => Some(self.mstatus),
            addr::MIE => Some(self.mie),
            addr::MTVEC => Some(self.mtvec),

            // Machine Trap Handling
            addr::MSCRATCH => Some(self.mscratch),
            addr::MEPC => Some(self.mepc),
            addr::MCAUSE => Some(self.mcause),
            addr::MTVAL => Some(self.mtval),
            addr::MIP => Some(self.mip),

            // Counters
            addr::MCYCLE | addr::CYCLE => Some(cycle as u32),
            addr::MCYCLEH | addr::CYCLEH => Some((cycle >> 32) as u32),
            addr::MINSTRET | addr::INSTRET => Some(instret as u32),
            addr::MINSTRETH | addr::INSTRETH => Some((instret >> 32) as u32),

            _ => None,
        }
    }

    /// Write a CSR by address.
    ///
    /// Returns `false` for read-only or unimplemented CSRs.
    pub fn write(&mut self, addr: u16, value: u32) -> bool {
        match addr {
            // Read-only registers
            addr::MVENDORID | addr::MARCHID | addr::MIMPID | addr::MHARTID | addr::MISA => false,

            // Machine Trap Setup
            addr::MSTATUS => {
                // Only certain bits are writable
                let mask = mstatus::MIE | mstatus::MPIE | mstatus::MPP_MASK;
                self.mstatus = (self.mstatus & !mask) | (value & mask);
                true
            }
            addr::MIE => {
                self.mie = value;
                true
            }
            addr::MTVEC => {
                // MODE field (bits 1:0): 0 = Direct, 1 = Vectored
                self.mtvec = value & !0b10; // Bit 1 reserved, must be 0
                true
            }

            // Machine Trap Handling
            addr::MSCRATCH => {
                self.mscratch = value;
                true
            }
            addr::MEPC => {
                // Low bit must be 0 (2-byte aligned for C ext, 4-byte otherwise)
                self.mepc = value & !0b1;
                true
            }
            addr::MCAUSE => {
                self.mcause = value;
                true
            }
            addr::MTVAL => {
                self.mtval = value;
                true
            }
            addr::MIP => {
                // Only MSIP is writable by software, MTIP/MEIP are external
                self.mip = (self.mip & !mie_mip::MSIE) | (value & mie_mip::MSIE);
                true
            }

            // Counters (read-only in this implementation)
            addr::MCYCLE | addr::MCYCLEH | addr::MINSTRET | addr::MINSTRETH => false,

            _ => false,
        }
    }

    /// Generate MISA value based on enabled features.
    #[must_use]
    fn misa(&self) -> u32 {
        let mut misa: u32 = 0b01 << 30; // MXL = 1 (32-bit)

        // Base ISA
        #[cfg(feature = "rv32i")]
        {
            misa |= 1 << 8; // I
        }
        #[cfg(feature = "rv32e")]
        {
            misa |= 1 << 4; // E
        }

        // Extensions
        #[cfg(feature = "ext_m")]
        {
            misa |= 1 << 12; // M
        }
        #[cfg(feature = "ext_c")]
        {
            misa |= 1 << 2; // C
        }

        misa
    }

    /// Check if machine interrupts are globally enabled.
    #[inline]
    #[must_use]
    pub fn interrupts_enabled(&self) -> bool {
        (self.mstatus & mstatus::MIE) != 0
    }

    /// Enter trap handler: save state and update mstatus.
    pub fn enter_trap(&mut self, pc: u32, cause: u32, tval: u32) {
        self.mepc = pc;
        self.mcause = cause;
        self.mtval = tval;

        // Save MIE to MPIE, clear MIE, set MPP to M-mode
        let mie = self.mstatus & mstatus::MIE;
        self.mstatus = (self.mstatus & !mstatus::MIE & !mstatus::MPIE & !mstatus::MPP_MASK)
            | (mie << 4) // MIE -> MPIE
            | mstatus::MPP_M; // MPP = M-mode
    }

    /// Return from trap (MRET): restore state.
    ///
    /// Returns the PC to jump to.
    #[must_use]
    pub fn exit_trap(&mut self) -> u32 {
        // Restore MIE from MPIE, set MPIE to 1
        let mpie = (self.mstatus & mstatus::MPIE) >> 4;
        self.mstatus = (self.mstatus & !mstatus::MIE & !mstatus::MPIE) | mpie | mstatus::MPIE;

        self.mepc
    }

    /// Get the trap vector address for a given cause.
    #[must_use]
    pub fn trap_vector(&self, cause: u32) -> u32 {
        let base = self.mtvec & !0b11;
        let mode = self.mtvec & 0b11;

        if mode == 1 && (cause & mcause::INTERRUPT) != 0 {
            // Vectored mode for interrupts
            let code = cause & !mcause::INTERRUPT;
            base + (code * 4)
        } else {
            // Direct mode
            base
        }
    }
}

impl Default for CsrFile {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mstatus_interrupt_enable() {
        let mut csrs = CsrFile::new();
        assert!(!csrs.interrupts_enabled());

        csrs.write(addr::MSTATUS, mstatus::MIE);
        assert!(csrs.interrupts_enabled());
    }

    #[test]
    fn test_trap_entry_exit() {
        let mut csrs = CsrFile::new();
        csrs.mstatus = mstatus::MIE; // Interrupts enabled

        // Enter trap
        csrs.enter_trap(0x1000, mcause::ILLEGAL_INSTRUCTION, 0xDEAD);

        assert_eq!(csrs.mepc, 0x1000);
        assert_eq!(csrs.mcause, mcause::ILLEGAL_INSTRUCTION);
        assert_eq!(csrs.mtval, 0xDEAD);
        assert!(!csrs.interrupts_enabled()); // MIE cleared
        assert_ne!(csrs.mstatus & mstatus::MPIE, 0); // MPIE set

        // Exit trap
        let ret_pc = csrs.exit_trap();
        assert_eq!(ret_pc, 0x1000);
        assert!(csrs.interrupts_enabled()); // MIE restored
    }

    #[test]
    fn test_vectored_trap() {
        let mut csrs = CsrFile::new();
        csrs.mtvec = 0x8000_0000 | 1; // Vectored mode

        // Exception: always goes to base
        assert_eq!(csrs.trap_vector(mcause::ILLEGAL_INSTRUCTION), 0x8000_0000);

        // Interrupt: vectored
        assert_eq!(csrs.trap_vector(mcause::MTI), 0x8000_0000 + (7 * 4));
    }

    #[test]
    fn test_read_only_csrs() {
        let mut csrs = CsrFile::new();
        assert!(!csrs.write(addr::MVENDORID, 0xFFFF_FFFF));
        assert!(!csrs.write(addr::MISA, 0xFFFF_FFFF));
    }
}
