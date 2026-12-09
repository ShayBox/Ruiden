//! # Ruiden
//!
//! A Rust library (and companion CLI) for Ruiden RD-series bench power
//! supplies over Modbus RTU: RD6006, RD6006P, RD6012, RD6012P, RD6018,
//! RD6018P, RD6018W, RD6024, RD6030 and the battery-powered RK6006.
//!
//! ## Library example
//!
//! ```no_run
//! use ruiden::{LinkConfig, Result, Ruiden};
//!
//! # #[allow(dead_code)]
//! async fn run() -> Result<()> {
//! //   Open the port and identify the unit (registers 0-20).
//! let mut psu = Ruiden::connect(&LinkConfig::new("/dev/ttyUSB0", 115_200, 1)).await?;
//! println!("Found {}", psu.info.model);
//!
//! //   Refresh every measurement in two bulk reads.
//! psu.update().await?;
//! println!("{:.2} V / {:.3} A", psu.info.v_out, psu.info.i_out);
//!
//! //   Setpoints are scaled using the model detected by `connect`.
//! psu.set_v_set(4.20).await?;
//! psu.set_i_set(0.69).await?;
//! psu.set_output(true).await?;
//! # Ok(())
//! # }
//! ```
//!
//! ## Polling strategy
//!
//! Prefer [`Ruiden::fetch_info`], [`Ruiden::fetch_status`] and
//! [`Ruiden::fetch_options`] (or [`Ruiden::update`]) over the single-register
//! getters: each getter is its own Modbus transaction, while the bulk reads
//! fetch whole blocks in one.
//!
//! ## Timeouts
//!
//! Modbus RTU is request/response: if nothing is attached to the serial line
//! (unplugged, unpowered, wrong slave ID or baud) the reply never arrives and a
//! read would block forever. Every request is therefore bounded by
//! [`DEFAULT_REQUEST_TIMEOUT`], which surfaces as [`Error::Timeout`] in the
//! error chain. Tune it with [`Ruiden::with_timeout`] or
//! [`LinkConfig::with_timeout`].
//!
//! A request that gave up while the unit was still answering leaves the reply on
//! the wire, so the next transaction can be misframed; after a timeout, prefer
//! re-opening the port (as [`Ruiden::connect`] does) over issuing more requests
//! on the same handle. [`LinkConfig::with_retry`] does exactly that, and keeps
//! asking until the unit shows up:
//!
//! ```no_run
//! # use std::time::Duration;
//! # use ruiden::{LinkConfig, Result, Retry, Ruiden};
//! # async fn run() -> Result<()> {
//! //   Up to 20 attempts, 500 ms apart: start this before switching the
//! //   supply on (or before plugging it in) and it attaches as soon as it can.
//! let psu = Ruiden::connect(
//!     &LinkConfig::new("/dev/ttyUSB0", 115_200, 1)
//!         .with_timeout(Duration::from_millis(500))
//!         .with_retry(Retry { attempts: 20, delay: Duration::from_millis(500) }),
//! )
//! .await?;
//! # Ok(())
//! # }
//! ```
//!
//! Retrying is deliberately limited to that handshake: once the unit has
//! identified itself, a later timeout means the line went dead mid-transaction,
//! and silently re-sending (possibly a write) is not the safe default. Polling
//! loops should catch [`Error::Timeout`] and re-run [`Ruiden::connect`].
//!
//! ## Custom firmware (`unisoft` feature)
//!
//! The community `UniSoft` build keeps the stock map above and adds a second
//! register bank from address 512 up: read-only measurement mirrors, a state
//! word that reports every protection (`STATE_OVERPOWER`, `ORP`, `UVP`, …),
//! signed temperature registers, the configured protection limits, raw ADC
//! values, self-averaged output readings, event flags that drain on read, the
//! menu settings as bulk blocks, and preset slots with an over-power limit.
//!
//! All of it sits behind the `unisoft` cargo feature: build with
//! `cargo build --features unisoft` and use the `unisoft` module, whose docs
//! carry a worked example. Stock firmware does not implement those addresses,
//! so [`Ruiden::is_unisoft`] reports `false` for the exception or timeout it
//! answers with.
//!
//! ## Safety notes
//!
//! - The calibration registers (55-62) and [`Register::CAL_COMMIT`] are
//!   exposed through the low-level read/write helpers but deliberately have no
//!   high-level API: miscalibration can make the supply dangerous. The custom
//!   firmware's extra calibration registers (890-893) and its `0x1501` commit
//!   key are left without helpers for the same reason.
//! - Some Ruiden stock firmware revisions break Modbus on USB; the community
//!   `UniSoft` firmware (see the README for links) is known to work.

