# Ruiden

A Rust library and command-line tool for [Ruiden RD-series bench power
supplies](https://riden.ruidenbdc.com/), speaking Modbus RTU over a serial (USB/RS-485) link.

## Features

- **Model auto-detection** — device ID and per-model scale factors are read
  from the unit; physical values come back already typed as volts, amps and
  watts.
- **Async Modbus client** built on [`tokio-modbus`](https://crates.io/crates/tokio-modbus),
  with bulk block reads so polling the full state costs a handful of transactions, not dozens.
- **Correct decoding** — signed temperatures (sign-flag registers), 32-bit
  Ah/Wh counters, enum-typed status (CV/CC, OVP/OCP, presets).
- **Full control API** — setpoints, output enable, preset recall and preset
  slot read/write, real-time clock, device options.
- **Firmware updating** — the stock bootloader protocol (detect, reboot,
  identify, chunked upload) is implemented directly, no vendor tools required.
- **Optional `UniSoft` custom-firmware support** — behind the `unisoft` cargo
  feature: the extra Modbus registers from 512 up (full state word, protection
  limits, ADC values, event flags, settings blocks, extended presets). See
  [Custom firmware](#custom-firmware-unisoft).

## Supported devices

| Model   | Device ID   | Voltage | Current        | Power | Rated max                 |
|---------|-------------|---------|----------------|-------|---------------------------|
| RD6006  | 60060–60064 | ÷100    | ÷1000          | ÷100  | 60 V / 6 A / 360 W        |
| RD6006P | 60065       | ÷1000   | ÷10000         | ÷1000 | 60 V / 6 A / 360 W        |
| RK6006  | 60066       | ÷100    | ÷1000          | ÷100  | 60 V / 6 A / 360 W        |
| RD6012  | 60120–60124 | ÷100    | ÷100           | ÷100  | 60 V / 12 A / 720 W       |
| RD6012P | 60125–60129 | ÷1000   | ÷10000 / ÷1000 | ÷1000 | 60 V / 6–12 A / 360–720 W |
| RD6018  | 60180–60184 | ÷100    | ÷100           | ÷100  | 60 V / 18 A / 1080 W      |
| RD6018P | 60185–60189 | ÷1000   | ÷1000          | ÷1000 | 60 V / 18 A / 1080 W      |
| RD6024  | 60240–60249 | ÷100    | ÷100           | ÷100  | 60 V / 24 A / 1440 W      |
| RD6030  | 60300–60309 | ÷100    | ÷100           | ÷100  | 60 V / 30 A / 1800 W      |

## Installation

As a library (library-only by default — the CLI dependencies are opt-in):

```toml
[dependencies]
ruiden = { git = "https://github.com/ShayBox/Ruiden" }

# optional: the UniSoft custom-firmware registers (see below)
# ruiden = { git = "https://github.com/ShayBox/Ruiden", features = ["unisoft"] }

# optional: serde derives on Info/Status/Options and friends
# ruiden = { git = "https://github.com/ShayBox/Ruiden", features = ["serde"] }
```

As a CLI (the binary requires the `cli` feature):

```console
$ cargo install --git https://github.com/ShayBox/Ruiden --features cli
$ cargo install --git https://github.com/ShayBox/Ruiden --features cli,unisoft  # with the custom-firmware commands
```

## Usage

### Library

```rust
use ruiden::{LinkConfig, Result, Ruiden};

#[tokio::main]
async fn main() -> Result<()> {
    // Opens the port and identifies the unit.
    let mut psu = Ruiden::connect(&LinkConfig::new("/dev/ttyUSB0", 115_200, 1)).await?;
    println!("Found {}", psu.info.model);

    // Refresh every measurement in two bulk reads.
    psu.update().await?;
    println!("{:.2} V / {:.3} A", psu.info.v_out, psu.info.i_out);

    // Setpoints are scaled using the detected model.
    psu.set_v_set(4.20).await?;
    psu.set_i_set(0.69).await?;
    psu.set_output(true).await?;
    Ok(())
}
```

Prefer the block fetchers (`fetch_info`, `fetch_status`, `fetch_options`,
`update`) over the single-register getters when polling; each getter is its own
Modbus transaction. Full API documentation lives in the crate docs (`cargo doc --open`).

Every request is bounded by `DEFAULT_REQUEST_TIMEOUT` (1 s), so a dead serial
line yields `Error::Timeout` rather than a call that never returns:

```rust
use std::time::Duration;
use ruiden::{LinkConfig, Ruiden};

let mut psu = Ruiden::connect(
    &LinkConfig::new("/dev/ttyUSB0", 115_200, 1).with_timeout(Duration::from_secs(3)),
).await?;
// …or keep the default and tune an existing handle:
psu = psu.with_timeout(Duration::from_millis(500));

if let Err(err) = psu.update().await {
    if err.is_timeout() {
        // no answer on the wire — nothing is listening (or wrong baud/slave ID)
    }
}
```

To attach to a unit that is not reachable yet, let the handshake retry. Each
attempt re-opens the port, so a late reply cannot be mistaken for the next
attempt's answer:

```rust
use std::time::Duration;
use ruiden::{LinkConfig, Retry, Ruiden};

let psu = Ruiden::connect(
    &LinkConfig::new("/dev/ttyUSB0", 115_200, 1)
        .with_timeout(Duration::from_millis(500))
        .with_retry(Retry { attempts: 20, delay: Duration::from_millis(1_000) }),  // ~29 s window
).await?;
```

`Ruiden::open(&link)` skips the identification read; use it for raw register
access, then `fetch_info` before the scaled setters. `Ruiden::attach(ctx)`
wraps an existing `tokio-modbus` context for non-serial transports.

### CLI

The binary is behind the `cli` feature (`cargo install --features cli`,
`cargo run --features cli -- …`).

```console
$ ruiden info                          # identification + live measurements
$ ruiden watch --interval 250          # stream measurements until interrupted
$ ruiden watch --json --count 3600     # one JSON object per second
$ ruiden set --v-set 4.2 --i-set 0.69 --output on
$ ruiden set --lock on --save-preset 3 # lock the keypad, store the setpoints in M3
$ ruiden dump                          # every known register, with names
$ ruiden unisoft                       # custom-firmware registers (feature)
$ ruiden flash RD60181_V1.36.bin       # reboot to bootloader, then update
```

`set` also takes `--take-ok`, `--take-out`, `--boot-pow`, `--buzz`, `--logo`
(`on`/`off`), `--light <N>` and `--lang <N>`.

`dump` reads one bulk block per contiguous register range instead of one
request per register; a block the unit rejects is retried register by register.
Built with `--features unisoft`, it also walks the custom bank (512-979) when
the unit answers register 512 — note that this drains the event flags and
resets the device's averaging window, since both are read-on-read.

Common options apply to every subcommand: `--port` (default `/dev/ttyUSB0`),
`--baud-rate` (default `115200`), `--slave-id` (default `1`), `--timeout` (ms to
wait for one Modbus reply, default `1000`), `--retries` (extra connect attempts,
default `10`) and `--retry-delay` (ms between them, default `500`).

The unit does not have to be up when the command starts: every retry re-opens
the port, so a device node that appears late (adapter just plugged in) or a unit
that is still booting is picked up as soon as it answers. When it never answers
you get `no device answered after N attempt(s)` instead of a command that blocks
forever. Use `--retries 0` to fail at once, or raise the window to wait out a
cold boot:

```console
$ ruiden --retries 40 --retry-delay 1000 info   # keep trying for ~80 s
$ ruiden --retries 0 info                       # one shot, fail fast
```

The defaults (`--timeout 1000 --retries 10 --retry-delay 500`) allow about 16 s
for the unit to answer.

## Custom firmware (UniSoft)

The community *UniSoft* build of the RD60xx firmware (linked from the
ShayBox/Riden README) keeps the stock register map and adds a second bank, from
address 512 up, with state, settings and diagnostics the stock firmware does not
export. That support is opt-in:

```console
$ cargo build --features unisoft     # library: ruiden = { …, features = ["unisoft"] }
```

Nothing else changes — the stock API is identical with or without the feature,
so a binary built without it still talks to a unit running the custom firmware.

### What it adds

| Registers    | Content                                                                                                                                                                  |
|--------------|--------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| 512–515      | Magic value `0x1234`, protocol revision, build/revision of the firmware                                                                                                  |
| 516–537      | Read-only mirrors of setpoints and measurements, 32-bit power, averaged V/I, the full state word, charging status, signed temperatures, Ah/Wh/timer/charge-time counters |
| 538–545      | Configured protection limits: OVP, OCP, 32-bit OPP, ORP, UVP, UCP, UCPT                                                                                                  |
| 546–553      | Raw ADC values (temperatures, input, battery, output V/I)                                                                                                                |
| 563, 588     | Event flags (drain-on-read), display controller ID                                                                                                                       |
| 590–634      | Home settings: language, fonts, layout, 25 colours, style flags                                                                                                          |
| 640–652      | Charge settings: cut-off time/current/capacity, OTP, dV/dT delays                                                                                                        |
| 660–698      | Settings: backlight, max power, boot behaviour, LED, interface, baud rates, units                                                                                        |
| 700–709      | Quick settings: UVP/ORP/UCP thresholds, graph window, min input, max output                                                                                              |
| 720–728      | Buzzer settings, one flag per sound                                                                                                                                      |
| 740–745      | Session/timer settings (on and off times, mode)                                                                                                                          |
| 889, 890–893 | Save command register, extra calibration registers (read/write only)                                                                                                     |
| 920–979      | Preset slots M0–M9, extended with a 32-bit over-power limit                                                                                                              |

Register 79 (`CF_FLAG`) and the extra values of the stock registers — keypad
lock bits, `OPT_BOOT_POW = 2` (restore the previous output state) and the system
register's `0xCCCC` restart — are also part of the feature.

```rust
use ruiden::{LinkConfig, Result, Ruiden};
use ruiden::unisoft::{Language, Save};

#[tokio::main]
async fn main() -> Result<()> {
    let mut psu = Ruiden::connect(&LinkConfig::new("/dev/ttyUSB0", 115_200, 1)).await?;

    // Stock firmware never answers 512, so this is how you detect the build.
    if !psu.is_unisoft().await? {
        println!("stock firmware");
        return Ok(());
    }
    println!("{} (protocol {})", psu.unisoft_firmware().await?, psu.info.fw);

    //   Measurements, state and counters in a single bulk read (516-537).
    let m = psu.unisoft_measurements().await?;
    println!("{:.2} W in {}, {:.1} °C", m.p_out, m.state.kind, m.int_c);

    //   Settings blocks decode into typed structs and can be written back.
    let mut home = psu.unisoft_home_settings().await?;
    home.language = Language::German;
    psu.set_unisoft_home_settings(&home).await?;   // writes 590-634, then saves

    //   The lower level stays available for anything without a helper.
    println!("ADC: {:?}", psu.unisoft_adc().await?);
    psu.write_unisoft(ruiden::unisoft::Register::HOME_IVSET_TIMEOUT, 30).await?;
    psu.save(Save::HomeSettings).await?;
    Ok(())
}
```

### Quirks worth knowing

- **Writes live in RAM.** The 590–745 blocks take effect immediately but are
  lost at power-off until the matching `Save` command is written to register
    889. Every `set_unisoft_*` helper sends it for you; `write_unisoft` does not.
- **Some reads have side effects.** Register 563 clears the event flags, and
  reading the averaged registers 523/524 resets the device's sample
  accumulators — call `clear_unisoft_averages` before a window you care about.
  The single-value helpers (`unisoft_state`, `unisoft_ah`, …) exist to fetch one
  thing without paying that average-reset.
- **32-bit counters must be read in one request**, which the helpers do (`read_unisoft_pair`). Output power is a pair in
  both banks: 12/13 in the
  stock map and 521/522 in the custom one. Older code sometimes labels
  register 12 as a displayed Ah value; it is the high word of the power, which
  is why an RD6018 (1080 W at ÷100) needs both words. The Ah/Wh counters are
  the 38/39 and 40/41 pairs.
- **Calibration is not wrapped.** Registers 890–893 and the `0x1501` key (`unisoft::CAL_KEY`) are only reachable through
  the raw helpers, as with the
  stock calibration registers: a miscalibrated supply can be dangerous.
- **Screenshot commands** (`0x5332`/`0x5353` on the system register) are USB-only
  and the pixel transfer is not part of the Modbus reply, so the constants are
  exported but no helper is provided.

## Notes & safety

- **Calibration registers** (55–62) and their NVRAM commit register (54) have
  no high-level API on purpose. A miscalibrated supply can be dangerous; the
  low-level `read_words`/`write_words` helpers exist if you really need them.
- **Firmware:** some stock firmware revisions break Modbus over USB. The
  community *UniSoft* build (linked from the ShayBox/Riden README) is known to
  work and can be flashed with `ruiden flash`. A failed update is usually
  recoverable: hold **ENTER** while powering on to reach the bootloader.
- **RD6012P** current resolution depends on the selected range; this is
  handled automatically once the device has been identified.
- **Ah/Wh counters** live in the 38/39 and 40/41 pairs at a ÷1000 divisor on
  every model — register 12, labelled `Ah` by some older maps, is the high word
  of the output power. Read it as `status.ah` after `fetch_status`/`update`, or
  with `get_ah()` when you want it on its own.
- Temperature registers encode the sign in the *preceding* register (`0` = positive, `1` = negative); decoding handles
  this transparently.
