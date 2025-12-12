//! YAML schema definitions for temperature sensor driver configuration.
//!
//! These structs map directly to the YAML input format.

use serde::{Deserialize, Serialize};

/// Root configuration structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriverConfig {
    pub metadata: Metadata,
    pub registers: RegistersConfig,
    pub driver: DriverStruct,
    pub async_mechanism: AsyncMechanism,
    pub conversion: Conversion,
    pub hil: HilConfig,
}

/// Metadata about the driver
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Metadata {
    pub chip: String,
    pub peripheral: String,
    pub description: String,
    pub license: String,
    pub copyright: String,
}

/// Register structure configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistersConfig {
    pub struct_name: String,
    pub base_address: String, // Hex string like "0x60040000"
    pub style: RegisterStyle,
    pub fields: Vec<RegisterField>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegisterStyle {
    RegisterStructs,
    ReprC,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterField {
    pub name: String,
    pub offset: Option<String>, // Hex string like "0x058"
    #[serde(rename = "type")]
    pub field_type: RegisterFieldType,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub count: Option<u32>, // For reserved arrays
    #[serde(default)]
    pub bitfields: Vec<Bitfield>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RegisterFieldType {
    ReadWrite,
    ReadOnly,
    WriteOnly,
    #[serde(rename = "reserved")]
    Reserved,
    #[serde(rename = "end")]
    End,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bitfield {
    pub name: String,
    pub offset: u32,
    pub width: u32,
}

/// Driver struct configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriverStruct {
    pub struct_name: String,
    #[serde(default)]
    pub states: Vec<String>,
    #[serde(default)]
    pub initial_state: Option<String>,
    #[serde(default)]
    pub calibration: Option<CalibrationConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationConfig {
    pub enum_name: String,
    pub repr: String,
    pub default: String,
    pub variants: Vec<CalibrationVariant>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationVariant {
    pub name: String,
    pub value: i32,
}

/// Async mechanism configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AsyncMechanism {
    #[serde(rename = "type")]
    pub mechanism_type: AsyncType,
    #[serde(default)]
    pub delay_us: Option<u32>,
    #[serde(default)]
    pub start_register: Option<String>,
    #[serde(default)]
    pub start_field: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AsyncType {
    Alarm,
    Interrupt,
}

/// Conversion configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversion {
    pub raw_type: String,
    pub formula: String,
    #[serde(default)]
    pub output_scale: Option<i32>,
    pub output_type: String,
}

/// HIL trait implementation configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HilConfig {
    #[serde(rename = "trait")]
    pub trait_name: String,
    pub read_temperature: Vec<Operation>,
    pub on_complete: Vec<Operation>,
}

/// Operation in the HIL implementation
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op")]
pub enum Operation {
    #[serde(rename = "check_state")]
    CheckState {
        state: String,
        on_fail: String,
    },
    #[serde(rename = "set_state")]
    SetState {
        state: String,
    },
    #[serde(rename = "register_read")]
    RegisterRead {
        register: String,
        #[serde(default)]
        field: Option<String>,
        #[serde(default)]
        method: Option<String>,
        cast: String,
        store: String,
    },
    #[serde(rename = "register_write")]
    RegisterWrite {
        register: String,
        #[serde(default)]
        set: Option<String>,
        #[serde(default)]
        clear: Option<String>,
    },
    #[serde(rename = "register_modify")]
    RegisterModify {
        register: String,
        #[serde(default)]
        set: Option<String>,
        #[serde(default)]
        clear: Option<String>,
    },
    #[serde(rename = "start_async")]
    StartAsync,
    #[serde(rename = "convert")]
    Convert {
        input: String,
        store: String,
    },
    #[serde(rename = "callback")]
    Callback {
        value: String,
    },
    #[serde(rename = "return")]
    Return {
        value: String,
    },
}

impl DriverConfig {
    /// Load configuration from YAML file
    pub fn from_yaml(yaml: &str) -> Result<Self, serde_yaml::Error> {
        serde_yaml::from_str(yaml)
    }

    /// Check if driver uses alarm-based async
    pub fn uses_alarm(&self) -> bool {
        matches!(self.async_mechanism.mechanism_type, AsyncType::Alarm)
    }

    /// Check if driver has state machine
    pub fn has_states(&self) -> bool {
        !self.driver.states.is_empty()
    }

    /// Check if driver has calibration
    pub fn has_calibration(&self) -> bool {
        self.driver.calibration.is_some()
    }
}