#[macro_use]
mod macros;

pub mod bootloader;
pub mod error;
pub mod info;
pub mod model;
pub mod register;

#[cfg(feature = "unisoft")]
pub mod unisoft;

#[cfg(test)]
mod mock;

use std::{
    fmt::{Debug, Formatter, Result as FmtResult},
    future::Future,
};

use error::Ctx as _;
pub use error::{Error, Result};
use info::{double_word, flag_word, per_mille, scaled_word, serial_number, temperature};
pub use info::{CvCc, DateTime, Info, Options, Preset, Protection, Status};
pub use model::Model;
use register::Register;
pub use register::{CAL_COMMIT_NVRAM, CMD_REBOOT};
use tokio::time::{sleep, timeout, Duration};
use tokio_modbus::{client::Context, prelude::*, Address, Quantity};
use tokio_serial::SerialStream;

/// A single Modbus holding register value.
pub type Word = u16;
/// A vector of Modbus holding register values.
pub type Words = Vec<Word>;
/// Two consecutive register values, ordered `[high, low]`.
pub type WordPair = [Word; 2];

/// Number of preset slots (M0-M9).
pub const PRESET_SLOTS: u8 = 10;

/// Default time to wait for the unit to answer a Modbus request.
///
/// A Modbus RTU read is a request/response exchange: if nothing (or nothing
/// listening) is attached to the serial line, the reply never arrives and the
/// call would block forever. Every request made through [`Ruiden`] is therefore
/// bounded by this timeout; override it with [`Ruiden::with_timeout`] or the
/// CLI `--timeout` flag.
pub const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_millis(1_000);

/// Time to wait for the unit to echo a system command (reboot, restart).
///
/// The unit normally resets without answering, so the wait is deliberately
/// shorter than [`DEFAULT_REQUEST_TIMEOUT`] and giving up counts as success.
const SYS_CMD_WAIT: Duration = Duration::from_millis(500);

/// How often to re-open the port and re-send the identification read when the
/// unit does not answer, and how long to pause between attempts.
///
/// Set through [`LinkConfig::with_retry`]; see also [`DEFAULT_CONNECT_ATTEMPTS`]
/// and [`DEFAULT_RETRY_DELAY`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retry {
    /// Total attempts, including the first one (`1` = no retry).
    pub attempts: usize,
    /// Pause between attempts.
    pub delay:    Duration,
}

impl Default for Retry {
    fn default() -> Self {
        Self {
            attempts: DEFAULT_CONNECT_ATTEMPTS,
            delay:    DEFAULT_RETRY_DELAY,
        }
    }
}

/// Default attempt count of [`Retry`], used by the CLI's retry defaults.
pub const DEFAULT_CONNECT_ATTEMPTS: usize = 10;
/// Default pause between retrying connect attempts.
pub const DEFAULT_RETRY_DELAY: Duration = Duration::from_millis(500);

/// Everything needed to open a link to a unit, used by [`Ruiden::open`] and
/// [`Ruiden::connect`].
#[derive(Debug, Clone)]
pub struct LinkConfig {
    /// Serial port path, e.g. `"/dev/ttyUSB0"`.
    pub port:      String,
    /// Serial baud rate, e.g. `115_200`.
    pub baud_rate: u32,
    /// Modbus slave ID.
    pub slave_id:  SlaveId,
    /// Response timeout for every individual Modbus request.
    pub timeout:   Duration,
    /// Re-connect policy; `None` (the default) makes a single attempt.
    pub retry:     Option<Retry>,
}

impl LinkConfig {
    /// A link to `port` at `baud_rate` speaking to `slave_id`, using
    /// [`DEFAULT_REQUEST_TIMEOUT`] and no retrying.
    #[must_use]
    pub fn new(port: impl Into<String>, baud_rate: u32, slave_id: SlaveId) -> Self {
        Self {
            port: port.into(),
            baud_rate,
            slave_id,
            timeout: DEFAULT_REQUEST_TIMEOUT,
            retry: None,
        }
    }

