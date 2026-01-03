//! RISC-V instruction decoder.
//!
//! Decodes 32-bit instruction words into the `Instruction` enum.
//! Supports RV32I base ISA with optional M and C extensions.

// Opcode patterns like 0b0110111 are clearer without underscores
#![allow(clippy::unreadable_literal)]

use serde::{Deserialize, Serialize};

/// Decoded RISC-V instruction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Instruction {
    // =========================================================================
    // RV32I Base Integer Instructions
    // =========================================================================
    /// Load Upper Immediate: rd = imm << 12
    Lui { rd: u8, imm: u32 },

    /// Add Upper Immediate to PC: rd = pc + (imm << 12)
    Auipc { rd: u8, imm: u32 },

    /// Jump and Link: rd = pc + 4; pc = pc + imm
    Jal { rd: u8, imm: i32 },

    /// Jump and Link Register: rd = pc + 4; pc = (rs1 + imm) & ~1
    Jalr { rd: u8, rs1: u8, imm: i32 },

    /// Conditional Branch
    Branch {
        funct3: u8,
        rs1: u8,
        rs2: u8,
        imm: i32,
    },

    /// Load from memory
    Load {
        funct3: u8,
        rd: u8,
        rs1: u8,
        imm: i32,
    },

    /// Store to memory
    Store {
        funct3: u8,
        rs1: u8,
        rs2: u8,
        imm: i32,
    },

    /// Register-Immediate ALU operation
    OpImm {
        funct3: u8,
        rd: u8,
        rs1: u8,
        imm: i32,
    },

    /// Register-Register ALU operation
    Op {
        funct3: u8,
        funct7: u8,
        rd: u8,
        rs1: u8,
        rs2: u8,
    },

    /// Memory fence
    Fence { pred: u8, succ: u8 },

    /// Environment call / break / CSR operations
    System {
        funct3: u8,
        rd: u8,
        rs1: u8,
        csr: u16,
    },

    // =========================================================================
    // RV32M Multiply/Divide Extension
    // =========================================================================
    /// Multiply/Divide operation (funct7 = 0x01)
    #[cfg(feature = "ext_m")]
    MulDiv {
        funct3: u8,
        rd: u8,
        rs1: u8,
        rs2: u8,
    },

    // =========================================================================
    // RV32C Compressed Instructions
    // =========================================================================
    /// Compressed instruction (16-bit)
    #[cfg(feature = "ext_c")]
    Compressed(CompressedInsn),

    /// Invalid or unrecognized instruction
    Invalid(u32),
}

/// Compressed instruction variants (RV32C).
#[cfg(feature = "ext_c")]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompressedInsn {
    // Lots of variants - to be implemented
    /// Placeholder for now
    Unknown(u16),
}

/// Branch comparison operations (funct3 encoding).
pub mod branch_op {
    pub const BEQ: u8 = 0b000;
    pub const BNE: u8 = 0b001;
    pub const BLT: u8 = 0b100;
    pub const BGE: u8 = 0b101;
    pub const BLTU: u8 = 0b110;
    pub const BGEU: u8 = 0b111;
}

/// Load operations (funct3 encoding).
pub mod load_op {
    pub const LB: u8 = 0b000;
    pub const LH: u8 = 0b001;
    pub const LW: u8 = 0b010;
    pub const LBU: u8 = 0b100;
    pub const LHU: u8 = 0b101;
}

/// Store operations (funct3 encoding).
pub mod store_op {
    pub const SB: u8 = 0b000;
    pub const SH: u8 = 0b001;
    pub const SW: u8 = 0b010;
}

/// ALU immediate operations (funct3 encoding).
pub mod alu_imm_op {
    pub const ADDI: u8 = 0b000;
    pub const SLTI: u8 = 0b010;
    pub const SLTIU: u8 = 0b011;
    pub const XORI: u8 = 0b100;
    pub const ORI: u8 = 0b110;
    pub const ANDI: u8 = 0b111;
    pub const SLLI: u8 = 0b001;
    pub const SRXI: u8 = 0b101; // SRLI or SRAI depending on funct7
}

/// ALU register operations (funct3 encoding).
pub mod alu_reg_op {
    pub const ADD_SUB: u8 = 0b000; // ADD or SUB depending on funct7
    pub const SLL: u8 = 0b001;
    pub const SLT: u8 = 0b010;
    pub const SLTU: u8 = 0b011;
    pub const XOR: u8 = 0b100;
    pub const SRX: u8 = 0b101; // SRL or SRA depending on funct7
    pub const OR: u8 = 0b110;
    pub const AND: u8 = 0b111;
}

