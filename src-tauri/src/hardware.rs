use anyhow::{anyhow, ensure, Context, Result};
use midir::MidiOutput;

// Adapters only accept typed settings. No arbitrary MIDI payload crosses IPC.
trait DacAdapter {
    fn recognizes(port: &str) -> bool;
    fn line_filter(model: &str, filter: u8) -> Result<[u8; 10]>;
}

struct Adi2;

impl DacAdapter for Adi2 {
    fn recognizes(port: &str) -> bool {
        let s = port.to_ascii_uppercase().replace([' ', '-'], "");
        s.contains("ADI2")
    }

    fn line_filter(model: &str, filter: u8) -> Result<[u8; 10]> {
        // RME ADI-2 MIDI Protocol 1.2, channel 3 (line out), parameter 9.
        // Only the four filter options common to all revisions are exposed.
        let product = match model {
            "ADI-2 DAC" => 0x71,
            "ADI-2 Pro" => 0x72,
            "ADI-2/4 Pro" => 0x73,
            _ => anyhow::bail!("Unrecognized RME model"),
        };
        ensure!(filter < 4, "Invalid DA filter");
        Ok([
            0xf0,
            0,
            0x20,
            0x0d,
            product,
            2,
            (3 << 3) | (9 >> 2),
            (9 & 3) << 5,
            filter,
            0xf7,
        ])
    }
}

pub fn ports() -> Vec<String> {
    let Ok(out) = MidiOutput::new("Vela") else {
        return vec![];
    };
    out.ports()
        .iter()
        .filter_map(|p| out.port_name(p).ok())
        .filter(|p| Adi2::recognizes(p))
        .collect()
}

pub fn send_filter(name: &str, model: &str, index: u8) -> Result<()> {
    ensure!(Adi2::recognizes(name), "Select an ADI-2 MIDI output");
    let data = Adi2::line_filter(model, index)?;
    let out = MidiOutput::new("Vela")?;
    let matches: Vec<_> = out
        .ports()
        .into_iter()
        .filter(|p| out.port_name(p).as_deref() == Ok(name))
        .collect();
    ensure!(
        matches.len() == 1,
        "The MIDI port disconnected or its name is ambiguous"
    );
    let mut connection = out
        .connect(&matches[0], "Vela ADI-2")
        .map_err(|e| anyhow!(e.to_string()))?;
    connection
        .send(&data)
        .context("Unable to send the filter command")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rme_whitelist() {
        assert_eq!(
            Adi2::line_filter("ADI-2 DAC", 3).unwrap(),
            [240, 0, 32, 13, 113, 2, 26, 32, 3, 247]
        );
        assert!(Adi2::line_filter("ADI-2 Pro", 4).is_err());
        assert!(!Adi2::recognizes("MIDI mapper"));
        assert!(Adi2::recognizes("RME ADI-2 DAC MIDI Port 1"));
    }
}