    /// Response timeout for every individual Modbus request (builder style).
    ///
    /// Pass [`Duration::MAX`] to wait indefinitely, i.e. no timeout at all.
    #[must_use]
    pub const fn with_timeout(mut self, wait: Duration) -> Self {
        self.timeout = wait;
        self
    }

    /// Re-open the port and retry the handshake while the unit does not answer
    /// (builder style).
    #[must_use]
    pub const fn with_retry(mut self, retry: Retry) -> Self {
        self.retry = Some(retry);
        self
    }
}

/// A connected Ruiden power supply.
///
/// The [`Self::info`], [`Self::status`] and [`Self::options`] fields hold the
/// most recently fetched blocks, refreshed by [`Self::fetch_info`],
/// [`Self::fetch_status`], [`Self::fetch_options`] and [`Self::update`].
pub struct Ruiden {
    ctx: Context,
    request_timeout: Duration,
    pub info: Info,
    pub status: Status,
    pub options: Options,
}

impl Debug for Ruiden {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.debug_struct("Ruiden")
            .field("info", &self.info)
            .field("status", &self.status)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl Ruiden {
    /* Constructors */

    /// Opens the serial port without talking to the device.
    ///
    /// Requests are bounded by [`LinkConfig::timeout`]; with
    /// [`LinkConfig::with_retry`] the open itself is retried, e.g. while the
    /// device node does not exist yet.
    ///
    /// Call [`Self::fetch_info`] before using setpoints: scale factors come
    /// from the device model. [`Self::connect`] does this for you.
    ///
    /// # Errors
    /// Will return `Err` if the serial port cannot be opened.
    pub async fn open(cfg: &LinkConfig) -> Result<Self> {
        let (attempts, delay) = retry_plan(cfg);

        for attempt in 1..=attempts {
            match Self::open_once(cfg) {
                Ok(psu) => return Ok(psu),
                Err(err) if attempt == attempts => return Err(err),
                Err(_) => sleep(delay).await,
            }
        }

        unreachable!("the loop above returns on its last attempt")
    }

    /// Opens the serial port and identifies the device, retrying while the
    /// unit is not answering yet, if [`LinkConfig::with_retry`] was set.
    ///
    /// Every attempt re-opens the port from scratch and re-sends the
    /// identification read, which covers both cases of a unit that is not
    /// reachable yet: the device node does not exist yet (a USB-serial adapter
    /// that has just been plugged in, or the supply is still booting), and the
    /// device node exists but nothing answers on it. It also throws away any
    /// reply that arrived after a previous attempt's timeout, so a late answer
    /// cannot be mistaken for the new one.
    ///
    /// # Errors
    /// Will return `Err` if no attempt managed to open the port and identify
    /// the device; the error carries the failure of the last attempt.
    pub async fn connect(cfg: &LinkConfig) -> Result<Self> {
        let (attempts, delay) = retry_plan(cfg);

        for attempt in 1..=attempts {
            let outcome = match Self::open_once(cfg) {
                Ok(mut psu) => match psu.fetch_info().await {
                    Ok(_) => Ok(psu),
                    Err(err) => Err(err).ctx(format!("identifying device on {}", cfg.port)),
                },
                Err(err) => Err(err),
            };

            match outcome {
                Ok(psu) => return Ok(psu),
                Err(err) if attempt == attempts && attempts > 1 => {
                    return Err(err).ctx(format!(
                        "{}: no device answered after {attempts} attempt(s)",
                        cfg.port
                    ));
                }
                Err(err) if attempt == attempts => return Err(err),
                Err(_) => sleep(delay).await,
            }
        }

        unreachable!("the loop above returns on its last attempt")
    }

    fn open_once(cfg: &LinkConfig) -> Result<Self> {
        let builder = tokio_serial::new(&cfg.port, cfg.baud_rate);
        let transport = SerialStream::open(&builder)
            .ctx(format!("opening {} at {} baud", cfg.port, cfg.baud_rate))?;
        let slave = Slave(cfg.slave_id);

        Ok(Self::attach(rtu::attach_slave(transport, slave)).with_timeout(cfg.timeout))
    }

    /// Wraps an already-attached Modbus RTU context.
    ///
    /// For transports that are not a plain serial port by path, e.g.
    /// RTU-over-TCP from `tokio-modbus`'s `rtu_over_tcp` client or a test
    /// double. Requests are bounded by [`DEFAULT_REQUEST_TIMEOUT`]; change it
    /// with [`Self::with_timeout`].
    #[must_use]
    pub fn attach(ctx: Context) -> Self {
        Self {
            ctx,
            request_timeout: DEFAULT_REQUEST_TIMEOUT,
            info: Info::default(),
            status: Status::default(),
            options: Options::default(),
        }
    }

    /// Sets the response timeout for all subsequent requests (builder style).
    ///
    /// Pass [`Duration::MAX`] to wait indefinitely, i.e. no timeout at all.
    #[must_use]
    pub const fn with_timeout(mut self, wait: Duration) -> Self {
        self.request_timeout = wait;
        self
    }

    /// Current response timeout, see [`Self::with_timeout`].
    #[must_use]
    pub const fn timeout(&self) -> Duration {
        self.request_timeout
    }

    /* Fetchers */

    /// Bulk-reads the identification/state block, registers 0-20.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or the response is short.
    pub async fn fetch_info(&mut self) -> Result<&Info> {
        let address = Register::ID.address();
        let quantity = Register::I_RANGE.address() - address + 1;
        let words = self.read_words(address, quantity).await?;
        self.info = Info::try_from(words.as_slice())?;

        Ok(&self.info)
    }

    /// Bulk-reads the battery/energy block, registers 32-41.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or the response is short.
    pub async fn fetch_status(&mut self) -> Result<&Status> {
        let address = Register::BAT_MODE.address();
        let quantity = Register::WH_L.address() - address + 1;
        let words = self.read_words(address, quantity).await?;
        self.status = Status::from_words(&words, self.info.model)?;

        Ok(&self.status)
    }

    /// Refreshes [`Self::info`] and [`Self::status`] in two bulk reads.
    ///
    /// # Errors
    /// Will return `Err` if either bulk read fails.
    pub async fn update(&mut self) -> Result<()> {
        self.fetch_info().await?;
        self.fetch_status().await?;

        Ok(())
    }

    /// Bulk-reads the device-options block, registers 66-72.
    ///
    /// One transaction instead of the seven individual `is_*`/`get_*` option
    /// getters; the result is cached in [`Self::options`].
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or the response is short.
    pub async fn fetch_options(&mut self) -> Result<&Options> {
        let address = Register::OPT_TAKE_OK.address();
        let quantity = Register::OPT_LIGHT.address() - address + 1;
        let words = self.read_words(address, quantity).await?;
        self.options = Options::from_words(&words)?;

        Ok(&self.options)
    }

    /* Getters */

    /// Raw device ID, see [`Model::from_id`].
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_id(&mut self) -> Result<Word> {
        self.read_one(Register::ID).await
    }

    /// Zero-padded serial number.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_sn(&mut self) -> Result<String> {
        let pair = self.read_pair(Register::SN_H).await?;

        Ok(serial_number(double_word(pair)))
    }

