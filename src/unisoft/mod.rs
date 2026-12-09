//! Support for the `UniSoft` custom firmware, enabled by the `unisoft` feature.
//!
//! The custom firmware keeps the stock register map (see
//! [`crate::register::Register`]) and adds a second bank from address 512 up:
//! read-only mirrors of the measurements, a full state word, the configured
//! protection limits, raw ADC values, the menu settings (home, charge, global,
//! quick, buzzer, timer) and preset slots that also carry an over-power limit.
//!
//! ```no_run
//! # use ruiden::{LinkConfig, Result, Ruiden};
//! # async fn run() -> Result<()> {
//! let mut psu = Ruiden::connect(&LinkConfig::new("/dev/ttyUSB0", 115_200, 1)).await?;
//!
//! //   Ask the unit whether it runs the custom firmware (register 512).
//! if !psu.is_unisoft().await? {
//!     return Ok(()); // stock firmware does not answer register 512
//! }
//! let firmware = psu.unisoft_firmware().await?;
//! println!("{firmware} (protocol {})", firmware.protocol);
//!
//! //   Everything measured, plus state and counters, in one read.
//! let m = psu.unisoft_measurements().await?;
//! println!("{:.2} W, {:?}, {} Ah", m.p_out, m.state.kind, m.ah);
//! # Ok(())
//! # }
//! ```
//!
//! # NVRAM
//!
//! Writes to the settings blocks (590-745) only change RAM: they take effect
//! immediately but are lost at power-off unless a [`Save`] command is written to
//! [`Register::SAVE_CMD`]. The `set_unisoft_*` helpers send that command for
//! you; use [`Ruiden::write_unisoft`] when you want to stay in RAM.

pub mod decode;
pub mod register;

pub use decode::{
    Adc,
    Baudrate,
    BootState,
    BuzzerSettings,
    ChargeSettings,
    ChargeState,
    ChargeStatus,
    Color,
    Colors,
    DateFormat,
    DigitsStyle,
    EventFlags,
    Firmware,
    GraphMode,
    GraphWindow,
    HomeSettings,
    Interface,
    Language,
    LeadZeros,
    LedMode,
    Limits,
    Locks,
    MainStyle,
    Measurements,
    MemHint,
    PresetExt,
    QuickSettings,
    SessionSettings,
    Settings,
    State,
    StateKind,
    StatusInfo,
    StyleFlags,
    TimerMode,
    UpdateRate,
    Word6,
    WordValue,
};
pub use register::Register;

use crate::{
    error::Result,
    info::{double_word, per_mille},
    register::Register as StockRegister,
    Error,
    Ruiden,
    Word,
    Words,
    PRESET_SLOTS,
};

/// Value [`Register::MAGIC`] returns on the custom firmware (`0x1234`).
pub const FW_MAGIC: Word = 0x1234;

/// The Modbus protocol revision the current custom firmware reports.
///
/// Read it back with [`Ruiden::unisoft_firmware`] instead of assuming it.
pub const PROTOCOL_VERSION: Word = 8;

/// Value to write to [`Register::CF_FLAG`] to switch the custom features on.
pub const CF_FLAG_ON: Word = 1;

/// Key for [`Register::CAL_RESTORE_FACTORY`], and the key the custom firmware
/// wants for committing its calibration registers (`CAL_COMMIT`, register 54).
///
/// Deliberately without a high-level helper: it rewrites the unit's factory
/// calibration, which can make the supply dangerous.
pub const CAL_KEY: Word = 0x1501;

/// Written to [`crate::register::Register::SYS_CMD`] to restart the
/// application, as opposed to [`crate::CMD_REBOOT`] which enters the bootloader.
pub const CMD_RESTART: Word = 0xCCCC;

/// Written to [`crate::register::Register::SYS_CMD`] for a packed screenshot
/// (custom firmware, USB only).
pub const CMD_SCREENSHOT_V2: Word = 0x5332;

/// Written to [`crate::register::Register::SYS_CMD`] for an uncompressed
/// screenshot (custom firmware, USB only, slow).
pub const CMD_SCREENSHOT_V1: Word = 0x5353;

