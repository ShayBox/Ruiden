//! Typed views over the custom firmware's register blocks.
//!
//! Every block decodes from the words of a single bulk read, so polling the
//! whole custom-firmware state costs a handful of Modbus transactions rather
//! than a hundred. Values whose meaning is a small fixed set are enum-typed
//! ([`Language`], [`Color`], [`Baudrate`], …) and round-trip through
//! [`WordValue::to_word`], so a decoded block can be written back unchanged.

use std::fmt::{self, Display, Formatter};

use anyhow::{bail, Result};

use crate::{
    info::{per_mille, CvCc},
    model::Model,
    unisoft::register::Register,
    Word,
    Words,
};

/// A register word with a small fixed set of meanings.
pub trait WordValue: Sized + Copy {
    /// Decodes a register word; unknown words fall back to [`Default`].
    fn from_word(word: Word) -> Self;

    /// Encodes the value as a register word.
    fn to_word(self) -> Word;
}

/// Defines a [`WordValue`] enum. Exactly one variant must carry `#[default]`:
/// that is what unrecognised register words decode to.
macro_rules! word_value {
    (
        $(#[$meta:meta])*
        enum $name:ident {
            $($(#[$attr:meta])* $variant:ident = $value:literal,)*
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name {
            $($(#[$attr])* $variant = $value,)*
        }

        impl WordValue for $name {
            fn from_word(word: Word) -> Self {
                match word {
                    $($value => Self::$variant,)*
                    _ => Self::default(),
                }
            }

            fn to_word(self) -> Word {
                match self {
                    $(Self::$variant => $value,)*
                }
            }
        }

        impl Display for $name {
            fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
                f.write_str(match self {
                    $(Self::$variant => stringify!($variant),)*
                })
            }
        }
    };
}

word_value! {
    /// Display language, stock register 71 and custom home setting 590.
    enum Language {
        /// English
        #[default]
        English = 0,
        /// Chinese
        Chinese = 1,
        /// German
        German = 2,
        /// French
        French = 3,
        /// Russian
        Russian = 4,
    }
}

word_value! {
    /// Digit font of the main screen ([`Register::HOME_DIGITS`]).
    enum DigitsStyle {
        /// 32x60, or 30x60 on the `P` models
        #[default]
        Large = 0,
        /// 24x48
        Small = 1,
        /// Seven segment, style 1
        SevenSeg1 = 2,
        /// Seven segment, style 2
        SevenSeg2 = 3,
    }
}

word_value! {
    /// How leading zeros are drawn ([`Register::HOME_LEAD_ZEROS`]).
    enum LeadZeros {
        /// As the stock firmware prints them
        #[default]
        Default = 0,
        /// Blank
        Blank = 1,
        /// Floating point style
        Float = 2,
    }
}

word_value! {
    /// What the status line shows ([`Register::HOME_STATUS_INFO`]).
    enum StatusInfo {
        /// Stock default
        #[default]
        Default = 1,
        /// Amp-hours
        Ah = 2,
        /// Watt-hours
        Wh = 3,
        /// Battery voltage
        VBatt = 4,
        /// Battery temperature
        TBatt = 5,
        /// Internal temperature
        SysTemp = 6,
        /// Amp-hours and watt-hours
        AhWh = 7,
        /// Internal and external temperature
        TempIntExt = 8,
        /// ORP and Ah
        OrpAh = 9,
        /// ADC voltage and current
        AdcVI = 10,
        /// ADC input and battery voltage
        AdcInBa = 11,
        /// ADC temperatures
        AdcTemp = 12,
    }
}

word_value! {
    /// How long the memory-cell hint stays on screen ([`Register::HOME_MEM_HINT`]).
    enum MemHint {
        /// Disabled
        #[default]
        Off = 0,
        /// Two seconds
        TwoSeconds = 1,
        /// Three seconds
        ThreeSeconds = 2,
        /// Five seconds
        FiveSeconds = 3,
    }
}

word_value! {
    /// Screen layout, used by the main and charge screens (registers 600, 642).
    enum MainStyle {
        /// Stock default
        #[default]
        Default = 0,
        /// Layout 0
        Layout0 = 1,
        /// Layout 1
        Layout1 = 2,
        /// Layout 2
        Layout2 = 3,
        /// Graph
        Graph = 4,
    }
}

word_value! {
    /// Palette entry of the custom colours (registers 606-630).
    enum Color {
        /// Firmware default
        #[default]
        Default = 0,
        Red = 1,
        Green = 2,
        Blue = 3,
        White = 4,
        Yellow = 5,
        Magenta = 6,
        Cyan = 7,
        DarkBlue = 8,
        Gray = 9,
        Brown = 10,
        Orange = 11,
        Olive = 12,
        Teal = 13,
        Pink = 14,
        Maroon = 15,
    }
}

word_value! {
    /// State machine state, bits 0-3 of [`Register::STATE`].
    enum StateKind {
        /// Normal operation (`UCP` and `IUVP` also report as normal)
        #[default]
        Normal = 0,
        /// Over-voltage (`UVP` reports here too)
        Overvoltage = 1,
        /// Over-current (`OVERPOWER` and `ORP` report here too)
        Overcurrent = 2,
        /// Over-temperature
        Overtemperature = 3,
        /// Over-power
        Overpower = 4,
        /// Reverse polarity
        Orp = 5,
        /// Under-voltage
        Uvp = 6,
        /// Under-current
        Ucp = 7,
        /// Input under-voltage
        Iuvp = 8,
    }
}

word_value! {
    /// Charging status, bits 0-3 of [`Register::CHARGE_STATE`].
    enum ChargeState {
        /// Charging is off
        #[default]
        Off = 0,
        /// A battery was detected
        Detect = 1,
        /// Charging is paused
        Pause = 2,
        /// Charging
        On = 3,
        /// Stopped: cut-off time reached
        OffTime = 4,
        /// Stopped: cut-off capacity reached
        OffCapacity = 5,
        /// Stopped: cut-off current reached
        OffCurrent = 6,
        /// Stopped: temperature
        OffTemperature = 7,
        /// Stopped: dV/dT
        OffDvDt = 8,
        /// Stopped: 0 dV/dT
        Off0DvDt = 9,
    }
}

word_value! {
    /// Screen refresh rate ([`Register::SET_UPDATE_RATE`]).
    enum UpdateRate {
        /// Fastest
        #[default]
        High = 0,
        /// Middle
        Middle = 1,
        /// Slow
        Slow = 2,
        /// Very slow
        VerySlow = 3,
        /// Extra slow
        ExtraSlow = 4,
    }
}

word_value! {
    /// Date format shown on the display ([`Register::SET_DATE_FORMAT`]).
    enum DateFormat {
        /// `YYYY-MM-DD`
        #[default]
        Ymd = 0,
        /// `DD-MM-YYYY`
        Dmy = 1,
    }
}

word_value! {
    /// Status LED behaviour ([`Register::SET_CUSTOM_LED`]).
    enum LedMode {
        /// Off
        #[default]
        Off = 0,
        /// On while an over-voltage/current/power protection is active
        Oxp = 1,
        /// On in CC
        Cc = 2,
        /// On in CC or `OxP`
        CcOxp = 3,
        /// Green in CV, red in CC
        CvGreenCcRed = 4,
        /// Red in CV, green in CC
        CvRedCcGreen = 5,
        /// Green in CV, red in CC, blink on `OxP`
        VgCrOxp = 6,
        /// Red in CV, green in CC, blink on `OxP`
        VrCgOxp = 7,
        /// Green in CV, cyan in CC, blink on `OxP`
        VgCyOxp = 8,
    }
}

word_value! {
    /// Output timer mode ([`Register::SESS_TIMER_MODE`]).
    enum TimerMode {
        /// Disabled
        #[default]
        Off = 0,
        /// Switch the output once
        Single = 1,
        /// Switch the output repeatedly
        Cyclic = 2,
    }
}

word_value! {
    /// Communication interface ([`Register::SET_INTERFACE`]).
    enum Interface {
        /// Disabled
        #[default]
        Off = 0,
        /// `WiFi` module
        Wifi = 1,
        /// TTL serial
        Ttl = 2,
        /// RS-485
        Rs485 = 3,
        /// TTL serial, with the enable line driven
        TtlEnable = 4,
    }
}

word_value! {
    /// Baud-rate index ([`Register::SET_BAUDRATE`] and [`Register::SET_USB_BAUDRATE`]).
    enum Baudrate {
        /// 9600 baud
        #[default]
        B9600 = 0,
        /// 19200 baud
        B19200 = 1,
        /// 38400 baud
        B38400 = 2,
        /// 57600 baud
        B57600 = 3,
        /// 115200 baud
        B115200 = 4,
        /// 230400 baud
        B230400 = 5,
        /// 250000 baud
        B250000 = 6,
        /// 460800 baud
        B460800 = 7,
        /// 921600 baud
        B921600 = 8,
        /// 1000000 baud
        B1000000 = 9,
    }
}

word_value! {
    /// How the graph combines samples inside its window, bits 14-15 of
    /// [`Register::QS_GRAPH_WINDOW`].
    enum GraphMode {
        /// Average
        #[default]
        Average = 0,
        /// Peak
        Peak = 1,
        /// Unprocessed samples
        Raw = 2,
    }
}

impl Baudrate {
    /// The bit rate this index selects, in bits per second.
    #[must_use]
    pub const fn to_bps(self) -> u32 {
        match self {
            Self::B9600 => 9_600,
            Self::B19200 => 19_200,
            Self::B38400 => 38_400,
            Self::B57600 => 57_600,
            Self::B115200 => 115_200,
            Self::B230400 => 230_400,
            Self::B250000 => 250_000,
            Self::B460800 => 460_800,
            Self::B921600 => 921_600,
            Self::B1000000 => 1_000_000,
        }
    }
}

/// Tests bit `index` of a register word.
const fn bit(word: Word, index: u16) -> bool {
    word & (1 << index) != 0
}

/// Sets or clears bit `index` of a register word.
const fn set_bit(word: &mut Word, index: u16, on: bool) {
    if on {
        *word |= 1 << index;
    } else {
        *word &= !(1 << index);
    }
}

/// Writes a boolean as the `0`/`1` the firmware expects.
fn flag_word(on: bool) -> Word {
    Word::from(on)
}

/// Bit field of [`Register::STATE`]: the front-panel state in one read.
#[allow(clippy::struct_excessive_bools)] // mirrors the hardware flag word
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct State {
    /// State machine/protection state, bits 0-3
    pub kind:        StateKind,
    /// Output is enabled, bit 8
    pub output_on:   bool,
    /// Regulation mode, bit 9 (`CC`) or CV
    pub cv_cc:       CvCc,
    /// Screen lock is active, bit 11
    pub screen_lock: bool,
    /// The `Fun` (voltage/current) mode is active, bit 12
    pub fun:         bool,
    /// Buzzer is muted, bit 13
    pub mute:        bool,
    /// Keypad lock is active, bit 14
    pub key_lock:    bool,
}

impl WordValue for State {
    fn from_word(word: Word) -> Self {
        Self {
            kind:        StateKind::from_word(word & 0x000F),
            output_on:   bit(word, 8),
            cv_cc:       CvCc::from((word >> 9) & 1),
            screen_lock: bit(word, 11),
            fun:         bit(word, 12),
            mute:        bit(word, 13),
            key_lock:    bit(word, 14),
        }
    }

    fn to_word(self) -> Word {
        let mut word = self.kind.to_word() & 0x000F;
        set_bit(&mut word, 8, self.output_on);
        set_bit(&mut word, 9, self.cv_cc == CvCc::Cc);
        set_bit(&mut word, 11, self.screen_lock);
        set_bit(&mut word, 12, self.fun);
        set_bit(&mut word, 13, self.mute);
        set_bit(&mut word, 14, self.key_lock);

        word
    }
}

/// Bit field of [`Register::CHARGE_STATE`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ChargeStatus {
    /// Charging status, bits 0-3
    pub state:    ChargeState,
    /// A battery is connected, bit 10
    pub detected: bool,
}

impl WordValue for ChargeStatus {
    fn from_word(word: Word) -> Self {
        Self {
            state:    ChargeState::from_word(word & 0x000F),
            detected: bit(word, 10),
        }
    }

    fn to_word(self) -> Word {
        let mut word = self.state.to_word() & 0x000F;
        set_bit(&mut word, 10, self.detected);

        word
    }
}

/// Bit field of [`Register::EVENTS`].
///
/// Reading that register clears the flags, so treat it as a drain:
/// [`Ruiden::unisoft_events`] reports what happened since the previous read.
///
/// [`Ruiden::unisoft_events`]: crate::Ruiden::unisoft_events
#[allow(clippy::struct_excessive_bools)] // mirrors the hardware flag word
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct EventFlags {
    /// Bit 0: the settings were saved
    pub saved_settings: bool,
    /// Bit 1: the home settings were saved
    pub saved_home_settings: bool,
    /// Bit 2: the quick settings were saved
    pub saved_quick_settings: bool,
    /// Bit 3: the session settings were saved
    pub saved_session_settings: bool,
    /// Bit 4: the charge settings were saved
    pub saved_charge_settings: bool,
    /// Bit 5: the buzzer settings were saved
    pub saved_buzzer_settings: bool,
    /// Bit 6: the current settings were saved
    pub saved_current_settings: bool,
    /// Bit 7: storage data was written
    pub saved_storage_data: bool,
    /// Bit 8: a preset was stored
    pub store_set: bool,
    /// Bit 9: a preset was loaded
    pub load_set: bool,
    /// Bit 10: a menu was opened
    pub menu_activated: bool,
    /// Bit 11: the state changed
    pub changed_state: bool,
    /// Bit 12: the output state changed
    pub changed_output: bool,
    /// Bit 13: the charging status changed
    pub changed_charge: bool,
}

impl WordValue for EventFlags {
    fn from_word(word: Word) -> Self {
        let flags = [
            bit(word, 0),
            bit(word, 1),
            bit(word, 2),
            bit(word, 3),
            bit(word, 4),
            bit(word, 5),
            bit(word, 6),
            bit(word, 7),
            bit(word, 8),
            bit(word, 9),
            bit(word, 10),
            bit(word, 11),
            bit(word, 12),
            bit(word, 13),
        ];

        Self {
            saved_settings: flags[0],
            saved_home_settings: flags[1],
            saved_quick_settings: flags[2],
            saved_session_settings: flags[3],
            saved_charge_settings: flags[4],
            saved_buzzer_settings: flags[5],
            saved_current_settings: flags[6],
            saved_storage_data: flags[7],
            store_set: flags[8],
            load_set: flags[9],
            menu_activated: flags[10],
            changed_state: flags[11],
            changed_output: flags[12],
            changed_charge: flags[13],
        }
    }

    fn to_word(self) -> Word {
        let mut word = 0;
        for (index, on) in [
            self.saved_settings,
            self.saved_home_settings,
            self.saved_quick_settings,
            self.saved_session_settings,
            self.saved_charge_settings,
            self.saved_buzzer_settings,
            self.saved_current_settings,
            self.saved_storage_data,
            self.store_set,
            self.load_set,
            self.menu_activated,
            self.changed_state,
            self.changed_output,
            self.changed_charge,
        ]
        .into_iter()
        .enumerate()
        {
            set_bit(&mut word, u16::try_from(index).unwrap_or(0), on);
        }

        word
    }
}

/// Bit field of [`Register::HOME_STYLE_FLAGS`]: what the main screen draws.
#[allow(clippy::struct_excessive_bools)] // mirrors the hardware flag word
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct StyleFlags {
    pub show_input:      bool,
    pub show_v_set:      bool,
    pub show_i_set:      bool,
    pub show_ovp:        bool,
    pub show_ocp:        bool,
    pub show_opp:        bool,
    pub show_v_batt:     bool,
    pub show_temp:       bool,
    pub show_time:       bool,
    pub show_charge:     bool,
    pub show_text:       bool,
    pub show_resistance: bool,
    pub show_ah:         bool,
    pub show_wh:         bool,
    pub show_timer:      bool,
}

impl WordValue for StyleFlags {
    fn from_word(word: Word) -> Self {
        let flags = (0..15).map(|index| bit(word, index)).collect::<Vec<_>>();

        Self {
            show_input:      flags[0],
            show_v_set:      flags[1],
            show_i_set:      flags[2],
            show_ovp:        flags[3],
            show_ocp:        flags[4],
            show_opp:        flags[5],
            show_v_batt:     flags[6],
            show_temp:       flags[7],
            show_time:       flags[8],
            show_charge:     flags[9],
            show_text:       flags[10],
            show_resistance: flags[11],
            show_ah:         flags[12],
            show_wh:         flags[13],
            show_timer:      flags[14],
        }
    }

    fn to_word(self) -> Word {
        let mut word = 0;
        for (index, on) in [
            self.show_input,
            self.show_v_set,
            self.show_i_set,
            self.show_ovp,
            self.show_ocp,
            self.show_opp,
            self.show_v_batt,
            self.show_temp,
            self.show_time,
            self.show_charge,
            self.show_text,
            self.show_resistance,
            self.show_ah,
            self.show_wh,
            self.show_timer,
        ]
        .into_iter()
        .enumerate()
        {
            set_bit(&mut word, u16::try_from(index).unwrap_or(0), on);
        }

        word
    }
}

/// [`Register::QS_GRAPH_WINDOW`]: graph window length and sampling mode.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct GraphWindow {
    /// Window length, bits 0-12
    pub time: u16,
    /// How samples inside the window are combined, bits 14-15
    pub mode: GraphMode,
}

impl WordValue for GraphWindow {
    fn from_word(word: Word) -> Self {
        Self {
            time: word & 0x1FFF,
            mode: GraphMode::from_word((word >> 14) & 3),
        }
    }

    fn to_word(self) -> Word {
        (self.time & 0x1FFF) | (self.mode.to_word() << 14)
    }
}

/// Keypad/screen lock word, stock register [`crate::Register::KEYPAD`], whose
/// upper bits only the custom firmware documents.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Locks {
    /// Bit 0: the keypad is locked
    pub keypad: bool,
    /// Bit 1: the screen is locked, i.e. nothing is drawn while Modbus is busy
    pub screen: bool,
    /// Bit 2: force the keypad lock even when `SkipKeypadLock` is set
    pub force:  bool,
}

impl WordValue for Locks {
    fn from_word(word: Word) -> Self {
        Self {
            keypad: bit(word, 0),
            screen: bit(word, 1),
            force:  bit(word, 2),
        }
    }

    fn to_word(self) -> Word {
        let mut word = 0;
        set_bit(&mut word, 0, self.keypad);
        set_bit(&mut word, 1, self.screen);
        set_bit(&mut word, 2, self.force);

        word
    }
}

word_value! {
    /// Output state after boot, stock register [`crate::Register::OPT_BOOT_POW`].
    ///
    /// The custom firmware adds [`BootState::Restore`].
    enum BootState {
        /// The output stays off
        #[default]
        Off = 0,
        /// The output turns on
        On = 1,
        /// The output returns to its previous state (custom firmware only)
        Restore = 2,
    }
}

/// Firmware identity: the stock version register plus registers 512-515.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Firmware {
    /// [`Register::MAGIC`], expected to be [`super::FW_MAGIC`]
    pub magic:    Word,
    /// [`Register::PROTOCOL`], the Modbus protocol revision
    pub protocol: Word,
    /// Stock register 3: `142` = v1.42
    pub version:  Word,
    /// [`Register::FW_EXT`] low byte: the build number
    pub build:    Word,
    /// [`Register::FW_EXT`] high byte: an ASCII revision letter, `0` when absent
    pub revision: Word,
}

impl Firmware {
    /// Decodes `MAGIC..=FW_EXT` (registers 512-515) together with the stock
    /// firmware version from register 3.
    ///
    /// # Errors
    /// Will return `Err` if the slice is shorter than the register block.
    pub fn from_words(words: &[Word], version: Word) -> Result<Self> {
        let block = Block::checked(Register::MAGIC, Register::FW_EXT, words)?;
        let extension = block.word(Register::FW_EXT);

        Ok(Self {
            magic: block.word(Register::MAGIC),
            protocol: block.word(Register::PROTOCOL),
            version,
            build: extension & 0xFF,
            revision: extension >> 8,
        })
    }

    /// Whether the unit answered with the custom-firmware magic value.
    #[must_use]
    pub const fn is_custom(&self) -> bool {
        self.magic == super::FW_MAGIC
    }

    /// The revision letter, e.g. `Some('p')` in `V1.42.1p`.
    #[must_use]
    pub fn revision_char(&self) -> Option<char> {
        match char::from_u32(u32::from(self.revision)) {
            Some('\0') | None => None,
            Some(ch) => Some(ch),
        }
    }
}

impl Display for Firmware {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let revision = self
            .revision_char()
            .map_or_else(String::new, |ch| ch.to_string());

        write!(
            f,
            "{}.{}{}{revision}",
            self.version / 100,
            self.version % 100,
            if self.build == 0 {
                String::new()
            } else {
                format!(".{}", self.build)
            }
        )
    }
}

