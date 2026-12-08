use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context as _, Result};
use clap::{Parser, Subcommand};
use ruiden::{bootloader::Bootloader, register::Register, Retry, Ruiden, TimeoutError};
use tokio::time::sleep;

#[derive(Debug, Parser)]
#[command(author, version, about = "Ruiden RD power supply Modbus tool")]
struct Args {
    /// Serial port
    #[arg(short, long, default_value = "/dev/ttyUSB0", global = true)]
    port: String,

    /// Serial baud rate
    #[arg(short, long, default_value_t = 115_200, global = true)]
    baud_rate: u32,

    /// Modbus slave ID
    #[arg(short, long, default_value_t = 1, global = true)]
    slave_id: u8,

    /// Milliseconds to wait for the device to answer before giving up
    #[arg(long, default_value_t = 1_000, value_name = "MS", global = true)]
    timeout: u64,

    /// Extra connect attempts while the unit is not answering (0 to fail at once)
    #[arg(long, default_value_t = 10, value_name = "N", global = true)]
    retries: usize,

    /// Milliseconds to wait between connect attempts
    #[arg(long, default_value_t = 500, value_name = "MS", global = true)]
    retry_delay: u64,

    #[command(subcommand)]
    command: Command,
}

/// Serial link options shared by every subcommand.
#[derive(Debug)]
struct Link<'a> {
    port:      &'a str,
    baud_rate: u32,
    slave_id:  u8,
    timeout:   Duration,
    retry:     Retry,
}

impl Link<'_> {
    /// Opens the port and identifies the unit, retrying while nothing answers.
    ///
    /// Each attempt re-opens the port, so a unit that appears (or finishes
    /// booting) between attempts is picked up, and a reply that arrives after a
    /// timeout cannot be mistaken for the next attempt's answer.
    async fn connect(&self) -> Result<Ruiden> {
        if self.retry.attempts < 2 {
            return Ruiden::connect_with_timeout(
                self.port,
                self.baud_rate,
                self.slave_id,
                self.timeout,
            )
            .await;
        }
        self.announce();

        Ruiden::connect_retrying(
            self.port,
            self.baud_rate,
            self.slave_id,
            self.timeout,
            self.retry,
        )
        .await
    }

    /// Opens the port without talking to the device (see [`dump`]), retrying
    /// while the device node is not there yet.
    async fn open(&self) -> Result<Ruiden> {
        let attempts = self.retry.attempts.max(1);
        if attempts > 1 {
            self.announce();
        }

        for attempt in 1..=attempts {
            match Ruiden::new(self.port, self.baud_rate, self.slave_id) {
                Ok(psu) => return Ok(psu.with_timeout(self.timeout)),
                Err(err) if attempt == attempts => return Err(err),
                Err(_) => sleep(self.retry.delay).await,
            }
        }

        unreachable!("the loop above returns on its last attempt")
    }

    /// Tells the user on stderr that we are waiting for the unit to show up.
    fn announce(&self) {
        eprintln!(
            "looking for a device on {} ({} attempt(s), {:#?} apart)",
            self.port, self.retry.attempts, self.retry.delay,
        );
    }
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print device identification and live measurements
    Info,
    /// Print every Modbus register the crate knows about
    Dump,
    /// Print the `UniSoft` custom firmware's extra registers (needs the
    /// `unisoft` feature)
    #[cfg(feature = "unisoft")]
    Unisoft,
    /// Configure setpoints and options
    Set {
        /// Voltage setpoint in volts
        #[arg(long)]
        v_set:  Option<f32>,
        /// Current setpoint in amps
        #[arg(long)]
        i_set:  Option<f32>,
        /// Turn the output on or off
        #[arg(long, value_parser = ["on", "off"])]
        output: Option<String>,
        /// Recall a preset slot (0-9)
        #[arg(long)]
        preset: Option<u16>,
    },
    /// Reboot the unit into bootloader mode and optionally flash firmware
    Flash {
        /// Firmware image; when omitted only reboot and print device info
        firmware: Option<PathBuf>,
    },
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let Args {
        port,
        baud_rate,
        slave_id,
        timeout,
        retries,
        retry_delay,
        command,
    } = Args::parse();
    let timeout = Duration::from_millis(timeout);
    let retry = Retry {
        // `--retries` counts the extra attempts on top of the first one.
        attempts: retries + 1,
        delay:    Duration::from_millis(retry_delay),
    };
    let link = Link {
        port: &port,
        baud_rate,
        slave_id,
        timeout,
        retry,
    };

    match command {
        Command::Info => info(&link).await?,
        Command::Dump => dump(&link).await?,
        #[cfg(feature = "unisoft")]
        Command::Unisoft => unisoft(&link).await?,
        Command::Set {
            v_set,
            i_set,
            output,
            preset,
        } => {
            set(&link, v_set, i_set, output, preset).await?;
        }
        Command::Flash { firmware } => {
            flash(&link, firmware.as_deref()).await?;
        }
    }

    Ok(())
}

