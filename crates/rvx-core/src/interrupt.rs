//! Interrupt controller.
//!
//! Manages pending interrupts from peripherals and coordinates with CPU CSRs
//! to determine when interrupts should be taken.

use serde::{Deserialize, Serialize};

use crate::bus::IrqSignal;
use crate::cpu::CpuState;
use crate::csr::{mcause, mie_mip};

/// Interrupt controller.
///
/// Manages external interrupt signals and coordinates with the CPU's
/// interrupt enable/pending CSRs.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InterruptController {
    /// Pending external interrupts (directly asserted by peripherals).
    pending: u32,

    /// Priority levels for each interrupt (0-255, higher = higher priority).
    priorities: [u8; 32],

    /// Priority threshold (interrupts at or below this level are masked).
    threshold: u8,
}

impl InterruptController {
    /// Create a new interrupt controller.
    #[must_use]
    pub fn new() -> Self {
        Self {
            pending: 0,
            priorities: [1; 32], // Default priority 1
            threshold: 0,
        }
    }

    /// Signal an interrupt from a peripheral.
    pub fn signal(&mut self, irq: IrqSignal) {
        if irq.level {
            self.pending |= 1 << irq.irq_num;
        } else {
            self.pending &= !(1 << irq.irq_num);
        }
    }

    /// Process multiple interrupt signals.
    pub fn process_signals(&mut self, signals: &[IrqSignal]) {
        for signal in signals {
            self.signal(*signal);
        }
    }

    /// Set the priority for an interrupt.
    pub fn set_priority(&mut self, irq: u8, priority: u8) {
        if (irq as usize) < self.priorities.len() {
            self.priorities[irq as usize] = priority;
        }
    }

    /// Set the priority threshold.
    pub fn set_threshold(&mut self, threshold: u8) {
        self.threshold = threshold;
    }

    /// Check if any interrupt should be taken given current CPU state.
    ///
    /// Returns the interrupt number if one should be taken, or None.
    #[must_use]
    pub fn check_pending(&self, cpu: &CpuState) -> Option<u8> {
        // Check global interrupt enable (mstatus.MIE)
        if !cpu.csrs.interrupts_enabled() {
            return None;
        }

        // Combine hardware pending with software pending (mip)
        // External interrupts are typically mapped to MEIE (bit 11)
        // We'll map our pending bits to the upper bits of mip
        let hw_pending = self.pending;

        // Check machine external interrupt enable
        if (cpu.csrs.mie & mie_mip::MEIE) == 0 {
            return None;
        }

        // Check if any external interrupt is pending and above threshold
        if hw_pending == 0 {
            return None;
        }

        // Find highest priority pending interrupt
        self.find_highest_priority_pending(hw_pending)
    }

    /// Find the highest priority pending interrupt above threshold.
    fn find_highest_priority_pending(&self, pending_mask: u32) -> Option<u8> {
        let mut best_irq: Option<u8> = None;
        let mut best_priority: u8 = 0;

        for i in 0..32 {
            let is_pending = (pending_mask >> i) & 1 != 0;
            if !is_pending {
                continue;
            }
            let priority = self.priorities[i];
            let above_threshold = priority > self.threshold;
            let is_higher_priority = priority > best_priority;
            if above_threshold && is_higher_priority {
                best_priority = priority;
                best_irq = Some(i as u8);
            }
        }

        best_irq
    }

    /// Get the mcause value for a machine external interrupt.
    #[must_use]
    pub fn mcause_for_irq(_irq: u8) -> u32 {
        // All external interrupts use the MEI cause code
        mcause::MEI
    }

    /// Acknowledge an interrupt (clear pending bit).
    pub fn acknowledge(&mut self, irq: u8) {
        self.pending &= !(1 << irq);
    }

    /// Get raw pending interrupt mask.
    #[must_use]
    pub fn pending(&self) -> u32 {
        self.pending
    }

    /// Reset the interrupt controller.
    pub fn reset(&mut self) {
        self.pending = 0;
    }
}

/// Check for pending software/timer interrupts from CSRs.
///
/// Returns the mcause value if an interrupt should be taken.
#[must_use]
pub fn check_csr_interrupts(cpu: &CpuState) -> Option<u32> {
    if !cpu.csrs.interrupts_enabled() {
        return None;
    }

    let enabled = cpu.csrs.mie;
    let pending = cpu.csrs.mip;
    let active = enabled & pending;

    // Priority: MEI > MSI > MTI
    if (active & mie_mip::MEIE) != 0 {
        return Some(mcause::MEI);
    }
    if (active & mie_mip::MSIE) != 0 {
        return Some(mcause::MSI);
    }
    if (active & mie_mip::MTIE) != 0 {
        return Some(mcause::MTI);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_signal_assert_deassert() {
        let mut ic = InterruptController::new();

        ic.signal(IrqSignal {
            irq_num: 5,
            level: true,
        });
        assert_eq!(ic.pending & (1 << 5), 1 << 5);

        ic.signal(IrqSignal {
            irq_num: 5,
            level: false,
        });
        assert_eq!(ic.pending & (1 << 5), 0);
    }

    #[test]
    fn test_interrupt_disabled() {
        let ic = InterruptController::new();
        let cpu = CpuState::new(0);

        // mstatus.MIE = 0, should not take interrupt
        assert!(ic.check_pending(&cpu).is_none());
    }

    #[test]
    fn test_interrupt_enabled() {
        let mut ic = InterruptController::new();
        let mut cpu = CpuState::new(0);

        // Enable interrupts globally and for external
        cpu.csrs.mstatus = crate::csr::mstatus::MIE;
        cpu.csrs.mie = mie_mip::MEIE;

        // Signal interrupt
        ic.signal(IrqSignal {
            irq_num: 3,
            level: true,
        });

        // Should return the pending interrupt
        assert_eq!(ic.check_pending(&cpu), Some(3));
    }

    #[test]
    fn test_priority_threshold() {
        let mut ic = InterruptController::new();
        let mut cpu = CpuState::new(0);

        cpu.csrs.mstatus = crate::csr::mstatus::MIE;
        cpu.csrs.mie = mie_mip::MEIE;

        // Set priority for IRQ 5 to 2
        ic.set_priority(5, 2);
        ic.signal(IrqSignal {
            irq_num: 5,
            level: true,
        });

        // Threshold 0: should fire
        assert_eq!(ic.check_pending(&cpu), Some(5));

        // Threshold 3: should not fire (priority 2 <= threshold 3)
        ic.set_threshold(3);
        assert!(ic.check_pending(&cpu).is_none());

        // Threshold 1: should fire (priority 2 > threshold 1)
        ic.set_threshold(1);
        assert_eq!(ic.check_pending(&cpu), Some(5));
    }

    #[test]
    fn test_acknowledge() {
        let mut ic = InterruptController::new();

        ic.signal(IrqSignal {
            irq_num: 7,
            level: true,
        });
        assert_ne!(ic.pending & (1 << 7), 0);

        ic.acknowledge(7);
        assert_eq!(ic.pending & (1 << 7), 0);
    }
}
