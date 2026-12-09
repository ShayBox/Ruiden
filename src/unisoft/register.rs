//! Modbus register map of the `UniSoft` custom firmware for `RD60xx` supplies.
//!
//! Compiled in only with the `unisoft` feature. Registers below 256 that are
//! shared with the stock firmware live in [`crate::register::Register`]; this
//! map covers the extra registers the custom firmware adds (everything from
//! 512 up, plus a few gaps such as [`Register::CF_FLAG`]).
//!
//! Beware two quirks of the custom firmware:
//!
//! - Reading [`Register::EVENTS`] clears the event flags, and reading
//!   [`Register::I_OUT_AVG`] resets the sample accumulators used by
//!   [`Register::V_OUT_AVG`], so neither is safe to poll casually.
//! - Settings written to the 590-745 block only take effect in RAM; they are
//!   persisted to NVRAM by a [`Register::SAVE_CMD`] command, e.g.
//!   [`crate::unisoft::Save::HomeSettings`].

register_map! {
    /// A holding register added by the custom firmware.
    pub enum Register {
    /* Custom firmware detection */
    /// Custom firmware flag; a non-zero read confirms a `UniSoft` build
    CF_FLAG    = 79,

    /* Version information */
    /// Magic value, `0x1234` on the custom firmware (see [`crate::unisoft::FW_MAGIC`])
    MAGIC      = 512,
    /// Modbus protocol version of the custom firmware (currently 8)
    PROTOCOL   = 513,
    /// Firmware version extension: low byte = build, high byte = revision letter, complementing
    /// [`crate::Register::FW`]
    FW_EXT     = 515,

    /* Measurement mirrors (read-only copies of the writable originals) */
    /// Voltage setpoint
    V_SET      = 516,
    /// Current setpoint
    I_SET      = 517,
    /// Input voltage
    V_IN       = 518,
    /// Output voltage
    V_OUT      = 519,
    /// Output current
    I_OUT      = 520,
    /// Output power, high word (32-bit)
    P_OUT_H    = 521,
    /// Output power, low word
    P_OUT_L    = 522,
    /// Output voltage averaged over the last <65 samples
    V_OUT_AVG  = 523,
    /// Output current averaged; reading it resets both accumulators
    I_OUT_AVG  = 524,
    /// Full state word: protection state, output, CV/CC, locks, mute (see
    /// [`crate::unisoft::State`])
    STATE      = 525,
    /// Charging status word (see [`crate::unisoft::ChargeStatus`])
    CHARGE_STATE = 526,
    /// Internal temperature in °C as a signed value, no sign flag needed
    INT_C      = 527,
    /// External/battery probe temperature in °C, signed
    EXT_C      = 528,
    /// Battery voltage
    V_BAT      = 529,
    /// Amp-hour counter, high word; must be read together with `AH_L` in one request
    AH_H       = 530,
    /// Amp-hour counter, low word
    AH_L       = 531,
    /// Watt-hour counter, high word; read together with `WH_L` in one request
    WH_H       = 532,
    /// Watt-hour counter, low word
    WH_L       = 533,
    /// Output timer, high word in seconds; read together with `TIMER_L`
    TIMER_H    = 534,
    /// Output timer, low word
    TIMER_L    = 535,
    /// Charge time, high word in seconds; read together with `CHARGE_TIME_L`
    CHARGE_TIME_H = 536,
    /// Charge time, low word
    CHARGE_TIME_L = 537,

    /* Protection settings as configured on the unit */
    /// Over-voltage protection limit
    OVP        = 538,
    /// Over-current protection limit
    OCP        = 539,
    /// Over-power protection limit, high word (32-bit)
    OPP_H      = 540,
    /// Over-power protection limit, low word
    OPP_L      = 541,
    /// Reverse-polarity protection threshold
    ORP        = 542,
    /// Under-voltage protection threshold
    UVP        = 543,
    /// Under-current protection threshold
    UCP        = 544,
    /// Under-current protection time
    UCPT       = 545,

    /* Raw ADC values */
    /// ADC reading of the internal temperature
    ADC_SYS_TEMP = 546,
    /// ADC reading of the battery temperature
    ADC_BATT_TEMP = 547,
    /// ADC reading of the input voltage
    ADC_IN_VOLT = 548,
    /// ADC reading of the battery voltage
    ADC_BATT_VOLT = 549,
    /// ADC reading of the output voltage, high word
    ADC_OUT_VOLT_H = 550,
    /// ADC reading of the output voltage, low word
    ADC_OUT_VOLT_L = 551,
    /// ADC reading of the output current, high word
    ADC_OUT_CURR_H = 552,
    /// ADC reading of the output current, low word
    ADC_OUT_CURR_L = 553,

    /* Events and hardware identification */
    /// Event flags, see [`crate::unisoft::EventFlags`]; reading clears them
    EVENTS     = 563,
    /// Display controller ID, high word
    DISPLAY_ID_H = 588,
    /// Display controller ID, low word
    DISPLAY_ID_L = 589,

    /* Home settings (registers 590-634) */
    /// Language
    HOME_LANG  = 590,
    /// Accept setpoints while the output is on
    HOME_TAKE_OK = 591,
    /// Recall setpoints when the output turns off
    HOME_TAKE_OUT = 592,
    /// Digit style: 32x60, 24x48, 7-seg v1, 7-seg v2
    HOME_DIGITS = 593,
    /// Leading zero style: default, blank, float
    HOME_LEAD_ZEROS = 594,
    /// What the status line shows: Ah, Wh, V-BATT, temperatures, ADC ...
    HOME_STATUS_INFO = 595,
    /// Memory cell hint duration: off, 2s, 3s, 5s
    HOME_MEM_HINT = 596,
    /// Shift the memory table
    HOME_SHIFT_MEM = 597,
    /// Skip leaving the VSET/ISET edit screen
    HOME_SKIP_LEAVE = 598,
    /// Save the multiplier with the settings
    HOME_SAVE_MUL = 599,
    /// Main screen layout
    HOME_MAIN_STYLE = 600,
    /// Seconds the VSET/ISET edit screen stays open (0-5999)
    HOME_IVSET_TIMEOUT = 601,
    /// Show the output state in the icon
    HOME_OFF_ICON = 602,
    /// Show the external temperature in the icon
    HOME_EXT_TEMP_ICON = 603,
    /// Save graph settings
    HOME_SAVE_GRAPH = 604,
    /// Use the custom colour palette
    HOME_CUSTOM_COLORS = 605,

    /* Home settings: custom colours (registers 606-630), see [`crate::unisoft::Color`] */
    /// Colour: output voltage
    COLOR_VOLTAGE = 606,
    /// Colour: output current
    COLOR_CURRENT = 607,
    /// Colour: output power
    COLOR_POWER = 608,
    /// Colour: input voltage
    COLOR_INPUT = 609,
    /// Colour: voltage setpoint
    COLOR_VSET = 610,
    /// Colour: current setpoint
    COLOR_ISET = 611,
    /// Colour: battery information
    COLOR_BATT_INFO = 612,
    /// Colour: OVP
    COLOR_OVP  = 613,
    /// Colour: OCP
    COLOR_OCP  = 614,
    /// Colour: OPP
    COLOR_OPP  = 615,
    /// Colour: ORP
    COLOR_ORP  = 616,
    /// Colour: Ah counter
    COLOR_AH   = 617,
    /// Colour: Wh counter
    COLOR_WH   = 618,
    /// Colour: battery voltage
    COLOR_V_BATT = 619,
    /// Colour: battery temperature
    COLOR_T_BATT = 620,
    /// Colour: CC indicator
    COLOR_CC   = 621,
    /// Colour: CC indicator background
    COLOR_CC_BG = 622,
    /// Colour: load resistance
    COLOR_RL   = 623,
    /// Colour: timer
    COLOR_TIMER = 624,
    /// Colour: graph curve V
    COLOR_CURVE_V = 625,
    /// Colour: graph curve I
    COLOR_CURVE_I = 626,
    /// Colour: graph curve W
    COLOR_CURVE_W = 627,
    /// Colour: graph curve T
    COLOR_CURVE_T = 628,
    /// Colour: legend 1 (Ah)
    COLOR_L1_AH = 629,
    /// Colour: legend 1 (Wh)
    COLOR_L1_WH = 630,

    /* Home settings: styles and flags (registers 631-634) */
    /// Invert label/number colours
    HOME_INVERT_LABELS = 631,
    /// Use the small font
    HOME_SMALL_FONT = 632,
    /// Draw inactive 7-seg elements
    HOME_SEG_INACTIVE = 633,
    /// Bit field of what the main screen shows, see [`crate::unisoft::StyleFlags`]
    HOME_STYLE_FLAGS = 634,

    /* Charge settings (registers 640-652) */
    /// Reset the Ah/Wh counters when charging
    CHG_RESET_AH_WH = 640,
    /// Charge buzzer
    CHG_BUZZER = 641,
    /// Charge screen layout
    CHG_MODE_STYLE = 642,
    /// Preset slot used for charge mode (0-9)
    CHG_MODE_MEM_CELL = 643,
    /// Charge cut-off time in seconds (0-5999)
    CHG_CUTOFF_TIME = 644,
    /// Charge cut-off current
    CHG_CUTOFF_CURRENT = 645,
    /// Charge cut-off capacity, high word in mAh; read together with `_L`
    CHG_CUTOFF_CAP_H = 646,
    /// Charge cut-off capacity, low word
    CHG_CUTOFF_CAP_L = 647,
    /// Charge over-temperature limit in °C (0-180)
    CHG_OTP    = 648,
    /// Charge dV/dT threshold (0-1000)
    CHG_DVDT   = 649,
    /// Charge dV/dT delay in seconds (1-60)
    CHG_DVDT_DELAY = 650,
    /// Charge 0 dV/dT delay in seconds (`0` disables, otherwise 10-60)
    CHG_0DVDT_DELAY = 651,
    /// Charge cut-off-current delay in seconds
    CHG_IOFF_DELAY = 652,

    /* Settings (registers 660-698) */
    /// Boot logo
    SET_LOGO   = 660,
    /// Backlight level (0-5)
    SET_BRIGHT = 661,
    /// Display update rate, see [`crate::unisoft::UpdateRate`]
    SET_UPDATE_RATE = 662,
    /// Maximum output power
    SET_MAX_POWER = 663,
    /// Power state after boot
    SET_BOOT_POWER = 664,
    /// Output state after boot
    SET_BOOT_OUTPUT = 665,
    /// Date format: `YYYY-MM-DD` or `DD-MM-YYYY`
    SET_DATE_FORMAT = 666,
    /// Show temperatures in °F
    SET_FAHRENHEIT = 667,
    /// Use the power switch for the output
    SET_POWER_SWITCH = 668,
    /// Allow the screensaver
    SET_ALLOW_SCREENSAVER = 669,
    /// Buzzer on Modbus traffic
    SET_COMM_BUZZER = 670,
    /// Status LED behaviour, see [`crate::unisoft::LedMode`]
    SET_CUSTOM_LED = 671,
    /// Power LED brightness step, `0` = off, `1`..=`21` = 0%..100%
    SET_POWER_LED = 672,
    /// Auto power-off delay in seconds (0-3599)
    SET_AUTO_POWER_OFF = 673,
    /// Screensaver delay in seconds (0-3599)
    SET_SCREENSAVER = 674,
    /// Backlight while in the screensaver
    SET_SCREENSAVER_BRIGHT = 675,
    /// External temperature limit in °C (0-180)
    SET_EXT_OTP = 676,
    /// V/I set restriction, high word; read together with `_L`
    SET_VISET_LIMIT_H = 677,
    /// V/I set restriction, low word
    SET_VISET_LIMIT_L = 678,
    /// Communication interface, see [`crate::unisoft::Interface`]
    SET_INTERFACE = 679,
    /// Modbus baud rate index, see [`crate::unisoft::Baudrate`]
    SET_BAUDRATE = 680,
    /// Restart after a blue-screen failure
    SET_BSOD_RESTART = 681,
    /// Skip the CV/CC transition delay
    SET_SKIP_CC_DELAY = 682,
    /// Ignore the keypad lock in Modbus
    SET_SKIP_KEYPAD_LOCK = 683,
    /// Lock the keypad on boot
    SET_BOOT_KEY_LOCK = 684,
    /// Run the clock while the output is off
    SET_STANDBY_CLOCK = 685,
    /// Preset slot recalled on boot (0-9)
    SET_BOOT_MEM = 686,
    /// RTC calibration offset (0-127)
    SET_RTC_CALIB = 687,
    /// Report voltage as mV instead of V
    SET_VOLTAGE_UNITS = 688,
    /// Report current as mA instead of A
    SET_CURRENT_UNITS = 689,
    /// Backlight level for key presses in the screensaver (0-20)
    SET_SCREENSAVER_KEYS = 690,
    /// Wake the display with the on/off key
    SET_WAKEUP_ONOFF = 691,
    /// Hide the date
    SET_HIDE_DATE = 692,
    /// Hide the time
    SET_HIDE_TIME = 693,
    /// USB serial baud rate index
    SET_USB_BAUDRATE = 698,

    /* Quick settings (registers 700-709) */
    /// Under-voltage protection threshold
    QS_UVP     = 700,
    /// Reverse-polarity protection threshold
    QS_ORP     = 701,
    /// Enable reverse-polarity protection
    QS_ORP_ENABLE = 702,
    /// ORP timeout (0-100)
    QS_ORP_TIMEOUT = 703,
    /// Graph window time in bits 0-12, mode in bits 14-15, see [`crate::unisoft::GraphWindow`]
    QS_GRAPH_WINDOW = 704,
    /// Treat the green terminal as the output
    QS_GREEN_TERM = 705,
    /// Under-current protection threshold
    QS_UCP     = 706,
    /// Under-current protection time
    QS_UCPT    = 707,
    /// Minimum input voltage in 0.1V steps
    QS_MIN_INPUT = 708,
    /// Maximum output voltage
    QS_MAX_OUTPUT = 709,

    /* Buzzer settings (registers 720-728) */
    /// Mute all buzzer output
    BUZ_MUTE   = 720,
    /// Key press beep
    BUZ_KEY    = 721,
    /// Beep on over-voltage/current/power
    BUZ_OXP    = 722,
    /// Beep when entering CC
    BUZ_CC     = 723,
    /// Keep beeping while in CC
    BUZ_CC_PERMANENT = 724,
    /// Beep on auto power-off
    BUZ_AUTO_OFF = 725,
    /// Beep when the timer expires
    BUZ_TIMER  = 726,
    /// Beep on auto power-on
    BUZ_AUTO_ON = 727,
    /// Beep on Modbus traffic
    BUZ_COMM   = 728,

    /* Session settings (registers 740-745) */
    /// Output off time, high word in seconds; read together with `_L`
    SESS_OFF_TIME_H = 740,
    /// Output off time, low word
    SESS_OFF_TIME_L = 741,
    /// Output on time, high word in seconds
    SESS_ON_TIME_H = 742,
    /// Output on time, low word
    SESS_ON_TIME_L = 743,
    /// Timer mode: off, single, cyclic
    SESS_TIMER_MODE = 744,
    /// Reset the output timer
    SESS_TIMER_RESET = 745,

    /* Save and calibration */
    /// Write-only command register: settings live in RAM until one of the `SAVE_*` commands is
    /// written
    SAVE_CMD   = 889,
    /// Calibration: input voltage scale
    CAL_IN_SCALE = 890,
    /// Calibration: input voltage zero offset
    CAL_IN_ZERO = 891,
    /// Calibration: battery voltage scale
    CAL_BATT_SCALE = 892,
    /// Write-only: restore the factory calibration from its backup, write `0x1501`
    CAL_RESTORE_FACTORY = 893,

    /* Extended preset/memory cells M0-M9: setpoints plus OVP, OCP and OPP limits, stride 6 */
    /// Preset 0: voltage setpoint
    M0_V       = 920,
    /// Preset 0: current setpoint
    M0_I       = 921,
    /// Preset 0: over-voltage limit
    M0_OVP     = 922,
    /// Preset 0: over-current limit
    M0_OCP     = 923,
    /// Preset 0: over-power limit, high word (32-bit)
    M0_OPP_H   = 924,
    /// Preset 0: over-power limit, low word
    M0_OPP_L   = 925,
    /// Preset 1: voltage setpoint
    M1_V       = 926,
    /// Preset 1: current setpoint
    M1_I       = 927,
    /// Preset 1: over-voltage limit
    M1_OVP     = 928,
    /// Preset 1: over-current limit
    M1_OCP     = 929,
    /// Preset 1: over-power limit, high word (32-bit)
    M1_OPP_H   = 930,
    /// Preset 1: over-power limit, low word
    M1_OPP_L   = 931,
    /// Preset 2: voltage setpoint
    M2_V       = 932,
    /// Preset 2: current setpoint
    M2_I       = 933,
    /// Preset 2: over-voltage limit
    M2_OVP     = 934,
    /// Preset 2: over-current limit
    M2_OCP     = 935,
    /// Preset 2: over-power limit, high word (32-bit)
    M2_OPP_H   = 936,
    /// Preset 2: over-power limit, low word
    M2_OPP_L   = 937,
    /// Preset 3: voltage setpoint
    M3_V       = 938,
    /// Preset 3: current setpoint
    M3_I       = 939,
    /// Preset 3: over-voltage limit
    M3_OVP     = 940,
    /// Preset 3: over-current limit
    M3_OCP     = 941,
    /// Preset 3: over-power limit, high word (32-bit)
    M3_OPP_H   = 942,
    /// Preset 3: over-power limit, low word
    M3_OPP_L   = 943,
    /// Preset 4: voltage setpoint
    M4_V       = 944,
    /// Preset 4: current setpoint
    M4_I       = 945,
    /// Preset 4: over-voltage limit
    M4_OVP     = 946,
    /// Preset 4: over-current limit
    M4_OCP     = 947,
    /// Preset 4: over-power limit, high word (32-bit)
    M4_OPP_H   = 948,
    /// Preset 4: over-power limit, low word
    M4_OPP_L   = 949,
    /// Preset 5: voltage setpoint
    M5_V       = 950,
    /// Preset 5: current setpoint
    M5_I       = 951,
    /// Preset 5: over-voltage limit
    M5_OVP     = 952,
    /// Preset 5: over-current limit
    M5_OCP     = 953,
    /// Preset 5: over-power limit, high word (32-bit)
    M5_OPP_H   = 954,
    /// Preset 5: over-power limit, low word
    M5_OPP_L   = 955,
    /// Preset 6: voltage setpoint
    M6_V       = 956,
    /// Preset 6: current setpoint
    M6_I       = 957,
    /// Preset 6: over-voltage limit
    M6_OVP     = 958,
    /// Preset 6: over-current limit
    M6_OCP     = 959,
    /// Preset 6: over-power limit, high word (32-bit)
    M6_OPP_H   = 960,
    /// Preset 6: over-power limit, low word
    M6_OPP_L   = 961,
    /// Preset 7: voltage setpoint
    M7_V       = 962,
    /// Preset 7: current setpoint
    M7_I       = 963,
    /// Preset 7: over-voltage limit
    M7_OVP     = 964,
    /// Preset 7: over-current limit
    M7_OCP     = 965,
    /// Preset 7: over-power limit, high word (32-bit)
    M7_OPP_H   = 966,
    /// Preset 7: over-power limit, low word
    M7_OPP_L   = 967,
    /// Preset 8: voltage setpoint
    M8_V       = 968,
    /// Preset 8: current setpoint
    M8_I       = 969,
    /// Preset 8: over-voltage limit
    M8_OVP     = 970,
    /// Preset 8: over-current limit
    M8_OCP     = 971,
    /// Preset 8: over-power limit, high word (32-bit)
    M8_OPP_H   = 972,
    /// Preset 8: over-power limit, low word
    M8_OPP_L   = 973,
    /// Preset 9: voltage setpoint
    M9_V       = 974,
    /// Preset 9: current setpoint
    M9_I       = 975,
    /// Preset 9: over-voltage limit
    M9_OVP     = 976,
    /// Preset 9: over-current limit
    M9_OCP     = 977,
    /// Preset 9: over-power limit, high word (32-bit)
    M9_OPP_H   = 978,
    /// Preset 9: over-power limit, low word
    M9_OPP_L   = 979,
    }
}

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
