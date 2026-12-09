use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context as _, Result};
use clap::{Parser, Subcommand};
use ruiden::{bootloader::Bootloader, register::Register, LinkConfig, Retry, Ruiden};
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

/// Tells the user on stderr that we are waiting for the unit to show up.
fn announce(link: &LinkConfig) {
    if let Some(retry) = link.retry {
        eprintln!(
            "looking for a device on {} ({} attempt(s), {:#?} apart)",
            link.port, retry.attempts, retry.delay,
        );
    }
}

/// Opens the port and identifies the unit, retrying while nothing answers.
///
/// Each attempt re-opens the port, so a unit that appears (or finishes booting)
/// between attempts is picked up, and a reply that arrives after a timeout
/// cannot be mistaken for the next attempt's answer.
async fn connect(link: &LinkConfig) -> Result<Ruiden> {
    announce(link);
    Ok(Ruiden::connect(link).await?)
}

/// Opens the port without talking to the device (see [`dump`]), retrying while
/// the device node is not there yet.
async fn open(link: &LinkConfig) -> Result<Ruiden> {
    announce(link);
    Ok(Ruiden::open(link).await?)
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print device identification and live measurements
    Info,
    /// Print every Modbus register the crate knows about
    Dump,
    /// Stream measurements until interrupted
    Watch {
        /// Milliseconds between polls
        #[arg(long, default_value_t = 1_000, value_name = "MS")]
        interval: u64,
        /// Poll this many times, then exit (default: keep going)
        #[arg(long, value_name = "N")]
        count:    Option<u64>,
        /// Print one JSON object per poll instead of text
        #[arg(long)]
        json:     bool,
    },
    /// Print the `UniSoft` custom firmware's extra registers (needs the
    /// `unisoft` feature)
    #[cfg(feature = "unisoft")]
    Unisoft,
    /// Configure setpoints and options
    Set(SetOptions),
    /// Reboot the unit into bootloader mode and optionally flash firmware
    Flash {
        /// Firmware image; when omitted only reboot and print device info
        firmware: Option<PathBuf>,
    },
}

#[derive(Debug, clap::Args)]
struct SetOptions {
    /// Voltage setpoint in volts
    #[arg(long)]
    v_set:       Option<f32>,
    /// Current setpoint in amps
    #[arg(long)]
    i_set:       Option<f32>,
    /// Turn the output on or off
    #[arg(long, value_parser = ["on", "off"])]
    output:      Option<String>,
    /// Recall a preset slot (0-9)
    #[arg(long)]
    preset:      Option<u16>,
    /// Store the current setpoints into a preset slot (0-9), keeping its
    /// protection limits
    #[arg(long)]
    save_preset: Option<u8>,
    /// Lock or unlock the keypad
    #[arg(long, value_parser = ["on", "off"])]
    lock:        Option<String>,
    /// Accept setpoints while the output is on
    #[arg(long, value_parser = ["on", "off"])]
    take_ok:     Option<String>,
    /// Recall setpoints when the output turns off
    #[arg(long, value_parser = ["on", "off"])]
    take_out:    Option<String>,
    /// Restore the output state on power-on
    #[arg(long, value_parser = ["on", "off"])]
    boot_pow:    Option<String>,
    /// Buzzer
    #[arg(long, value_parser = ["on", "off"])]
    buzz:        Option<String>,
    /// Boot logo
    #[arg(long, value_parser = ["on", "off"])]
    logo:        Option<String>,
    /// Backlight level
    #[arg(long)]
    light:       Option<u16>,
    /// Display language index
    #[arg(long)]
    lang:        Option<u16>,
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
    let mut link = LinkConfig::new(port, baud_rate, slave_id).with_timeout(timeout);
    if retry.attempts > 1 {
        link = link.with_retry(retry);
    }

