// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2025

//! Implementation of the ESP32-C3 ADC peripheral.

use core::cell::Cell;
use kernel::hil;
use kernel::utilities::cells::OptionalCell;
use kernel::utilities::registers::interfaces::{ReadWriteable, Readable, Writeable};
use kernel::utilities::registers::{register_bitfields, register_structs, ReadOnly, ReadWrite, WriteOnly};
use kernel::utilities::StaticRef;
use kernel::ErrorCode;


/// APB_SAR_ADC base address: 0x6004_0000
/// Per ESP32-C3 Technical Reference Manual Section 34.5
const ADC_BASE: StaticRef<AdcRegisters> =
    unsafe { StaticRef::new(0x6004_0000 as *const AdcRegisters) };

register_structs! {
    /// Control and data interface to SAR ADC
    /// Base address: 0x6004_0000 (APB_SAR_ADC base, per ESP32-C3 TRM Section 34.5)
    AdcRegisters {
        /// SAR ADC control register
        /// Register name: APB_SARADC_CTRL_REG (offset 0x0000, per TRM Section 34.5)
        (0x0000 => ctrl_reg: ReadWrite<u32, CTRL_REG::Register>),
        (0x0004 => ctrl2_reg: ReadWrite<u32, CTRL2_REG::Register>),
        (0x0008 => _reserved1),
        /// Configuration register for one-time sampling
        /// Register name: APB_SARADC_ONETIME_SAMPLE_REG (offset 0x0020, per TRM Section 34.5)
        (0x0020 => onetime_sample_reg: ReadWrite<u32, ONETIME_SAMPLE_REG::Register>),
        (0x0024 => _reserved2),
        /// SAR ADC1 sampling data register
        /// Register name: APB_SARADC_DATA1_STATUS_REG (offset 0x002C, per TRM Section 34.5)
        (0x002C => data1_status_reg: ReadOnly<u32, DATA1_STATUS_REG::Register>),
        (0x0030 => _reserved3),
        /// Enable register of SAR ADC interrupts
        /// Register name: APB_SARADC_INT_ENA_REG (offset 0x0040, per TRM Section 34.5)
        (0x0040 => int_ena_reg: ReadWrite<u32, INT_ENA_REG::Register>),
        /// Raw register of SAR ADC interrupts
        /// Register name: APB_SARADC_INT_RAW_REG (offset 0x0044, per TRM Section 34.5)
        (0x0044 => int_raw_reg: ReadOnly<u32>),
        /// State register of SAR ADC interrupts
        /// Register name: APB_SARADC_INT_ST_REG (offset 0x0048, per TRM Section 34.5)
        (0x0048 => int_st_reg: ReadOnly<u32>),
        /// Clear register of SAR ADC interrupts
        /// Register name: APB_SARADC_INT_CLR_REG (offset 0x004C, per TRM Section 34.5)
        (0x004C => int_clr_reg: WriteOnly<u32>),
        (0x0050 => _reserved4),
        (0x0054 => clkm_conf_reg: ReadWrite<u32, CLKM_CONF_REG::Register>),
        (0x0058 => _reserved5),
        (0x0400 => @END),
    }
}
register_bitfields![u32,
    /// SAR ADC control register
    CTRL_REG [
        /// Force start SAR ADC1
        START_FORCE OFFSET(0) NUMBITS(1) [],
        // TODO: Update remaining bitfield positions based on page 879 of TRM
        // Please provide the complete bitfield table from the documentation
        /// Start SAR ADC1
        START OFFSET(1) NUMBITS(1) [],
        
        SAR_CLK_GATED OFFSET(6) NUMBITS(1) [],
        /// SAR ADC1 clock divider
        SAR_CLK_DIV OFFSET(7) NUMBITS(8) [],
        /// SAR ADC1 pattern table length
        SAR_PATT_LEN OFFSET(15) NUMBITS(3) [],

        SAR_PATT_P_CLEAR OFFSET(23) NUMBITS(1) [],

        XPD_SAR_FORCE OFFSET(27) NUMBITS(2) [],
        
        WAIT_ARB_CYCLE OFFSET(30) NUMBITS(2) [],
    ],
    ONETIME_SAMPLE_REG [
        ONETIME_ATTEN OFFSET(23) NUMBITS(2) [],
        ONETIME_CHANNEL OFFSET(25) NUMBITS(4) [],
        ONETIME_START OFFSET(29) NUMBITS(1) [],
        ADC2_ONETIME_SAMPLE OFFSET(30) NUMBITS(1) [],
        ADC1_ONETIME_SAMPLE OFFSET(31) NUMBITS(1) [],
    ],
    DATA1_STATUS_REG [
        APB_SARADC1_DATA OFFSET(0) NUMBITS(17) [],
    ],
    INT_ENA_REG [
        ADC1_DONE_INT OFFSET(31) NUMBITS(1) [],
    ],
    CLKM_CONF_REG [
        CLK_EN OFFSET(20) NUMBITS(1) [],
        CLK_SEL OFFSET(21) NUMBITS(2) [],
    ]
];


