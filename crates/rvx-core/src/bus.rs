//! Memory bus and peripheral interface.
//!
//! Provides the memory-mapped I/O infrastructure including:
//! - `Peripheral` trait for implementing memory-mapped devices
//! - `Bus` for routing memory accesses to the appropriate handler
//! - RAM and ROM region management

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::any::Any;
use core::ops::Range;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Memory access size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccessSize {
    /// 8-bit byte access.
    Byte,
    /// 16-bit halfword access.
    HalfWord,
    /// 32-bit word access.
    Word,
}

impl AccessSize {
    /// Size in bytes.
    #[must_use]
    pub const fn bytes(self) -> u32 {
        match self {
            Self::Byte => 1,
            Self::HalfWord => 2,
            Self::Word => 4,
        }
    }

    /// Check if an address is naturally aligned for this access size.
    #[must_use]
    pub const fn is_aligned(self, addr: u32) -> bool {
        (addr & (self.bytes() - 1)) == 0
    }
}

/// Bus transaction errors.
#[derive(Debug, Clone, Error)]
pub enum BusError {
    /// Address is not mapped to any memory region or peripheral.
    #[error("unmapped address: 0x{0:08X}")]
    UnmappedAddress(u32),

    /// Access is not naturally aligned.
    #[error("misaligned {size:?} access at 0x{addr:08X}")]
    MisalignedAccess {
        /// The address accessed.
        addr: u32,
        /// The size of the access.
        size: AccessSize,
    },

    /// Attempted write to read-only memory.
    #[error("write to read-only address: 0x{0:08X}")]
    ReadOnly(u32),

    /// Attempted read from write-only register.
    #[error("read from write-only address: 0x{0:08X}")]
    WriteOnly(u32),

    /// Peripheral-specific error.
    #[error("device error: {0}")]
    DeviceError(String),
}

/// Result type for bus operations.
pub type BusResult<T> = Result<T, BusError>;

/// Interrupt signal from a peripheral.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IrqSignal {
    /// IRQ number (0-31 typically).
    pub irq_num: u8,
    /// Level: true = assert, false = deassert.
    pub level: bool,
}

/// Type-erased peripheral snapshot for time-travel debugging.
///
/// Peripherals implement this trait to enable state capture and restore.
pub trait PeripheralSnapshot: Send + Sync {
    /// Convert to bytes for storage.
    fn to_bytes(&self) -> Vec<u8>;

    /// Type identifier for deserialization.
    fn type_id(&self) -> &'static str;

    /// Downcast to concrete type.
    fn as_any(&self) -> &dyn Any;
}

/// Trait for memory-mapped peripherals.
///
/// Implementors provide register read/write handling and can generate
/// interrupt signals. All peripherals must be serializable for snapshots.
pub trait Peripheral: Send {
    /// Unique name for this peripheral instance (e.g., "UART0", "TIMER1").
    fn name(&self) -> &str;

    /// Address range this peripheral responds to.
    ///
    /// The bus will route accesses within this range to this peripheral,
    /// with the offset relative to `range.start`.
    fn address_range(&self) -> Range<u32>;

    /// Handle a read from the peripheral.
    ///
    /// # Arguments
    /// * `offset` - Byte offset from the peripheral's base address
    /// * `size` - Access size (byte, halfword, word)
    ///
    /// # Returns
    /// The value read, zero-extended to 32 bits.
    fn read(&mut self, offset: u32, size: AccessSize) -> BusResult<u32>;

    /// Handle a write to the peripheral.
    ///
    /// # Arguments
    /// * `offset` - Byte offset from the peripheral's base address
    /// * `size` - Access size (byte, halfword, word)
    /// * `value` - Value to write (only lower bits used for sub-word access)
    fn write(&mut self, offset: u32, size: AccessSize, value: u32) -> BusResult<()>;

    /// Advance peripheral state by the given number of cycles.
    ///
    /// Called after each instruction. Peripherals with timers or FIFOs
    /// should update their state and return any interrupt signal changes.
    ///
    /// # Returns
    /// `Some(signal)` if the peripheral wants to change an interrupt line.
    fn tick(&mut self, cycles: u64) -> Option<IrqSignal>;

    /// Reset peripheral to power-on state.
    fn reset(&mut self);

    /// Capture current state for time-travel debugging.
    fn snapshot(&self) -> Box<dyn PeripheralSnapshot>;

    /// Restore state from a previous snapshot.
    ///
    /// # Panics
    /// May panic if the snapshot type doesn't match this peripheral.
    fn restore(&mut self, snapshot: &dyn PeripheralSnapshot);
}

/// Bus configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusConfig {
    /// ROM base address.
    pub rom_base: u32,
    /// ROM size in bytes.
    pub rom_size: u32,
    /// RAM base address.
    pub ram_base: u32,
    /// RAM size in bytes.
    pub ram_size: u32,
}

