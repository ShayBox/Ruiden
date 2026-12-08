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

/// A holding register added by the custom firmware.
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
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

impl Register {
    /// The register's Modbus address.
    #[must_use]
    pub const fn address(self) -> u16 {
        self as u16
    }

    /// The register's name, e.g. `"HOME_LANG"`.
    // The table is a flat mirror of the register map, so it is long by
    // construction.
    #[allow(clippy::too_many_lines)]
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::CF_FLAG => "CF_FLAG",
            Self::MAGIC => "MAGIC",
            Self::PROTOCOL => "PROTOCOL",
            Self::FW_EXT => "FW_EXT",
            Self::V_SET => "V_SET",
            Self::I_SET => "I_SET",
            Self::V_IN => "V_IN",
            Self::V_OUT => "V_OUT",
            Self::I_OUT => "I_OUT",
            Self::P_OUT_H => "P_OUT_H",
            Self::P_OUT_L => "P_OUT_L",
            Self::V_OUT_AVG => "V_OUT_AVG",
            Self::I_OUT_AVG => "I_OUT_AVG",
            Self::STATE => "STATE",
            Self::CHARGE_STATE => "CHARGE_STATE",
            Self::INT_C => "INT_C",
            Self::EXT_C => "EXT_C",
            Self::V_BAT => "V_BAT",
            Self::AH_H => "AH_H",
            Self::AH_L => "AH_L",
            Self::WH_H => "WH_H",
            Self::WH_L => "WH_L",
            Self::TIMER_H => "TIMER_H",
            Self::TIMER_L => "TIMER_L",
            Self::CHARGE_TIME_H => "CHARGE_TIME_H",
            Self::CHARGE_TIME_L => "CHARGE_TIME_L",
            Self::OVP => "OVP",
            Self::OCP => "OCP",
            Self::OPP_H => "OPP_H",
            Self::OPP_L => "OPP_L",
            Self::ORP => "ORP",
            Self::UVP => "UVP",
            Self::UCP => "UCP",
            Self::UCPT => "UCPT",
            Self::ADC_SYS_TEMP => "ADC_SYS_TEMP",
            Self::ADC_BATT_TEMP => "ADC_BATT_TEMP",
            Self::ADC_IN_VOLT => "ADC_IN_VOLT",
            Self::ADC_BATT_VOLT => "ADC_BATT_VOLT",
            Self::ADC_OUT_VOLT_H => "ADC_OUT_VOLT_H",
            Self::ADC_OUT_VOLT_L => "ADC_OUT_VOLT_L",
            Self::ADC_OUT_CURR_H => "ADC_OUT_CURR_H",
            Self::ADC_OUT_CURR_L => "ADC_OUT_CURR_L",
            Self::EVENTS => "EVENTS",
            Self::DISPLAY_ID_H => "DISPLAY_ID_H",
            Self::DISPLAY_ID_L => "DISPLAY_ID_L",
            Self::HOME_LANG => "HOME_LANG",
            Self::HOME_TAKE_OK => "HOME_TAKE_OK",
            Self::HOME_TAKE_OUT => "HOME_TAKE_OUT",
            Self::HOME_DIGITS => "HOME_DIGITS",
            Self::HOME_LEAD_ZEROS => "HOME_LEAD_ZEROS",
            Self::HOME_STATUS_INFO => "HOME_STATUS_INFO",
            Self::HOME_MEM_HINT => "HOME_MEM_HINT",
            Self::HOME_SHIFT_MEM => "HOME_SHIFT_MEM",
            Self::HOME_SKIP_LEAVE => "HOME_SKIP_LEAVE",
            Self::HOME_SAVE_MUL => "HOME_SAVE_MUL",
            Self::HOME_MAIN_STYLE => "HOME_MAIN_STYLE",
            Self::HOME_IVSET_TIMEOUT => "HOME_IVSET_TIMEOUT",
            Self::HOME_OFF_ICON => "HOME_OFF_ICON",
            Self::HOME_EXT_TEMP_ICON => "HOME_EXT_TEMP_ICON",
            Self::HOME_SAVE_GRAPH => "HOME_SAVE_GRAPH",
            Self::HOME_CUSTOM_COLORS => "HOME_CUSTOM_COLORS",
            Self::COLOR_VOLTAGE => "COLOR_VOLTAGE",
            Self::COLOR_CURRENT => "COLOR_CURRENT",
            Self::COLOR_POWER => "COLOR_POWER",
            Self::COLOR_INPUT => "COLOR_INPUT",
            Self::COLOR_VSET => "COLOR_VSET",
            Self::COLOR_ISET => "COLOR_ISET",
            Self::COLOR_BATT_INFO => "COLOR_BATT_INFO",
            Self::COLOR_OVP => "COLOR_OVP",
            Self::COLOR_OCP => "COLOR_OCP",
            Self::COLOR_OPP => "COLOR_OPP",
            Self::COLOR_ORP => "COLOR_ORP",
            Self::COLOR_AH => "COLOR_AH",
            Self::COLOR_WH => "COLOR_WH",
            Self::COLOR_V_BATT => "COLOR_V_BATT",
            Self::COLOR_T_BATT => "COLOR_T_BATT",
            Self::COLOR_CC => "COLOR_CC",
            Self::COLOR_CC_BG => "COLOR_CC_BG",
            Self::COLOR_RL => "COLOR_RL",
            Self::COLOR_TIMER => "COLOR_TIMER",
            Self::COLOR_CURVE_V => "COLOR_CURVE_V",
            Self::COLOR_CURVE_I => "COLOR_CURVE_I",
            Self::COLOR_CURVE_W => "COLOR_CURVE_W",
            Self::COLOR_CURVE_T => "COLOR_CURVE_T",
            Self::COLOR_L1_AH => "COLOR_L1_AH",
            Self::COLOR_L1_WH => "COLOR_L1_WH",
            Self::HOME_INVERT_LABELS => "HOME_INVERT_LABELS",
            Self::HOME_SMALL_FONT => "HOME_SMALL_FONT",
            Self::HOME_SEG_INACTIVE => "HOME_SEG_INACTIVE",
            Self::HOME_STYLE_FLAGS => "HOME_STYLE_FLAGS",
            Self::CHG_RESET_AH_WH => "CHG_RESET_AH_WH",
            Self::CHG_BUZZER => "CHG_BUZZER",
            Self::CHG_MODE_STYLE => "CHG_MODE_STYLE",
            Self::CHG_MODE_MEM_CELL => "CHG_MODE_MEM_CELL",
            Self::CHG_CUTOFF_TIME => "CHG_CUTOFF_TIME",
            Self::CHG_CUTOFF_CURRENT => "CHG_CUTOFF_CURRENT",
            Self::CHG_CUTOFF_CAP_H => "CHG_CUTOFF_CAP_H",
            Self::CHG_CUTOFF_CAP_L => "CHG_CUTOFF_CAP_L",
            Self::CHG_OTP => "CHG_OTP",
            Self::CHG_DVDT => "CHG_DVDT",
            Self::CHG_DVDT_DELAY => "CHG_DVDT_DELAY",
            Self::CHG_0DVDT_DELAY => "CHG_0DVDT_DELAY",
            Self::CHG_IOFF_DELAY => "CHG_IOFF_DELAY",
            Self::SET_LOGO => "SET_LOGO",
            Self::SET_BRIGHT => "SET_BRIGHT",
            Self::SET_UPDATE_RATE => "SET_UPDATE_RATE",
            Self::SET_MAX_POWER => "SET_MAX_POWER",
            Self::SET_BOOT_POWER => "SET_BOOT_POWER",
            Self::SET_BOOT_OUTPUT => "SET_BOOT_OUTPUT",
            Self::SET_DATE_FORMAT => "SET_DATE_FORMAT",
            Self::SET_FAHRENHEIT => "SET_FAHRENHEIT",
            Self::SET_POWER_SWITCH => "SET_POWER_SWITCH",
            Self::SET_ALLOW_SCREENSAVER => "SET_ALLOW_SCREENSAVER",
            Self::SET_COMM_BUZZER => "SET_COMM_BUZZER",
            Self::SET_CUSTOM_LED => "SET_CUSTOM_LED",
            Self::SET_POWER_LED => "SET_POWER_LED",
            Self::SET_AUTO_POWER_OFF => "SET_AUTO_POWER_OFF",
            Self::SET_SCREENSAVER => "SET_SCREENSAVER",
            Self::SET_SCREENSAVER_BRIGHT => "SET_SCREENSAVER_BRIGHT",
            Self::SET_EXT_OTP => "SET_EXT_OTP",
            Self::SET_VISET_LIMIT_H => "SET_VISET_LIMIT_H",
            Self::SET_VISET_LIMIT_L => "SET_VISET_LIMIT_L",
            Self::SET_INTERFACE => "SET_INTERFACE",
            Self::SET_BAUDRATE => "SET_BAUDRATE",
            Self::SET_BSOD_RESTART => "SET_BSOD_RESTART",
            Self::SET_SKIP_CC_DELAY => "SET_SKIP_CC_DELAY",
            Self::SET_SKIP_KEYPAD_LOCK => "SET_SKIP_KEYPAD_LOCK",
            Self::SET_BOOT_KEY_LOCK => "SET_BOOT_KEY_LOCK",
            Self::SET_STANDBY_CLOCK => "SET_STANDBY_CLOCK",
            Self::SET_BOOT_MEM => "SET_BOOT_MEM",
            Self::SET_RTC_CALIB => "SET_RTC_CALIB",
            Self::SET_VOLTAGE_UNITS => "SET_VOLTAGE_UNITS",
            Self::SET_CURRENT_UNITS => "SET_CURRENT_UNITS",
            Self::SET_SCREENSAVER_KEYS => "SET_SCREENSAVER_KEYS",
            Self::SET_WAKEUP_ONOFF => "SET_WAKEUP_ONOFF",
            Self::SET_HIDE_DATE => "SET_HIDE_DATE",
            Self::SET_HIDE_TIME => "SET_HIDE_TIME",
            Self::SET_USB_BAUDRATE => "SET_USB_BAUDRATE",
            Self::QS_UVP => "QS_UVP",
            Self::QS_ORP => "QS_ORP",
            Self::QS_ORP_ENABLE => "QS_ORP_ENABLE",
            Self::QS_ORP_TIMEOUT => "QS_ORP_TIMEOUT",
            Self::QS_GRAPH_WINDOW => "QS_GRAPH_WINDOW",
            Self::QS_GREEN_TERM => "QS_GREEN_TERM",
            Self::QS_UCP => "QS_UCP",
            Self::QS_UCPT => "QS_UCPT",
            Self::QS_MIN_INPUT => "QS_MIN_INPUT",
            Self::QS_MAX_OUTPUT => "QS_MAX_OUTPUT",
            Self::BUZ_MUTE => "BUZ_MUTE",
            Self::BUZ_KEY => "BUZ_KEY",
            Self::BUZ_OXP => "BUZ_OXP",
            Self::BUZ_CC => "BUZ_CC",
            Self::BUZ_CC_PERMANENT => "BUZ_CC_PERMANENT",
            Self::BUZ_AUTO_OFF => "BUZ_AUTO_OFF",
            Self::BUZ_TIMER => "BUZ_TIMER",
            Self::BUZ_AUTO_ON => "BUZ_AUTO_ON",
            Self::BUZ_COMM => "BUZ_COMM",
            Self::SESS_OFF_TIME_H => "SESS_OFF_TIME_H",
            Self::SESS_OFF_TIME_L => "SESS_OFF_TIME_L",
            Self::SESS_ON_TIME_H => "SESS_ON_TIME_H",
            Self::SESS_ON_TIME_L => "SESS_ON_TIME_L",
            Self::SESS_TIMER_MODE => "SESS_TIMER_MODE",
            Self::SESS_TIMER_RESET => "SESS_TIMER_RESET",
            Self::SAVE_CMD => "SAVE_CMD",
            Self::CAL_IN_SCALE => "CAL_IN_SCALE",
            Self::CAL_IN_ZERO => "CAL_IN_ZERO",
            Self::CAL_BATT_SCALE => "CAL_BATT_SCALE",
            Self::CAL_RESTORE_FACTORY => "CAL_RESTORE_FACTORY",
            Self::M0_V => "M0_V",
            Self::M0_I => "M0_I",
            Self::M0_OVP => "M0_OVP",
            Self::M0_OCP => "M0_OCP",
            Self::M0_OPP_H => "M0_OPP_H",
            Self::M0_OPP_L => "M0_OPP_L",
            Self::M1_V => "M1_V",
            Self::M1_I => "M1_I",
            Self::M1_OVP => "M1_OVP",
            Self::M1_OCP => "M1_OCP",
            Self::M1_OPP_H => "M1_OPP_H",
            Self::M1_OPP_L => "M1_OPP_L",
            Self::M2_V => "M2_V",
            Self::M2_I => "M2_I",
            Self::M2_OVP => "M2_OVP",
            Self::M2_OCP => "M2_OCP",
            Self::M2_OPP_H => "M2_OPP_H",
            Self::M2_OPP_L => "M2_OPP_L",
            Self::M3_V => "M3_V",
            Self::M3_I => "M3_I",
            Self::M3_OVP => "M3_OVP",
            Self::M3_OCP => "M3_OCP",
            Self::M3_OPP_H => "M3_OPP_H",
            Self::M3_OPP_L => "M3_OPP_L",
            Self::M4_V => "M4_V",
            Self::M4_I => "M4_I",
            Self::M4_OVP => "M4_OVP",
            Self::M4_OCP => "M4_OCP",
            Self::M4_OPP_H => "M4_OPP_H",
            Self::M4_OPP_L => "M4_OPP_L",
            Self::M5_V => "M5_V",
            Self::M5_I => "M5_I",
            Self::M5_OVP => "M5_OVP",
            Self::M5_OCP => "M5_OCP",
            Self::M5_OPP_H => "M5_OPP_H",
            Self::M5_OPP_L => "M5_OPP_L",
            Self::M6_V => "M6_V",
            Self::M6_I => "M6_I",
            Self::M6_OVP => "M6_OVP",
            Self::M6_OCP => "M6_OCP",
            Self::M6_OPP_H => "M6_OPP_H",
            Self::M6_OPP_L => "M6_OPP_L",
            Self::M7_V => "M7_V",
            Self::M7_I => "M7_I",
            Self::M7_OVP => "M7_OVP",
            Self::M7_OCP => "M7_OCP",
            Self::M7_OPP_H => "M7_OPP_H",
            Self::M7_OPP_L => "M7_OPP_L",
            Self::M8_V => "M8_V",
            Self::M8_I => "M8_I",
            Self::M8_OVP => "M8_OVP",
            Self::M8_OCP => "M8_OCP",
            Self::M8_OPP_H => "M8_OPP_H",
            Self::M8_OPP_L => "M8_OPP_L",
            Self::M9_V => "M9_V",
            Self::M9_I => "M9_I",
            Self::M9_OVP => "M9_OVP",
            Self::M9_OCP => "M9_OCP",
            Self::M9_OPP_H => "M9_OPP_H",
            Self::M9_OPP_L => "M9_OPP_L",
        }
    }
}