#[allow(dead_code)]
#[repr(u32)]
#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Channel {
    Channel0 = 0,
    Channel1 = 1,
    Channel2 = 2,
    Channel3 = 3,
    Channel4 = 4,
}

#[derive(Copy, Clone, PartialEq, Debug)]
enum ADCStatus {
    Idle,
    OneSample,
}

pub struct Adc<'a> {
    registers: StaticRef<AdcRegisters>,
    status: Cell<ADCStatus>,
    channel: Cell<Channel>,
    client: OptionalCell<&'a dyn hil::adc::Client>,
}

impl Adc<'_> {
    pub const fn new() -> Self {
        Self {
            registers: ADC_BASE,
            status: Cell::new(ADCStatus::Idle),
            channel: Cell::new(Channel::Channel0),
            client: OptionalCell::empty(),
        }
    }

    pub fn init(&self) {
       
    }

    fn enable_interrupt(&self) {
        // Enable ADC1 conversion complete interrupt
        // According to ESP32-C3 TRM Register 34.14, bit 31 enables ADC1_DONE_INT
        let before = self.registers.int_ena_reg.get();
        // kernel::debug_verbose!("ESP32-C3 ADC: enable_interrupt() - before: 0x{:x}", before);
        
        // Try using bitfield modify first
        self.registers.int_ena_reg.modify(INT_ENA_REG::ADC1_DONE_INT::SET);
        
        let after = self.registers.int_ena_reg.get();
        let bit31_set = (after >> 31) & 1;
        // kernel::debug_verbose!("ESP32-C3 ADC: enable_interrupt() - after modify: 0x{:x} (bit 31 = {})", 
        //                      after, bit31_set);
        
        // If bitfield modify didn't work, try using bitfield operations with read-modify-write
        if bit31_set == 0 {
            // kernel::debug_verbose!("ESP32-C3 ADC: Bitfield modify failed, trying again with bitfield...");
            // Try again with bitfield operation
            self.registers.int_ena_reg.modify(INT_ENA_REG::ADC1_DONE_INT::SET);
            let after2 = self.registers.int_ena_reg.get();
            let bit31_set2 = (after2 >> 31) & 1;
            // kernel::debug_verbose!("ESP32-C3 ADC: After second bitfield attempt: 0x{:x} (bit 31 = {})", after2, bit31_set2);
            
            if bit31_set2 == 0 {
                // kernel::debug_verbose!("ESP32-C3 ADC: ERROR - Cannot enable interrupt! Register may be read-only or ADC not powered.");
            }
        }
    }

    fn disable_interrupt(&self) {
        // Disable interrupts using bitfield
        self.registers.int_ena_reg.modify(INT_ENA_REG::ADC1_DONE_INT::CLEAR);
    }

    pub fn disable(&self) {
        // Power off SAR ADC
        self.registers.ctrl_reg.modify(CTRL_REG::XPD_SAR_FORCE.val(0));
    }

    /// Helper function to process a completed sample
    fn process_sample(&self) {
        if self.status.get() == ADCStatus::OneSample {
            self.status.set(ADCStatus::Idle);
            
            // Read the ADC result
            let data = self.registers.data1_status_reg.read(DATA1_STATUS_REG::APB_SARADC1_DATA);
            let adc_value = (data & 0xFFF) as u16;
            let shifted_value = adc_value << 4;
            
            kernel::debug_verbose!("ESP32-C3 ADC: Sample complete, value = {} (shifted = {})", adc_value, shifted_value);
            
            // Disable interrupt
            self.disable_interrupt();
            
            // Notify client
            self.client.map(|client| {
                kernel::debug_verbose!("ESP32-C3 ADC: Calling client.sample_ready({})", shifted_value);
                client.sample_ready(shifted_value);
            });
        }
    }

    pub fn handle_interrupt(&self) {
        kernel::debug_verbose!("ESP32-C3 ADC: handle_interrupt() called");
        // Check if ADC1 conversion complete interrupt fired
        // According to TRM, APB_SARADC_ADC1_DONE_INT is bit 31
        let int_status = self.registers.int_st_reg.get();
        let int_raw = self.registers.int_raw_reg.get();
        kernel::debug_verbose!("ESP32-C3 ADC: int_status = 0x{:x}, int_raw = 0x{:x}", int_status, int_raw);
        
        // Check bit 31 for ADC1 done interrupt (per TRM Register 34.14)
        let bit31_set = (int_status & 0x8000_0000) != 0;
        kernel::debug_verbose!("ESP32-C3 ADC: ADC1_DONE_INT (bit 31) = {}", bit31_set);
        
        if bit31_set {
            kernel::debug_verbose!("ESP32-C3 ADC: ADC1 interrupt bit set, status = {:?}", self.status.get());
            // Clear the interrupt - bit 31 per TRM
            self.registers.int_clr_reg.set(0x8000_0000);
            self.process_sample();
        } else {
            kernel::debug_verbose!("ESP32-C3 ADC: Interrupt handler called but ADC1 bit not set");
        }
    }
}

