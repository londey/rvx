//! RISC-V instruction execution.
//!
//! Executes decoded instructions, modifying CPU and memory state.

use crate::bus::{AccessSize, Bus, BusError};
use crate::cpu::CpuState;
use crate::decode::{
    alu_imm_op, alu_reg_op, branch_op, load_op, store_op, system_op, Instruction,
};

#[cfg(feature = "ext_m")]
use crate::decode::muldiv_op;

/// CPU exception.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exception {
    /// Instruction address misaligned.
    InstructionAddressMisaligned(u32),
    /// Instruction access fault.
    InstructionAccessFault(u32),
    /// Illegal instruction.
    IllegalInstruction(u32),
    /// Breakpoint (EBREAK).
    Breakpoint,
    /// Load address misaligned.
    LoadAddressMisaligned(u32),
    /// Load access fault.
    LoadAccessFault(u32),
    /// Store address misaligned.
    StoreAddressMisaligned(u32),
    /// Store access fault.
    StoreAccessFault(u32),
    /// Environment call from M-mode.
    EnvironmentCallMMode,
}

impl Exception {
    /// Get the mcause value for this exception.
    #[must_use]
    pub fn mcause(&self) -> u32 {
        match self {
            Self::InstructionAddressMisaligned(_) => 0,
            Self::InstructionAccessFault(_) => 1,
            Self::IllegalInstruction(_) => 2,
            Self::Breakpoint => 3,
            Self::LoadAddressMisaligned(_) => 4,
            Self::LoadAccessFault(_) => 5,
            Self::StoreAddressMisaligned(_) => 6,
            Self::StoreAccessFault(_) => 7,
            Self::EnvironmentCallMMode => 11,
        }
    }

    /// Get the mtval value for this exception, if any.
    #[must_use]
    pub fn mtval(&self) -> u32 {
        match self {
            Self::InstructionAddressMisaligned(addr)
            | Self::InstructionAccessFault(addr)
            | Self::LoadAddressMisaligned(addr)
            | Self::LoadAccessFault(addr)
            | Self::StoreAddressMisaligned(addr)
            | Self::StoreAccessFault(addr) => *addr,
            Self::IllegalInstruction(insn) => *insn,
            Self::Breakpoint | Self::EnvironmentCallMMode => 0,
        }
    }
}

/// Result of instruction execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecResult {
    /// Continue to next instruction (PC + 4).
    Continue,
    /// Branch/jump to a new PC.
    Jump(u32),
    /// Halt execution (EBREAK).
    Halt,
    /// Wait for interrupt (WFI).
    Wfi,
    /// Exception occurred.
    Exception(Exception),
}