impl Default for BusConfig {
    fn default() -> Self {
        Self {
            rom_base: 0x0000_0000,
            rom_size: 0x0001_0000, // 64KB
            ram_base: 0x0002_0000,
            ram_size: 0x0001_0000, // 64KB
        }
    }
}

/// Memory region (RAM or ROM).
#[derive(Clone, Serialize, Deserialize)]
pub struct MemoryRegion {
    base: u32,
    data: Vec<u8>,
    read_only: bool,
}

impl MemoryRegion {
    /// Create a new memory region.
    #[must_use]
    pub fn new(base: u32, size: u32, read_only: bool) -> Self {
        Self {
            base,
            data: alloc::vec![0; size as usize],
            read_only,
        }
    }

    /// Check if an address falls within this region.
    #[inline]
    #[must_use]
    pub fn contains(&self, addr: u32) -> bool {
        addr >= self.base && addr < self.base + self.data.len() as u32
    }

    /// Get the address range of this region.
    #[must_use]
    pub fn range(&self) -> Range<u32> {
        self.base..self.base + self.data.len() as u32
    }

    /// Read from the memory region.
    pub fn read(&self, addr: u32, size: AccessSize) -> BusResult<u32> {
        if !size.is_aligned(addr) {
            return Err(BusError::MisalignedAccess { addr, size });
        }

        let offset = (addr - self.base) as usize;
        let value = match size {
            AccessSize::Byte => u32::from(self.data[offset]),
            AccessSize::HalfWord => {
                u32::from(self.data[offset]) | (u32::from(self.data[offset + 1]) << 8)
            }
            AccessSize::Word => {
                u32::from(self.data[offset])
                    | (u32::from(self.data[offset + 1]) << 8)
                    | (u32::from(self.data[offset + 2]) << 16)
                    | (u32::from(self.data[offset + 3]) << 24)
            }
        };
        Ok(value)
    }

    /// Write to the memory region.
    pub fn write(&mut self, addr: u32, size: AccessSize, value: u32) -> BusResult<()> {
        if self.read_only {
            return Err(BusError::ReadOnly(addr));
        }

        if !size.is_aligned(addr) {
            return Err(BusError::MisalignedAccess { addr, size });
        }

        let offset = (addr - self.base) as usize;
        match size {
            AccessSize::Byte => {
                self.data[offset] = value as u8;
            }
            AccessSize::HalfWord => {
                self.data[offset] = value as u8;
                self.data[offset + 1] = (value >> 8) as u8;
            }
            AccessSize::Word => {
                self.data[offset] = value as u8;
                self.data[offset + 1] = (value >> 8) as u8;
                self.data[offset + 2] = (value >> 16) as u8;
                self.data[offset + 3] = (value >> 24) as u8;
            }
        }
        Ok(())
    }

    /// Load binary data at an offset.
    pub fn load(&mut self, offset: u32, data: &[u8]) {
        let start = offset as usize;
        let end = start + data.len();
        self.data[start..end].copy_from_slice(data);
    }

    /// Get raw data slice.
    #[must_use]
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Get mutable raw data slice.
    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }
}

/// Memory bus managing address space.
pub struct Bus {
    rom: MemoryRegion,
    ram: MemoryRegion,
    peripherals: Vec<Box<dyn Peripheral>>,
}

impl Bus {
    /// Create a new bus with the given configuration.
    #[must_use]
    pub fn new(config: &BusConfig) -> Self {
        Self {
            rom: MemoryRegion::new(config.rom_base, config.rom_size, true),
            ram: MemoryRegion::new(config.ram_base, config.ram_size, false),
            peripherals: Vec::new(),
        }
    }

    /// Add a peripheral to the bus.
    ///
    /// # Panics
    /// Panics if the peripheral's address range overlaps with existing regions.
    pub fn add_peripheral(&mut self, peripheral: Box<dyn Peripheral>) {
        let new_range = peripheral.address_range();

        // Check for overlaps with ROM
        if ranges_overlap(&new_range, &self.rom.range()) {
            panic!(
                "Peripheral {} (0x{:08X}..0x{:08X}) overlaps with ROM",
                peripheral.name(),
                new_range.start,
                new_range.end
            );
        }

        // Check for overlaps with RAM
        if ranges_overlap(&new_range, &self.ram.range()) {
            panic!(
                "Peripheral {} (0x{:08X}..0x{:08X}) overlaps with RAM",
                peripheral.name(),
                new_range.start,
                new_range.end
            );
        }

        // Check for overlaps with other peripherals
        for existing in &self.peripherals {
            if ranges_overlap(&new_range, &existing.address_range()) {
                panic!(
                    "Peripheral {} overlaps with {}",
                    peripheral.name(),
                    existing.name()
                );
            }
        }

        self.peripherals.push(peripheral);
    }