/// Multiply/divide operations (funct3 encoding, M extension).
#[cfg(feature = "ext_m")]
pub mod muldiv_op {
    pub const MUL: u8 = 0b000;
    pub const MULH: u8 = 0b001;
    pub const MULHSU: u8 = 0b010;
    pub const MULHU: u8 = 0b011;
    pub const DIV: u8 = 0b100;
    pub const DIVU: u8 = 0b101;
    pub const REM: u8 = 0b110;
    pub const REMU: u8 = 0b111;
}

/// System/CSR operations (funct3 encoding).
pub mod system_op {
    pub const PRIV: u8 = 0b000; // ECALL, EBREAK, xRET, WFI
    pub const CSRRW: u8 = 0b001;
    pub const CSRRS: u8 = 0b010;
    pub const CSRRC: u8 = 0b011;
    pub const CSRRWI: u8 = 0b101;
    pub const CSRRSI: u8 = 0b110;
    pub const CSRRCI: u8 = 0b111;
}

/// Decode a 32-bit instruction word.
#[must_use]
pub fn decode(bits: u32) -> Instruction {
    let opcode = bits & 0x7f;

    match opcode {
        // LUI
        0b0110111 => {
            let rd = extract_rd(bits);
            let imm = bits & 0xFFFF_F000;
            Instruction::Lui { rd, imm }
        }

        // AUIPC
        0b0010111 => {
            let rd = extract_rd(bits);
            let imm = bits & 0xFFFF_F000;
            Instruction::Auipc { rd, imm }
        }

        // JAL
        0b1101111 => {
            let rd = extract_rd(bits);
            let imm = extract_j_imm(bits);
            Instruction::Jal { rd, imm }
        }

        // JALR
        0b1100111 => {
            let rd = extract_rd(bits);
            let rs1 = extract_rs1(bits);
            let imm = extract_i_imm(bits);
            Instruction::Jalr { rd, rs1, imm }
        }

        // BRANCH
        0b1100011 => {
            let funct3 = extract_funct3(bits);
            let rs1 = extract_rs1(bits);
            let rs2 = extract_rs2(bits);
            let imm = extract_b_imm(bits);
            Instruction::Branch {
                funct3,
                rs1,
                rs2,
                imm,
            }
        }

        // LOAD
        0b0000011 => {
            let funct3 = extract_funct3(bits);
            let rd = extract_rd(bits);
            let rs1 = extract_rs1(bits);
            let imm = extract_i_imm(bits);
            Instruction::Load {
                funct3,
                rd,
                rs1,
                imm,
            }
        }

        // STORE
        0b0100011 => {
            let funct3 = extract_funct3(bits);
            let rs1 = extract_rs1(bits);
            let rs2 = extract_rs2(bits);
            let imm = extract_s_imm(bits);
            Instruction::Store {
                funct3,
                rs1,
                rs2,
                imm,
            }
        }

        // OP-IMM
        0b0010011 => {
            let funct3 = extract_funct3(bits);
            let rd = extract_rd(bits);
            let rs1 = extract_rs1(bits);
            let imm = extract_i_imm(bits);
            Instruction::OpImm {
                funct3,
                rd,
                rs1,
                imm,
            }
        }

        // OP
        0b0110011 => {
            let funct3 = extract_funct3(bits);
            let funct7 = extract_funct7(bits);
            let rd = extract_rd(bits);
            let rs1 = extract_rs1(bits);
            let rs2 = extract_rs2(bits);

            // Check for M extension multiply/divide
            #[cfg(feature = "ext_m")]
            if funct7 == 0x01 {
                return Instruction::MulDiv {
                    funct3,
                    rd,
                    rs1,
                    rs2,
                };
            }

            Instruction::Op {
                funct3,
                funct7,
                rd,
                rs1,
                rs2,
            }
        }

        // MISC-MEM (FENCE)
        0b0001111 => {
            let pred = ((bits >> 24) & 0xf) as u8;
            let succ = ((bits >> 20) & 0xf) as u8;
            Instruction::Fence { pred, succ }
        }

        // SYSTEM (ECALL, EBREAK, CSR)
        0b1110011 => {
            let funct3 = extract_funct3(bits);
            let rd = extract_rd(bits);
            let rs1 = extract_rs1(bits);
            let csr = ((bits >> 20) & 0xfff) as u16;
            Instruction::System {
                funct3,
                rd,
                rs1,
                csr,
            }
        }

        _ => Instruction::Invalid(bits),
    }
}

// Helper functions to extract instruction fields

#[inline]
fn extract_rd(bits: u32) -> u8 {
    ((bits >> 7) & 0x1f) as u8
}

#[inline]
fn extract_rs1(bits: u32) -> u8 {
    ((bits >> 15) & 0x1f) as u8
}

