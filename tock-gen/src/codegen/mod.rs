//! Code generation for Tock temperature sensor drivers.

use crate::schema::*;

/// Main code generator
pub struct CodeGenerator<'a> {
    config: &'a DriverConfig,
}

impl<'a> CodeGenerator<'a> {
    pub fn new(config: &'a DriverConfig) -> Self {
        Self { config }
    }

    /// Generate the complete driver file
    pub fn generate(&self) -> String {
        let mut output = String::new();

        // 1. License header
        output.push_str(&self.generate_header());

        // 2. Imports
        output.push_str(&self.generate_imports());

        // 3. Register definitions
        output.push_str(&self.generate_registers());

        // 4. Constants
        output.push_str(&self.generate_constants());

        // 5. Types (State enum, Calibration enum)
        output.push_str(&self.generate_types());

        // 6. Driver struct
        output.push_str(&self.generate_driver_struct());

        // 7. Driver impl block
        output.push_str(&self.generate_driver_impl());

        // 8. Async handler (AlarmClient or handle_interrupt)
        output.push_str(&self.generate_async_handler());

        // 9. HIL trait implementation
        output.push_str(&self.generate_hil_impl());

        output
    }

    fn generate_header(&self) -> String {
        format!(
            r#"// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: {}
// Copyright {}

//! {} driver for {}.
//!
//! {}

"#,
            self.config.metadata.license,
            self.config.metadata.copyright,
            capitalize(&self.config.metadata.peripheral),
            self.config.metadata.chip.to_uppercase(),
            self.config.metadata.description
        )
    }

    fn generate_imports(&self) -> String {
        let mut imports = String::new();

        imports.push_str("use core::cell::Cell;\n");
        imports.push_str("use kernel::hil::sensors::{TemperatureClient, TemperatureDriver};\n");

        if self.config.uses_alarm() {
            imports.push_str("use kernel::hil::time::{Alarm, AlarmClient, ConvertTicks};\n");
        }

        imports.push_str("use kernel::utilities::cells::OptionalCell;\n");
        imports.push_str("use kernel::utilities::registers::interfaces::{ReadWriteable, Readable");

        // Add Writeable if we have WriteOnly registers
        if self.has_write_only_registers() {
            imports.push_str(", Writeable");
        }

        imports.push_str("};\n");
        imports.push_str("use kernel::utilities::registers::{register_bitfields, ");

        match self.config.registers.style {
            RegisterStyle::RegisterStructs => {
                imports.push_str("register_structs, ");
            }
            RegisterStyle::ReprC => {}
        }

        // Add register types
        let mut reg_types = Vec::new();
        for field in &self.config.registers.fields {
            match field.field_type {
                RegisterFieldType::ReadWrite => {
                    if !reg_types.contains(&"ReadWrite") {
                        reg_types.push("ReadWrite");
                    }
                }
                RegisterFieldType::ReadOnly => {
                    if !reg_types.contains(&"ReadOnly") {
                        reg_types.push("ReadOnly");
                    }
                }
                RegisterFieldType::WriteOnly => {
                    if !reg_types.contains(&"WriteOnly") {
                        reg_types.push("WriteOnly");
                    }
                }
                _ => {}
            }
        }
        imports.push_str(&reg_types.join(", "));
        imports.push_str("};\n");

        imports.push_str("use kernel::utilities::StaticRef;\n");
        imports.push_str("use kernel::ErrorCode;\n");
        imports.push_str("\n");

        imports
    }

    fn has_write_only_registers(&self) -> bool {
        self.config
            .registers
            .fields
            .iter()
            .any(|f| matches!(f.field_type, RegisterFieldType::WriteOnly))
    }

    fn generate_registers(&self) -> String {
        let mut output = String::new();

        output.push_str("// ============================================================================\n");
        output.push_str("// Register Definitions\n");
        output.push_str("// ============================================================================\n\n");

        // Base address constant
        let struct_name = &self.config.registers.struct_name;
        let base_addr = &self.config.registers.base_address;

        output.push_str(&format!(
            "const {}_BASE: StaticRef<{}> =\n    unsafe {{ StaticRef::new({} as *const {}) }};\n\n",
            to_screaming_snake(struct_name),
            struct_name,
            base_addr,
            struct_name
        ));

        // Register struct
        match self.config.registers.style {
            RegisterStyle::RegisterStructs => {
                output.push_str(&self.generate_register_structs_macro());
            }
            RegisterStyle::ReprC => {
                output.push_str(&self.generate_repr_c_struct());
            }
        }

        // Bitfields
        output.push_str(&self.generate_bitfields());

        output
    }

