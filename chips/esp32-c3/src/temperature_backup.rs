// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2024.

//! Temperature sensor driver for ESP32-C3.
//!
//! This driver provides access to the on-chip temperature sensor using
//! a non-blocking alarm-based approach for the stabilization delay.
//!
//! ## Conversion Formula
//!
//! T(°C) = 0.4386 × VALUE − 27.88 × offset − 20.52

use core::cell::Cell;
use kernel::hil::sensors::{TemperatureClient, TemperatureDriver};
use kernel::hil::time::{Alarm, AlarmClient, ConvertTicks};
use kernel::utilities::cells::OptionalCell;
use kernel::utilities::registers::interfaces::{ReadWriteable, Readable};
use kernel::utilities::registers::{register_bitfields, register_structs, ReadWrite};
use kernel::utilities::StaticRef;
use kernel::ErrorCode;

// ============================================================================
// Register Definitions
// ============================================================================

const APB_SARADC_BASE: StaticRef<ApbSaradcRegisters> =
    unsafe { StaticRef::new(0x6004_0000 as *const ApbSaradcRegisters) };

register_structs! {
    ApbSaradcRegisters {
        (0x000 => _reserved0),
        (0x058 => tsens_ctrl: ReadWrite<u32, TSENS_CTRL::Register>),
        (0x05C => tsens_ctrl2: ReadWrite<u32, TSENS_CTRL2::Register>),
        (0x060 => @END),
    }
}

register_bitfields![u32,
    TSENS_CTRL [
        TSENS_OUT OFFSET(0) NUMBITS(8) [],
        TSENS_PU OFFSET(22) NUMBITS(1) []
    ],
    TSENS_CTRL2 [
        TSENS_XPD_WAIT OFFSET(0) NUMBITS(12) []
    ]
];

// ============================================================================
// Constants
// ============================================================================

/// Stabilization delay in microseconds.
/// The datasheet says "wait for a while" - 300µs is empirically sufficient.
const STABILIZATION_DELAY_US: u32 = 900;

// ============================================================================
// Types
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(i32)]
pub enum TemperatureOffset {
    Range50To125 = -2,
    Range20To100 = -1,
    RangeNeg10To80 = 0,
    RangeNeg30To50 = 1,
    RangeNeg40To20 = 2,
}

impl Default for TemperatureOffset {
    fn default() -> Self {
        TemperatureOffset::RangeNeg10To80
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Idle,
    Stabilizing,
}

// ============================================================================
// Driver Implementation
// ============================================================================

pub struct Temp<'a, A: Alarm<'a>> {
    registers: StaticRef<ApbSaradcRegisters>,
    alarm: &'a A,
    client: OptionalCell<&'a dyn TemperatureClient>,
    offset: Cell<TemperatureOffset>,
    state: Cell<State>,
}

impl<'a, A: Alarm<'a>> Temp<'a, A> {
    pub const fn new(alarm: &'a A) -> Self {
        Self {
            registers: APB_SARADC_BASE,
            alarm,
            client: OptionalCell::empty(),
            offset: Cell::new(TemperatureOffset::RangeNeg10To80),
            state: Cell::new(State::Idle),
        }
    }

    pub fn set_offset(&self, offset: TemperatureOffset) {
        self.offset.set(offset);
    }

    pub fn get_offset(&self) -> TemperatureOffset {
        self.offset.get()
    }

    fn power_up(&self) {
        self.registers.tsens_ctrl.modify(TSENS_CTRL::TSENS_PU::SET);
    }

    fn power_down(&self) {
        self.registers.tsens_ctrl.modify(TSENS_CTRL::TSENS_PU::CLEAR);
    }

    fn read_raw(&self) -> u8 {
        self.registers.tsens_ctrl.read(TSENS_CTRL::TSENS_OUT) as u8
    }

    fn convert_to_centicelsius(&self, raw: u8) -> i32 {
        let value = raw as f32;
        let offset = self.offset.get() as i32 as f32;
        let temp_celsius = 0.4386 * value - 27.88 * offset - 20.52;
        (temp_celsius * 100.0) as i32
    }

    /// Start the stabilization timer.
    fn start_stabilization_timer(&self) {
        let delay = self.alarm.ticks_from_us(STABILIZATION_DELAY_US);
        self.alarm.set_alarm(self.alarm.now(), delay);
    }
}

// ============================================================================
// Alarm Client Implementation
// ============================================================================

impl<'a, A: Alarm<'a>> AlarmClient for Temp<'a, A> {
    fn alarm(&self) {
        // Stabilization complete - read temperature
        if self.state.get() == State::Stabilizing {
            let raw = self.read_raw();
            let temp_centicelsius = self.convert_to_centicelsius(raw);

            // Power down to save energy
            self.power_down();

            // Return to idle state
            self.state.set(State::Idle);

            // Notify client
            self.client.map(|client| {
                client.callback(Ok(temp_centicelsius));
            });
        }
    }
}

// ============================================================================
// HIL Implementation
// ============================================================================

impl<'a, A: Alarm<'a>> TemperatureDriver<'a> for Temp<'a, A> {
    fn read_temperature(&self) -> Result<(), ErrorCode> {
        if self.state.get() != State::Idle {
            return Err(ErrorCode::BUSY);
        }

        // Power up the sensor
        self.power_up();

        // Set state and start timer
        self.state.set(State::Stabilizing);
        self.start_stabilization_timer();

        // Return immediately - result will come via alarm callback
        Ok(())
    }

    fn set_client(&self, client: &'a dyn TemperatureClient) {
        self.client.set(client);
    }
}