impl<'a> hil::adc::Adc<'a> for Adc<'a> {
    type Channel = Channel;

    fn sample(&self, channel: &Self::Channel) -> Result<(), ErrorCode> {
        if self.status.get() == ADCStatus::Idle {
            
            self.registers.ctrl_reg.set(0);
            self.registers.ctrl2_reg.set(0);
            self.registers.onetime_sample_reg.set(0);
            self.registers.int_ena_reg.set(0);
            
            self.registers.clkm_conf_reg.modify(CLKM_CONF_REG::CLK_EN::SET);
            self.registers.clkm_conf_reg.modify(CLKM_CONF_REG::CLK_SEL.val(1));
            self.registers.ctrl_reg.modify(CTRL_REG::START_FORCE::SET);
            self.registers.ctrl_reg.modify(CTRL_REG::START::SET);
            self.registers.ctrl_reg.modify(CTRL_REG::SAR_CLK_DIV.val(2));
            self.registers.ctrl_reg.modify(CTRL_REG::SAR_CLK_GATED::SET);
            // self.registers.ctrl_reg.modify(CTRL_REG::XPD_SAR_FORCE.val(3));
            let ctrl_val = self.registers.ctrl_reg.get();
            let ctrl2_val = self.registers.ctrl2_reg.get();
                    kernel::debug_verbose!("ESP32-C3 ADC: ctrl_reg = 0x{:x}", ctrl_val);
                    kernel::debug_verbose!("ESP32-C3 ADC: ctrl2_reg = 0x{:x}", ctrl2_val);


            //Ajays new code
           
            self.registers.onetime_sample_reg.modify(ONETIME_SAMPLE_REG::ONETIME_CHANNEL.val(0));
            self.registers.onetime_sample_reg.modify(ONETIME_SAMPLE_REG::ADC1_ONETIME_SAMPLE::SET);
            self.registers.int_ena_reg.modify(INT_ENA_REG::ADC1_DONE_INT::SET);
            self.registers.onetime_sample_reg.modify(ONETIME_SAMPLE_REG::ONETIME_START::SET);
            
            
            // Poll the raw interrupt register a few times to see if it fires
            // ADC conversions typically take a few microseconds
            // Check specifically for bit 31 (ADC1_DONE_INT per TRM)
            for i in 0..20 {
                // Check interrupt registers
                let raw_int = self.registers.int_raw_reg.get();
                let int_status = self.registers.int_st_reg.get();
                let bit31_raw = (raw_int & 0x8000_0000) != 0;
                let bit31_status = (int_status & 0x8000_0000) != 0;
                
                // Also check data register to see if conversion completed
                let data_reg = self.registers.data1_status_reg.get();
                
                // Check if START bit cleared (indicates conversion might be done)
                let onetime_current = self.registers.onetime_sample_reg.get();
                let start_current = (onetime_current >> 29) & 1;
                
                // Debug only at key iterations to avoid overwhelming the buffer
                if i == 0 || i == 4 || i == 9 || i == 14 || i == 19 {
                    kernel::debug_verbose!("ESP32-C3 ADC: Poll[{}]: raw=0x{:x} st=0x{:x} data=0x{:x} START={}", 
                                 i, raw_int, int_status, data_reg, start_current);
                }
                
                if bit31_raw || bit31_status {
                    kernel::debug_verbose!("ESP32-C3 ADC: ADC1_DONE_INT detected! raw=0x{:x} (bit31={}), status=0x{:x} (bit31={}), data=0x{:x} (iteration {})", 
                                 raw_int, bit31_raw, int_status, bit31_status, data_reg, i);
                    break;
                }
                
                // If START bit cleared, conversion might be done even without interrupt
                if start_current == 0 && i > 5 {
                    kernel::debug_verbose!("ESP32-C3 ADC: START bit cleared (conversion may be done) but no interrupt! raw=0x{:x}, status=0x{:x}, data=0x{:x}", 
                                 raw_int, int_status, data_reg);
                    // Check if data register has a valid value
                    if data_reg != 0 {
                        kernel::debug_verbose!("ESP32-C3 ADC: Data register has value but no interrupt - manually processing sample");
                        // Manually clear interrupt and process sample
                        self.registers.int_clr_reg.set(0x8000_0000);
                        self.process_sample();
                        break;
                    }
                }
                
                if i == 19 {
                    kernel::debug_verbose!("ESP32-C3 ADC: No ADC1_DONE_INT after polling (raw=0x{:x}, status=0x{:x}, data=0x{:x}, START={})", 
                                 raw_int, int_status, data_reg, start_current);
                    // Check CTRL register to see if ADC is properly configured
                    let ctrl_val = self.registers.ctrl_reg.get();
                    kernel::debug_verbose!("ESP32-C3 ADC: ctrl_reg = 0x{:x}", ctrl_val);
                    
                    // Last resort: if data register has a value, process it anyway
                    if data_reg != 0 {
                        kernel::debug_verbose!("ESP32-C3 ADC: Data register has value (0x{:x}) - processing sample despite no interrupt", data_reg);
                        self.registers.int_clr_reg.set(0x8000_0000);
                        self.process_sample();
                    }
                }
            }
            
            Ok(())
        } else {
            kernel::debug_verbose!("ESP32-C3 ADC: sample() called but status is {:?} (not Idle)", self.status.get());
            Err(ErrorCode::BUSY)
        }
    }

    fn sample_continuous(
        &self,
        _channel: &Self::Channel,
        _frequency: u32,
    ) -> Result<(), ErrorCode> {
        Err(ErrorCode::NOSUPPORT)
    }

    fn stop_sampling(&self) -> Result<(), ErrorCode> {
        if self.status.get() != ADCStatus::Idle {
            self.status.set(ADCStatus::Idle);
            Ok(())
        } else {
            Err(ErrorCode::OFF)
        }
    }

    fn get_resolution_bits(&self) -> usize {
        12
    }

    fn get_voltage_reference_mv(&self) -> Option<usize> {
        Some(3300)
    }

    fn set_client(&self, client: &'a dyn hil::adc::Client) {
        self.client.set(client);
    }
}