    fn generate_register_structs_macro(&self) -> String {
        let mut output = String::new();

        output.push_str("register_structs! {\n");
        output.push_str(&format!("    {} {{\n", self.config.registers.struct_name));

        for field in &self.config.registers.fields {
            match field.field_type {
                RegisterFieldType::Reserved => {
                    if let Some(offset) = &field.offset {
                        output.push_str(&format!("        ({} => {}),\n", offset, field.name));
                    }
                }
                RegisterFieldType::End => {
                    if let Some(offset) = &field.offset {
                        output.push_str(&format!("        ({} => @END),\n", offset));
                    }
                }
                RegisterFieldType::ReadWrite
                | RegisterFieldType::ReadOnly
                | RegisterFieldType::WriteOnly => {
                    if let Some(offset) = &field.offset {
                        let type_str = match field.field_type {
                            RegisterFieldType::ReadWrite => "ReadWrite",
                            RegisterFieldType::ReadOnly => "ReadOnly",
                            RegisterFieldType::WriteOnly => "WriteOnly",
                            _ => unreachable!(),
                        };
                        let bitfield_name = to_screaming_snake(&field.name);
                        output.push_str(&format!(
                            "        ({} => {}: {}<u32, {}::Register>),\n",
                            offset, field.name, type_str, bitfield_name
                        ));
                    }
                }
            }
        }

        output.push_str("    }\n");
        output.push_str("}\n\n");

        output
    }

    fn generate_repr_c_struct(&self) -> String {
        let mut output = String::new();

        output.push_str("#[repr(C)]\n");
        output.push_str(&format!("struct {} {{\n", self.config.registers.struct_name));

        for field in &self.config.registers.fields {
            match field.field_type {
                RegisterFieldType::Reserved => {
                    if let Some(count) = field.count {
                        output.push_str(&format!("    pub {}: [u32; {}],\n", field.name, count));
                    }
                }
                RegisterFieldType::End => {}
                RegisterFieldType::ReadWrite
                | RegisterFieldType::ReadOnly
                | RegisterFieldType::WriteOnly => {
                    let type_str = match field.field_type {
                        RegisterFieldType::ReadWrite => "ReadWrite",
                        RegisterFieldType::ReadOnly => "ReadOnly",
                        RegisterFieldType::WriteOnly => "WriteOnly",
                        _ => unreachable!(),
                    };
                    let bitfield_name = to_screaming_snake(&field.name);
                    output.push_str(&format!(
                        "    pub {}: {}<u32, {}::Register>,\n",
                        field.name, type_str, bitfield_name
                    ));
                }
            }
        }

        output.push_str("}\n\n");

        output
    }

    fn generate_bitfields(&self) -> String {
        let mut output = String::new();

        output.push_str("register_bitfields![u32,\n");

        for field in &self.config.registers.fields {
            if !field.bitfields.is_empty() {
                let bitfield_name = to_screaming_snake(&field.name);
                output.push_str(&format!("    {} [\n", bitfield_name));

                for (i, bf) in field.bitfields.iter().enumerate() {
                    output.push_str(&format!(
                        "        {} OFFSET({}) NUMBITS({}) []",
                        bf.name, bf.offset, bf.width
                    ));
                    if i < field.bitfields.len() - 1 {
                        output.push_str(",");
                    }
                    output.push_str("\n");
                }

                output.push_str("    ],\n");
            }
        }

        output.push_str("];\n\n");

        output
    }

    fn generate_constants(&self) -> String {
        let mut output = String::new();

        if self.config.uses_alarm() {
            if let Some(delay) = self.config.async_mechanism.delay_us {
                output.push_str("// ============================================================================\n");
                output.push_str("// Constants\n");
                output.push_str("// ============================================================================\n\n");
                output.push_str(&format!(
                    "/// Stabilization delay in microseconds.\nconst STABILIZATION_DELAY_US: u32 = {};\n\n",
                    delay
                ));
            }
        }

        output
    }