/// Mirrored measurements, state and counters: registers 516-537 in one read.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Measurements {
    /// Voltage setpoint (V)
    pub v_set:       f32,
    /// Current setpoint (A)
    pub i_set:       f32,
    /// Input voltage (V)
    pub v_in:        f32,
    /// Output voltage (V)
    pub v_out:       f32,
    /// Output current (A)
    pub i_out:       f32,
    /// Output power (W), from the 32-bit pair 521/522
    pub p_out:       f32,
    /// Output voltage averaged by the device over its own sample window (V)
    pub v_out_avg:   f32,
    /// Output current averaged (A)
    pub i_out_avg:   f32,
    /// Front-panel state word (525)
    pub state:       State,
    /// Charging status word (526)
    pub charge:      ChargeStatus,
    /// Internal temperature in °C, signed (527)
    pub int_c:       i16,
    /// External/battery probe in °C, signed (528)
    pub ext_c:       i16,
    /// Battery voltage (V)
    pub v_bat:       f32,
    /// Amp-hour counter (Ah), 32-bit
    pub ah:          f32,
    /// Watt-hour counter (Wh), 32-bit
    pub wh:          f32,
    /// Output timer (s), 32-bit
    pub timer:       u32,
    /// Charge time (s), 32-bit
    pub charge_time: u32,
}