/// Execute a single instruction.
///
/// Returns the execution result indicating how to proceed.
pub fn execute(cpu: &mut CpuState, bus: &mut Bus, insn: &Instruction) -> ExecResult {
    match insn {
        Instruction::Lui { rd, imm } => {
            cpu.write_reg(*rd, *imm);
            ExecResult::Continue
        }

        Instruction::Auipc { rd, imm } => {
            cpu.write_reg(*rd, cpu.pc.wrapping_add(*imm));
            ExecResult::Continue
        }

        Instruction::Jal { rd, imm } => {
            let target = cpu.pc.wrapping_add(*imm as u32);
            if target & 0x3 != 0 {
                return ExecResult::Exception(Exception::InstructionAddressMisaligned(target));
            }
            cpu.write_reg(*rd, cpu.pc.wrapping_add(4));
            ExecResult::Jump(target)
        }

        Instruction::Jalr { rd, rs1, imm } => {
            let base = cpu.read_reg(*rs1);
            let target = base.wrapping_add(*imm as u32) & !1;
            if target & 0x3 != 0 {
                return ExecResult::Exception(Exception::InstructionAddressMisaligned(target));
            }
            cpu.write_reg(*rd, cpu.pc.wrapping_add(4));
            ExecResult::Jump(target)
        }

        Instruction::Branch {
            funct3,
            rs1,
            rs2,
            imm,
        } => {
            let a = cpu.read_reg(*rs1);
            let b = cpu.read_reg(*rs2);
            let taken = match *funct3 {
                branch_op::BEQ => a == b,
                branch_op::BNE => a != b,
                branch_op::BLT => (a as i32) < (b as i32),
                branch_op::BGE => (a as i32) >= (b as i32),
                branch_op::BLTU => a < b,
                branch_op::BGEU => a >= b,
                _ => {
                    return ExecResult::Exception(Exception::IllegalInstruction(0));
                }
            };
            if taken {
                let target = cpu.pc.wrapping_add(*imm as u32);
                if target & 0x3 != 0 {
                    return ExecResult::Exception(Exception::InstructionAddressMisaligned(target));
                }
                ExecResult::Jump(target)
            } else {
                ExecResult::Continue
            }
        }

        Instruction::Load {
            funct3,
            rd,
            rs1,
            imm,
        } => {
            let addr = cpu.read_reg(*rs1).wrapping_add(*imm as u32);
            let (size, sign_extend) = match *funct3 {
                load_op::LB => (AccessSize::Byte, true),
                load_op::LH => (AccessSize::HalfWord, true),
                load_op::LW => (AccessSize::Word, false),
                load_op::LBU => (AccessSize::Byte, false),
                load_op::LHU => (AccessSize::HalfWord, false),
                _ => {
                    return ExecResult::Exception(Exception::IllegalInstruction(0));
                }
            };

            match bus.read(addr, size) {
                Ok(value) => {
                    let value = if sign_extend {
                        match size {
                            AccessSize::Byte => (value as i8) as u32,
                            AccessSize::HalfWord => (value as i16) as u32,
                            AccessSize::Word => value,
                        }
                    } else {
                        value
                    };
                    cpu.write_reg(*rd, value);
                    ExecResult::Continue
                }
                Err(BusError::MisalignedAccess { addr, .. }) => {
                    ExecResult::Exception(Exception::LoadAddressMisaligned(addr))
                }
                Err(_) => ExecResult::Exception(Exception::LoadAccessFault(addr)),
            }
        }

        Instruction::Store {
            funct3,
            rs1,
            rs2,
            imm,
        } => {
            let addr = cpu.read_reg(*rs1).wrapping_add(*imm as u32);
            let value = cpu.read_reg(*rs2);
            let size = match *funct3 {
                store_op::SB => AccessSize::Byte,
                store_op::SH => AccessSize::HalfWord,
                store_op::SW => AccessSize::Word,
                _ => {
                    return ExecResult::Exception(Exception::IllegalInstruction(0));
                }
            };

            match bus.write(addr, size, value) {
                Ok(()) => ExecResult::Continue,
                Err(BusError::MisalignedAccess { addr, .. }) => {
                    ExecResult::Exception(Exception::StoreAddressMisaligned(addr))
                }
                Err(_) => ExecResult::Exception(Exception::StoreAccessFault(addr)),
            }
        }

        Instruction::OpImm {
            funct3,
            rd,
            rs1,
            imm,
        } => {
            let a = cpu.read_reg(*rs1);
            let b = *imm as u32;
            let shamt = (b & 0x1f) as u32;
            let result = match *funct3 {
                alu_imm_op::ADDI => a.wrapping_add(b),
                alu_imm_op::SLTI => {
                    if (a as i32) < (*imm) {
                        1
                    } else {
                        0
                    }
                }
                alu_imm_op::SLTIU => {
                    if a < b {
                        1
                    } else {
                        0
                    }
                }
                alu_imm_op::XORI => a ^ b,
                alu_imm_op::ORI => a | b,
                alu_imm_op::ANDI => a & b,
                alu_imm_op::SLLI => a << shamt,
                alu_imm_op::SRXI => {
                    if (b >> 10) & 1 == 0 {
                        a >> shamt // SRLI
                    } else {
                        ((a as i32) >> shamt) as u32 // SRAI
                    }
                }
                _ => {
                    return ExecResult::Exception(Exception::IllegalInstruction(0));
                }
            };
            cpu.write_reg(*rd, result);
            ExecResult::Continue
        }

        Instruction::Op {
            funct3,
            funct7,
            rd,
            rs1,
            rs2,
        } => {
            let a = cpu.read_reg(*rs1);
            let b = cpu.read_reg(*rs2);
            let shamt = b & 0x1f;
            let result = match (*funct3, *funct7) {
                (alu_reg_op::ADD_SUB, 0x00) => a.wrapping_add(b),
                (alu_reg_op::ADD_SUB, 0x20) => a.wrapping_sub(b),
                (alu_reg_op::SLL, 0x00) => a << shamt,
                (alu_reg_op::SLT, 0x00) => {
                    if (a as i32) < (b as i32) {
                        1
                    } else {
                        0
                    }
                }
                (alu_reg_op::SLTU, 0x00) => {
                    if a < b {
                        1
                    } else {
                        0
                    }
                }
                (alu_reg_op::XOR, 0x00) => a ^ b,
                (alu_reg_op::SRX, 0x00) => a >> shamt,
                (alu_reg_op::SRX, 0x20) => ((a as i32) >> shamt) as u32,
                (alu_reg_op::OR, 0x00) => a | b,
                (alu_reg_op::AND, 0x00) => a & b,
                _ => {
                    return ExecResult::Exception(Exception::IllegalInstruction(0));
                }
            };
            cpu.write_reg(*rd, result);
            ExecResult::Continue
        }

        #[cfg(feature = "ext_m")]
        Instruction::MulDiv {
            funct3,
            rd,
            rs1,
            rs2,
        } => {
            let a = cpu.read_reg(*rs1);
            let b = cpu.read_reg(*rs2);
            let result = match *funct3 {
                muldiv_op::MUL => a.wrapping_mul(b),
                muldiv_op::MULH => {
                    let product = (a as i32 as i64) * (b as i32 as i64);
                    (product >> 32) as u32
                }
                muldiv_op::MULHSU => {
                    let product = (a as i32 as i64) * (b as u64 as i64);
                    (product >> 32) as u32
                }
                muldiv_op::MULHU => {
                    let product = (a as u64) * (b as u64);
                    (product >> 32) as u32
                }
                muldiv_op::DIV => {
                    if b == 0 {
                        u32::MAX
                    } else if a == 0x8000_0000 && b == 0xFFFF_FFFF {
                        a // Overflow case
                    } else {
                        ((a as i32).wrapping_div(b as i32)) as u32
                    }
                }
                muldiv_op::DIVU => {
                    if b == 0 {
                        u32::MAX
                    } else {
                        a / b
                    }
                }
                muldiv_op::REM => {
                    if b == 0 {
                        a
                    } else if a == 0x8000_0000 && b == 0xFFFF_FFFF {
                        0 // Overflow case
                    } else {
                        ((a as i32).wrapping_rem(b as i32)) as u32
                    }
                }
                muldiv_op::REMU => {
                    if b == 0 {
                        a
                    } else {
                        a % b
                    }
                }
                _ => {
                    return ExecResult::Exception(Exception::IllegalInstruction(0));
                }
            };
            cpu.write_reg(*rd, result);
            ExecResult::Continue
        }

        Instruction::Fence { .. } => {
            // Fence is a no-op in a single-hart simulator
            ExecResult::Continue
        }

        Instruction::System {
            funct3,
            rd,
            rs1,
            csr,
        } => {
            if *funct3 == system_op::PRIV {
                match *csr {
                    0x000 => ExecResult::Exception(Exception::EnvironmentCallMMode),
                    0x001 => ExecResult::Halt, // EBREAK
                    0x105 => ExecResult::Wfi,  // WFI
                    0x302 => {
                        // MRET
                        let mepc = cpu.csrs.mepc;
                        ExecResult::Jump(mepc)
                    }
                    _ => ExecResult::Exception(Exception::IllegalInstruction(0)),
                }
            } else {
                // CSR instructions
                let csr_addr = *csr;
                let old_value = cpu
                    .csrs
                    .read(csr_addr, cpu.cycle_count, cpu.instret)
                    .unwrap_or(0);
                let rs1_val = if *funct3 >= system_op::CSRRWI {
                    *rs1 as u32 // Immediate form uses rs1 field as immediate
                } else {
                    cpu.read_reg(*rs1)
                };

                let new_value = match *funct3 {
                    system_op::CSRRW | system_op::CSRRWI => rs1_val,
                    system_op::CSRRS | system_op::CSRRSI => old_value | rs1_val,
                    system_op::CSRRC | system_op::CSRRCI => old_value & !rs1_val,
                    _ => {
                        return ExecResult::Exception(Exception::IllegalInstruction(0));
                    }
                };

                // Only write if rs1 != 0 for set/clear, always write for swap
                let should_write = match *funct3 {
                    system_op::CSRRW | system_op::CSRRWI => true,
                    system_op::CSRRS | system_op::CSRRSI | system_op::CSRRC | system_op::CSRRCI => {
                        *rs1 != 0
                    }
                    _ => false,
                };

                if should_write {
                    cpu.csrs.write(csr_addr, new_value);
                }
                cpu.write_reg(*rd, old_value);
                ExecResult::Continue
            }
        }

        #[cfg(feature = "ext_c")]
        Instruction::Compressed(_) => {
            // TODO: Implement compressed instruction expansion
            ExecResult::Exception(Exception::IllegalInstruction(0))
        }

        Instruction::Invalid(bits) => ExecResult::Exception(Exception::IllegalInstruction(*bits)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bus::BusConfig;
    use crate::decode::decode;

    fn setup() -> (CpuState, Bus) {
        let cpu = CpuState::new(0);
        let config = BusConfig {
            rom_base: 0x0000_0000,
            rom_size: 0x1000,
            ram_base: 0x2000_0000,
            ram_size: 0x1000,
        };
        let bus = Bus::new(&config);
        (cpu, bus)
    }

    #[test]
    fn test_addi() {
        let (mut cpu, mut bus) = setup();
        cpu.write_reg(1, 10);
        // addi x2, x1, 5
        let insn = Instruction::OpImm {
            funct3: alu_imm_op::ADDI,
            rd: 2,
            rs1: 1,
            imm: 5,
        };
        let result = execute(&mut cpu, &mut bus, &insn);
        assert_eq!(result, ExecResult::Continue);
        assert_eq!(cpu.read_reg(2), 15);
    }

    #[test]
    fn test_add() {
        let (mut cpu, mut bus) = setup();
        cpu.write_reg(1, 100);
        cpu.write_reg(2, 200);
        let insn = Instruction::Op {
            funct3: alu_reg_op::ADD_SUB,
            funct7: 0x00,
            rd: 3,
            rs1: 1,
            rs2: 2,
        };
        let result = execute(&mut cpu, &mut bus, &insn);
        assert_eq!(result, ExecResult::Continue);
        assert_eq!(cpu.read_reg(3), 300);
    }

    #[test]
    fn test_sub() {
        let (mut cpu, mut bus) = setup();
        cpu.write_reg(1, 100);
        cpu.write_reg(2, 30);
        let insn = Instruction::Op {
            funct3: alu_reg_op::ADD_SUB,
            funct7: 0x20,
            rd: 3,
            rs1: 1,
            rs2: 2,
        };
        let result = execute(&mut cpu, &mut bus, &insn);
        assert_eq!(result, ExecResult::Continue);
        assert_eq!(cpu.read_reg(3), 70);
    }

    #[test]
    fn test_lui() {
        let (mut cpu, mut bus) = setup();
        let insn = Instruction::Lui {
            rd: 1,
            imm: 0x12345000,
        };
        let result = execute(&mut cpu, &mut bus, &insn);
        assert_eq!(result, ExecResult::Continue);
        assert_eq!(cpu.read_reg(1), 0x12345000);
    }

    #[test]
    fn test_jal() {
        let (mut cpu, mut bus) = setup();
        cpu.pc = 0x1000;
        let insn = Instruction::Jal { rd: 1, imm: 0x100 };
        let result = execute(&mut cpu, &mut bus, &insn);
        assert_eq!(result, ExecResult::Jump(0x1100));
        assert_eq!(cpu.read_reg(1), 0x1004); // Return address
    }

    #[test]
    fn test_beq_taken() {
        let (mut cpu, mut bus) = setup();
        cpu.pc = 0x1000;
        cpu.write_reg(1, 42);
        cpu.write_reg(2, 42);
        let insn = Instruction::Branch {
            funct3: branch_op::BEQ,
            rs1: 1,
            rs2: 2,
            imm: 0x20,
        };
        let result = execute(&mut cpu, &mut bus, &insn);
        assert_eq!(result, ExecResult::Jump(0x1020));
    }

    #[test]
    fn test_beq_not_taken() {
        let (mut cpu, mut bus) = setup();
        cpu.pc = 0x1000;
        cpu.write_reg(1, 42);
        cpu.write_reg(2, 43);
        let insn = Instruction::Branch {
            funct3: branch_op::BEQ,
            rs1: 1,
            rs2: 2,
            imm: 0x20,
        };
        let result = execute(&mut cpu, &mut bus, &insn);
        assert_eq!(result, ExecResult::Continue);
    }

    #[test]
    fn test_load_store() {
        let (mut cpu, mut bus) = setup();
        cpu.write_reg(1, 0x2000_0000); // Base address in RAM
        cpu.write_reg(2, 0xDEAD_BEEF);

        // Store word
        let store = Instruction::Store {
            funct3: store_op::SW,
            rs1: 1,
            rs2: 2,
            imm: 0,
        };
        let result = execute(&mut cpu, &mut bus, &store);
        assert_eq!(result, ExecResult::Continue);

        // Load word
        let load = Instruction::Load {
            funct3: load_op::LW,
            rd: 3,
            rs1: 1,
            imm: 0,
        };
        let result = execute(&mut cpu, &mut bus, &load);
        assert_eq!(result, ExecResult::Continue);
        assert_eq!(cpu.read_reg(3), 0xDEAD_BEEF);
    }

    #[test]
    fn test_decode_execute_integration() {
        let (mut cpu, mut bus) = setup();
        cpu.write_reg(2, 100);

        // addi x1, x2, 50 (encoded)
        let bits = 0x032_10_093_u32;
        let insn = decode(bits);
        let result = execute(&mut cpu, &mut bus, &insn);
        assert_eq!(result, ExecResult::Continue);
        assert_eq!(cpu.read_reg(1), 150);
    }
}