    fn generate_types(&self) -> String {
        let mut output = String::new();

        output.push_str("// ============================================================================\n");
        output.push_str("// Types\n");
        output.push_str("// ============================================================================\n\n");

        // Calibration enum
        if let Some(cal) = &self.config.driver.calibration {
            output.push_str("#[derive(Clone, Copy, Debug, PartialEq)]\n");
            output.push_str(&format!("#[repr({})]\n", cal.repr));
            output.push_str(&format!("pub enum {} {{\n", cal.enum_name));

            for variant in &cal.variants {
                output.push_str(&format!("    {} = {},\n", variant.name, variant.value));
            }

            output.push_str("}\n\n");

            // Default impl
            output.push_str(&format!("impl Default for {} {{\n", cal.enum_name));
            output.push_str("    fn default() -> Self {\n");
            output.push_str(&format!("        {}::{}\n", cal.enum_name, cal.default));
            output.push_str("    }\n");
            output.push_str("}\n\n");
        }

        // State enum
        if self.config.has_states() {
            output.push_str("#[derive(Clone, Copy, PartialEq)]\n");
            output.push_str("enum State {\n");

            for state in &self.config.driver.states {
                output.push_str(&format!("    {},\n", state));
            }

            output.push_str("}\n\n");
        }

        output
    }

    fn generate_driver_struct(&self) -> String {
        let mut output = String::new();

        output.push_str("// ============================================================================\n");
        output.push_str("// Driver Implementation\n");
        output.push_str("// ============================================================================\n\n");

        let struct_name = &self.config.driver.struct_name;
        let reg_struct = &self.config.registers.struct_name;

        if self.config.uses_alarm() {
            output.push_str(&format!(
                "pub struct {}<'a, A: Alarm<'a>> {{\n",
                struct_name
            ));
            output.push_str(&format!(
                "    registers: StaticRef<{}>,\n",
                reg_struct
            ));
            output.push_str("    alarm: &'a A,\n");
        } else {
            output.push_str(&format!("pub struct {}<'a> {{\n", struct_name));
            output.push_str(&format!(
                "    registers: StaticRef<{}>,\n",
                reg_struct
            ));
        }

        output.push_str("    client: OptionalCell<&'a dyn TemperatureClient>,\n");

        if let Some(cal) = &self.config.driver.calibration {
            output.push_str(&format!("    offset: Cell<{}>,\n", cal.enum_name));
        }

        if self.config.has_states() {
            output.push_str("    state: Cell<State>,\n");
        }

        output.push_str("}\n\n");

        output
    }

    fn generate_driver_impl(&self) -> String {
        let mut output = String::new();

        let struct_name = &self.config.driver.struct_name;
        let reg_struct = &self.config.registers.struct_name;
        let base_const = to_screaming_snake(reg_struct);

        if self.config.uses_alarm() {
            output.push_str(&format!(
                "impl<'a, A: Alarm<'a>> {}<'a, A> {{\n",
                struct_name
            ));
            output.push_str(&format!(
                "    pub const fn new(alarm: &'a A) -> Self {{\n"
            ));
            output.push_str("        Self {\n");
            output.push_str(&format!("            registers: {}_BASE,\n", base_const));
            output.push_str("            alarm,\n");
        } else {
            output.push_str(&format!("impl<'a> {}<'a> {{\n", struct_name));
            output.push_str(&format!("    pub const fn new() -> {}<'a> {{\n", struct_name));
            output.push_str(&format!("        {} {{\n", struct_name));
            output.push_str(&format!("            registers: {}_BASE,\n", base_const));
        }

        output.push_str("            client: OptionalCell::empty(),\n");

        if let Some(cal) = &self.config.driver.calibration {
            output.push_str(&format!(
                "            offset: Cell::new({}::{}),\n",
                cal.enum_name, cal.default
            ));
        }

        if self.config.has_states() {
            let initial = self
                .config
                .driver
                .initial_state
                .as_ref()
                .unwrap_or(&self.config.driver.states[0]);
            output.push_str(&format!("            state: Cell::new(State::{}),\n", initial));
        }

        output.push_str("        }\n");
        output.push_str("    }\n");

        // Calibration methods
        if let Some(cal) = &self.config.driver.calibration {
            output.push_str(&format!(
                "\n    pub fn set_offset(&self, offset: {}) {{\n",
                cal.enum_name
            ));
            output.push_str("        self.offset.set(offset);\n");
            output.push_str("    }\n");

            output.push_str(&format!(
                "\n    pub fn get_offset(&self) -> {} {{\n",
                cal.enum_name
            ));
            output.push_str("        self.offset.get()\n");
            output.push_str("    }\n");
        }

        // Generate helper methods from operations
        output.push_str(&self.generate_helper_methods());

        output.push_str("}\n\n");

        output
    }