async fn info(link: &Link<'_>) -> Result<()> {
    let mut psu = link.connect().await?;
    psu.update().await?;

    let datetime = if psu.info.model.has_rtc() {
        psu.get_date_time().await?.to_string()
    } else {
        "n/a".to_owned()
    };

    println!("Model   : {} ({})", psu.info.model, psu.info.id);
    println!("SN      : {}", psu.info.sn);
    println!("FW      : {}.{}", psu.info.fw / 100, psu.info.fw % 100);
    println!("INT_C   : {} C", psu.info.int_c);
    println!("INT_F   : {} F", psu.info.int_f);
    println!("V_SET   : {}", psu.info.v_set);
    println!("I_SET   : {}", psu.info.i_set);
    println!("V_OUT   : {}", psu.info.v_out);
    println!("I_OUT   : {}", psu.info.i_out);
    println!("AH_DISP : {}", psu.info.ah);
    println!("P_OUT   : {}", psu.info.p_out);
    println!("V_IN    : {}", psu.info.v_in);
    println!("KEYPAD  : {}", psu.info.keypad);
    println!("OVP_OCP : {}", psu.info.ovp_ocp);
    println!("CV_CC   : {}", psu.info.cv_cc);
    println!("OUTPUT  : {}", psu.info.output);
    println!("PRESET  : {}", psu.info.preset);
    println!("I_RANGE : {}", psu.info.i_range);
    println!("BAT_MODE: {}", psu.status.bat_mode);
    println!("V_BAT   : {}", psu.status.v_bat);
    println!("EXT_C   : {} C", psu.status.ext_c);
    println!("EXT_F   : {} F", psu.status.ext_f);
    println!("AH      : {}", psu.status.ah);
    println!("WH      : {}", psu.status.wh);
    println!("DATETIME: {datetime}");
    println!("TAKE_OK : {}", psu.is_take_ok().await?);
    println!("TAKE_OUT: {}", psu.is_take_out().await?);
    println!("BOOT_POW: {}", psu.is_boot_pow().await?);
    println!("BUZZ    : {}", psu.is_buzz().await?);
    println!("LOGO    : {}", psu.is_logo().await?);
    println!("LANG    : {}", psu.get_lang().await?);
    println!("LIGHT   : {}", psu.get_light().await?);

    Ok(())
}

async fn dump(link: &Link<'_>) -> Result<()> {
    let mut psu = link.open().await?;

    for address in 0..=255 {
        dump_register(
            &mut psu,
            address,
            Register::try_from(address).map_or("", Register::name),
        )
        .await?;
    }

    // The UniSoft firmware keeps its extra registers from 512 up; dumping them
    // too would stall for a timeout per register on stock firmware, so it only
    // happens when the crate was built with the `unisoft` feature.
    #[cfg(feature = "unisoft")]
    if psu.is_unisoft().await.unwrap_or(false) {
        use ruiden::unisoft::Register as Custom;

        // Three registers of that bank are write-only in effect: reading 563
        // clears the event flags and reading 524 resets the sample accumulators
        // behind 523/524. Dumping is a diagnostic act, so they are still read,
        // but the side effect is announced first.
        println!("note: reading 523/524 resets the averaging window, 563 clears the event flags");
        for address in Custom::MAGIC.address()..=Custom::M9_OPP_L.address() {
            dump_register(
                &mut psu,
                address,
                Custom::try_from(address).map_or("", Custom::name),
            )
            .await?;
        }
    }

    Ok(())
}

/// Reads and prints a single register; a silent unit aborts the whole dump.
async fn dump_register(psu: &mut Ruiden, address: u16, name: &str) -> Result<()> {
    match psu.read_words(address, 1).await {
        Ok(words) => println!("{name:>11} {address:03}: {}", words[0]),
        Err(err) => {
            println!("{name:>11} {address:03}: ERROR ({err})");
            // A timeout means the unit is not answering at all: continuing
            // would repeat the same wait for every remaining register, and a
            // reply that arrives late could be taken for the next register's.
            if err.downcast_ref::<TimeoutError>().is_some() {
                return Err(err).context("dump aborted: the unit is not answering");
            }
        }
    }

    Ok(())
}

