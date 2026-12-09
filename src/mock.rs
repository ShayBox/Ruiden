//! An in-memory Modbus RTU device for tests: a canned register map behind a
//! duplex stream, spoken in real RTU frames so the whole client stack is
//! exercised.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _, DuplexStream};
use tokio_modbus::Slave;

use crate::{bootloader::crc16, Ruiden, Word, DEFAULT_REQUEST_TIMEOUT};

/// A [`Ruiden`] wired to a mock device; the device task is aborted on drop.
struct Mock {
    psu:     Ruiden,
    task:    tokio::task::JoinHandle<()>,
    /// Every write the device accepted, as `(address, words)`.
    written: Writes,
}

type Writes = Arc<Mutex<Vec<(u16, Vec<Word>)>>>;

impl Drop for Mock {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// A device answering from `registers`; reads outside the map reply with the
/// `IllegalDataAddress` exception, like stock firmware does.
fn device(registers: HashMap<u16, Word>) -> Mock {
    device_inner(registers, false, DEFAULT_REQUEST_TIMEOUT)
}

/// A device that consumes requests but never answers, to trigger timeouts.
fn silent_device(wait: Duration) -> Mock {
    device_inner(HashMap::new(), true, wait)
}

fn device_inner(registers: HashMap<u16, Word>, silent: bool, wait: Duration) -> Mock {
    let (client_io, device_io) = tokio::io::duplex(1024);
    let written: Writes = Arc::new(Mutex::new(Vec::new()));
    let task = tokio::spawn(serve(device_io, registers, silent, Arc::clone(&written)));
    let ctx = tokio_modbus::client::rtu::attach_slave(client_io, Slave(1));

    Mock {
        psu: Ruiden::attach(ctx).with_timeout(wait),
        task,
        written,
    }
}

async fn serve(
    mut io: DuplexStream,
    mut registers: HashMap<u16, Word>,
    silent: bool,
    written: Writes,
) {
    while let Some(frame) = read_frame(&mut io).await {
        if silent {
            continue;
        }
        let reply = match frame[1] {
            0x03 => read_registers(&frame, &registers),
            0x06 => write_single(&frame, &mut registers, &written),
            0x10 => write_multiple(&frame, &mut registers, &written),
            _ => exception(&frame, 0x01),
        };
        if io.write_all(&reply).await.is_err() || io.flush().await.is_err() {
            return;
        }
    }
}

/// Assembles one request ADU; lengths follow from the function code.
async fn read_frame(io: &mut DuplexStream) -> Option<Vec<u8>> {
    let mut frame = Vec::new();
    let mut byte = [0u8; 1];

    loop {
        io.read_exact(&mut byte).await.ok()?;
        frame.push(byte[0]);

        if frame.len() == 1 {
            continue;
        }
        let needed = match frame[1] {
            0x03 | 0x06 => 8,
            // Header is slave, fc, addr(2), qty(2), byte count, then data + CRC.
            0x10 if frame.len() >= 7 => 9 + usize::from(frame[6]),
            0x10 => continue,
            _ => return None,
        };
        if frame.len() == needed {
            let crc = u16::from_le_bytes([frame[needed - 2], frame[needed - 1]]);
            if crc16(&frame[..needed - 2]) == crc {
                return Some(frame);
            }
            return None;
        }
    }
}

fn read_registers(frame: &[u8], registers: &HashMap<u16, Word>) -> Vec<u8> {
    let start = u16::from_be_bytes([frame[2], frame[3]]);
    let quantity = u16::from_be_bytes([frame[4], frame[5]]);

    let mut data = Vec::new();
    for offset in 0..quantity {
        match registers.get(&(start + offset)) {
            Some(word) => data.extend_from_slice(&word.to_be_bytes()),
            None => return exception(frame, 0x02),
        }
    }

    let mut reply = vec![frame[0], 0x03];
    #[allow(clippy::cast_possible_truncation)] // Modbus caps a read at 125 words
    {
        reply.push(data.len() as u8);
    }
    reply.extend_from_slice(&data);
    reply.extend_from_slice(&crc16(&reply).to_le_bytes());
    reply
}

fn write_single(frame: &[u8], registers: &mut HashMap<u16, Word>, written: &Writes) -> Vec<u8> {
    let address = u16::from_be_bytes([frame[2], frame[3]]);
    let value = u16::from_be_bytes([frame[4], frame[5]]);
    registers.insert(address, value);
    written.lock().unwrap().push((address, vec![value]));

    frame.to_vec()
}

fn write_multiple(frame: &[u8], registers: &mut HashMap<u16, Word>, written: &Writes) -> Vec<u8> {
    let address = u16::from_be_bytes([frame[2], frame[3]]);
    let quantity = u16::from_be_bytes([frame[4], frame[5]]);

    let mut values = Vec::new();
    for word in frame[7..7 + usize::from(quantity) * 2].chunks_exact(2) {
        values.push(u16::from_be_bytes([word[0], word[1]]));
    }
    for (offset, value) in values.iter().copied().enumerate() {
        registers.insert(address + u16::try_from(offset).unwrap(), value);
    }
    written.lock().unwrap().push((address, values));

    let mut reply = vec![frame[0], 0x10];
    reply.extend_from_slice(&frame[2..6]);
    reply.extend_from_slice(&crc16(&reply).to_le_bytes());
    reply
}

fn exception(frame: &[u8], code: u8) -> Vec<u8> {
    let mut reply = vec![frame[0], frame[1] | 0x80, code];
    reply.extend_from_slice(&crc16(&reply).to_le_bytes());
    reply
}

/// The RD6018 register blocks used across the tests: `ID 60181, SN 00011608,
/// FW 136, INT 29C/84F, 1080 W out, V_IN 68.07`, options `TAKE_OK on,
/// BOOT_POW on, BUZZ on, LOGO off, LANG 2, LIGHT 3`, and preset slot 0 with
/// zero setpoints and the default protection limits.
fn rd6018_registers() -> HashMap<u16, Word> {
    let info: [Word; 21] = [
        60_181, 0, 11_608, 136, // ID, SN_H, SN_L, FW
        0, 29, 0, 84, // INT_C_S, INT_C, INT_F_S, INT_F
        0, 0, // V_SET, I_SET
        0, 0, 1, 42_464, 6_807, // V_OUT, I_OUT, P_OUT_H, P_OUT_L, V_IN
        0, 0, 0, 0, 0, 0, // KEYPAD, OVP_OCP, CV_CC, OUTPUT, PRESET, I_RANGE
    ];
    let status: [Word; 10] = [
        0, 0, // BAT_MODE, V_BAT
        1, 89, 1, 128, // EXT_C_S, EXT_C, EXT_F_S, EXT_F
        1, 0, 0, 500, // AH_H, AH_L, WH_H, WH_L
    ];
    let options: [Word; 7] = [1, 0, 1, 1, 0, 2, 3]; // TAKE_OK..LIGHT
    let preset: [Word; 4] = [0, 0, 6_100, 2_000]; // M0: v, i, ovp, ocp

    let mut registers = HashMap::new();
    for (base, block) in [
        (0u16, info.as_slice()),
        (32, status.as_slice()),
        (66, options.as_slice()),
        (80, preset.as_slice()),
    ] {
        for (offset, word) in block.iter().enumerate() {
            registers.insert(base + u16::try_from(offset).unwrap(), *word);
        }
    }

    registers
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{Error, Model, Preset};

    #[tokio::test]
    async fn update_refreshes_info_and_status() {
        let mut mock = device(rd6018_registers());
        mock.psu.update().await.unwrap();

        assert_eq!(mock.psu.info.model, Model::RD6018);
        assert_eq!(mock.psu.info.sn, "00011608");
        assert!((mock.psu.info.p_out - 1_080.0).abs() < 1e-3);
        assert_eq!(mock.psu.status.ext_c, -89);
        assert!((mock.psu.status.ah - 65.536).abs() < 1e-3);
    }

    #[tokio::test]
    async fn fetch_options_is_one_bulk_read() {
        let mut mock = device(rd6018_registers());
        let options = mock.psu.fetch_options().await.unwrap();

        assert!(options.take_ok);
        assert!(!options.take_out);
        assert_eq!(options.lang, 2);
        assert_eq!(options.light, 3);
    }

    #[tokio::test]
    async fn setpoints_are_scaled_into_the_device() {
        let mut mock = device(rd6018_registers());
        mock.psu.fetch_info().await.unwrap();

        mock.psu.set_v_set(4.20).await.unwrap();
        mock.psu.set_i_set(0.69).await.unwrap();
        mock.psu.set_output(true).await.unwrap();

        assert_eq!(
            *mock.written.lock().unwrap(),
            vec![(8, vec![420]), (9, vec![69]), (18, vec![1])]
        );
    }

    #[tokio::test]
    async fn preset_slots_round_trip() {
        let mut mock = device(rd6018_registers());
        mock.psu.fetch_info().await.unwrap();

        let preset = Preset {
            v:   12.5,
            i:   5.0,
            ovp: 61.0,
            ocp: 20.0,
        };
        mock.psu.set_preset_slot(0, &preset).await.unwrap();
        assert_eq!(mock.psu.get_preset_slot(0).await.unwrap(), preset);

        assert!(matches!(
            mock.psu.set_preset_slot(10, &preset).await,
            Err(Error::InvalidSlot { .. })
        ));
    }

    #[tokio::test]
    async fn unknown_registers_answer_as_exceptions() {
        let mut mock = device(rd6018_registers());

        let err = mock.psu.read_words(512, 1).await.unwrap_err();
        assert!(err.is_exception());
        assert!(matches!(err, Error::Exception(_)));
    }

    #[tokio::test]
    async fn silent_device_times_out() {
        let mut mock = silent_device(Duration::from_millis(50));

        let err = mock.psu.fetch_info().await.unwrap_err();
        assert!(err.is_timeout());
    }

    #[tokio::test]
    async fn reboot_tolerates_the_missing_reply() {
        let mut mock = silent_device(Duration::from_millis(50));
        // The unit resets without answering, so giving up on the reply counts
        // as success.
        mock.psu.reboot_to_bootloader().await.unwrap();
    }

    #[cfg(feature = "unisoft")]
    #[tokio::test]
    async fn is_unisoft_is_false_for_stock_exceptions() {
        let mut mock = device(rd6018_registers());
        assert!(!mock.psu.is_unisoft().await.unwrap());
    }
}