    match command {
        Command::Info => info(&link).await?,
        Command::Dump => dump(&link).await?,
        Command::Watch {
            interval,
            count,
            json,
        } => watch(&link, interval, count, json).await?,
        #[cfg(feature = "unisoft")]
        Command::Unisoft => unisoft(&link).await?,
        Command::Set(opts) => set(&link, opts).await?,
        Command::Flash { firmware } => {
            flash(&link, firmware.as_deref()).await?;
        }
    }

    Ok(())
}

async fn info(link: &LinkConfig) -> Result<()> {
    let mut psu = connect(link).await?;
    psu.update().await?;

    let datetime = if psu.info.model.has_rtc() {
        psu.get_date_time().await?.to_string()
    } else {
        "n/a".to_owned()
    };

    println!("Model   : {} ({})", psu.info.model, psu.info.id);
    println!(
        "LIMITS  : {} V / {} A / {} W",
        psu.info.model.v_max(),
        psu.info.model.i_max(psu.info.i_range),
        psu.info.model.p_max(psu.info.i_range),
    );
    println!("SN      : {}", psu.info.sn);
    println!("FW      : {}.{}", psu.info.fw / 100, psu.info.fw % 100);
    println!("INT_C   : {} C", psu.info.int_c);
    println!("INT_F   : {} F", psu.info.int_f);
    println!("V_SET   : {}", psu.info.v_set);
    println!("I_SET   : {}", psu.info.i_set);
    println!("V_OUT   : {}", psu.info.v_out);
    println!("I_OUT   : {}", psu.info.i_out);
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
    let options = psu.fetch_options().await?;
    println!("TAKE_OK : {}", options.take_ok);
    println!("TAKE_OUT: {}", options.take_out);
    println!("BOOT_POW: {}", options.boot_pow);
    println!("BUZZ    : {}", options.buzz);
    println!("LOGO    : {}", options.logo);
    println!("LANG    : {}", options.lang);
    println!("LIGHT   : {}", options.light);

    Ok(())
}

async fn dump(link: &LinkConfig) -> Result<()> {
    let mut psu = open(link).await?;

    let stock: Vec<(u16, &str)> = Register::ALL
        .iter()
        .map(|register| (register.address(), register.name()))
        .collect();
    dump_table(&mut psu, &stock).await?;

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
        let custom: Vec<(u16, &str)> = Custom::ALL
            .iter()
            .map(|register| (register.address(), register.name()))
            .filter(|(address, _)| *address >= Custom::MAGIC.address())
            .collect();
        dump_table(&mut psu, &custom).await?;
    }

    Ok(())
}

