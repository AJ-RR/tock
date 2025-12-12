// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2022

//! Temperature driver for NRF5X.
//!
//! Temperature sensor driver, nRF5X-family

use core::cell::Cell;
use kernel::hil::sensors::{TemperatureClient, TemperatureDriver};
use kernel::utilities::cells::OptionalCell;
use kernel::utilities::registers::interfaces::{ReadWriteable, Readable, Writeable};
use kernel::utilities::registers::{register_bitfields, WriteOnly, ReadWrite, ReadOnly};
use kernel::utilities::StaticRef;
use kernel::ErrorCode;

// ============================================================================
// Register Definitions
// ============================================================================

const TEMP_REGISTERS_BASE: StaticRef<TempRegisters> =
    unsafe { StaticRef::new(0x4000C000 as *const TempRegisters) };

#[repr(C)]
struct TempRegisters {
    pub task_start: WriteOnly<u32, TASK_START::Register>,
    pub task_stop: WriteOnly<u32, TASK_STOP::Register>,
    pub _reserved1: [u32; 62],
    pub event_datardy: ReadWrite<u32, EVENT_DATARDY::Register>,
    pub _reserved2: [u32; 128],
    pub intenset: ReadWrite<u32, INTENSET::Register>,
    pub intenclr: ReadWrite<u32, INTENCLR::Register>,
    pub _reserved3: [u32; 127],
    pub temp: ReadOnly<u32, TEMP::Register>,
}

register_bitfields![u32,
    TASK_START [
        ENABLE OFFSET(0) NUMBITS(1) []
    ],
    TASK_STOP [
        ENABLE OFFSET(0) NUMBITS(1) []
    ],
    EVENT_DATARDY [
        READY OFFSET(0) NUMBITS(1) []
    ],
    INTENSET [
        DATARDY OFFSET(0) NUMBITS(1) []
    ],
    INTENCLR [
        DATARDY OFFSET(0) NUMBITS(1) []
    ],
    TEMP [
        TEMP OFFSET(0) NUMBITS(32) []
    ],
];

// ============================================================================
// Types
// ============================================================================

// ============================================================================
// Driver Implementation
// ============================================================================

pub struct Temp<'a> {
    registers: StaticRef<TempRegisters>,
    client: OptionalCell<&'a dyn TemperatureClient>,
}

impl<'a> Temp<'a> {
    pub const fn new() -> Temp<'a> {
        Temp {
            registers: TEMP_REGISTERS_BASE,
            client: OptionalCell::empty(),
        }
    }

    fn read_raw(&self) -> i32 {
        self.registers.temp.get() as i32
    }

    fn convert_to_centicelsius(&self, raw: i32) -> i32 {
        (raw * 100) / 4
    }

    fn enable_interrupts(&self) {
        self.registers.intenset.write(INTENSET::DATARDY::SET);
    }

    fn disable_interrupts(&self) {
        self.registers.intenclr.write(INTENCLR::DATARDY::SET);
    }
}

impl Temp<'_> {
    /// Temperature interrupt handler
    pub fn handle_interrupt(&self) {
        self.disable_interrupts();
        let raw = self.read_raw();
        let result = self.convert_to_centicelsius(raw);
        self.registers.task_stop.write(TASK_STOP::ENABLE::SET);
        self.disable_interrupts();
        self.client.map(|client| {
            client.callback(Ok(result));
        });
    }
}

// ============================================================================
// HIL Implementation
// ============================================================================

impl<'a> kernel::hil::sensors::TemperatureDriver<'a> for Temp<'a> {
    fn read_temperature(&self) -> Result<(), ErrorCode> {
        self.registers.intenset.write(INTENSET::DATARDY::SET);
        self.registers.event_datardy.write(EVENT_DATARDY::READY::CLEAR);
        self.registers.task_start.write(TASK_START::ENABLE::SET);
        Ok(())
    }

    fn set_client(&self, client: &'a dyn TemperatureClient) {
        self.client.set(client);
    }
}