/// Configured protection limits: registers 538-545 in one read.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Limits {
    /// Over-voltage limit (V)
    pub ovp:  f32,
    /// Over-current limit (A)
    pub ocp:  f32,
    /// Over-power limit (W), 32-bit
    pub opp:  f32,
    /// Reverse-polarity threshold (V)
    pub orp:  f32,
    /// Under-voltage threshold (V)
    pub uvp:  f32,
    /// Under-current threshold (A)
    pub ucp:  f32,
    /// Under-current tolerance time (s), unscaled
    pub ucpt: Word,
}

/// Raw ADC values: registers 546-553 in one read, unscaled.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Adc {
    /// Internal temperature sensor
    pub internal_temp:   Word,
    /// Battery temperature sensor
    pub battery_temp:    Word,
    /// Input voltage
    pub input_voltage:   Word,
    /// Battery voltage
    pub battery_voltage: Word,
    /// Output voltage, 32-bit
    pub output_voltage:  u32,
    /// Output current, 32-bit
    pub output_current:  u32,
}

/// The 25 custom colour entries, registers 606-630.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Colors {
    pub voltage:    Color,
    pub current:    Color,
    pub power:      Color,
    pub input:      Color,
    pub v_set:      Color,
    pub i_set:      Color,
    pub batt_info:  Color,
    pub ovp:        Color,
    pub ocp:        Color,
    pub opp:        Color,
    pub orp:        Color,
    pub ah:         Color,
    pub wh:         Color,
    pub v_batt:     Color,
    pub t_batt:     Color,
    pub cc:         Color,
    pub cc_bg:      Color,
    pub resistance: Color,
    pub timer:      Color,
    pub curve_v:    Color,
    pub curve_i:    Color,
    pub curve_w:    Color,
    pub curve_t:    Color,
    pub legend_ah:  Color,
    pub legend_wh:  Color,
}