    /// Read from the bus.
    pub fn read(&mut self, addr: u32, size: AccessSize) -> BusResult<u32> {
        // Check ROM
        if self.rom.contains(addr) {
            return self.rom.read(addr, size);
        }

        // Check RAM
        if self.ram.contains(addr) {
            return self.ram.read(addr, size);
        }

        // Check peripherals
        for periph in &mut self.peripherals {
            let range = periph.address_range();
            if range.contains(&addr) {
                let offset = addr - range.start;
                return periph.read(offset, size);
            }
        }

        Err(BusError::UnmappedAddress(addr))
    }

    /// Write to the bus.
    pub fn write(&mut self, addr: u32, size: AccessSize, value: u32) -> BusResult<()> {
        // Check ROM (will return ReadOnly error)
        if self.rom.contains(addr) {
            return self.rom.write(addr, size, value);
        }

        // Check RAM
        if self.ram.contains(addr) {
            return self.ram.write(addr, size, value);
        }

        // Check peripherals
        for periph in &mut self.peripherals {
            let range = periph.address_range();
            if range.contains(&addr) {
                let offset = addr - range.start;
                return periph.write(offset, size, value);
            }
        }

        Err(BusError::UnmappedAddress(addr))
    }

    /// Tick all peripherals and collect interrupt signals.
    pub fn tick(&mut self, cycles: u64) -> Vec<IrqSignal> {
        self.peripherals
            .iter_mut()
            .filter_map(|p| p.tick(cycles))
            .collect()
    }

    /// Reset all peripherals.
    pub fn reset(&mut self) {
        for periph in &mut self.peripherals {
            periph.reset();
        }
    }

    /// Load binary data into ROM.
    pub fn load_rom(&mut self, offset: u32, data: &[u8]) {
        // Temporarily allow writes to ROM for loading
        self.rom.read_only = false;
        self.rom.load(offset, data);
        self.rom.read_only = true;
    }

    /// Load binary data into RAM.
    pub fn load_ram(&mut self, offset: u32, data: &[u8]) {
        self.ram.load(offset, data);
    }

    /// Get reference to ROM region.
    #[must_use]
    pub fn rom(&self) -> &MemoryRegion {
        &self.rom
    }

    /// Get reference to RAM region.
    #[must_use]
    pub fn ram(&self) -> &MemoryRegion {
        &self.ram
    }

    /// Get mutable reference to RAM region.
    pub fn ram_mut(&mut self) -> &mut MemoryRegion {
        &mut self.ram
    }
}

/// Check if two ranges overlap.
fn ranges_overlap(a: &Range<u32>, b: &Range<u32>) -> bool {
    a.start < b.end && b.start < a.end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_access_size_alignment() {
        assert!(AccessSize::Byte.is_aligned(0x1001));
        assert!(AccessSize::HalfWord.is_aligned(0x1002));
        assert!(!AccessSize::HalfWord.is_aligned(0x1001));
        assert!(AccessSize::Word.is_aligned(0x1004));
        assert!(!AccessSize::Word.is_aligned(0x1002));
    }

    #[test]
    fn test_memory_region_read_write() {
        let mut region = MemoryRegion::new(0x1000, 0x100, false);

        // Write and read back
        region.write(0x1000, AccessSize::Word, 0xDEAD_BEEF).unwrap();
        assert_eq!(region.read(0x1000, AccessSize::Word).unwrap(), 0xDEAD_BEEF);

        // Byte access
        assert_eq!(region.read(0x1000, AccessSize::Byte).unwrap(), 0xEF);
        assert_eq!(region.read(0x1001, AccessSize::Byte).unwrap(), 0xBE);

        // Halfword access
        assert_eq!(region.read(0x1000, AccessSize::HalfWord).unwrap(), 0xBEEF);
    }

    #[test]
    fn test_memory_region_read_only() {
        let mut region = MemoryRegion::new(0x0, 0x100, true);
        let result = region.write(0x0, AccessSize::Word, 0x1234);
        assert!(matches!(result, Err(BusError::ReadOnly(_))));
    }

    #[test]
    fn test_bus_routing() {
        let config = BusConfig {
            rom_base: 0x0000_0000,
            rom_size: 0x1000,
            ram_base: 0x2000_0000,
            ram_size: 0x1000,
        };
        let mut bus = Bus::new(&config);

        // RAM read/write
        bus.write(0x2000_0000, AccessSize::Word, 0x1234_5678)
            .unwrap();
        assert_eq!(bus.read(0x2000_0000, AccessSize::Word).unwrap(), 0x1234_5678);

        // ROM write should fail
        let result = bus.write(0x0000_0000, AccessSize::Word, 0xFFFF);
        assert!(matches!(result, Err(BusError::ReadOnly(_))));

        // Unmapped address
        let result = bus.read(0xFFFF_0000, AccessSize::Word);
        assert!(matches!(result, Err(BusError::UnmappedAddress(_))));
    }
}