/// [`Register::SET_POWER_LED`] off; `1`..=`21` then select 0%..=100% in 5% steps.
pub const POWER_LED_OFF: Word = 0;

/// A command for [`Register::SAVE_CMD`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Save {
    /// Persist the global settings block (660-698)
    Settings,
    /// Persist the home settings block (590-634)
    HomeSettings,
    /// Persist the charge settings block (640-652)
    ChargeSettings,
    /// Persist the buzzer settings block (720-728)
    BuzzerSettings,
    /// Persist the quick settings block (700-709)
    QuickSettings,
    /// Persist the session settings block (740-745)
    SessionSettings,
    /// Switch the output off
    OutputOff,
    /// Reset the graph, Ah, Wh and charge-time counters
    ResetCounters,
    /// Reset the min/max voltage and current statistics
    ResetMinMax,
}

impl Save {
    /// The word the command register expects.
    #[must_use]
    pub const fn to_word(self) -> Word {
        match self {
            Self::Settings => 0x5A11,
            Self::HomeSettings => 0x5A22,
            Self::ChargeSettings => 0x5A33,
            Self::BuzzerSettings => 0x5A44,
            Self::QuickSettings => 0x5A55,
            Self::SessionSettings => 0x5A66,
            Self::OutputOff => 0x1111,
            Self::ResetCounters => 0x1234,
            Self::ResetMinMax => 0x1235,
        }
    }
}

impl Ruiden {
    /* Identity */

    /// Whether the unit answers [`Register::MAGIC`] with [`FW_MAGIC`].
    ///
    /// Stock firmware rejects register 512 with a Modbus exception or stays
    /// silent; both cases are reported as `false` rather than an error. After a
    /// timeout the reply may still be in flight, so re-open the port before
    /// issuing further requests.
    ///
    /// # Errors
    /// Will return `Err` only for transport failures other than a timeout.
    pub async fn is_unisoft(&mut self) -> Result<bool> {
        match self.read_unisoft(Register::MAGIC).await {
            Ok(word) => Ok(word == FW_MAGIC),
            Err(err) if err.is_exception() || err.is_timeout() => Ok(false),
            Err(err) => Err(err),
        }
    }

    /// Firmware identity: magic value, protocol revision, version and build.
    ///
    /// The base version is the stock register 3 cached by [`Ruiden::fetch_info`],
    /// so identify the device first ([`Ruiden::connect`] does that).
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or the response is short.
    pub async fn unisoft_firmware(&mut self) -> Result<Firmware> {
        let words = self
            .read_unisoft_range(Register::MAGIC, Register::FW_EXT)
            .await?;

        Firmware::from_words(&words, self.info.fw)
    }

    /// Display controller ID, registers 588/589.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or returns fewer than two
    /// registers.
    pub async fn unisoft_display_id(&mut self) -> Result<u32> {
        let pair = self.read_unisoft_pair(Register::DISPLAY_ID_H).await?;

        Ok(double_word(pair))
    }

    /* Measurements, state and counters */

    /// Bulk-reads the measurement mirror, state word and counters: registers
    /// 516-537 in a single transaction.
    ///
    /// Reading the averaged registers (523/524) resets the device's sample
    /// accumulators, so every call starts a fresh window - but both averaged
    /// values of one call do belong to the same window.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or the response is short.
    pub async fn unisoft_measurements(&mut self) -> Result<Measurements> {
        let words = self
            .read_unisoft_range(Register::V_SET, Register::CHARGE_TIME_L)
            .await?;

        Measurements::from_words(&words, self.info.model, self.info.i_range)
    }