/// Home/display settings: registers 590-634 in one read.
#[allow(clippy::struct_excessive_bools)] // mirrors the register block
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct HomeSettings {
    pub language:        Language,
    pub take_ok:         bool,
    pub take_out:        bool,
    pub digits:          DigitsStyle,
    pub lead_zeros:      LeadZeros,
    pub status_info:     StatusInfo,
    pub mem_hint:        MemHint,
    pub shift_mem_table: bool,
    pub skip_leave_set:  bool,
    pub save_multiplier: bool,
    pub main_style:      MainStyle,
    /// Seconds the VSET/ISET edit screen stays open
    pub iv_set_timeout:  Word,
    pub off_time_icon:   bool,
    pub ext_temp_icon:   bool,
    pub save_graph:      bool,
    pub custom_colors:   bool,
    pub colors:          Colors,
    pub invert_labels:   bool,
    pub small_font:      bool,
    pub seg_inactive:    bool,
    pub style_flags:     StyleFlags,
}

/// Charge-mode settings: registers 640-652 in one read.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct ChargeSettings {
    /// Reset the Ah/Wh counters for a new charge session
    pub reset_ah_wh: bool,
    pub buzzer: bool,
    pub style: MainStyle,
    /// Preset slot used when charge mode is entered
    pub mem_cell: Word,
    /// Charge cut-off time in seconds
    pub cut_off_time: Word,
    /// Charge cut-off current (A)
    pub cut_off_current: f32,
    /// Charge cut-off capacity (Ah)
    pub cut_off_capacity: f32,
    /// Charge over-temperature limit (°C)
    pub over_temp: Word,
    /// dV/dT threshold
    pub dv_dt: Word,
    /// dV/dT delay in seconds
    pub dv_dt_delay: Word,
    /// 0 dV/dT delay in seconds (`0` disables)
    pub zero_dv_dt_delay: Word,
    /// Cut-off-current delay in seconds
    pub i_off_delay: Word,
}

/// Global settings: registers 660-693 in one read.
#[allow(clippy::struct_excessive_bools)] // mirrors the register block
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub logo: bool,
    /// Backlight level, `0..=5`
    pub bright: Word,
    pub update_rate: UpdateRate,
    /// Maximum output power, raw (the firmware's own power unit)
    pub max_power: Word,
    pub boot_power: bool,
    pub boot_output: bool,
    pub date_format: DateFormat,
    pub fahrenheit: bool,
    pub power_switch: bool,
    pub allow_screensaver: bool,
    pub comm_buzzer: bool,
    pub led_mode: LedMode,
    /// Power LED brightness step, `0` = off, `1`..=`21` = 0%..100%
    pub power_led: Word,
    /// Auto power-off delay in seconds
    pub auto_power_off: Word,
    /// Screensaver delay in seconds
    pub screensaver: Word,
    /// Backlight while the screensaver runs
    pub screensaver_bright: Word,
    /// External probe over-temperature limit (°C)
    pub ext_over_temp: Word,
    /// Raw V/I set restriction, 32-bit
    pub vi_set_limit: u32,
    pub interface: Interface,
    pub baudrate: Baudrate,
    pub bsod_restart: bool,
    pub skip_cc_delay: bool,
    pub skip_keypad_lock: bool,
    pub boot_key_lock: bool,
    pub standby_clock: bool,
    /// Preset slot recalled on boot
    pub boot_mem: Word,
    pub rtc_calib: Word,
    /// Register 688: the device reports voltages in mV
    pub voltage_milli: bool,
    /// Register 689: the device reports currents in mA
    pub current_milli: bool,
    /// Backlight level for key presses in the screensaver
    pub screensaver_keys: Word,
    pub wakeup_on_off: bool,
    pub hide_date: bool,
    pub hide_time: bool,
}

/// Quick settings: registers 700-709 in one read.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct QuickSettings {
    /// Under-voltage threshold (V)
    pub uvp: f32,
    /// Reverse-polarity threshold (V)
    pub orp: f32,
    pub orp_enable: bool,
    /// ORP timeout, seconds
    pub orp_timeout: Word,
    pub graph_window: GraphWindow,
    pub green_term_out: bool,
    /// Under-current threshold (A)
    pub ucp: f32,
    /// Under-current tolerance time (s), unscaled
    pub ucpt: Word,
    /// Minimum input voltage (V)
    pub min_input: f32,
    /// Maximum output voltage (V)
    pub max_output: f32,
}

/// Buzzer settings: registers 720-728 in one read.
#[allow(clippy::struct_excessive_bools)] // mirrors the register block
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BuzzerSettings {
    pub mute:         bool,
    pub key:          bool,
    /// Beep on over-voltage/current/power
    pub over_load:    bool,
    pub cc:           bool,
    /// Keep beeping while in CC
    pub cc_permanent: bool,
    pub auto_off:     bool,
    pub timer:        bool,
    pub auto_on:      bool,
    /// Beep on Modbus traffic
    pub comm:         bool,
}

/// Timer/session settings: registers 740-745 in one read.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SessionSettings {
    /// Output off time (s), 32-bit
    pub off_time: u32,
    /// Output on time (s), 32-bit
    pub on_time:  u32,
    pub mode:     TimerMode,
    /// Writing `1` resets the output timer
    pub reset:    bool,
}

/// One extended preset slot: the four stock fields plus the 32-bit OPP limit.
///
/// Slot `n` lives at registers `920 + n * 6` through `925 + n * 6`.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct PresetExt {
    /// Voltage setpoint (V)
    pub v:   f32,
    /// Current setpoint (A)
    pub i:   f32,
    /// Over-voltage limit (V)
    pub ovp: f32,
    /// Over-current limit (A)
    pub ocp: f32,
    /// Over-power limit (W), 32-bit
    pub opp: f32,
}