impl TryFrom<u16> for Register {
    type Error = u16;

    /// Converts a Modbus address into a known custom-firmware [`Register`].
    ///
    /// Returns the address back as the error when it is not one.
    #[allow(clippy::too_many_lines)]
    fn try_from(address: u16) -> Result<Self, Self::Error> {
        Ok(match address {
            79 => Self::CF_FLAG,
            512 => Self::MAGIC,
            513 => Self::PROTOCOL,
            515 => Self::FW_EXT,
            516 => Self::V_SET,
            517 => Self::I_SET,
            518 => Self::V_IN,
            519 => Self::V_OUT,
            520 => Self::I_OUT,
            521 => Self::P_OUT_H,
            522 => Self::P_OUT_L,
            523 => Self::V_OUT_AVG,
            524 => Self::I_OUT_AVG,
            525 => Self::STATE,
            526 => Self::CHARGE_STATE,
            527 => Self::INT_C,
            528 => Self::EXT_C,
            529 => Self::V_BAT,
            530 => Self::AH_H,
            531 => Self::AH_L,
            532 => Self::WH_H,
            533 => Self::WH_L,
            534 => Self::TIMER_H,
            535 => Self::TIMER_L,
            536 => Self::CHARGE_TIME_H,
            537 => Self::CHARGE_TIME_L,
            538 => Self::OVP,
            539 => Self::OCP,
            540 => Self::OPP_H,
            541 => Self::OPP_L,
            542 => Self::ORP,
            543 => Self::UVP,
            544 => Self::UCP,
            545 => Self::UCPT,
            546 => Self::ADC_SYS_TEMP,
            547 => Self::ADC_BATT_TEMP,
            548 => Self::ADC_IN_VOLT,
            549 => Self::ADC_BATT_VOLT,
            550 => Self::ADC_OUT_VOLT_H,
            551 => Self::ADC_OUT_VOLT_L,
            552 => Self::ADC_OUT_CURR_H,
            553 => Self::ADC_OUT_CURR_L,
            563 => Self::EVENTS,
            588 => Self::DISPLAY_ID_H,
            589 => Self::DISPLAY_ID_L,
            590 => Self::HOME_LANG,
            591 => Self::HOME_TAKE_OK,
            592 => Self::HOME_TAKE_OUT,
            593 => Self::HOME_DIGITS,
            594 => Self::HOME_LEAD_ZEROS,
            595 => Self::HOME_STATUS_INFO,
            596 => Self::HOME_MEM_HINT,
            597 => Self::HOME_SHIFT_MEM,
            598 => Self::HOME_SKIP_LEAVE,
            599 => Self::HOME_SAVE_MUL,
            600 => Self::HOME_MAIN_STYLE,
            601 => Self::HOME_IVSET_TIMEOUT,
            602 => Self::HOME_OFF_ICON,
            603 => Self::HOME_EXT_TEMP_ICON,
            604 => Self::HOME_SAVE_GRAPH,
            605 => Self::HOME_CUSTOM_COLORS,
            606 => Self::COLOR_VOLTAGE,
            607 => Self::COLOR_CURRENT,
            608 => Self::COLOR_POWER,
            609 => Self::COLOR_INPUT,
            610 => Self::COLOR_VSET,
            611 => Self::COLOR_ISET,
            612 => Self::COLOR_BATT_INFO,
            613 => Self::COLOR_OVP,
            614 => Self::COLOR_OCP,
            615 => Self::COLOR_OPP,
            616 => Self::COLOR_ORP,
            617 => Self::COLOR_AH,
            618 => Self::COLOR_WH,
            619 => Self::COLOR_V_BATT,
            620 => Self::COLOR_T_BATT,
            621 => Self::COLOR_CC,
            622 => Self::COLOR_CC_BG,
            623 => Self::COLOR_RL,
            624 => Self::COLOR_TIMER,
            625 => Self::COLOR_CURVE_V,
            626 => Self::COLOR_CURVE_I,
            627 => Self::COLOR_CURVE_W,
            628 => Self::COLOR_CURVE_T,
            629 => Self::COLOR_L1_AH,
            630 => Self::COLOR_L1_WH,
            631 => Self::HOME_INVERT_LABELS,
            632 => Self::HOME_SMALL_FONT,
            633 => Self::HOME_SEG_INACTIVE,
            634 => Self::HOME_STYLE_FLAGS,
            640 => Self::CHG_RESET_AH_WH,
            641 => Self::CHG_BUZZER,
            642 => Self::CHG_MODE_STYLE,
            643 => Self::CHG_MODE_MEM_CELL,
            644 => Self::CHG_CUTOFF_TIME,
            645 => Self::CHG_CUTOFF_CURRENT,
            646 => Self::CHG_CUTOFF_CAP_H,
            647 => Self::CHG_CUTOFF_CAP_L,
            648 => Self::CHG_OTP,
            649 => Self::CHG_DVDT,
            650 => Self::CHG_DVDT_DELAY,
            651 => Self::CHG_0DVDT_DELAY,
            652 => Self::CHG_IOFF_DELAY,
            660 => Self::SET_LOGO,
            661 => Self::SET_BRIGHT,
            662 => Self::SET_UPDATE_RATE,
            663 => Self::SET_MAX_POWER,
            664 => Self::SET_BOOT_POWER,
            665 => Self::SET_BOOT_OUTPUT,
            666 => Self::SET_DATE_FORMAT,
            667 => Self::SET_FAHRENHEIT,
            668 => Self::SET_POWER_SWITCH,
            669 => Self::SET_ALLOW_SCREENSAVER,
            670 => Self::SET_COMM_BUZZER,
            671 => Self::SET_CUSTOM_LED,
            672 => Self::SET_POWER_LED,
            673 => Self::SET_AUTO_POWER_OFF,
            674 => Self::SET_SCREENSAVER,
            675 => Self::SET_SCREENSAVER_BRIGHT,
            676 => Self::SET_EXT_OTP,
            677 => Self::SET_VISET_LIMIT_H,
            678 => Self::SET_VISET_LIMIT_L,
            679 => Self::SET_INTERFACE,
            680 => Self::SET_BAUDRATE,
            681 => Self::SET_BSOD_RESTART,
            682 => Self::SET_SKIP_CC_DELAY,
            683 => Self::SET_SKIP_KEYPAD_LOCK,
            684 => Self::SET_BOOT_KEY_LOCK,
            685 => Self::SET_STANDBY_CLOCK,
            686 => Self::SET_BOOT_MEM,
            687 => Self::SET_RTC_CALIB,
            688 => Self::SET_VOLTAGE_UNITS,
            689 => Self::SET_CURRENT_UNITS,
            690 => Self::SET_SCREENSAVER_KEYS,
            691 => Self::SET_WAKEUP_ONOFF,
            692 => Self::SET_HIDE_DATE,
            693 => Self::SET_HIDE_TIME,
            698 => Self::SET_USB_BAUDRATE,
            700 => Self::QS_UVP,
            701 => Self::QS_ORP,
            702 => Self::QS_ORP_ENABLE,
            703 => Self::QS_ORP_TIMEOUT,
            704 => Self::QS_GRAPH_WINDOW,
            705 => Self::QS_GREEN_TERM,
            706 => Self::QS_UCP,
            707 => Self::QS_UCPT,
            708 => Self::QS_MIN_INPUT,
            709 => Self::QS_MAX_OUTPUT,
            720 => Self::BUZ_MUTE,
            721 => Self::BUZ_KEY,
            722 => Self::BUZ_OXP,
            723 => Self::BUZ_CC,
            724 => Self::BUZ_CC_PERMANENT,
            725 => Self::BUZ_AUTO_OFF,
            726 => Self::BUZ_TIMER,
            727 => Self::BUZ_AUTO_ON,
            728 => Self::BUZ_COMM,
            740 => Self::SESS_OFF_TIME_H,
            741 => Self::SESS_OFF_TIME_L,
            742 => Self::SESS_ON_TIME_H,
            743 => Self::SESS_ON_TIME_L,
            744 => Self::SESS_TIMER_MODE,
            745 => Self::SESS_TIMER_RESET,
            889 => Self::SAVE_CMD,
            890 => Self::CAL_IN_SCALE,
            891 => Self::CAL_IN_ZERO,
            892 => Self::CAL_BATT_SCALE,
            893 => Self::CAL_RESTORE_FACTORY,
            920 => Self::M0_V,
            921 => Self::M0_I,
            922 => Self::M0_OVP,
            923 => Self::M0_OCP,
            924 => Self::M0_OPP_H,
            925 => Self::M0_OPP_L,
            926 => Self::M1_V,
            927 => Self::M1_I,
            928 => Self::M1_OVP,
            929 => Self::M1_OCP,
            930 => Self::M1_OPP_H,
            931 => Self::M1_OPP_L,
            932 => Self::M2_V,
            933 => Self::M2_I,
            934 => Self::M2_OVP,
            935 => Self::M2_OCP,
            936 => Self::M2_OPP_H,
            937 => Self::M2_OPP_L,
            938 => Self::M3_V,
            939 => Self::M3_I,
            940 => Self::M3_OVP,
            941 => Self::M3_OCP,
            942 => Self::M3_OPP_H,
            943 => Self::M3_OPP_L,
            944 => Self::M4_V,
            945 => Self::M4_I,
            946 => Self::M4_OVP,
            947 => Self::M4_OCP,
            948 => Self::M4_OPP_H,
            949 => Self::M4_OPP_L,
            950 => Self::M5_V,
            951 => Self::M5_I,
            952 => Self::M5_OVP,
            953 => Self::M5_OCP,
            954 => Self::M5_OPP_H,
            955 => Self::M5_OPP_L,
            956 => Self::M6_V,
            957 => Self::M6_I,
            958 => Self::M6_OVP,
            959 => Self::M6_OCP,
            960 => Self::M6_OPP_H,
            961 => Self::M6_OPP_L,
            962 => Self::M7_V,
            963 => Self::M7_I,
            964 => Self::M7_OVP,
            965 => Self::M7_OCP,
            966 => Self::M7_OPP_H,
            967 => Self::M7_OPP_L,
            968 => Self::M8_V,
            969 => Self::M8_I,
            970 => Self::M8_OVP,
            971 => Self::M8_OCP,
            972 => Self::M8_OPP_H,
            973 => Self::M8_OPP_L,
            974 => Self::M9_V,
            975 => Self::M9_I,
            976 => Self::M9_OVP,
            977 => Self::M9_OCP,
            978 => Self::M9_OPP_H,
            979 => Self::M9_OPP_L,
            _ => return Err(address),
        })
    }
}