    /// The full front-panel state word, register 525, including the states the
    /// stock `OVP_OCP` register cannot report.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn unisoft_state(&mut self) -> Result<State> {
        Ok(State::from_word(self.read_unisoft(Register::STATE).await?))
    }

    /// Charging status word, register 526.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn unisoft_charge_status(&mut self) -> Result<ChargeStatus> {
        Ok(ChargeStatus::from_word(
            self.read_unisoft(Register::CHARGE_STATE).await?,
        ))
    }

    /// Internal temperature in °C from the signed register 527, with no sign
    /// flag register involved.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    #[allow(clippy::cast_possible_wrap)] // signed temperature register
    pub async fn unisoft_int_c(&mut self) -> Result<i16> {
        Ok(self.read_unisoft(Register::INT_C).await? as i16)
    }

    /// External/battery probe in °C from the signed register 528.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    #[allow(clippy::cast_possible_wrap)] // signed temperature register
    pub async fn unisoft_ext_c(&mut self) -> Result<i16> {
        Ok(self.read_unisoft(Register::EXT_C).await? as i16)
    }

    /// Battery voltage in volts, register 529.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn unisoft_v_bat(&mut self) -> Result<f32> {
        Ok(f32::from(self.read_unisoft(Register::V_BAT).await?) / self.info.model.v_mul())
    }

    /// Amp-hour counter in Ah, registers 530/531 read together as the firmware
    /// requires.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or returns fewer than two
    /// registers.
    pub async fn unisoft_ah(&mut self) -> Result<f32> {
        let pair = self.read_unisoft_pair(Register::AH_H).await?;

        Ok(per_mille(double_word(pair)))
    }

    /// Watt-hour counter in Wh, registers 532/533 read together.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or returns fewer than two
    /// registers.
    pub async fn unisoft_wh(&mut self) -> Result<f32> {
        let pair = self.read_unisoft_pair(Register::WH_H).await?;

        Ok(per_mille(double_word(pair)))
    }

    /// Output timer in seconds, registers 534/535 read together.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or returns fewer than two
    /// registers.
    pub async fn unisoft_timer(&mut self) -> Result<u32> {
        let pair = self.read_unisoft_pair(Register::TIMER_H).await?;

        Ok(double_word(pair))
    }

    /// Charge time in seconds, registers 536/537 read together.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or returns fewer than two
    /// registers.
    pub async fn unisoft_charge_time(&mut self) -> Result<u32> {
        let pair = self.read_unisoft_pair(Register::CHARGE_TIME_H).await?;

        Ok(double_word(pair))
    }

    /// Output voltage and current averaged by the device itself, registers
    /// 523/524 in one request.
    ///
    /// The read resets the accumulators; call
    /// [`Ruiden::clear_unisoft_averages`] first to drop whatever the firmware
    /// had already collected.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or returns fewer than two
    /// registers.
    pub async fn unisoft_averaged(&mut self) -> Result<(f32, f32)> {
        let [v_out, i_out] = self.read_unisoft_pair(Register::V_OUT_AVG).await?;
        let model = self.info.model;

        Ok((
            f32::from(v_out) / model.v_mul(),
            f32::from(i_out) / model.i_mul(self.info.i_range),
        ))
    }

    /// Clears the device's averaging accumulators with a throw-away read.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn clear_unisoft_averages(&mut self) -> Result<()> {
        self.read_unisoft_pair(Register::V_OUT_AVG).await?;

        Ok(())
    }

    /// Configured protection limits, registers 538-545 in one read.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or the response is short.
    pub async fn unisoft_limits(&mut self) -> Result<Limits> {
        let words = self
            .read_unisoft_range(Register::OVP, Register::UCPT)
            .await?;

        Limits::from_words(&words, self.info.model)
    }

    /// Raw ADC values, registers 546-553 in one read.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or the response is short.
    pub async fn unisoft_adc(&mut self) -> Result<Adc> {
        let words = self
            .read_unisoft_range(Register::ADC_SYS_TEMP, Register::ADC_OUT_CURR_L)
            .await?;

        Adc::from_words(&words)
    }

    /// Drains the event flags (register 563): reading them clears the register,
    /// so each call reports what happened since the previous one.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn unisoft_events(&mut self) -> Result<EventFlags> {
        Ok(EventFlags::from_word(
            self.read_unisoft(Register::EVENTS).await?,
        ))
    }

    /* Settings blocks */

    /// Home/display settings, registers 590-634 in one read.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or the response is short.
    pub async fn unisoft_home_settings(&mut self) -> Result<HomeSettings> {
        let words = self
            .read_unisoft_range(Register::HOME_LANG, Register::HOME_STYLE_FLAGS)
            .await?;

        HomeSettings::from_words(&words)
    }

    /// Writes the home settings block (590-634), then saves it to NVRAM.
    ///
    /// # Errors
    /// Will return `Err` if either Modbus write fails.
    pub async fn set_unisoft_home_settings(&mut self, settings: &HomeSettings) -> Result<()> {
        self.write_unisoft_range(Register::HOME_LANG, &settings.to_words())
            .await?;

        self.save(Save::HomeSettings).await
    }

    /// Charge-mode settings, registers 640-652 in one read.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or the response is short.
    pub async fn unisoft_charge_settings(&mut self) -> Result<ChargeSettings> {
        let words = self
            .read_unisoft_range(Register::CHG_RESET_AH_WH, Register::CHG_IOFF_DELAY)
            .await?;

        ChargeSettings::from_words(&words, self.info.model)
    }

    /// Writes the charge settings block (640-652), then saves it to NVRAM.
    ///
    /// # Errors
    /// Will return `Err` if either Modbus write fails.
    pub async fn set_unisoft_charge_settings(&mut self, settings: &ChargeSettings) -> Result<()> {
        let words = settings.to_words(self.info.model)?;
        self.write_unisoft_range(Register::CHG_RESET_AH_WH, &words)
            .await?;

        self.save(Save::ChargeSettings).await
    }

    /// Global settings, registers 660-693 in one read.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or the response is short.
    pub async fn unisoft_settings(&mut self) -> Result<Settings> {
        let words = self
            .read_unisoft_range(Register::SET_LOGO, Register::SET_HIDE_TIME)
            .await?;

        Settings::from_words(&words)
    }

    /// Writes the global settings block (660-693), then saves it to NVRAM.
    ///
    /// # Errors
    /// Will return `Err` if either Modbus write fails.
    pub async fn set_unisoft_settings(&mut self, settings: &Settings) -> Result<()> {
        self.write_unisoft_range(Register::SET_LOGO, &settings.to_words())
            .await?;

        self.save(Save::Settings).await
    }

    /// Quick settings - protection thresholds and the graph window - registers
    /// 700-709 in one read.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or the response is short.
    pub async fn unisoft_quick_settings(&mut self) -> Result<QuickSettings> {
        let words = self
            .read_unisoft_range(Register::QS_UVP, Register::QS_MAX_OUTPUT)
            .await?;

        QuickSettings::from_words(&words, self.info.model)
    }

    /// Writes the quick settings block (700-709), then saves it to NVRAM.
    ///
    /// # Errors
    /// Will return `Err` if either Modbus write fails.
    pub async fn set_unisoft_quick_settings(&mut self, settings: &QuickSettings) -> Result<()> {
        let words = settings.to_words(self.info.model)?;
        self.write_unisoft_range(Register::QS_UVP, &words).await?;

        self.save(Save::QuickSettings).await
    }

    /// Buzzer settings, registers 720-728 in one read.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or the response is short.
    pub async fn unisoft_buzzer_settings(&mut self) -> Result<BuzzerSettings> {
        let words = self
            .read_unisoft_range(Register::BUZ_MUTE, Register::BUZ_COMM)
            .await?;

        BuzzerSettings::from_words(&words)
    }

    /// Writes the buzzer settings block (720-728), then saves it to NVRAM.
    ///
    /// # Errors
    /// Will return `Err` if either Modbus write fails.
    pub async fn set_unisoft_buzzer_settings(&mut self, settings: &BuzzerSettings) -> Result<()> {
        self.write_unisoft_range(Register::BUZ_MUTE, &settings.to_words())
            .await?;

        self.save(Save::BuzzerSettings).await
    }

    /// Output timer settings, registers 740-745 in one read.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or the response is short.
    pub async fn unisoft_session_settings(&mut self) -> Result<SessionSettings> {
        let words = self
            .read_unisoft_range(Register::SESS_OFF_TIME_H, Register::SESS_TIMER_RESET)
            .await?;

        SessionSettings::from_words(&words)
    }

    /// Writes the session settings block (740-745), then saves it to NVRAM.
    ///
    /// # Errors
    /// Will return `Err` if either Modbus write fails.
    pub async fn set_unisoft_session_settings(&mut self, settings: &SessionSettings) -> Result<()> {
        self.write_unisoft_range(Register::SESS_OFF_TIME_H, &settings.to_words())
            .await?;

        self.save(Save::SessionSettings).await
    }

    /* Single settings worth a helper */

    /// Language as stored by the custom firmware (register 590).
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn unisoft_language(&mut self) -> Result<Language> {
        Ok(Language::from_word(
            self.read_unisoft(Register::HOME_LANG).await?,
        ))
    }

    /// Sets the language (register 590) and saves it to NVRAM.
    ///
    /// # Errors
    /// Will return `Err` if either Modbus write fails.
    pub async fn set_unisoft_language(&mut self, language: Language) -> Result<()> {
        self.write_unisoft(Register::HOME_LANG, language.to_word())
            .await?;

        self.save(Save::HomeSettings).await
    }

    /// Date format shown on the display (register 666).
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn unisoft_date_format(&mut self) -> Result<DateFormat> {
        Ok(DateFormat::from_word(
            self.read_unisoft(Register::SET_DATE_FORMAT).await?,
        ))
    }

    /// Graph window length and sampling mode (register 704).
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn unisoft_graph_window(&mut self) -> Result<GraphWindow> {
        Ok(GraphWindow::from_word(
            self.read_unisoft(Register::QS_GRAPH_WINDOW).await?,
        ))
    }

    /// Sets the graph window (register 704) and saves it to NVRAM.
    ///
    /// # Errors
    /// Will return `Err` if either Modbus write fails.
    pub async fn set_unisoft_graph_window(&mut self, window: GraphWindow) -> Result<()> {
        self.write_unisoft(Register::QS_GRAPH_WINDOW, window.to_word())
            .await?;

        self.save(Save::QuickSettings).await
    }

    /// Modbus baud-rate index (register 680).
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn unisoft_baudrate(&mut self) -> Result<Baudrate> {
        Ok(Baudrate::from_word(
            self.read_unisoft(Register::SET_BAUDRATE).await?,
        ))
    }

    /// Sets the Modbus baud-rate index (register 680) and saves it to NVRAM.
    ///
    /// The link itself keeps speaking the old rate: re-open the serial port at
    /// [`Baudrate::to_bps`] afterwards.
    ///
    /// # Errors
    /// Will return `Err` if either Modbus write fails.
    pub async fn set_unisoft_baudrate(&mut self, baudrate: Baudrate) -> Result<()> {
        self.write_unisoft(Register::SET_BAUDRATE, baudrate.to_word())
            .await?;

        self.save(Save::Settings).await
    }

    /// USB serial baud-rate index (register 698).
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn unisoft_usb_baudrate(&mut self) -> Result<Baudrate> {
        Ok(Baudrate::from_word(
            self.read_unisoft(Register::SET_USB_BAUDRATE).await?,
        ))
    }

    /// Keypad and screen lock state (stock register 15, whose upper bits only
    /// the custom firmware documents).
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn unisoft_locks(&mut self) -> Result<Locks> {
        Ok(Locks::from_word(
            self.read_one(StockRegister::KEYPAD).await?,
        ))
    }

    /// Applies a keypad/screen lock state (stock register 15).
    ///
    /// The unit refuses a keypad lock while its `SkipKeypadLock` option is set;
    /// set [`Locks::force`] to lock it anyway.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus write fails.
    pub async fn set_unisoft_locks(&mut self, locks: &Locks) -> Result<()> {
        self.write_one(StockRegister::KEYPAD, locks.to_word()).await
    }

    /// Output state after boot (stock register 68); the custom firmware adds
    /// [`BootState::Restore`].
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn unisoft_boot_state(&mut self) -> Result<BootState> {
        Ok(BootState::from_word(
            self.read_one(StockRegister::OPT_BOOT_POW).await?,
        ))
    }

    /// Sets the output state after boot (stock register 68).
    ///
    /// # Errors
    /// Will return `Err` if the Modbus write fails.
    pub async fn set_unisoft_boot_state(&mut self, state: BootState) -> Result<()> {
        self.write_one(StockRegister::OPT_BOOT_POW, state.to_word())
            .await
    }

    /* Extended preset slots */

    /// Contents of preset slot `0..=9`, including the 32-bit over-power limit
    /// (registers 920-975).
    ///
    /// # Errors
    /// Will return `Err` if the slot is out of range or the read fails.
    pub async fn unisoft_preset(&mut self, slot: u8) -> Result<PresetExt> {
        let words = self.read_unisoft_preset(slot).await?;

        Ok(PresetExt::from_words(words, self.info.model))
    }

    /// Writes preset slot `0..=9`, including the 32-bit over-power limit.
    ///
    /// # Errors
    /// Will return `Err` if the slot is out of range or the write fails.
    pub async fn set_unisoft_preset(&mut self, slot: u8, preset: &PresetExt) -> Result<()> {
        let base = unisoft_preset_base(slot)?;
        let words = preset.to_words(self.info.model)?;

        self.write_words(base, &words).await
    }

    /// Reads the six raw words of preset slot `0..=9`.
    ///
    /// # Errors
    /// Will return `Err` if the slot is out of range or the read fails.
    async fn read_unisoft_preset(&mut self, slot: u8) -> Result<Word6> {
        let base = unisoft_preset_base(slot)?;
        let words = self.read_words(base, 6).await?;

        words.as_slice().try_into().map_err(|_| Error::ShortBlock {
            block:    "preset block",
            expected: 6,
            got:      words.len(),
        })
    }

    /* Commands */

    /// Writes a command to [`Register::SAVE_CMD`]: persist a settings block to
    /// NVRAM, or trigger a device action such as [`Save::OutputOff`].
    ///
    /// # Errors
    /// Will return `Err` if the Modbus write fails.
    pub async fn save(&mut self, command: Save) -> Result<()> {
        self.write_unisoft(Register::SAVE_CMD, command.to_word())
            .await
    }

    /// Restarts the application by writing [`CMD_RESTART`] to the system
    /// register (256).
    ///
    /// As with [`Ruiden::reboot_to_bootloader`], the unit usually resets without
    /// answering, so a [`crate::Error::Timeout`] counts as success.
    ///
    /// # Errors
    /// Will return `Err` for a Modbus exception or a transport error other than
    /// a missing reply.
    pub async fn restart(&mut self) -> Result<()> {
        self.system_command(CMD_RESTART).await
    }

    /* Generic access to the custom register bank */

    /// Reads one custom-firmware register.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn read_unisoft(&mut self, register: Register) -> Result<Word> {
        let mut words = self.read_words(register.address(), 1).await?;

        words.pop().ok_or(Error::ShortBlock {
            block:    register.name(),
            expected: 1,
            got:      words.len(),
        })
    }

    /// Reads `high` and the register right after it, as `[high, low]`.
    ///
    /// The custom firmware requires its 32-bit counters to be read that way, in
    /// one request.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or returns fewer than two
    /// registers.
    pub async fn read_unisoft_pair(&mut self, high: Register) -> Result<[Word; 2]> {
        let words = self.read_words(high.address(), 2).await?;

        words.as_slice().try_into().map_err(|_| Error::ShortBlock {
            block:    high.name(),
            expected: 2,
            got:      words.len(),
        })
    }

    /// Reads the inclusive register range `first..=last` in one request.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn read_unisoft_range(&mut self, first: Register, last: Register) -> Result<Words> {
        let quantity = last.address() - first.address() + 1;

        self.read_words(first.address(), quantity).await
    }

    /// Writes one custom-firmware register.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus write fails.
    pub async fn write_unisoft(&mut self, register: Register, word: Word) -> Result<()> {
        self.write_words(register.address(), &[word]).await
    }

    /// Writes `words` to the custom-firmware registers starting at `first`.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus write fails.
    pub async fn write_unisoft_range(&mut self, first: Register, words: &[Word]) -> Result<()> {
        self.write_words(first.address(), words).await
    }
}

/// First register of custom-firmware preset slot `0..=9`.
///
/// # Errors
/// Will return `Err` if the slot is out of range.
fn unisoft_preset_base(slot: u8) -> Result<u16> {
    if slot >= PRESET_SLOTS {
        return Err(Error::InvalidSlot {
            slot: u16::from(slot),
            max:  PRESET_SLOTS - 1,
        });
    }

    Ok(PresetExt::base(slot))
}