/// Six consecutive register words: one extended preset slot.
pub type Word6 = [Word; 6];

/// A contiguous register block, indexed by absolute [`Register`] rather than by
/// offset, so the decoders below read like the register map itself.
struct Block<'a> {
    base:  u16,
    words: &'a [Word],
}

impl<'a> Block<'a> {
    /// Wraps `words` after checking that it covers `first..=last`.
    fn checked(first: Register, last: Register, words: &'a [Word]) -> Result<Self> {
        let needed = usize::from(last.address() - first.address() + 1);
        if words.len() < needed {
            bail!(
                "expected at least {} words for the {} block, got {}",
                needed,
                first.name(),
                words.len()
            );
        }

        Ok(Self {
            base: first.address(),
            words,
        })
    }

    fn word(&self, register: Register) -> Word {
        self.words[usize::from(register.address() - self.base)]
    }

    /// The 32-bit value formed by `high` and the register right after it.
    fn double(&self, high: Register) -> u32 {
        let at = usize::from(high.address() - self.base);

        (u32::from(self.words[at]) << 16) | u32::from(self.words[at + 1])
    }

    fn flag(&self, register: Register) -> bool {
        self.word(register) != 0
    }

    fn value<T: WordValue>(&self, register: Register) -> T {
        T::from_word(self.word(register))
    }

    fn scaled(&self, register: Register, mul: f32) -> f32 {
        f32::from(self.word(register)) / mul
    }

    /// A 32-bit pair decoded with the same scale factor as a single word.
    #[allow(clippy::cast_precision_loss)] // device ranges fit in f32
    fn scaled_double(&self, high: Register, mul: f32) -> f32 {
        self.double(high) as f32 / mul
    }

    /// Scales a physical value up into a register word.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn unscaled(value: f32, mul: f32) -> Word {
        let raw = (f64::from(value) * f64::from(mul)).round();
        debug_assert!(
            raw <= f64::from(Word::MAX),
            "{value} does not fit one register at scale {mul}"
        );

        raw as Word
    }

    /// Scales a physical value up into the `[high, low]` of a pair register.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn unscaled_double(value: f32, mul: f32) -> [Word; 2] {
        split_pair((f64::from(value) * f64::from(mul)).round() as u32)
    }
}

/// Splits a 32-bit value into the `[high, low]` words a pair register expects.
#[allow(clippy::cast_possible_truncation)] // the low half belongs in the low word
const fn split_pair(value: u32) -> [Word; 2] {
    [(value >> 16) as Word, value as Word]
}

/// Joins the `[high, low]` of a pair register back into a 32-bit value.
fn join_pair(high: Word, low: Word) -> u32 {
    (u32::from(high) << 16) | u32::from(low)
}

impl Measurements {
    /// Decodes `V_SET..=CHARGE_TIME_L` (registers 516-537).
    ///
    /// # Errors
    /// Will return `Err` if the slice is shorter than the register block.
    pub fn from_words(words: &[Word], model: Model, i_range: Word) -> Result<Self> {
        let block = Block::checked(Register::V_SET, Register::CHARGE_TIME_L, words)?;
        let (v_mul, i_mul) = (model.v_mul(), model.i_mul(i_range));

        Ok(Self {
            v_set:       block.scaled(Register::V_SET, v_mul),
            i_set:       block.scaled(Register::I_SET, i_mul),
            v_in:        block.scaled(Register::V_IN, model.v_in_mul()),
            v_out:       block.scaled(Register::V_OUT, v_mul),
            i_out:       block.scaled(Register::I_OUT, i_mul),
            p_out:       block.scaled_double(Register::P_OUT_H, model.p_mul()),
            v_out_avg:   block.scaled(Register::V_OUT_AVG, v_mul),
            i_out_avg:   block.scaled(Register::I_OUT_AVG, i_mul),
            state:       block.value(Register::STATE),
            charge:      block.value(Register::CHARGE_STATE),
            int_c:       block.word(Register::INT_C).cast_signed(),
            ext_c:       block.word(Register::EXT_C).cast_signed(),
            v_bat:       block.scaled(Register::V_BAT, v_mul),
            ah:          per_mille(block.double(Register::AH_H)),
            wh:          per_mille(block.double(Register::WH_H)),
            timer:       block.double(Register::TIMER_H),
            charge_time: block.double(Register::CHARGE_TIME_H),
        })
    }
}

impl Limits {
    /// Decodes `OVP..=UCPT` (registers 538-545).
    ///
    /// # Errors
    /// Will return `Err` if the slice is shorter than the register block.
    pub fn from_words(words: &[Word], model: Model) -> Result<Self> {
        let block = Block::checked(Register::OVP, Register::UCPT, words)?;
        let (v_mul, i_mul) = (model.v_mul(), model.i_mul(0));

        Ok(Self {
            ovp:  block.scaled(Register::OVP, v_mul),
            ocp:  block.scaled(Register::OCP, i_mul),
            opp:  block.scaled_double(Register::OPP_H, model.p_mul()),
            orp:  block.scaled(Register::ORP, v_mul),
            uvp:  block.scaled(Register::UVP, v_mul),
            ucp:  block.scaled(Register::UCP, i_mul),
            ucpt: block.word(Register::UCPT),
        })
    }
}

impl Adc {
    /// Decodes `ADC_SYS_TEMP..=ADC_OUT_CURR_L` (registers 546-553).
    ///
    /// # Errors
    /// Will return `Err` if the slice is shorter than the register block.
    pub fn from_words(words: &[Word]) -> Result<Self> {
        let block = Block::checked(Register::ADC_SYS_TEMP, Register::ADC_OUT_CURR_L, words)?;

        Ok(Self {
            internal_temp:   block.word(Register::ADC_SYS_TEMP),
            battery_temp:    block.word(Register::ADC_BATT_TEMP),
            input_voltage:   block.word(Register::ADC_IN_VOLT),
            battery_voltage: block.word(Register::ADC_BATT_VOLT),
            output_voltage:  block.double(Register::ADC_OUT_VOLT_H),
            output_current:  block.double(Register::ADC_OUT_CURR_H),
        })
    }
}

