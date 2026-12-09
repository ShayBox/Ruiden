//! The crate-wide [`enum@Error`] and [`Result`] types.

use std::io;

use thiserror::Error;
use tokio_modbus::{Error as ModbusError, ExceptionCode};

use crate::model::Model;

/// The result type used by every fallible call in this crate.
pub type Result<T> = std::result::Result<T, Error>;

/// Anything that can go wrong talking to a Ruiden unit.
#[derive(Debug, Error)]
pub enum Error {
    /// The unit did not answer within the configured timeout.
    ///
    /// The late reply may still be sitting in the port buffer, so re-open the
    /// port before talking to the unit again.
    #[error("{op}: device did not answer in time")]
    Timeout {
        /// The request that gave up, e.g. `"reading 21 register(s) from 0"`.
        op: String,
    },

    /// The unit answered with a Modbus exception.
    #[error(transparent)]
    Exception(#[from] ExceptionCode),

    /// A Modbus protocol or transport failure.
    #[error(transparent)]
    Modbus(#[from] ModbusError),

    /// A serial port failure, such as opening the device node.
    #[error(transparent)]
    Serial(#[from] io::Error),

    /// Another failure with extra context attached.
    #[error("{context}: {source}")]
    Context {
        context: String,
        #[source]
        source:  Box<Self>,
    },

    /// A read came back shorter than the requested register block.
    #[error("short read for {block}: expected {expected} word(s), got {got}")]
    ShortBlock {
        block:    &'static str,
        expected: usize,
        got:      usize,
    },

    /// A setpoint is above the model's rated output.
    #[error("{value} {what} exceeds the rated {max} {what} of {model}")]
    OutOfRange {
        what:  &'static str,
        value: f32,
        max:   f32,
        model: Model,
    },

    /// A setpoint is not a finite, non-negative number.
    #[error("value must be a non-negative finite number, got {value}")]
    InvalidValue { value: f32 },

    /// A scaled value does not fit into the register(s) that hold it.
    #[error("value {value} does not fit {bits}-bit register(s) at scale {scale}")]
    NotRepresentable { value: f32, scale: f32, bits: u8 },

    /// The model does not have a real-time clock.
    #[error("{model} has no real-time clock")]
    NoRtc { model: Model },

    /// A preset slot outside `0..=9`.
    #[error("preset slot {slot} out of range 0-{max}")]
    InvalidSlot { slot: u16, max: u8 },

    /// The bootloader did not answer at all.
    #[error("no response from bootloader")]
    NoBootloaderReply,

    /// The bootloader answered something unrecognised.
    #[error("invalid bootloader response: {response:02x?}")]
    BadBootloaderReply { response: Vec<u8> },

    /// The unit did not show up in bootloader mode.
    #[error("unit did not enter bootloader mode")]
    NotInBootloader,

    /// The bootloader refused the `upfirm` flash command.
    #[error("failed to enter flash mode: {response:02x?}")]
    FlashRejected { response: Vec<u8> },

    /// A firmware chunk was acknowledged with something other than `OK`.
    #[error("flash failed at chunk {chunk}: bad ack {ack:02x?}")]
    FlashBadAck { chunk: usize, ack: [u8; 2] },

    /// A firmware chunk went unacknowledged.
    #[error("no acknowledgement for chunk {chunk}")]
    FlashNoAck { chunk: usize },
}

impl Error {
    /// Whether this error is (or wraps) a [`Self::Timeout`].
    #[must_use]
    pub fn is_timeout(&self) -> bool {
        match self {
            Self::Timeout { .. } => true,
            Self::Context { source, .. } => source.is_timeout(),
            _ => false,
        }
    }

    /// Whether this error is (or wraps) a [`Self::Exception`].
    #[must_use]
    pub fn is_exception(&self) -> bool {
        match self {
            Self::Exception(_) => true,
            Self::Context { source, .. } => source.is_exception(),
            _ => false,
        }
    }
}

impl From<tokio_serial::Error> for Error {
    fn from(err: tokio_serial::Error) -> Self {
        Self::Serial(err.into())
    }
}

pub(crate) trait Ctx<T> {
    /// Attaches a human-readable context to any error convertible to [`Error`].
    fn ctx(self, context: impl Into<String>) -> Result<T>;
}

impl<T, E: Into<Error>> Ctx<T> for std::result::Result<T, E> {
    fn ctx(self, context: impl Into<String>) -> Result<T> {
        self.map_err(|err| Error::Context {
            context: context.into(),
            source:  Box::new(err.into()),
        })
    }
}