#[inline]
fn extract_rs2(bits: u32) -> u8 {
    ((bits >> 20) & 0x1f) as u8
}

#[inline]
fn extract_funct3(bits: u32) -> u8 {
    ((bits >> 12) & 0x7) as u8
}

#[inline]
fn extract_funct7(bits: u32) -> u8 {
    ((bits >> 25) & 0x7f) as u8
}

/// Extract I-type immediate (sign-extended).
#[inline]
fn extract_i_imm(bits: u32) -> i32 {
    (bits as i32) >> 20
}

/// Extract S-type immediate (sign-extended).
#[inline]
fn extract_s_imm(bits: u32) -> i32 {
    let imm11_5 = (bits >> 25) & 0x7f;
    let imm4_0 = (bits >> 7) & 0x1f;
    let imm = (imm11_5 << 5) | imm4_0;
    // Sign extend from 12 bits
    ((imm as i32) << 20) >> 20
}

/// Extract B-type immediate (sign-extended, scaled by 2).
#[inline]
fn extract_b_imm(bits: u32) -> i32 {
    let imm12 = (bits >> 31) & 1;
    let imm11 = (bits >> 7) & 1;
    let imm10_5 = (bits >> 25) & 0x3f;
    let imm4_1 = (bits >> 8) & 0xf;
    let imm = (imm12 << 12) | (imm11 << 11) | (imm10_5 << 5) | (imm4_1 << 1);
    // Sign extend from 13 bits
    ((imm as i32) << 19) >> 19
}

/// Extract J-type immediate (sign-extended, scaled by 2).
#[inline]
fn extract_j_imm(bits: u32) -> i32 {
    let imm20 = (bits >> 31) & 1;
    let imm19_12 = (bits >> 12) & 0xff;
    let imm11 = (bits >> 20) & 1;
    let imm10_1 = (bits >> 21) & 0x3ff;
    let imm = (imm20 << 20) | (imm19_12 << 12) | (imm11 << 11) | (imm10_1 << 1);
    // Sign extend from 21 bits
    ((imm as i32) << 11) >> 11
}