impl HomeSettings {
    /// Decodes `HOME_LANG..=HOME_STYLE_FLAGS` (registers 590-634).
    ///
    /// # Errors
    /// Will return `Err` if the slice is shorter than the register block.
    pub fn from_words(words: &[Word]) -> Result<Self> {
        let block = Block::checked(Register::HOME_LANG, Register::HOME_STYLE_FLAGS, words)?;
        let color = |register| block.value(register);

        let colors = Colors {
            voltage:    color(Register::COLOR_VOLTAGE),
            current:    color(Register::COLOR_CURRENT),
            power:      color(Register::COLOR_POWER),
            input:      color(Register::COLOR_INPUT),
            v_set:      color(Register::COLOR_VSET),
            i_set:      color(Register::COLOR_ISET),
            batt_info:  color(Register::COLOR_BATT_INFO),
            ovp:        color(Register::COLOR_OVP),
            ocp:        color(Register::COLOR_OCP),
            opp:        color(Register::COLOR_OPP),
            orp:        color(Register::COLOR_ORP),
            ah:         color(Register::COLOR_AH),
            wh:         color(Register::COLOR_WH),
            v_batt:     color(Register::COLOR_V_BATT),
            t_batt:     color(Register::COLOR_T_BATT),
            cc:         color(Register::COLOR_CC),
            cc_bg:      color(Register::COLOR_CC_BG),
            resistance: color(Register::COLOR_RL),
            timer:      color(Register::COLOR_TIMER),
            curve_v:    color(Register::COLOR_CURVE_V),
            curve_i:    color(Register::COLOR_CURVE_I),
            curve_w:    color(Register::COLOR_CURVE_W),
            curve_t:    color(Register::COLOR_CURVE_T),
            legend_ah:  color(Register::COLOR_L1_AH),
            legend_wh:  color(Register::COLOR_L1_WH),
        };

        Ok(Self {
            language: block.value(Register::HOME_LANG),
            take_ok: block.flag(Register::HOME_TAKE_OK),
            take_out: block.flag(Register::HOME_TAKE_OUT),
            digits: block.value(Register::HOME_DIGITS),
            lead_zeros: block.value(Register::HOME_LEAD_ZEROS),
            status_info: block.value(Register::HOME_STATUS_INFO),
            mem_hint: block.value(Register::HOME_MEM_HINT),
            shift_mem_table: block.flag(Register::HOME_SHIFT_MEM),
            skip_leave_set: block.flag(Register::HOME_SKIP_LEAVE),
            save_multiplier: block.flag(Register::HOME_SAVE_MUL),
            main_style: block.value(Register::HOME_MAIN_STYLE),
            iv_set_timeout: block.word(Register::HOME_IVSET_TIMEOUT),
            off_time_icon: block.flag(Register::HOME_OFF_ICON),
            ext_temp_icon: block.flag(Register::HOME_EXT_TEMP_ICON),
            save_graph: block.flag(Register::HOME_SAVE_GRAPH),
            custom_colors: block.flag(Register::HOME_CUSTOM_COLORS),
            colors,
            invert_labels: block.flag(Register::HOME_INVERT_LABELS),
            small_font: block.flag(Register::HOME_SMALL_FONT),
            seg_inactive: block.flag(Register::HOME_SEG_INACTIVE),
            style_flags: block.value(Register::HOME_STYLE_FLAGS),
        })
    }

    /// Encodes the 45 words of the block, for writing back to 590.
    #[must_use]
    pub fn to_words(self) -> Words {
        let colors = [
            self.colors.voltage,
            self.colors.current,
            self.colors.power,
            self.colors.input,
            self.colors.v_set,
            self.colors.i_set,
            self.colors.batt_info,
            self.colors.ovp,
            self.colors.ocp,
            self.colors.opp,
            self.colors.orp,
            self.colors.ah,
            self.colors.wh,
            self.colors.v_batt,
            self.colors.t_batt,
            self.colors.cc,
            self.colors.cc_bg,
            self.colors.resistance,
            self.colors.timer,
            self.colors.curve_v,
            self.colors.curve_i,
            self.colors.curve_w,
            self.colors.curve_t,
            self.colors.legend_ah,
            self.colors.legend_wh,
        ];

        let mut words = vec![
            self.language.to_word(),
            flag_word(self.take_ok),
            flag_word(self.take_out),
            self.digits.to_word(),
            self.lead_zeros.to_word(),
            self.status_info.to_word(),
            self.mem_hint.to_word(),
            flag_word(self.shift_mem_table),
            flag_word(self.skip_leave_set),
            flag_word(self.save_multiplier),
            self.main_style.to_word(),
            self.iv_set_timeout,
            flag_word(self.off_time_icon),
            flag_word(self.ext_temp_icon),
            flag_word(self.save_graph),
            flag_word(self.custom_colors),
        ];
        words.extend_from_slice(&colors.map(Color::to_word));
        words.extend_from_slice(&[
            flag_word(self.invert_labels),
            flag_word(self.small_font),
            flag_word(self.seg_inactive),
            self.style_flags.to_word(),
        ]);

        words
    }
}

impl ChargeSettings {
    /// Decodes `CHG_RESET_AH_WH..=CHG_IOFF_DELAY` (registers 640-652).
    ///
    /// # Errors
    /// Will return `Err` if the slice is shorter than the register block.
    pub fn from_words(words: &[Word], model: Model) -> Result<Self> {
        let block = Block::checked(Register::CHG_RESET_AH_WH, Register::CHG_IOFF_DELAY, words)?;

        Ok(Self {
            reset_ah_wh: block.flag(Register::CHG_RESET_AH_WH),
            buzzer: block.flag(Register::CHG_BUZZER),
            style: block.value(Register::CHG_MODE_STYLE),
            mem_cell: block.word(Register::CHG_MODE_MEM_CELL),
            cut_off_time: block.word(Register::CHG_CUTOFF_TIME),
            cut_off_current: block.scaled(Register::CHG_CUTOFF_CURRENT, model.i_mul(0)),
            cut_off_capacity: per_mille(block.double(Register::CHG_CUTOFF_CAP_H)),
            over_temp: block.word(Register::CHG_OTP),
            dv_dt: block.word(Register::CHG_DVDT),
            dv_dt_delay: block.word(Register::CHG_DVDT_DELAY),
            zero_dv_dt_delay: block.word(Register::CHG_0DVDT_DELAY),
            i_off_delay: block.word(Register::CHG_IOFF_DELAY),
        })
    }

    /// Encodes the 13 words of the block, for writing back to 640.
    #[must_use]
    pub fn to_words(self, model: Model) -> Words {
        let capacity = Block::unscaled_double(self.cut_off_capacity, 1_000.0);

        [
            vec![
                flag_word(self.reset_ah_wh),
                flag_word(self.buzzer),
                self.style.to_word(),
                self.mem_cell,
                self.cut_off_time,
                Block::unscaled(self.cut_off_current, model.i_mul(0)),
            ],
            vec![
                capacity[0],
                capacity[1],
                self.over_temp,
                self.dv_dt,
                self.dv_dt_delay,
                self.zero_dv_dt_delay,
                self.i_off_delay,
            ],
        ]
        .concat()
    }
}

impl Settings {
    /// Decodes `SET_LOGO..=SET_HIDE_TIME` (registers 660-693).
    ///
    /// # Errors
    /// Will return `Err` if the slice is shorter than the register block.
    pub fn from_words(words: &[Word]) -> Result<Self> {
        let block = Block::checked(Register::SET_LOGO, Register::SET_HIDE_TIME, words)?;

        Ok(Self {
            logo: block.flag(Register::SET_LOGO),
            bright: block.word(Register::SET_BRIGHT),
            update_rate: block.value(Register::SET_UPDATE_RATE),
            max_power: block.word(Register::SET_MAX_POWER),
            boot_power: block.flag(Register::SET_BOOT_POWER),
            boot_output: block.flag(Register::SET_BOOT_OUTPUT),
            date_format: block.value(Register::SET_DATE_FORMAT),
            fahrenheit: block.flag(Register::SET_FAHRENHEIT),
            power_switch: block.flag(Register::SET_POWER_SWITCH),
            allow_screensaver: block.flag(Register::SET_ALLOW_SCREENSAVER),
            comm_buzzer: block.flag(Register::SET_COMM_BUZZER),
            led_mode: block.value(Register::SET_CUSTOM_LED),
            power_led: block.word(Register::SET_POWER_LED),
            auto_power_off: block.word(Register::SET_AUTO_POWER_OFF),
            screensaver: block.word(Register::SET_SCREENSAVER),
            screensaver_bright: block.word(Register::SET_SCREENSAVER_BRIGHT),
            ext_over_temp: block.word(Register::SET_EXT_OTP),
            vi_set_limit: block.double(Register::SET_VISET_LIMIT_H),
            interface: block.value(Register::SET_INTERFACE),
            baudrate: block.value(Register::SET_BAUDRATE),
            bsod_restart: block.flag(Register::SET_BSOD_RESTART),
            skip_cc_delay: block.flag(Register::SET_SKIP_CC_DELAY),
            skip_keypad_lock: block.flag(Register::SET_SKIP_KEYPAD_LOCK),
            boot_key_lock: block.flag(Register::SET_BOOT_KEY_LOCK),
            standby_clock: block.flag(Register::SET_STANDBY_CLOCK),
            boot_mem: block.word(Register::SET_BOOT_MEM),
            rtc_calib: block.word(Register::SET_RTC_CALIB),
            voltage_milli: block.flag(Register::SET_VOLTAGE_UNITS),
            current_milli: block.flag(Register::SET_CURRENT_UNITS),
            screensaver_keys: block.word(Register::SET_SCREENSAVER_KEYS),
            wakeup_on_off: block.flag(Register::SET_WAKEUP_ONOFF),
            hide_date: block.flag(Register::SET_HIDE_DATE),
            hide_time: block.flag(Register::SET_HIDE_TIME),
        })
    }