/// The extra state only the `UniSoft` firmware exposes.
#[cfg(feature = "unisoft")]
async fn unisoft(link: &Link<'_>) -> Result<()> {
    let mut psu = link.connect().await?;
    anyhow::ensure!(
        psu.is_unisoft().await?,
        "the unit does not answer register 512, so it is not running the custom firmware"
    );

    let firmware = psu.unisoft_firmware().await?;
    println!("FW       : {firmware} (protocol {})", firmware.protocol);
    println!("DISPLAY  : {}", psu.unisoft_display_id().await?);

    let m = psu.unisoft_measurements().await?;
    println!("V_SET    : {} V", m.v_set);
    println!("I_SET    : {} A", m.i_set);
    println!("V_IN     : {} V", m.v_in);
    println!("V_OUT    : {} V", m.v_out);
    println!("I_OUT    : {} A", m.i_out);
    println!("P_OUT    : {} W", m.p_out);
    println!("V_OUT_AVG: {} V", m.v_out_avg);
    println!("I_OUT_AVG: {} A", m.i_out_avg);
    println!("INT_C    : {} C", m.int_c);
    println!("EXT_C    : {} C", m.ext_c);
    println!("V_BAT    : {} V", m.v_bat);
    println!("AH       : {} Ah", m.ah);
    println!("WH       : {} Wh", m.wh);
    println!("TIMER    : {} s", m.timer);
    println!("CHARGE_T : {} s", m.charge_time);
    println!("STATE    : {:?}", m.state);
    println!("CHARGE   : {:?}", m.charge);

    let limits = psu.unisoft_limits().await?;
    println!("OVP      : {} V", limits.ovp);
    println!("OCP      : {} A", limits.ocp);
    println!("OPP      : {} W", limits.opp);
    println!("ORP      : {} V", limits.orp);
    println!("UVP      : {} V", limits.uvp);
    println!("UCP      : {} A", limits.ucp);
    println!("UCPT     : {} s", limits.ucpt);

    let adc = psu.unisoft_adc().await?;
    println!("ADC_T    : {}/{}", adc.internal_temp, adc.battery_temp);
    println!("ADC_V    : {}/{}", adc.input_voltage, adc.battery_voltage);
    println!("ADC_OUT_V: {}", adc.output_voltage);
    println!("ADC_OUT_I: {}", adc.output_current);

    println!("BOOT     : {}", psu.unisoft_boot_state().await?);
    println!("LANGUAGE : {}", psu.unisoft_language().await?);
    println!("BAUD     : {}", psu.unisoft_baudrate().await?.to_bps());
    println!("USB_BAUD : {}", psu.unisoft_usb_baudrate().await?.to_bps());
    println!("GRAPH    : {:?}", psu.unisoft_graph_window().await?);
    println!("LOCKS    : {:?}", psu.unisoft_locks().await?);
    println!("PRESET0  : {:?}", psu.unisoft_preset(0).await?);
    println!("HOME     : {:?}", psu.unisoft_home_settings().await?);
    println!("CHARGE_S : {:?}", psu.unisoft_charge_settings().await?);
    println!("SETTINGS : {:?}", psu.unisoft_settings().await?);
    println!("QUICK    : {:?}", psu.unisoft_quick_settings().await?);
    println!("BUZZER   : {:?}", psu.unisoft_buzzer_settings().await?);
    println!("SESSION  : {:?}", psu.unisoft_session_settings().await?);
    // Reading the event flags clears them, so this is reported last.
    println!("EVENTS   : {:?}", psu.unisoft_events().await?);

    Ok(())
}

async fn set(
    link: &Link<'_>,
    v_set: Option<f32>,
    i_set: Option<f32>,
    output: Option<String>,
    preset: Option<u16>,
) -> Result<()> {
    let mut psu = link.connect().await?;

    if let Some(v_set) = v_set {
        psu.set_v_set(v_set).await?;
    }
    if let Some(i_set) = i_set {
        psu.set_i_set(i_set).await?;
    }
    if let Some(preset) = preset {
        psu.set_preset(preset).await?;
    }
    if let Some(output) = output.as_deref() {
        psu.set_output(output == "on").await?;
    }

    // Re-read so the printed values are what the device actually holds.
    psu.fetch_info().await?;
    println!("V_SET : {} V", psu.info.v_set);
    println!("I_SET : {} A", psu.info.i_set);
    println!("OUTPUT: {}", psu.info.output);
    println!("PRESET: {}", psu.info.preset);

    Ok(())
}

async fn flash(link: &Link<'_>, firmware: Option<&Path>) -> Result<()> {
    let mut boot = Bootloader::enter(link.port, link.baud_rate, link.slave_id).await?;
    let info = boot.info().await?;

    println!("Model   : {} ({})", info.model(), info.id);
    println!("FW      : {}.{}", info.fw / 100, info.fw % 100);
    println!("SN      : {}", info.sn);

    let Some(firmware) = firmware else {
        println!("Device is in bootloader mode; no firmware given, not flashing.");
        return Ok(());
    };

    let image = std::fs::read(firmware)?;
    println!("Flashing {} bytes...", image.len());
    boot.flash(&image, |_| print!(".")).await?;
    println!(" done.");

    Ok(())
}