    /// Firmware version, `136` = v1.36.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_fw(&mut self) -> Result<Word> {
        self.read_one(Register::FW).await
    }

    /// Internal temperature in °C.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_int_c(&mut self) -> Result<i16> {
        Ok(temperature(self.read_pair(Register::INT_C_S).await?))
    }

    /// Internal temperature in °F.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_int_f(&mut self) -> Result<i16> {
        Ok(temperature(self.read_pair(Register::INT_F_S).await?))
    }

    /// Voltage setpoint in volts.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_v_set(&mut self) -> Result<f32> {
        Ok(f32::from(self.read_one(Register::V_SET).await?) / self.info.model.v_mul())
    }

    /// Current setpoint in amps.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_i_set(&mut self) -> Result<f32> {
        let mul = self.info.model.i_mul(self.info.i_range);
        Ok(f32::from(self.read_one(Register::I_SET).await?) / mul)
    }

    /// Output voltage in volts.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_v_out(&mut self) -> Result<f32> {
        Ok(f32::from(self.read_one(Register::V_OUT).await?) / self.info.model.v_mul())
    }

    /// Output current in amps.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_i_out(&mut self) -> Result<f32> {
        let mul = self.info.model.i_mul(self.info.i_range);
        Ok(f32::from(self.read_one(Register::I_OUT).await?) / mul)
    }

    /// Output power in watts.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_p_out(&mut self) -> Result<f32> {
        let pair = self.read_pair(Register::P_OUT_H).await?;
        #[allow(clippy::cast_precision_loss)] // the device range fits in f32
        let watts = double_word(pair) as f32;

        Ok(watts / self.info.model.p_mul())
    }

    /// Input voltage in volts.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_v_in(&mut self) -> Result<f32> {
        Ok(f32::from(self.read_one(Register::V_IN).await?) / self.info.model.v_in_mul())
    }

    /// Charge counter shown on the display, an alias for [`Self::get_ah`].
    ///
    /// Registers 38/39 hold it at a 1000 divisor on every model. Register 12,
    /// which some older maps label "Ah", is the high word of the output power;
    /// use [`Self::get_p_out`] for that.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_ah_display(&mut self) -> Result<f32> {
        self.get_ah().await
    }

    /// Whether the keypad is locked.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn is_keypad_locked(&mut self) -> Result<bool> {
        Ok(self.read_one(Register::KEYPAD).await? != 0)
    }

    /// Lock or unlock the keypad.
    ///
    /// Only the lock bit is written; any custom-firmware lock sub-state
    /// (screen lock, force) is reset, see `unisoft::Ruiden::set_unisoft_locks`
    /// to control the full word.
    ///
    /// # Errors
    /// Will return `Err` if the write fails.
    pub async fn set_keypad_locked(&mut self, locked: bool) -> Result<()> {
        self.write_one(Register::KEYPAD, flag_word(locked)).await
    }

    /// Which output protection tripped, if any.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_protection(&mut self) -> Result<Protection> {
        Ok(Protection::from(self.read_one(Register::OVP_OCP).await?))
    }

    /// Regulation mode, constant voltage or constant current.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_cv_cc(&mut self) -> Result<CvCc> {
        Ok(CvCc::from(self.read_one(Register::CV_CC).await?))
    }

    /// Whether the output is enabled.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn is_output_on(&mut self) -> Result<bool> {
        Ok(self.read_one(Register::OUTPUT).await? != 0)
    }

    /// Active preset slot.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_preset(&mut self) -> Result<Word> {
        self.read_one(Register::PRESET).await
    }
    /// Current range (RD6012P only: `0` = 6A, `1` = 12A).
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_i_range(&mut self) -> Result<Word> {
        self.read_one(Register::I_RANGE).await
    }

    /// Whether battery mode is active.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn is_bat_mode(&mut self) -> Result<bool> {
        Ok(self.read_one(Register::BAT_MODE).await? != 0)
    }

    /// Battery voltage in volts.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_v_bat(&mut self) -> Result<f32> {
        Ok(f32::from(self.read_one(Register::V_BAT).await?) / self.info.model.v_mul())
    }

    /// External temperature probe in °C; unconnected probes read `-128`.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_ext_c(&mut self) -> Result<i16> {
        Ok(temperature(self.read_pair(Register::EXT_C_S).await?))
    }

    /// External temperature probe in °F.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_ext_f(&mut self) -> Result<i16> {
        Ok(temperature(self.read_pair(Register::EXT_F_S).await?))
    }

    /// Amp-hour counter, registers 38/39 combined, divided by 1000.
    ///
    /// This is the Ah number on the display; the same value sits in
    /// [`Status::ah`] after [`Self::fetch_status`].
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_ah(&mut self) -> Result<f32> {
        let pair = self.read_pair(Register::AH_H).await?;

        Ok(per_mille(double_word(pair)))
    }

    /// Watt-hour counter, registers 40/41 combined, divided by 1000.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_wh(&mut self) -> Result<f32> {
        let pair = self.read_pair(Register::WH_H).await?;

        Ok(per_mille(double_word(pair)))
    }

    /// Real-time clock, registers 48-53.
    ///
    /// # Errors
    /// Will return `Err` if the model has no RTC or the Modbus read fails.
    pub async fn get_date_time(&mut self) -> Result<DateTime> {
        if !self.info.model.has_rtc() {
            return Err(Error::NoRtc {
                model: self.info.model,
            });
        }
        let words = self.read_words(Register::YEAR.address(), 6).await?;
        let words: [Word; 6] = words.as_slice().try_into().map_err(|_| Error::ShortBlock {
            block:    "date/time block",
            expected: 6,
            got:      words.len(),
        })?;

        Ok(DateTime::from_words(words))
    }

    /// Option: setpoints are accepted while the output is on.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn is_take_ok(&mut self) -> Result<bool> {
        Ok(self.read_one(Register::OPT_TAKE_OK).await? != 0)
    }

    /// Option: setpoints are recalled when the output turns off.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn is_take_out(&mut self) -> Result<bool> {
        Ok(self.read_one(Register::OPT_TAKE_OUT).await? != 0)
    }

    /// Option: the output state is restored on power-on.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn is_boot_pow(&mut self) -> Result<bool> {
        Ok(self.read_one(Register::OPT_BOOT_POW).await? != 0)
    }

    /// Option: buzzer enabled.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn is_buzz(&mut self) -> Result<bool> {
        Ok(self.read_one(Register::OPT_BUZZ).await? != 0)
    }

    /// Option: boot logo enabled.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn is_logo(&mut self) -> Result<bool> {
        Ok(self.read_one(Register::OPT_LOGO).await? != 0)
    }

    /// Option: display language index.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_lang(&mut self) -> Result<Word> {
        self.read_one(Register::OPT_LANG).await
    }

    /// Option: backlight level.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn get_light(&mut self) -> Result<Word> {
        self.read_one(Register::OPT_LIGHT).await
    }

    /// Contents of a preset/memory slot `0..=9` (registers 80-119).
    ///
    /// # Errors
    /// Will return `Err` if the slot is out of range or the read fails.
    pub async fn get_preset_slot(&mut self, slot: u8) -> Result<Preset> {
        if slot >= PRESET_SLOTS {
            return Err(Error::InvalidSlot {
                slot: u16::from(slot),
                max:  PRESET_SLOTS - 1,
            });
        }
        let address = Register::M0_V.address() + u16::from(slot) * 4;
        let words = self.read_words(address, 4).await?;
        let words: [Word; 4] = words.as_slice().try_into().map_err(|_| Error::ShortBlock {
            block:    "preset block",
            expected: 4,
            got:      words.len(),
        })?;

        Ok(Preset::from_words(words, self.info.model))
    }

    /* Setters */

    /// Set the output voltage setpoint in volts.
    ///
    /// Scales using the model from the last [`Self::fetch_info`]; the cached
    /// [`Info::v_set`] is updated on success.
    ///
    /// # Errors
    /// Will return `Err` if the value is out of range or the write fails.
    pub async fn set_v_set(&mut self, volts: f32) -> Result<()> {
        let model = self.info.model;
        check_limit("voltage", volts, model.v_max(), model)?;
        let word = scaled_word(volts, model.v_mul())?;
        self.write_one(Register::V_SET, word).await?;
        self.info.v_set = volts;

        Ok(())
    }

    /// Set the output current setpoint in amps.
    ///
    /// Scales using the model (and current range on the RD6012P) from the last
    /// [`Self::fetch_info`]; the cached [`Info::i_set`] is updated on success.
    ///
    /// # Errors
    /// Will return `Err` if the value is out of range or the write fails.
    pub async fn set_i_set(&mut self, amps: f32) -> Result<()> {
        let model = self.info.model;
        check_limit("current", amps, model.i_max(), model)?;
        let word = scaled_word(amps, model.i_mul(self.info.i_range))?;
        self.write_one(Register::I_SET, word).await?;
        self.info.i_set = amps;

        Ok(())
    }

    /// Enable or disable the output.
    ///
    /// # Errors
    /// Will return `Err` if the write fails.
    pub async fn set_output(&mut self, on: bool) -> Result<()> {
        self.write_one(Register::OUTPUT, flag_word(on)).await?;
        self.info.output = on;

        Ok(())
    }

    /// Recall a preset slot, `0..=9`.
    ///
    /// # Errors
    /// Will return `Err` if the slot is out of range or the write fails.
    pub async fn set_preset(&mut self, slot: Word) -> Result<()> {
        if slot >= u16::from(PRESET_SLOTS) {
            return Err(Error::InvalidSlot {
                slot,
                max: PRESET_SLOTS - 1,
            });
        }
        self.write_one(Register::PRESET, slot).await?;
        self.info.preset = slot;

        Ok(())
    }

    /// Write the contents of preset/memory slot `0..=9` (registers 80-119).
    ///
    /// This stores the preset; recalling it is [`Self::set_preset`]. Scales
    /// using the model from the last [`Self::fetch_info`].
    ///
    /// # Errors
    /// Will return `Err` if the slot is out of range, a value does not fit its
    /// scale or the write fails.
    pub async fn set_preset_slot(&mut self, slot: u8, preset: &Preset) -> Result<()> {
        if slot >= PRESET_SLOTS {
            return Err(Error::InvalidSlot {
                slot: u16::from(slot),
                max:  PRESET_SLOTS - 1,
            });
        }
        let address = Register::M0_V.address() + u16::from(slot) * 4;
        let words = preset.to_words(self.info.model)?;

        self.write_words(address, &words).await
    }

    /// Set the real-time clock.
    ///
    /// # Errors
    /// Will return `Err` if the model has no RTC or the write fails.
    pub async fn set_date_time(&mut self, dt: &DateTime) -> Result<()> {
        if !self.info.model.has_rtc() {
            return Err(Error::NoRtc {
                model: self.info.model,
            });
        }
        self.write_words(Register::YEAR.address(), &dt.to_words())
            .await
    }

    /// Option: accept setpoints while the output is on.
    ///
    /// # Errors
    /// Will return `Err` if the write fails.
    pub async fn set_take_ok(&mut self, on: bool) -> Result<()> {
        self.write_one(Register::OPT_TAKE_OK, flag_word(on)).await
    }

    /// Option: recall setpoints when the output turns off.
    ///
    /// # Errors
    /// Will return `Err` if the write fails.
    pub async fn set_take_out(&mut self, on: bool) -> Result<()> {
        self.write_one(Register::OPT_TAKE_OUT, flag_word(on)).await
    }

    /// Option: restore the output state on power-on.
    ///
    /// # Errors
    /// Will return `Err` if the write fails.
    pub async fn set_boot_pow(&mut self, on: bool) -> Result<()> {
        self.write_one(Register::OPT_BOOT_POW, flag_word(on)).await
    }

    /// Option: buzzer.
    ///
    /// # Errors
    /// Will return `Err` if the write fails.
    pub async fn set_buzz(&mut self, on: bool) -> Result<()> {
        self.write_one(Register::OPT_BUZZ, flag_word(on)).await
    }

    /// Option: boot logo.
    ///
    /// # Errors
    /// Will return `Err` if the write fails.
    pub async fn set_logo(&mut self, on: bool) -> Result<()> {
        self.write_one(Register::OPT_LOGO, flag_word(on)).await
    }

    /// Option: display language index.
    ///
    /// # Errors
    /// Will return `Err` if the write fails.
    pub async fn set_lang(&mut self, lang: Word) -> Result<()> {
        self.write_one(Register::OPT_LANG, lang).await
    }

    /// Option: backlight level.
    ///
    /// # Errors
    /// Will return `Err` if the write fails.
    pub async fn set_light(&mut self, level: Word) -> Result<()> {
        self.write_one(Register::OPT_LIGHT, level).await
    }

    /* Device control */

    /// Reboot the unit into bootloader (flash) mode.
    ///
    /// The device usually resets without answering, so I/O/timeout errors are
    /// treated as expected: verify the result with
    /// [`bootloader::Bootloader::detect`], or let
    /// [`bootloader::Bootloader::enter`] handle the whole handshake.
    ///
    /// # Errors
    /// Will return `Err` only for serial open/flush failures.
    pub async fn reboot_to_bootloader(&mut self) -> Result<()> {
        self.system_command(CMD_REBOOT).await
    }

    /// Write a system command, tolerating the missing reply.
    ///
    /// The unit usually resets without answering, so a timeout counts as
    /// success; a Modbus exception or transport error in the answer is unusual
    /// but not fatal (the reboot may still have happened), so it is surfaced
    /// for the caller to decide about.
    pub(crate) async fn system_command(&mut self, command: Word) -> Result<()> {
        let write = timeout(
            SYS_CMD_WAIT,
            self.ctx
                .write_single_register(Register::SYS_CMD.address(), command),
        );
        match write.await {
            // A clean `06` echo is fine, and so is no reply at all.
            Ok(Ok(Ok(()))) | Err(_) => Ok(()),
            Ok(Ok(Err(exc))) => {
                Err::<(), Error>(exc.into()).ctx("device answered the system command")
            }
            Ok(Err(err)) => Err::<(), Error>(err.into()).ctx("device answered the system command"),
        }
    }

    /* Low-level wrappers */

    /// Read `quantity` holding registers starting at `address`.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails, the unit stays silent for
    /// longer than [`Self::timeout`], or the response is malformed.
    pub async fn read_words(&mut self, address: Address, quantity: Quantity) -> Result<Words> {
        let wait = self.request_timeout;
        let reply = guarded(
            wait,
            format!("reading {quantity} register(s) from {address}"),
            self.ctx.read_holding_registers(address, quantity),
        )
        .await?;

        Ok(reply??)
    }

    /// Read one holding register.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails.
    pub async fn read_one(&mut self, register: Register) -> Result<Word> {
        let mut words = self.read_words(register.address(), 1).await?;

        words.pop().ok_or(Error::ShortBlock {
            block:    register.name(),
            expected: 1,
            got:      words.len(),
        })
    }

    /// Read two consecutive holding registers, `[high, low]`.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus read fails or returns fewer than two
    /// registers.
    pub async fn read_pair(&mut self, register: Register) -> Result<WordPair> {
        let words = self.read_words(register.address(), 2).await?;

        words.as_slice().try_into().map_err(|_| Error::ShortBlock {
            block:    register.name(),
            expected: 2,
            got:      words.len(),
        })
    }

    /// Write one holding register.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus write fails or the unit does not confirm
    /// within [`Self::timeout`].
    pub async fn write_one(&mut self, register: Register, word: Word) -> Result<()> {
        let wait = self.request_timeout;
        let reply = guarded(
            wait,
            format!("writing {} ({})", register.name(), register.address()),
            self.ctx.write_single_register(register.address(), word),
        )
        .await?;

        Ok(reply??)
    }

    /// Write consecutive holding registers starting at `address`.
    ///
    /// # Errors
    /// Will return `Err` if the Modbus write fails or the unit does not confirm
    /// within [`Self::timeout`].
    pub async fn write_words(&mut self, address: Address, words: &[Word]) -> Result<()> {
        let wait = self.request_timeout;
        let reply = guarded(
            wait,
            format!("writing {} register(s) from {address}", words.len()),
            self.ctx.write_multiple_registers(address, words),
        )
        .await?;

        Ok(reply??)
    }
}