    /// Encodes the 34 words of the block, for writing back to 660.
    #[must_use]
    pub fn to_words(self) -> Words {
        let limit = split_pair(self.vi_set_limit);

        [
            vec![
                flag_word(self.logo),
                self.bright,
                self.update_rate.to_word(),
                self.max_power,
                flag_word(self.boot_power),
                flag_word(self.boot_output),
                self.date_format.to_word(),
                flag_word(self.fahrenheit),
                flag_word(self.power_switch),
                flag_word(self.allow_screensaver),
                flag_word(self.comm_buzzer),
                self.led_mode.to_word(),
                self.power_led,
                self.auto_power_off,
                self.screensaver,
                self.screensaver_bright,
                self.ext_over_temp,
            ],
            vec![
                limit[0],
                limit[1],
                self.interface.to_word(),
                self.baudrate.to_word(),
                flag_word(self.bsod_restart),
                flag_word(self.skip_cc_delay),
                flag_word(self.skip_keypad_lock),
                flag_word(self.boot_key_lock),
                flag_word(self.standby_clock),
                self.boot_mem,
                self.rtc_calib,
                flag_word(self.voltage_milli),
                flag_word(self.current_milli),
                self.screensaver_keys,
                flag_word(self.wakeup_on_off),
                flag_word(self.hide_date),
                flag_word(self.hide_time),
            ],
        ]
        .concat()
    }
}

impl QuickSettings {
    /// Decodes `QS_UVP..=QS_MAX_OUTPUT` (registers 700-709).
    ///
    /// # Errors
    /// Will return `Err` if the slice is shorter than the register block.
    pub fn from_words(words: &[Word], model: Model) -> Result<Self> {
        let block = Block::checked(Register::QS_UVP, Register::QS_MAX_OUTPUT, words)?;
        let (v_mul, i_mul) = (model.v_mul(), model.i_mul(0));

        Ok(Self {
            uvp: block.scaled(Register::QS_UVP, v_mul),
            orp: block.scaled(Register::QS_ORP, v_mul),
            orp_enable: block.flag(Register::QS_ORP_ENABLE),
            orp_timeout: block.word(Register::QS_ORP_TIMEOUT),
            graph_window: block.value(Register::QS_GRAPH_WINDOW),
            green_term_out: block.flag(Register::QS_GREEN_TERM),
            ucp: block.scaled(Register::QS_UCP, i_mul),
            ucpt: block.word(Register::QS_UCPT),
            min_input: block.scaled(Register::QS_MIN_INPUT, 10.0),
            max_output: block.scaled(Register::QS_MAX_OUTPUT, v_mul),
        })
    }

    /// Encodes the 10 words of the block, for writing back to 700.
    #[must_use]
    pub fn to_words(self, model: Model) -> Words {
        let (v_mul, i_mul) = (model.v_mul(), model.i_mul(0));

        vec![
            Block::unscaled(self.uvp, v_mul),
            Block::unscaled(self.orp, v_mul),
            flag_word(self.orp_enable),
            self.orp_timeout,
            self.graph_window.to_word(),
            flag_word(self.green_term_out),
            Block::unscaled(self.ucp, i_mul),
            self.ucpt,
            Block::unscaled(self.min_input, 10.0),
            Block::unscaled(self.max_output, v_mul),
        ]
    }
}

impl BuzzerSettings {
    /// Decodes `BUZ_MUTE..=BUZ_COMM` (registers 720-728).
    ///
    /// # Errors
    /// Will return `Err` if the slice is shorter than the register block.
    pub fn from_words(words: &[Word]) -> Result<Self> {
        let block = Block::checked(Register::BUZ_MUTE, Register::BUZ_COMM, words)?;

        Ok(Self {
            mute:         block.flag(Register::BUZ_MUTE),
            key:          block.flag(Register::BUZ_KEY),
            over_load:    block.flag(Register::BUZ_OXP),
            cc:           block.flag(Register::BUZ_CC),
            cc_permanent: block.flag(Register::BUZ_CC_PERMANENT),
            auto_off:     block.flag(Register::BUZ_AUTO_OFF),
            timer:        block.flag(Register::BUZ_TIMER),
            auto_on:      block.flag(Register::BUZ_AUTO_ON),
            comm:         block.flag(Register::BUZ_COMM),
        })
    }

    /// Encodes the 9 words of the block, for writing back to 720.
    #[must_use]
    pub fn to_words(self) -> Words {
        vec![
            flag_word(self.mute),
            flag_word(self.key),
            flag_word(self.over_load),
            flag_word(self.cc),
            flag_word(self.cc_permanent),
            flag_word(self.auto_off),
            flag_word(self.timer),
            flag_word(self.auto_on),
            flag_word(self.comm),
        ]
    }
}

impl SessionSettings {
    /// Decodes `SESS_OFF_TIME_H..=SESS_TIMER_RESET` (registers 740-745).
    ///
    /// # Errors
    /// Will return `Err` if the slice is shorter than the register block.
    pub fn from_words(words: &[Word]) -> Result<Self> {
        let block = Block::checked(Register::SESS_OFF_TIME_H, Register::SESS_TIMER_RESET, words)?;

        Ok(Self {
            off_time: block.double(Register::SESS_OFF_TIME_H),
            on_time:  block.double(Register::SESS_ON_TIME_H),
            mode:     block.value(Register::SESS_TIMER_MODE),
            reset:    block.flag(Register::SESS_TIMER_RESET),
        })
    }

    /// Encodes the 6 words of the block, for writing back to 740.
    #[must_use]
    pub fn to_words(self) -> Words {
        let mut words = Vec::with_capacity(6);
        for value in [self.off_time, self.on_time] {
            words.extend_from_slice(&split_pair(value));
        }
        words.extend_from_slice(&[self.mode.to_word(), flag_word(self.reset)]);

        words
    }
}

impl PresetExt {
    /// Decodes one slot as `[v, i, ovp, ocp, opp_h, opp_l]`.
    #[must_use]
    #[allow(clippy::cast_precision_loss)] // device ranges fit in f32
    pub fn from_words(words: Word6, model: Model) -> Self {
        let (v_mul, i_mul) = (model.v_mul(), model.i_mul(0));

        Self {
            v:   f32::from(words[0]) / v_mul,
            i:   f32::from(words[1]) / i_mul,
            ovp: f32::from(words[2]) / v_mul,
            ocp: f32::from(words[3]) / i_mul,
            opp: join_pair(words[4], words[5]) as f32 / model.p_mul(),
        }
    }