    fn generate_helper_methods(&self) -> String {
        let mut output = String::new();
        let mut generated_methods = std::collections::HashSet::new();

        // Analyze operations to find needed helper methods
        let all_ops: Vec<&Operation> = self
            .config
            .hil
            .read_temperature
            .iter()
            .chain(self.config.hil.on_complete.iter())
            .collect();

        for op in &all_ops {
            if let Operation::RegisterModify { register, set, clear } = op {
                if let Some(field) = set {
                    let method_name = "power_up".to_string();
                    if !generated_methods.contains(&method_name) {
                        let reg_upper = to_screaming_snake(register);
                        output.push_str(&format!(
                            "\n    fn power_up(&self) {{\n        self.registers.{}.modify({}::{}::SET);\n    }}\n",
                            register, reg_upper, field
                        ));
                        generated_methods.insert(method_name);
                    }
                }
                if let Some(field) = clear {
                    let method_name = "power_down".to_string();
                    if !generated_methods.contains(&method_name) {
                        let reg_upper = to_screaming_snake(register);
                        output.push_str(&format!(
                            "\n    fn power_down(&self) {{\n        self.registers.{}.modify({}::{}::CLEAR);\n    }}\n",
                            register, reg_upper, field
                        ));
                        generated_methods.insert(method_name);
                    }
                }
            }
        }

        // read_raw method
        for op in &all_ops {
            if let Operation::RegisterRead {
                register,
                field,
                cast,
                ..
            } = op
            {
                if !generated_methods.contains("read_raw") {
                    let reg_upper = to_screaming_snake(register);
                    if let Some(f) = field {
                        output.push_str(&format!(
                            "\n    fn read_raw(&self) -> {} {{\n        self.registers.{}.read({}::{}) as {}\n    }}\n",
                            cast, register, reg_upper, f, cast
                        ));
                    } else {
                        output.push_str(&format!(
                            "\n    fn read_raw(&self) -> {} {{\n        self.registers.{}.get() as {}\n    }}\n",
                            cast, register, cast
                        ));
                    }
                    generated_methods.insert("read_raw".to_string());
                }
            }
        }

        // Conversion method
        output.push_str(&self.generate_conversion_method());

        // Timer method for alarm-based
        if self.config.uses_alarm() {
            output.push_str("\n    fn start_stabilization_timer(&self) {\n");
            output.push_str("        let delay = self.alarm.ticks_from_us(STABILIZATION_DELAY_US);\n");
            output.push_str("        self.alarm.set_alarm(self.alarm.now(), delay);\n");
            output.push_str("    }\n");
        }

        // Interrupt methods for interrupt-based
        if !self.config.uses_alarm() {
            output.push_str("\n    fn enable_interrupts(&self) {\n");
            // Find intenset register operation
            for op in &self.config.hil.read_temperature {
                if let Operation::RegisterWrite { register, set, .. } = op {
                    if register.contains("intenset") || register.contains("inten") {
                        if let Some(field) = set {
                            let reg_upper = to_screaming_snake(register);
                            output.push_str(&format!(
                                "        self.registers.{}.write({}::{}::SET);\n",
                                register, reg_upper, field
                            ));
                        }
                    }
                }
            }
            output.push_str("    }\n");

            output.push_str("\n    fn disable_interrupts(&self) {\n");
            for op in &self.config.hil.on_complete {
                if let Operation::RegisterWrite { register, set, .. } = op {
                    if register.contains("intenclr") || register.contains("inten") {
                        if let Some(field) = set {
                            let reg_upper = to_screaming_snake(register);
                            output.push_str(&format!(
                                "        self.registers.{}.write({}::{}::SET);\n",
                                register, reg_upper, field
                            ));
                            break;
                        }
                    }
                }
            }
            output.push_str("    }\n");
        }

        output
    }

