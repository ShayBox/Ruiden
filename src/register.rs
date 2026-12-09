//! Modbus RTU holding-register map for Ruiden RD-series power supplies.
//!
//! Registers 21-31, 42-47, 54, 63-65, 73-79 and 120-255 are unused/unknown.
//! The calibration registers (55-62) are only persisted after writing a commit
//! value to [`Register::CAL_COMMIT`]; changing them can make the unit unsafe.

register_map! {
    /// A holding register address.
    pub enum Register {
    /* Identification */
    /// Device ID, e.g. `60181` for an RD6018 (see [`crate::Model::from_id`])
    ID         = 0,
    /// Serial number, high word
    SN_H       = 1,
    /// Serial number, low word
    SN_L       = 2,
    /// Firmware version, e.g. `136` = v1.36
    FW         = 3,

    /* Measurement & state */
    /// Internal temperature (°C) sign flag, `0` = positive, `1` = negative
    INT_C_S    = 4,
    /// Internal temperature (°C) magnitude
    INT_C      = 5,
    /// Internal temperature (°F) sign flag, `0` = positive, `1` = negative
    INT_F_S    = 6,
    /// Internal temperature (°F) magnitude
    INT_F      = 7,
    /// Voltage setpoint
    V_SET      = 8,
    /// Current setpoint
    I_SET      = 9,
    /// Voltage measured at the output
    V_OUT      = 10,
    /// Current measured at the output
    I_OUT      = 11,
    /// Output power, high word: registers 12/13 are one 32-bit value because
    /// an RD6018 (1080 W) does not fit a single word at the ÷100 scale
    P_OUT_H    = 12,
    /// Output power, low word
    P_OUT_L    = 13,
    /// Voltage at the input
    V_IN       = 14,
    /// Keypad lock, `0` = unlocked, `1` = locked
    KEYPAD     = 15,
    /// Protection status, `0` = none, `1` = over-voltage, `2` = over-current
    OVP_OCP    = 16,
    /// Regulation mode, `0` = constant voltage, `1` = constant current
    CV_CC      = 17,
    /// Output enable, `0` = off, `1` = on
    OUTPUT     = 18,
    /// Active preset/memory slot (writing it recalls that preset)
    PRESET     = 19,
    /// Current range, only meaningful on the RD6012P: `0` = 6A, `1` = 12A
    I_RANGE    = 20,

    /* Battery mode */
    /// Battery mode active, `0` = off, `1` = on
    BAT_MODE   = 32,
    /// Battery voltage
    V_BAT      = 33,
    /// External temperature probe (°C) sign flag, `0` = positive, `1` = negative
    EXT_C_S    = 34,
    /// External temperature probe (°C) magnitude, unconnected probes read `-128`
    EXT_C      = 35,
    /// External temperature probe (°F) sign flag, `0` = positive, `1` = negative
    EXT_F_S    = 36,
    /// External temperature probe (°F) magnitude
    EXT_F      = 37,
    /// Charge counter (Ah), high word, divide the combined value by 1000
    AH_H       = 38,
    /// Charge counter (Ah), low word
    AH_L       = 39,
    /// Energy counter (Wh), high word, divide the combined value by 1000
    WH_H       = 40,
    /// Energy counter (Wh), low word
    WH_L       = 41,

    /* Real-time clock (absent on the RK6006) */
    /// Year, e.g. `2022`
    YEAR       = 48,
    /// Month, 1-12
    MONTH      = 49,
    /// Day of month, 1-31
    DAY        = 50,
    /// Hour, 0-23
    HOUR       = 51,
    /// Minute, 0-59
    MINUTE     = 52,
    /// Second, 0-59
    SECOND     = 53,

    /* Calibration - DO NOT CHANGE unless you know what you are doing! */
    /// Commit calibration registers (55-62) to NVRAM, write `0xA1` (161) to save
    CAL_COMMIT = 54,
    /// Output voltage, zero offset
    V_OUT_ZERO = 55,
    /// Output voltage, scale
    V_OUT_SCALE = 56,
    /// Back-side voltage, zero offset
    V_BACK_ZERO = 57,
    /// Back-side voltage, scale
    V_BACK_SCALE = 58,
    /// Output current, zero offset
    I_OUT_ZERO = 59,
    /// Output current, scale
    I_OUT_SCALE = 60,
    /// Back-side current, zero offset
    I_BACK_ZERO = 61,
    /// Back-side current, scale
    I_BACK_SCALE = 62,

    /* Settings/options */
    /// Option: accept set values while the output is on
    OPT_TAKE_OK = 66,
    /// Option: recall set values when the output turns off
    OPT_TAKE_OUT = 67,
    /// Option: restore the output state on power-on
    OPT_BOOT_POW = 68,
    /// Option: buzzer enabled
    OPT_BUZZ   = 69,
    /// Option: boot logo enabled
    OPT_LOGO   = 70,
    /// Option: display language
    OPT_LANG   = 71,
    /// Option: backlight
    OPT_LIGHT  = 72,

    /* Presets/memory slots M0-M9: voltage, current, OVP, OCP per slot */
    M0_V       = 80,
    M0_I       = 81,
    M0_OVP     = 82,
    M0_OCP     = 83,
    M1_V       = 84,
    M1_I       = 85,
    M1_OVP     = 86,
    M1_OCP     = 87,
    M2_V       = 88,
    M2_I       = 89,
    M2_OVP     = 90,
    M2_OCP     = 91,
    M3_V       = 92,
    M3_I       = 93,
    M3_OVP     = 94,
    M3_OCP     = 95,
    M4_V       = 96,
    M4_I       = 97,
    M4_OVP     = 98,
    M4_OCP     = 99,
    M5_V       = 100,
    M5_I       = 101,
    M5_OVP     = 102,
    M5_OCP     = 103,
    M6_V       = 104,
    M6_I       = 105,
    M6_OVP     = 106,
    M6_OCP     = 107,
    M7_V       = 108,
    M7_I       = 109,
    M7_OVP     = 110,
    M7_OCP     = 111,
    M8_V       = 112,
    M8_I       = 113,
    M8_OVP     = 114,
    M8_OCP     = 115,
    M9_V       = 116,
    M9_I       = 117,
    M9_OVP     = 118,
    M9_OCP     = 119,

    /* System */
    /// System command register. Write [`CMD_REBOOT`] to reboot into the
    /// bootloader (flash) mode; the unit usually does not answer this write.
    SYS_CMD    = 256,
    }
}

/// Value for [`Register::CAL_COMMIT`]: writes the calibration registers to NVRAM.
pub const CAL_COMMIT_NVRAM: u16 = 0xA1;

/// Value for [`Register::SYS_CMD`]: reboots the unit into bootloader (flash) mode.
pub const CMD_REBOOT: u16 = 0x1601;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_register_round_trips_through_its_address() {
        for register in Register::ALL {
            assert_eq!(
                <Register as TryFrom<u16>>::try_from(register.address()),
                Ok(*register)
            );
        }
    }

    #[test]
    fn the_table_is_sorted_unique_and_named() {
        for pair in Register::ALL.windows(2) {
            assert!(pair[0].address() < pair[1].address());
            assert_ne!(pair[0].name(), pair[1].name());
            assert_ne!(pair[0].name(), "");
        }
    }
}