    /// Encodes as `[v, i, ovp, ocp, opp_h, opp_l]`.
    #[must_use]
    pub fn to_words(self, model: Model) -> Word6 {
        let (v_mul, i_mul) = (model.v_mul(), model.i_mul(0));
        let [opp_h, opp_l] = Block::unscaled_double(self.opp, model.p_mul());

        [
            Block::unscaled(self.v, v_mul),
            Block::unscaled(self.i, i_mul),
            Block::unscaled(self.ovp, v_mul),
            Block::unscaled(self.ocp, i_mul),
            opp_h,
            opp_l,
        ]
    }

    /// The first register of preset slot `slot` (`0..=9`).
    #[must_use]
    pub const fn base(slot: u8) -> u16 {
        Register::M0_V.address() + (slot as u16) * 6
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_values_round_trip_and_default() {
        assert_eq!(Language::from_word(2), Language::German);
        assert_eq!(Language::from_word(99), Language::English);
        assert_eq!(Color::Maroon.to_word(), 15);
        assert_eq!(Baudrate::B250000.to_bps(), 250_000);
    }

    #[test]
    fn state_bits() {
        // Normal state, output on (bit 8), CC (bit 9), muted (bit 13)
        let state = State::from_word(0x2300);
        assert_eq!(state.kind, StateKind::Normal);
        assert!(state.output_on);
        assert_eq!(state.cv_cc, CvCc::Cc);
        assert!(state.mute);
        assert!(!state.key_lock);
        assert_eq!(state.to_word(), 0x2300);
    }

    #[test]
    fn charge_status_bits() {
        let charge = ChargeStatus::from_word(0x0403);
        assert_eq!(charge.state, ChargeState::On);
        assert!(charge.detected);
        assert_eq!(charge.to_word(), 0x0403);
    }

    #[test]
    fn locks_and_boot_state() {
        let locks = Locks::from_word(0b011);
        assert!(locks.keypad);
        assert!(locks.screen);
        assert!(!locks.force);
        assert_eq!(locks.to_word(), 0b011);
        assert_eq!(BootState::from_word(2), BootState::Restore);
        assert_eq!(BootState::Restore.to_word(), 2);
    }

    #[test]
    fn graph_window_bits() {
        let window = GraphWindow::from_word(0x4005); // bit 14 = peak, window time 5
        assert_eq!(window.time, 5);
        assert_eq!(window.mode, GraphMode::Peak);
        assert_eq!(window.to_word(), 0x4005);
    }

    #[test]
    fn events_round_trip() {
        let events = EventFlags::from_word(0x1801); // bits 0, 11 and 12
        assert!(events.saved_settings);
        assert!(events.changed_state);
        assert!(events.changed_output);
        assert_eq!(events.to_word(), 0x1801);
    }

    #[test]
    fn firmware_string() {
        // reg 3 = 142, reg 515 = 0x7001 ("p", build 1) -> 1.42.1p
        let fw = Firmware::from_words(&[0x1234, 8, 0, 0x7001], 142).unwrap();
        assert!(fw.is_custom());
        assert_eq!(fw.to_string(), "1.42.1p");
        assert_eq!(fw.revision_char(), Some('p'));

        let stock = Firmware::from_words(&[0, 0, 0, 0], 136).unwrap();
        assert!(!stock.is_custom());
        assert_eq!(stock.to_string(), "1.36");
    }

    #[test]
    fn measurements_decode() {
        // 516..=537 on an RD6018 (v/100, i/100, p/100)
        let mut words = vec![0; 22];
        let mut at = |register: Register, value: Word| {
            words[usize::from(register.address() - Register::V_SET.address())] = value;
        };
        at(Register::V_OUT, 1_234);
        at(Register::I_OUT, 5_678);
        at(Register::P_OUT_H, 0);
        at(Register::P_OUT_L, 15_000);
        at(Register::STATE, 0x0101);
        at(Register::INT_C, (-4i16).cast_unsigned());
        at(Register::AH_H, 1);
        at(Register::AH_L, 0);
        at(Register::TIMER_H, 0);
        at(Register::TIMER_L, 1_234);

        let m = Measurements::from_words(&words, Model::RD6018, 0).unwrap();
        assert!((m.v_out - 12.34).abs() < 1e-3);
        assert!((m.i_out - 56.78).abs() < 1e-3);
        assert!((m.p_out - 150.0).abs() < 1e-3);
        assert!(m.state.output_on);
        assert_eq!(m.int_c, -4);
        assert!((m.ah - 65.536).abs() < 1e-3);
        assert_eq!(m.timer, 1_234);

        assert!(Measurements::from_words(&words[..21], Model::RD6018, 0).is_err());
    }

    #[test]
    fn settings_round_trip() {
        let settings = Settings {
            logo: true,
            bright: 3,
            update_rate: UpdateRate::Slow,
            max_power: 1_080,
            interface: Interface::Rs485,
            baudrate: Baudrate::B115200,
            vi_set_limit: 0x0001_86A0,
            screensaver_keys: 12,
            ..Settings::default()
        };
        let words = settings.to_words();
        assert_eq!(words.len(), 34);

        let back = Settings::from_words(&words).unwrap();
        assert_eq!(back, settings);
    }

    #[test]
    fn home_settings_round_trip() {
        let home = HomeSettings {
            language: Language::Russian,
            digits: DigitsStyle::SevenSeg2,
            colors: Colors {
                voltage: Color::Teal,
                timer: Color::Maroon,
                ..Colors::default()
            },
            style_flags: StyleFlags {
                show_input: true,
                show_timer: true,
                ..StyleFlags::default()
            },
            ..HomeSettings::default()
        };
        let words = home.to_words();
        assert_eq!(words.len(), 45);

        let back = HomeSettings::from_words(&words).unwrap();
        assert_eq!(back, home);
    }

    #[test]
    fn other_blocks_round_trip() {
        assert_eq!(ChargeSettings::default().to_words(Model::RD6018).len(), 13);
        assert_eq!(QuickSettings::default().to_words(Model::RD6018).len(), 10);
        assert_eq!(BuzzerSettings::default().to_words().len(), 9);
        assert_eq!(SessionSettings::default().to_words().len(), 6);

        let charge = ChargeSettings {
            cut_off_capacity: 12.345,
            cut_off_current: 3.0,
            ..ChargeSettings::default()
        };
        let words = charge.to_words(Model::RD6018);
        let back = ChargeSettings::from_words(&words, Model::RD6018).unwrap();
        assert!((back.cut_off_capacity - 12.345).abs() < 1e-6);
        assert!((back.cut_off_current - 3.0).abs() < 1e-6);

        let session = SessionSettings {
            off_time: 3_599_999,
            on_time:  60,
            mode:     TimerMode::Cyclic,
            reset:    false,
        };
        let back = SessionSettings::from_words(&session.to_words()).unwrap();
        assert_eq!(back, session);
    }

    #[test]
    fn extended_preset_round_trip() {
        let preset = PresetExt {
            v:   60.0,
            i:   18.0,
            ovp: 61.0,
            ocp: 20.0,
            opp: 1_080.0,
        };
        let back = PresetExt::from_words(preset.to_words(Model::RD6018), Model::RD6018);
        assert_eq!(back, preset);
        assert_eq!(PresetExt::base(3), 938);
    }
}