fn retry_plan(cfg: &LinkConfig) -> (usize, Duration) {
    cfg.retry.map_or((1, Duration::ZERO), |retry| {
        (retry.attempts.max(1), retry.delay)
    })
}

/// Await a Modbus request, turning an expired deadline into [`Error::Timeout`].
///
/// `tokio_modbus`'s async client has no response timeout of its own, so with no
/// device on the serial line the request would wait forever.
async fn guarded<T>(wait: Duration, op: String, request: impl Future<Output = T>) -> Result<T> {
    timeout(wait, request)
        .await
        .map_err(|_| Error::Timeout { op })
}

/// Rejects a setpoint above the model's maximum accepted output.
///
/// Unknown models carry no rating (`0.0`), which means "no limit recorded"
/// rather than "nothing may be written". The unit clamps what it accepts; this
/// only catches plain mistakes such as a misplaced decimal point.
fn check_limit(what: &'static str, value: f32, max: f32, model: Model) -> Result<()> {
    if max != 0.0 && value > max {
        return Err(Error::OutOfRange {
            what,
            value,
            max,
            model,
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setpoints_are_checked_against_the_rated_output() {
        assert!(check_limit("voltage", 61.0, Model::RD6018.v_max(), Model::RD6018).is_ok());
        assert!(check_limit("voltage", 61.1, Model::RD6018.v_max(), Model::RD6018).is_err());
        assert!(check_limit("current", 6.0, Model::RD6006.i_max(), Model::RD6006).is_ok());
        assert!(check_limit("current", 6.1, Model::RD6006.i_max(), Model::RD6006).is_err());
        assert!(check_limit("current", 12.1, Model::RD6012P.i_max(), Model::RD6012P).is_ok());
        assert!(check_limit("current", 12.2, Model::RD6012P.i_max(), Model::RD6012P).is_err());
        // an unidentified unit reports no rating, so nothing is rejected
        assert!(check_limit("current", 99.0, Model::Unknown.i_max(), Model::Unknown).is_ok());
    }

    #[test]
    fn scaled_word_rounds_and_validates() {
        assert_eq!(scaled_word(4.20, 100.0).unwrap(), 420);
        assert_eq!(scaled_word(0.69, 1_000.0).unwrap(), 690);
        assert_eq!(scaled_word(0.456_7, 1_000.0).unwrap(), 457);
        assert!(scaled_word(-1.0, 100.0).is_err());
        assert!(scaled_word(f32::NAN, 100.0).is_err());
        assert!(scaled_word(700.0, 100.0).is_err());
    }
}