    fn generate_conversion_method(&self) -> String {
        let mut output = String::new();

        let raw_type = &self.config.conversion.raw_type;
        let output_type = &self.config.conversion.output_type;
        let formula = &self.config.conversion.formula;

        output.push_str(&format!(
            "\n    fn convert_to_centicelsius(&self, raw: {}) -> {} {{\n",
            raw_type, output_type
        ));

        // Check if formula uses floats
        if formula.contains("as f32") || formula.contains('.') {
            output.push_str(&format!("        let value = raw as f32;\n"));

            if self.config.has_calibration() {
                output.push_str("        let offset = self.offset.get() as i32 as f32;\n");
            }

            // Parse and emit formula
            let processed_formula = formula
                .replace("(raw as f32)", "value")
                .replace("(offset as f32)", "offset");

            output.push_str(&format!("        let temp_celsius = {};\n", processed_formula));

            if let Some(scale) = self.config.conversion.output_scale {
                output.push_str(&format!(
                    "        (temp_celsius * {}.0) as {}\n",
                    scale, output_type
                ));
            } else {
                output.push_str(&format!("        temp_celsius as {}\n", output_type));
            }
        } else {
            // Integer formula
            let processed_formula = formula.replace("raw", "raw");
            output.push_str(&format!("        {}\n", processed_formula));
        }

        output.push_str("    }\n");

        output
    }

    fn generate_async_handler(&self) -> String {
        let mut output = String::new();

        let struct_name = &self.config.driver.struct_name;

        if self.config.uses_alarm() {
            output.push_str("// ============================================================================\n");
            output.push_str("// Alarm Client Implementation\n");
            output.push_str("// ============================================================================\n\n");

            output.push_str(&format!(
                "impl<'a, A: Alarm<'a>> AlarmClient for {}<'a, A> {{\n",
                struct_name
            ));
            output.push_str("    fn alarm(&self) {\n");

            // Generate on_complete operations
            output.push_str(&self.generate_on_complete_body(true));

            output.push_str("    }\n");
            output.push_str("}\n\n");
        } else {
            output.push_str(&format!(
                "impl {}<'_> {{\n",
                struct_name
            ));
            output.push_str("    /// Temperature interrupt handler\n");
            output.push_str("    pub fn handle_interrupt(&self) {\n");

            // Generate on_complete operations
            output.push_str(&self.generate_on_complete_body(false));

            output.push_str("    }\n");
            output.push_str("}\n\n");
        }

        output
    }

    fn generate_on_complete_body(&self, with_state_check: bool) -> String {
        let mut output = String::new();
        let indent = "        ";

        let ops = &self.config.hil.on_complete;
        let mut in_state_block = false;

        for op in ops {
            match op {
                Operation::CheckState { state, on_fail } => {
                    if with_state_check && on_fail == "ignore" {
                        output.push_str(&format!(
                            "{}if self.state.get() == State::{} {{\n",
                            indent, state
                        ));
                        in_state_block = true;
                    }
                }
                Operation::RegisterRead { store, .. } => {
                    let inner_indent = if in_state_block {
                        format!("{}    ", indent)
                    } else {
                        indent.to_string()
                    };
                    output.push_str(&format!("{}let {} = self.read_raw();\n", inner_indent, store));
                }
                Operation::Convert { input, store } => {
                    let inner_indent = if in_state_block {
                        format!("{}    ", indent)
                    } else {
                        indent.to_string()
                    };
                    output.push_str(&format!(
                        "{}let {} = self.convert_to_centicelsius({});\n",
                        inner_indent, store, input
                    ));
                }
                Operation::RegisterModify { clear, .. } => {
                    if clear.is_some() {
                        let inner_indent = if in_state_block {
                            format!("{}    ", indent)
                        } else {
                            indent.to_string()
                        };
                        output.push_str(&format!("{}self.power_down();\n", inner_indent));
                    }
                }
                Operation::RegisterWrite { register, .. } => {
                    let inner_indent = if in_state_block {
                        format!("{}    ", indent)
                    } else {
                        indent.to_string()
                    };
                    if register.contains("intenclr") {
                        output.push_str(&format!("{}self.disable_interrupts();\n", inner_indent));
                    } else if register.contains("task_stop") {
                        let reg_upper = to_screaming_snake(register);
                        output.push_str(&format!(
                            "{}self.registers.{}.write({}::ENABLE::SET);\n",
                            inner_indent, register, reg_upper
                        ));
                    }
                }
                Operation::SetState { state } => {
                    let inner_indent = if in_state_block {
                        format!("{}    ", indent)
                    } else {
                        indent.to_string()
                    };
                    output.push_str(&format!(
                        "{}self.state.set(State::{});\n",
                        inner_indent, state
                    ));
                }
                Operation::Callback { value } => {
                    let inner_indent = if in_state_block {
                        format!("{}    ", indent)
                    } else {
                        indent.to_string()
                    };
                    let result_var = value.trim_start_matches("Ok(").trim_end_matches(')');
                    output.push_str(&format!(
                        "{}self.client.map(|client| {{\n{}    client.callback(Ok({}));\n{}}});\n",
                        inner_indent, inner_indent, result_var, inner_indent
                    ));
                }
                _ => {}
            }
        }

        if in_state_block {
            output.push_str(&format!("{}}}\n", indent));
        }

        output
    }