/// Disassemble an instruction to a string.
#[must_use]
#[allow(clippy::too_many_lines)] // One match arm per instruction type is clearest
pub fn disassemble(insn: &Instruction) -> String {
    match insn {
        Instruction::Lui { rd, imm } => {
            let upper = imm >> 12;
            format!("lui x{rd}, 0x{upper:x}")
        }
        Instruction::Auipc { rd, imm } => {
            let upper = imm >> 12;
            format!("auipc x{rd}, 0x{upper:x}")
        }
        Instruction::Jal { rd, imm } => format!("jal x{rd}, {imm}"),
        Instruction::Jalr { rd, rs1, imm } => format!("jalr x{rd}, {imm}(x{rs1})"),

        Instruction::Branch {
            funct3,
            rs1,
            rs2,
            imm,
        } => {
            let op = match *funct3 {
                branch_op::BEQ => "beq",
                branch_op::BNE => "bne",
                branch_op::BLT => "blt",
                branch_op::BGE => "bge",
                branch_op::BLTU => "bltu",
                branch_op::BGEU => "bgeu",
                _ => "b???",
            };
            format!("{op} x{rs1}, x{rs2}, {imm}")
        }

        Instruction::Load {
            funct3,
            rd,
            rs1,
            imm,
        } => {
            let op = match *funct3 {
                load_op::LB => "lb",
                load_op::LH => "lh",
                load_op::LW => "lw",
                load_op::LBU => "lbu",
                load_op::LHU => "lhu",
                _ => "l???",
            };
            format!("{op} x{rd}, {imm}(x{rs1})")
        }

        Instruction::Store {
            funct3,
            rs1,
            rs2,
            imm,
        } => {
            let op = match *funct3 {
                store_op::SB => "sb",
                store_op::SH => "sh",
                store_op::SW => "sw",
                _ => "s???",
            };
            format!("{op} x{rs2}, {imm}(x{rs1})")
        }

        Instruction::OpImm {
            funct3,
            rd,
            rs1,
            imm,
        } => {
            let op = match *funct3 {
                alu_imm_op::ADDI => "addi",
                alu_imm_op::SLTI => "slti",
                alu_imm_op::SLTIU => "sltiu",
                alu_imm_op::XORI => "xori",
                alu_imm_op::ORI => "ori",
                alu_imm_op::ANDI => "andi",
                alu_imm_op::SLLI => "slli",
                alu_imm_op::SRXI => {
                    if (*imm >> 10) & 1 == 0 {
                        "srli"
                    } else {
                        "srai"
                    }
                }
                _ => "???i",
            };
            format!("{op} x{rd}, x{rs1}, {imm}")
        }

        Instruction::Op {
            funct3,
            funct7,
            rd,
            rs1,
            rs2,
        } => {
            let op = match (*funct3, *funct7) {
                (alu_reg_op::ADD_SUB, 0x00) => "add",
                (alu_reg_op::ADD_SUB, 0x20) => "sub",
                (alu_reg_op::SLL, 0x00) => "sll",
                (alu_reg_op::SLT, 0x00) => "slt",
                (alu_reg_op::SLTU, 0x00) => "sltu",
                (alu_reg_op::XOR, 0x00) => "xor",
                (alu_reg_op::SRX, 0x00) => "srl",
                (alu_reg_op::SRX, 0x20) => "sra",
                (alu_reg_op::OR, 0x00) => "or",
                (alu_reg_op::AND, 0x00) => "and",
                _ => "???",
            };
            format!("{op} x{rd}, x{rs1}, x{rs2}")
        }

        #[cfg(feature = "ext_m")]
        Instruction::MulDiv {
            funct3,
            rd,
            rs1,
            rs2,
        } => {
            let op = match *funct3 {
                muldiv_op::MUL => "mul",
                muldiv_op::MULH => "mulh",
                muldiv_op::MULHSU => "mulhsu",
                muldiv_op::MULHU => "mulhu",
                muldiv_op::DIV => "div",
                muldiv_op::DIVU => "divu",
                muldiv_op::REM => "rem",
                muldiv_op::REMU => "remu",
                _ => "m???",
            };
            format!("{op} x{rd}, x{rs1}, x{rs2}")
        }

        Instruction::Fence { pred, succ } => format!("fence {pred}, {succ}"),

        Instruction::System {
            funct3,
            rd,
            rs1,
            csr,
        } => {
            if *funct3 == system_op::PRIV {
                match *csr {
                    0x000 => "ecall".into(),
                    0x001 => "ebreak".into(),
                    0x302 => "mret".into(),
                    0x105 => "wfi".into(),
                    _ => format!("system 0x{csr:03x}"),
                }
            } else {
                let op = match *funct3 {
                    system_op::CSRRW => "csrrw",
                    system_op::CSRRS => "csrrs",
                    system_op::CSRRC => "csrrc",
                    system_op::CSRRWI => "csrrwi",
                    system_op::CSRRSI => "csrrsi",
                    system_op::CSRRCI => "csrrci",
                    _ => "csr???",
                };
                format!("{op} x{rd}, 0x{csr:03x}, x{rs1}")
            }
        }

        #[cfg(feature = "ext_c")]
        Instruction::Compressed(_) => "c.???".into(),

        Instruction::Invalid(bits) => format!("invalid 0x{bits:08x}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_lui() {
        // lui x1, 0x12345
        let bits = 0x12345_0b7;
        let insn = decode(bits);
        assert_eq!(
            insn,
            Instruction::Lui {
                rd: 1,
                imm: 0x12345000
            }
        );
    }

    #[test]
    fn test_decode_addi() {
        // addi x1, x2, 100
        let bits = 0x064_10_093; // imm=100, rs1=2, funct3=0, rd=1, opcode=0010011
        let insn = decode(bits);
        assert_eq!(
            insn,
            Instruction::OpImm {
                funct3: 0,
                rd: 1,
                rs1: 2,
                imm: 100
            }
        );
    }

    #[test]
    fn test_decode_negative_imm() {
        // addi x1, x0, -1
        let bits = 0xfff_00_093; // imm=-1 (0xfff sign-extended), rs1=0, rd=1
        let insn = decode(bits);
        assert_eq!(
            insn,
            Instruction::OpImm {
                funct3: 0,
                rd: 1,
                rs1: 0,
                imm: -1
            }
        );
    }

    #[test]
    fn test_decode_jal() {
        // jal x1, 0x100
        // J-imm encoding: imm[20|10:1|11|19:12]
        let bits = 0x100_000_ef; // This needs proper encoding
        let insn = decode(bits);
        if let Instruction::Jal { rd, imm: _ } = insn {
            assert_eq!(rd, 1);
        } else {
            panic!("Expected Jal instruction");
        }
    }

    #[test]
    fn test_disassemble_add() {
        let insn = Instruction::Op {
            funct3: 0,
            funct7: 0,
            rd: 1,
            rs1: 2,
            rs2: 3,
        };
        assert_eq!(disassemble(&insn), "add x1, x2, x3");
    }

    #[test]
    fn test_disassemble_sub() {
        let insn = Instruction::Op {
            funct3: 0,
            funct7: 0x20,
            rd: 5,
            rs1: 6,
            rs2: 7,
        };
        assert_eq!(disassemble(&insn), "sub x5, x6, x7");
    }
}
