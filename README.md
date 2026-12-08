# Ruiden

A Rust library and command-line tool for [Ruiden RD-series bench power
supplies](https://riden.ruidenbdc.com/), speaking Modbus RTU over a serial (USB/RS-485) link.

## Features

- **Model auto-detection** — device ID and per-model scale factors are read
  from the unit; physical values come back already typed as volts, amps and
  watts.
- **Async Modbus client** built on [`tokio-modbus`](https://crates.io/crates/tokio-modbus),
  with bulk block reads so polling the full state costs two transactions, not dozens.
- **Correct decoding** — signed temperatures (sign-flag registers), 32-bit
  Ah/Wh counters, enum-typed status (CV/CC, OVP/OCP, presets).
- **Full control API** — setpoints, output enable, preset recall and slot
  reads, real-time clock, device options.
- **Firmware updating** — the stock bootloader protocol (detect, reboot,
  identify, chunked upload) is implemented directly, no vendor tools required.
- **Optional `UniSoft` custom-firmware support** — behind the `unisoft` cargo
  feature: the extra Modbus registers from 512 up (full state word, protection
  limits, ADC values, event flags, settings blocks, extended presets). See
  [Custom firmware](#custom-firmware-unisoft).

## Supported devices

| Model    | Device ID   | Voltage | Current         | Power | Notes                      |
|----------|-------------|---------|-----------------|-------|----------------------------|
| RD6006   | 60060–60064 | ÷100    | ÷1000           | ÷100  |                            |
| RD6006P  | 60065       | ÷1000   | ÷10000          | ÷1000 |                            |
| RK6006   | 60066       | ÷100    | ÷1000           | ÷100  | battery variant, no RTC    |
| RD6012   | 60120–60124 | ÷100    | ÷100            | ÷100  |                            |
| RD6012P  | 60125–60129 | ÷1000   | ÷10000 / ÷1000¹ | ÷1000 | ¹ depends on current range |
| RD6018/W | 60180–60189 | ÷100    | ÷100            | ÷100  |                            |
| RD6024   | 60240–60249 | ÷100    | ÷100            | ÷100  |                            |
| RD6030   | 60300–60309 | ÷100    | ÷100            | ÷100  | scale factors unverified   |

## Installation

As a library:

```toml
[dependencies]
ruiden = { git = "https://github.com/ShayBox/Ruiden" }

# optional: the UniSoft custom-firmware registers (see below)
# ruiden = { git = "https://github.com/ShayBox/Ruiden", features = ["unisoft"] }
```

As a CLI:

```console
$ cargo install --git https://github.com/ShayBox/Ruiden
$ cargo install --git https://github.com/ShayBox/Ruiden --features unisoft  # with the custom-firmware commands
```

## Usage

### Library

```rust
use anyhow::Result;
use ruiden::Ruiden;

#[tokio::main]
async fn main() -> Result<()> {
    // Opens the port and identifies the unit.
    let mut psu = Ruiden::connect("/dev/ttyUSB0", 115_200, 1).await?;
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

Prefer the block fetchers (`fetch_info`, `fetch_status`, `update`) over the
single-register getters when polling; each getter is its own Modbus
transaction. Full API documentation lives in the crate docs (`cargo doc --open`).

Every request is bounded by `DEFAULT_REQUEST_TIMEOUT` (1 s), so a dead serial
line yields `TimeoutError` rather than a call that never returns:

```rust
use std::time::Duration;
use ruiden::{Ruiden, TimeoutError};

let mut psu = Ruiden::connect_with_timeout("/dev/ttyUSB0", 115_200, 1, Duration::from_secs(3)).await?;
// …or keep the default and tune an existing handle:
psu = psu.with_timeout(Duration::from_millis(500));

if let Err(err) = psu.update().await {
    if err.downcast_ref::<TimeoutError>().is_some() {
        // no answer on the wire — nothing is listening (or wrong baud/slave ID)
    }
}
```

To attach to a unit that is not reachable yet, let the handshake retry. Each
attempt re-opens the port, so a late reply cannot be mistaken for the next
attempt's answer:

```rust
use std::time::Duration;
use ruiden::{Retry, Ruiden};

let psu = Ruiden::connect_retrying(
    "/dev/ttyUSB0",
    115_200,
    1,
    Duration::from_millis(500),
    Retry { attempts: 20, delay: Duration::from_millis(1_000) },  // ~29 s window
).await?;
```

### CLI

```console
$ ruiden info                          # identification + live measurements
$ ruiden set --v-set 4.2 --i-set 0.69 --output on
$ ruiden dump                          # every known register, with names
$ ruiden unisoft                       # custom-firmware registers (feature)
$ ruiden flash RD60181_V1.36.bin       # reboot to bootloader, then update
```

Built with `--features unisoft`, `dump` also walks the custom bank (512-979)
when the unit answers register 512 — note that this drains the event flags and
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

| Registers | Content |
|-----------|---------|
| 512–515   | Magic value `0x1234`, protocol revision, build/revision of the firmware |
| 516–537   | Read-only mirrors of setpoints and measurements, 32-bit power, averaged V/I, the full state word, charging status, signed temperatures, Ah/Wh/timer/charge-time counters |
| 538–545   | Configured protection limits: OVP, OCP, 32-bit OPP, ORP, UVP, UCP, UCPT |
| 546–553   | Raw ADC values (temperatures, input, battery, output V/I) |
| 563, 588  | Event flags (drain-on-read), display controller ID |
| 590–634   | Home settings: language, fonts, layout, 25 colours, style flags |
| 640–652   | Charge settings: cut-off time/current/capacity, OTP, dV/dT delays |
| 660–698   | Settings: backlight, max power, boot behaviour, LED, interface, baud rates, units |
| 700–709   | Quick settings: UVP/ORP/UCP thresholds, graph window, min input, max output |
| 720–728   | Buzzer settings, one flag per sound |
| 740–745   | Session/timer settings (on and off times, mode) |
| 889, 890–893 | Save command register, extra calibration registers (read/write only) |
| 920–979   | Preset slots M0–M9, extended with a 32-bit over-power limit |

Register 79 (`CF_FLAG`) and the extra values of the stock registers — keypad
lock bits, `OPT_BOOT_POW = 2` (restore the previous output state) and the system
register's `0xCCCC` restart — are also part of the feature.

```rust
use anyhow::Result;
use ruiden::Ruiden;
use ruiden::unisoft::{Language, Save};

#[tokio::main]
async fn main() -> Result<()> {
    let mut psu = Ruiden::connect("/dev/ttyUSB0", 115_200, 1).await?;

    // Stock firmware never answers 512, so this is how you detect the build.
    if !psu.is_unisoft().await? {
        anyhow::bail!("stock firmware");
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
- **32-bit counters must be read in one request**, which the helpers do
  (`read_unisoft_pair`). The `UniSoft` sheet labels registers 12/13 as a 32-bit
  power value; the stock map (and this crate) uses 12 for the displayed Ah and
  13 for power, so use 521/522 for the untruncated power.
- **Calibration is not wrapped.** Registers 890–893 and the `0x1501` key
  (`unisoft::CAL_KEY`) are only reachable through the raw helpers, as with the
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
- Temperature registers encode the sign in the *preceding* register (`0` = positive, `1` = negative); decoding handles
  this transparently.