    fn generate_hil_impl(&self) -> String {
        let mut output = String::new();

        output.push_str("// ============================================================================\n");
        output.push_str("// HIL Implementation\n");
        output.push_str("// ============================================================================\n\n");

        let struct_name = &self.config.driver.struct_name;

        if self.config.uses_alarm() {
            output.push_str(&format!(
                "impl<'a, A: Alarm<'a>> TemperatureDriver<'a> for {}<'a, A> {{\n",
                struct_name
            ));
        } else {
            output.push_str(&format!(
                "impl<'a> kernel::hil::sensors::TemperatureDriver<'a> for {}<'a> {{\n",
                struct_name
            ));
        }

        // read_temperature method
        output.push_str("    fn read_temperature(&self) -> Result<(), ErrorCode> {\n");
        output.push_str(&self.generate_read_temperature_body());
        output.push_str("    }\n\n");

        // set_client method
        output.push_str("    fn set_client(&self, client: &'a dyn TemperatureClient) {\n");
        output.push_str("        self.client.set(client);\n");
        output.push_str("    }\n");

        output.push_str("}\n");

        output
    }

    fn generate_read_temperature_body(&self) -> String {
        let mut output = String::new();
        let indent = "        ";

        for op in &self.config.hil.read_temperature {
            match op {
                Operation::CheckState { state, on_fail } => {
                    output.push_str(&format!(
                        "{}if self.state.get() != State::{} {{\n{}    return Err(ErrorCode::{});\n{}}}\n\n",
                        indent, state, indent, on_fail, indent
                    ));
                }
                Operation::RegisterModify { set, .. } => {
                    if set.is_some() {
                        output.push_str(&format!("{}self.power_up();\n\n", indent));
                    }
                }
                Operation::RegisterWrite { register, set, clear } => {
                    let reg_upper = to_screaming_snake(register);
                    if let Some(field) = set {
                        output.push_str(&format!(
                            "{}self.registers.{}.write({}::{}::SET);\n",
                            indent, register, reg_upper, field
                        ));
                    } else if let Some(field) = clear {
                        output.push_str(&format!(
                            "{}self.registers.{}.write({}::{}::CLEAR);\n",
                            indent, register, reg_upper, field
                        ));
                    }
                }
                Operation::SetState { state } => {
                    output.push_str(&format!("{}self.state.set(State::{});\n", indent, state));
                }
                Operation::StartAsync => {
                    if self.config.uses_alarm() {
                        output.push_str(&format!("{}self.start_stabilization_timer();\n\n", indent));
                    } else {
                        // For interrupt-based, start task is done via register write
                        if let Some(reg) = &self.config.async_mechanism.start_register {
                            if let Some(field) = &self.config.async_mechanism.start_field {
                                let reg_upper = to_screaming_snake(reg);
                                output.push_str(&format!(
                                    "{}self.registers.{}.write({}::{}::SET);\n",
                                    indent, reg, reg_upper, field
                                ));
                            }
                        }
                    }
                }
                Operation::Return { value } => {
                    if value == "Ok" {
                        output.push_str(&format!("{}Ok(())\n", indent));
                    } else {
                        output.push_str(&format!("{}{}(())\n", indent, value));
                    }
                }
                _ => {}
            }
        }

        output
    }
}

// Helper functions

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().chain(chars).collect(),
    }
}

fn to_screaming_snake(s: &str) -> String {
    let mut result = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            result.push('_');
        }
        result.push(c.to_ascii_uppercase());
    }
    result
}