/// Dumps a sorted `(address, name)` table with one bulk read per contiguous
/// block; a block the unit rejects is retried one register at a time. A unit
/// that stops answering aborts the whole dump.
async fn dump_table(psu: &mut Ruiden, table: &[(u16, &'static str)]) -> Result<()> {
    let width = table.iter().map(|(_, name)| name.len()).max().unwrap_or(0);

    for (start, end) in contiguous_blocks(table.iter().map(|(address, _)| *address)) {
        match psu.read_words(start, end - start + 1).await {
            Ok(words) => {
                for (address, word) in (start..=end).zip(words) {
                    let name = label(table, address);
                    println!("{name:>width$} {address:03}: {word}");
                }
            }
            // A timeout means the unit is not answering at all: continuing
            // would repeat the same wait for every remaining register, and a
            // reply that arrives late could be taken for the next register's.
            Err(err) if err.is_timeout() => {
                println!("block {start:03}-{end:03}: ERROR ({err})");
                return Err(err).context("dump aborted: the unit is not answering");
            }
            Err(err) => {
                println!("block {start:03}-{end:03}: ERROR ({err}), retrying individually");
                for address in start..=end {
                    let name = label(table, address);
                    match psu.read_words(address, 1).await {
                        Ok(words) => println!("{name:>width$} {address:03}: {}", words[0]),
                        Err(err) => {
                            println!("{name:>width$} {address:03}: ERROR ({err})");
                            if err.is_timeout() {
                                return Err(err).context("dump aborted: the unit is not answering");
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(())
}

fn label(table: &[(u16, &'static str)], address: u16) -> &'static str {
    table
        .iter()
        .find(|(at, _)| *at == address)
        .map_or("", |(_, name)| name)
}

fn contiguous_blocks(addresses: impl Iterator<Item = u16>) -> Vec<(u16, u16)> {
    let mut blocks: Vec<(u16, u16)> = Vec::new();

    for address in addresses {
        match blocks.last_mut() {
            Some(block) if address == block.1 + 1 => block.1 = address,
            _ => blocks.push((address, address)),
        }
    }

    blocks
}

async fn watch(link: &LinkConfig, interval: u64, count: Option<u64>, json: bool) -> Result<()> {
    let mut psu = connect(link).await?;
    let interval = Duration::from_millis(interval);
    let polls = count.unwrap_or(u64::MAX);

    for poll in 0..polls {
        if poll > 0 {
            sleep(interval).await;
        }
        psu.update().await?;
        if json {
            println!(
                "{}",
                serde_json::json!({"info": &psu.info, "status": &psu.status})
            );
        } else {
            println!(
                "{:>8.3} V  {:>7.3} A  {:>8.1} W  {:>2} {}",
                psu.info.v_out,
                psu.info.i_out,
                psu.info.p_out,
                psu.info.cv_cc,
                if psu.info.output { "ON" } else { "OFF" },
            );
        }
    }

    Ok(())
}

/// The extra state only the `UniSoft` firmware exposes.
#[cfg(feature = "unisoft")]
async fn unisoft(link: &LinkConfig) -> Result<()> {
    let mut psu = connect(link).await?;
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

async fn set(link: &LinkConfig, opts: SetOptions) -> Result<()> {
    let on = |value: &str| value == "on";

    let mut psu = connect(link).await?;

    if let Some(v_set) = opts.v_set {
        psu.set_v_set(v_set).await?;
    }
    if let Some(i_set) = opts.i_set {
        psu.set_i_set(i_set).await?;
    }
    if let Some(slot) = opts.save_preset {
        // Keep the slot's protection limits, store the live setpoints.
        let mut preset = psu.get_preset_slot(slot).await?;
        psu.fetch_info().await?;
        preset.v = psu.info.v_set;
        preset.i = psu.info.i_set;
        psu.set_preset_slot(slot, &preset).await?;
    }
    if let Some(preset) = opts.preset {
        psu.set_preset(preset).await?;
    }
    if let Some(output) = opts.output.as_deref() {
        psu.set_output(on(output)).await?;
    }
    if let Some(lock) = opts.lock.as_deref() {
        psu.set_keypad_locked(on(lock)).await?;
    }
    if let Some(take_ok) = opts.take_ok.as_deref() {
        psu.set_take_ok(on(take_ok)).await?;
    }
    if let Some(take_out) = opts.take_out.as_deref() {
        psu.set_take_out(on(take_out)).await?;
    }
    if let Some(boot_pow) = opts.boot_pow.as_deref() {
        psu.set_boot_pow(on(boot_pow)).await?;
    }
    if let Some(buzz) = opts.buzz.as_deref() {
        psu.set_buzz(on(buzz)).await?;
    }
    if let Some(logo) = opts.logo.as_deref() {
        psu.set_logo(on(logo)).await?;
    }
    if let Some(light) = opts.light {
        psu.set_light(light).await?;
    }
    if let Some(lang) = opts.lang {
        psu.set_lang(lang).await?;
    }

    // Re-read so the printed values are what the device actually holds.
    psu.fetch_info().await?;
    println!("V_SET : {} V", psu.info.v_set);
    println!("I_SET : {} A", psu.info.i_set);
    println!("OUTPUT: {}", psu.info.output);
    println!("PRESET: {}", psu.info.preset);

    Ok(())
}

async fn flash(link: &LinkConfig, firmware: Option<&Path>) -> Result<()> {
    let mut boot = Bootloader::enter(&link.port, link.baud_rate, link.slave_id).await?;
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
