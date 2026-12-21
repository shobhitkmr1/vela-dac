use crate::{
    devices,
    dsp::{fir, Method, Pass, Settings},
};
use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};
use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
pub mod preset;

// Only the physical USB endpoint identified on the Spark is eligible.
// The webview never supplies a filesystem path, APO text or a MIDI command.
const SPARK: &str = r"USB\VID_3302&PID_33A7";
const GFX: &str = "{EC1CC9CE-FAED-4822-828A-82A81A6F018F}";
const ROOT: &str = "config.txt";
const PROFILE: &str = "Vela-Spark.txt";
const BACKUP: &str = "Vela-before-Spark.bak";
const HEADER: &str = "# Vela Spark DSP v1 ";
const MARK: &str = "# BEGIN Vela Spark ";
const STOCK:&str="Preamp: -6 dB\r\nInclude: example.txt\r\nGraphicEQ: 25 0; 40 0; 63 0; 100 0; 160 0; 250 0; 400 0; 630 0; 1000 0; 1600 0; 2500 0; 4000 0; 6300 0; 10000 0; 16000 0";
static WRITES: Mutex<()> = Mutex::new(());

#[derive(Serialize, Debug)]
pub struct Status {
    installed: bool,
    attached: bool,
    linked: bool,
    profile: Option<Settings>,
    requested: bool,
    pulse: bool,
    preset: Option<preset::Preset>,
    plugin: bool,
    epoch: u32,
    #[serde(rename = "presetError")]
    preset_error: Option<String>,
}

#[derive(Deserialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Link,
    Update,
    Unlink,
}

fn spark(hardware: Option<&str>) -> bool {
    hardware.is_some_and(|s| {
        s == SPARK
            || s.strip_prefix(SPARK)
                .is_some_and(|suffix| suffix.starts_with("&MI_"))
    })
}

fn guid(id: &str) -> Option<&str> {
    let key = id.strip_prefix("{0.0.0.00000000}.")?;
    let inner = key.strip_prefix('{')?.strip_suffix('}')?;
    (inner.len() == 36
        && inner.bytes().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            _ => c.is_ascii_hexdigit(),
        }))
    .then_some(key)
}
fn directory() -> Option<PathBuf> {
    let reg = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\EqualizerAPO")
        .ok()?;
    let dir = PathBuf::from(reg.get_value::<String, _>("ConfigPath").ok()?);
    (dir.is_absolute() && dir.join(ROOT).is_file()).then_some(dir)
}
fn attached(key: &str) -> bool {
    let path = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render\{key}");
    let Ok(endpoint) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(path) else {
        return false;
    };
    let Ok(fx) = endpoint.open_subkey("FxProperties") else {
        return false;
    };
    let disabled = |r: &RegKey| {
        r.get_value::<u32, _>("{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},5")
            .unwrap_or(0)
            != 0
    };
    if disabled(&fx)
        || endpoint
            .open_subkey("Properties")
            .is_ok_and(|k| disabled(&k))
    {
        return false;
    }
    // Legacy GFX, mode or endpoint effect, including composite registrations.
    [2, 6, 7, 14, 15].into_iter().any(|pid| {
        fx.get_value::<String, _>(format!("{{d04e05a6-594b-4fb6-a80d-01af5eed7d1d}},{pid}"))
            .is_ok_and(|v| v.lines().any(|line| line.eq_ignore_ascii_case(GFX)))
    })
}
fn block(key: &str) -> String {
    format!("{MARK}{key}\r\nDevice: all\r\nStage: post-mix\r\nDevice: {key}\r\nChannel: L R\r\nInclude: {PROFILE}\r\n# END Vela Spark\r\n")
}
fn stored(text: &str) -> Option<Settings> {
    let profile: Settings =
        serde_json::from_str(text.lines().next()?.strip_prefix(HEADER)?).ok()?;
    validate(&profile).ok()?;
    Some(profile)
}
pub fn inspect(id: &str, hardware: Option<&str>) -> Option<Status> {
    if !spark(hardware) {
        return None;
    }
    // A notification racing this read must trigger another refresh.
    let epoch = preset::epoch();
    let key = guid(id)?;
    let dir = directory();
    let linked = dir
        .as_ref()
        .and_then(|d| fs::read_to_string(d.join(ROOT)).ok())
        .is_some_and(|s| s.contains(&block(key)));
    let profile = if linked {
        dir.as_ref()
            .and_then(|d| fs::read_to_string(d.join(PROFILE)).ok())
            .and_then(|s| stored(&s))
    } else {
        None
    };
    let (preset, preset_error) = if let Some(d) = dir.as_ref().filter(|_| linked) {
        match preset::read(d, key) {
            Ok(saved) => (saved, None),
            Err(e) => (None, Some(format!("{e:#}"))),
        }
    } else {
        (None, None)
    };
    Some(Status {
        plugin: plugin_installed(),
        preset,
        preset_error,
        epoch,
        installed: dir.is_some(),
        attached: attached(key),
        linked,
        profile,
        requested: std::env::args_os().any(|a| a == "--enable-spark"),
        pulse: linked && std::env::args_os().any(|a| a == "--spark-pulse"),
    })
}

pub const PLUGIN: &str = "VelaDynamics050.dll";
fn plugin_installed() -> bool {
    let Ok(root) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\EqualizerAPO") else {
        return false;
    };
    let Ok(path) = root.get_value::<String, _>("InstallPath") else {
        return false;
    };
    Path::new(&path).join("VSTPlugins").join(PLUGIN).is_file()
}

fn validate(settings: &Settings) -> Result<()> {
    let mut all = settings.clone();
    all.bypass = false;
    all.eq = true;
    all.pass = Pass::Low;
    all.prepare(48000)?;
    Ok(())
}

// Float mono WAV. Equalizer APO distributes the one impulse to both channels.
fn impulse(pass: Pass, cutoff: f64, rate: u32) -> Vec<u8> {
    let h = fir(pass, cutoff / rate as f64);
    let size = h.len() as u32 * 4;
    let mut out = Vec::with_capacity(size as usize + 56);
    out.extend(b"RIFF");
    out.extend((size + 48).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([3, 0, 1, 0]);
    out.extend(rate.to_le_bytes());
    out.extend((rate * 4).to_le_bytes());
    out.extend([4, 0, 32, 0]);
    out.extend(b"fact");
    out.extend(4u32.to_le_bytes());
    out.extend((h.len() as u32).to_le_bytes());
    out.extend(b"data");
    out.extend(size.to_le_bytes());
    for sample in h {
        out.extend(sample.to_le_bytes())
    }
    out
}

#[derive(Default)]
struct Output {
    text: String,
    waves: Vec<(String, Vec<u8>)>,
}
fn render(settings: &Settings, slot: char) -> Result<Output> {
    let mut s = settings.clone();
    // The master dial and mute are intentionally local, even in shared mode.
    s.volume = 1.;
    s.muted = false;
    validate(&s)?;
    let mut out = Output::default();
    let text = &mut out.text;
    text.push_str(&format!("{HEADER}{}\r\n", serde_json::to_string(&s)?));
    if s.bypass {
        text.push_str("# Processing bypassed\r\n");
        return Ok(out);
    }
    let studio = s.studio.clone().unwrap_or_default();
    text.push_str(&format!("Preamp: {:.5} dB\r\n", s.preamp + studio.trim()));
    s.spatial.apo(text);
    studio.apo(text);
    if s.width != 1. || s.balance != 0. {
        let direct = (1. + s.width) * 0.5;
        let cross = (1. - s.width) * 0.5;
        let l = 1. - s.balance.max(0.);
        let r = 1. + s.balance.min(0.);
        text.push_str(&format!(
            "Copy: L={:.9}*L+{:.9}*R R={:.9}*R+{:.9}*L\r\n",
            direct * l,
            cross * l,
            direct * r,
            cross * r
        ));
    }
    for band in s.bands.iter().filter(|_| s.eq).chain(studio.correction()) {
        band.apo(text);
    }
    if s.pass != Pass::Off {
        let cutoff = s.cutoff;
        match s.method {
            Method::Iir => {
                let shape = if s.pass == Pass::Low { "LPQ" } else { "HPQ" };
                text.push_str(&format!("If: sampleRate > {}\r\nFilter: ON {shape} Fc {cutoff} Hz Q 0.7071067812\r\nEndIf:\r\n",cutoff*2.));
            }
            Method::Fir => {
                // Select at stream creation, so a Windows format change works with Vela closed.
                for rate in devices::RATES {
                    if rate as f64 <= 2. * cutoff {
                        continue;
                    }
                    let name = format!("Vela-Spark-{slot}-{rate}.wav");
                    out.waves
                        .push((name.clone(), impulse(s.pass, cutoff, rate)));
                    text.push_str(&format!(
                        "If: sampleRate == {rate}\r\nConvolution: {name}\r\nEndIf:\r\n"
                    ));
                }
            }
        }
    }
    if studio.system_dynamics && studio.params().active() {
        text.push_str(&format!(
            "VSTPlugin: Library \"{PLUGIN}\" Bass {:.6} Body {:.6} Limit {}\r\n",
            studio.bass,
            studio.loudness,
            u8::from(studio.limit)
        ));
    }
    Ok(out)
}

fn publish(path: &Path, data: &[u8]) -> Result<()> {
    if fs::read(path).is_ok_and(|old| old == data) {
        return Ok(());
    }
    let pending = path.with_extension(format!("{}.vela-tmp", std::process::id()));
    let mut file =
        File::create_new(&pending).with_context(|| format!("Cannot stage {}", path.display()))?;
    let result = (|| -> Result<()> {
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&pending, path).with_context(|| format!("Cannot publish {}", path.display()))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(pending);
    }
    result
}

fn edit(root: &str, key: &str, action: Action) -> Result<String> {
    let tag = block(key);
    if action == Action::Unlink {
        let (base, tail) = root
            .split_once(&tag)
            .context("Spark routing changed outside Vela. Check config.txt.")?;
        let base = base.strip_suffix("\r\n").unwrap_or(base);
        return Ok(format!("{base}{tail}"));
    }
    if root.contains(&tag) {
        return Ok(root.into());
    }
    ensure!(
        action == Action::Link,
        "Spark routing was removed. Link it again under DSP & Filters."
    );
    ensure!(
        !root.contains(MARK) && !root.to_ascii_lowercase().contains("vela-spark.txt"),
        "Another Spark routing block already exists. Check config.txt first."
    );
    // The shipped bass boost would otherwise stack with Vela's parametric EQ.
    if root == STOCK {
        return Ok(tag);
    }
    Ok(format!("{root}\r\n{tag}"))
}

fn apply(dir: &Path, key: &str, action: Action, s: &Settings) -> Result<()> {
    let root = dir.join(ROOT);
    let path = dir.join(PROFILE);
    let original = fs::read_to_string(&root)
        .context("Cannot read the Equalizer APO configuration as UTF-8")?;
    let next = edit(&original, key, action)?;
    if action == Action::Unlink {
        publish(&root, next.as_bytes())?;
        return Ok(());
    }
    if next != original {
        let backup = dir.join(BACKUP);
        if !backup.exists() {
            let mut f = File::create_new(&backup)?;
            f.write_all(original.as_bytes())?;
            f.sync_all()?;
        }
    }
    let current = match fs::read_to_string(&path) {
        Ok(text) => {
            ensure!(
                text.starts_with(HEADER),
                "Vela-Spark.txt already exists and isn't managed by Vela"
            );
            text
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    let old = if current.contains("Convolution: Vela-Spark-B-") {
        'B'
    } else {
        'A'
    };
    if !s.bypass
        && s.studio
            .as_ref()
            .is_some_and(|v| v.system_dynamics && v.params().active())
    {
        ensure!(plugin_installed(), "Install VelaDynamics050.dll in Equalizer APO’s VSTPlugins directory or choose player dynamics.");
    }
    let mut output = render(s, old)?;
    if current != output.text {
        if !output.waves.is_empty()
            && !output
                .waves
                .iter()
                .all(|(n, w)| fs::read(dir.join(n)).is_ok_and(|v| v == *w))
        {
            output = render(s, if old == 'A' { 'B' } else { 'A' })?;
        }
        for (name, data) in output.waves {
            publish(&dir.join(name), &data)?
        }
        publish(&path, output.text.as_bytes())?;
    }
    if next != original {
        ensure!(
            fs::read_to_string(&root)? == original,
            "config.txt changed during setup. Retry the link."
        );
        publish(&root, next.as_bytes())?;
    }
    Ok(())
}

pub fn write(id: &str, action: Action, settings: &Settings, epoch: u32) -> Result<Status> {
    let _guard = WRITES
        .lock()
        .map_err(|_| anyhow::anyhow!("Routing is busy"))?;
    let key = guid(id).context("Invalid render endpoint ID")?;
    if action == Action::Update {
        preset::check_session(epoch)?;
    }
    let hardware = devices::hardware_id(id);
    ensure!(
        spark(hardware.as_deref()),
        "The Audiocular Spark is disconnected."
    );
    let dir =
        directory().context("Install Equalizer APO and select the Spark in Device Selector.")?;
    if action != Action::Unlink && !attached(key) {
        bail!("Enable the Spark in Device Selector and turn on Windows audio enhancements.")
    }
    apply(&dir, key, action, settings)?;
    inspect(id, hardware.as_deref()).context("Could not verify Spark configuration")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const KEY: &str = "{fc9ff553-a837-477a-9790-eba48bc6cd32}";

    pub(super) fn setup() -> Settings {
        serde_json::from_value(json!({
            "muted":true,"volume":0.05,"eq":true,"bypass":false,
            "bands":vec![json!({"enabled":true,"hz":1000,"gain":-0.6,"q":1.25,"shape":"bell"});10],
            "balance":0.25,"width":1.2,"preamp":-3,
            "pass":"low","cutoff":5000,"method":"iir"
        }))
        .unwrap()
    }

    #[test]
    #[ignore = "Exports synthetic profiles for the Equalizer APO offline benchmark"]
    fn export_benchmark_profiles() {
        let out = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("benchmark");
        fs::create_dir_all(&out).unwrap();
        let mut settings = setup();
        let mut space = settings.clone();
        space.spatial.enabled = true;
        space.eq = false;
        space.pass = Pass::Off;
        space.balance = 0.;
        space.width = 1.;
        space.preamp = 0.;
        space.volume = 1.;
        space.muted = false;
        for name in ["spatial", "studio"] {
            if name == "studio" {
                space.studio = Some(crate::dsp::Studio {
                    focus: 0.75,
                    detail: 0.42,
                    anchor: 0.75,
                    binaural: 0.85,
                    bass: 0.8,
                    loudness: 0.6,
                    limit: true,
                    system_dynamics: true,
                    ..Default::default()
                });
            }
            fs::write(
                out.join(format!("{name}.txt")),
                render(&space, 'A').unwrap().text,
            )
            .unwrap();
            for rate in [44100, 48000, 384000] {
                let mut p = crate::dsp::Processor::new(space.prepare(rate).unwrap(), rate);
                let mut reference = Vec::new();
                for i in 0..rate / 10 {
                    let x = match i {
                        0 => [0.5, 0.],
                        n if n == rate / 30 => [0., 0.5],
                        n if n == rate / 15 => [0.5, 0.5],
                        _ => [0., 0.],
                    };
                    for v in p.process(x) {
                        reference.extend(v.to_le_bytes());
                    }
                }
                fs::write(out.join(format!("{name}-{rate}.f32")), reference).unwrap();
            }
        }
        for (name, method) in [("iir", Method::Iir), ("fir", Method::Fir)] {
            settings.method = method;
            let result = render(&settings, 'A').unwrap();
            fs::write(out.join(format!("{name}.txt")), result.text).unwrap();
            for (name, bytes) in result.waves {
                fs::write(out.join(name), bytes).unwrap()
            }
        }
    }

    #[test]
    fn spatial_legacy_profile_and_routing() {
        let mut s = setup();
        assert!(!s.spatial.active());
        assert!(!render(&s, 'A').unwrap().text.contains("Delay:"));
        s.spatial.enabled = true;
        let text = render(&s, 'A').unwrap().text;
        assert_eq!(text.matches("Delay:").count(), 5);
        assert!(text.contains("R=R+-1.0*VZ\r\nChannel: L R"));
        assert!(stored(&text).unwrap().spatial.active());
        s.bypass = true;
        assert!(!render(&s, 'A').unwrap().text.contains("Delay:"));
    }
    #[test]
    fn device_scope_and_restore() {
        assert!(spark(Some(r"USB\VID_3302&PID_33A7&MI_00")));
        assert!(!spark(Some(r"USB\VID_3302&PID_33A70")));
        assert!(guid(&format!("{{0.0.0.00000000}}.{KEY}")).is_some());
        assert!(guid(&format!("{{0.0.0.00000000}}.{KEY}\nDevice: all")).is_none());
        for root in ["Preamp: -2 dB", "# Dashboard\r\nInclude: peace.txt\r\n", ""] {
            let new = edit(root, KEY, Action::Link).unwrap();
            assert_eq!(new.matches("Include: Vela-Spark.txt").count(), 1);
            assert!(new.contains(&format!("Stage: post-mix\r\nDevice: {KEY}")));
            assert_eq!(edit(&new, KEY, Action::Link).unwrap(), new);
            assert_eq!(edit(&new, KEY, Action::Unlink).unwrap(), root);
        }
        assert!(edit("Device: all", KEY, Action::Update).is_err());
    }

    #[test]
    fn local_controls_never_enter_apo() {
        let mut s = setup();
        let original = render(&s, 'A').unwrap().text;
        assert!(original.contains("Filter: ON LPQ Fc 5000 Hz"));
        assert_eq!(original.matches("Filter: ON PK").count(), 10);
        assert!(original.contains("Copy: L=0.825000000*L+-0.075000000*R"));
        s.volume = 1.;
        s.muted = false;
        assert_eq!(original, render(&s, 'A').unwrap().text);
        s.bypass = true;
        assert!(render(&s, 'A')
            .unwrap()
            .text
            .lines()
            .all(|line| line.starts_with('#')));
        s.bands[0].q = -1.;
        assert!(render(&s, 'A').is_err());
    }

    #[test]
    fn shared_impulse_matches_native_kernel() {
        let mut s = setup();
        s.method = Method::Fir;
        for pass in [Pass::High, Pass::Low] {
            s.pass = pass;
            let result = render(&s, 'A').unwrap();
            for rate in [32000u32, 44100, 48000, 96000, 192000, 384000] {
                let name = format!("Vela-Spark-A-{rate}.wav");
                let wav = &result.waves.iter().find(|(n, _)| n == &name).unwrap().1;
                assert_eq!(wav.len(), 56 + 257 * 4);
                assert_eq!(&wav[24..28], &rate.to_le_bytes());
                let samples: Vec<f32> = wav[56..]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|bytes| f32::from_le_bytes(*bytes))
                    .collect();
                assert_eq!(samples, fir(pass, s.cutoff / rate as f64));
                assert!(result
                    .text
                    .contains(&format!("If: sampleRate == {rate}\r\nConvolution: {name}")));
            }
        }
    }

    #[test]
    fn studio_profile_is_scoped_and_validated() {
        let mut s = setup();
        s.bands.extend(s.bands.clone());
        s.studio = Some(crate::dsp::Studio {
            focus: 0.4,
            limit: true,
            ..Default::default()
        });
        let local = render(&s, 'A').unwrap().text;
        assert!(local.contains("Channel: VCM"));
        assert!(!local.contains("VSTPlugin:"));
        assert_eq!(local.matches("Filter: ON PK").count(), 22);
        s.studio.as_mut().unwrap().system_dynamics = true;
        let global = render(&s, 'A').unwrap().text;
        assert!(global
            .lines()
            .last()
            .unwrap()
            .contains("VelaDynamics050.dll"));
        assert_eq!(stored(&global).unwrap().bands.len(), 20);
        s.bypass = true;
        assert_eq!(render(&s, 'A').unwrap().text.lines().count(), 2);
        s.studio.as_mut().unwrap().focus = 1.1;
        assert!(render(&s, 'A').is_err());
    }
    #[test]
    fn configuration_round_trip() {
        let dir = std::env::temp_dir().join(format!("vela-apo-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join(ROOT), STOCK).unwrap();
        let mut s = setup();
        apply(&dir, KEY, Action::Link, &s).unwrap();
        let read = |file: &str| fs::read_to_string(dir.join(file)).unwrap();
        assert_eq!(read(BACKUP), STOCK);
        assert_eq!(read(ROOT), block(KEY));
        assert!(stored(&read(PROFILE)).is_some());
        s.method = Method::Fir;
        apply(&dir, KEY, Action::Update, &s).unwrap();
        assert!(read(PROFILE).contains("Convolution: Vela-Spark-B-384000.wav"));
        s.cutoff = 8000.;
        apply(&dir, KEY, Action::Update, &s).unwrap();
        assert!(read(PROFILE).contains("Convolution: Vela-Spark-A-384000.wav"));
        fs::write(dir.join(ROOT), format!("{}# later edit", read(ROOT))).unwrap();
        apply(&dir, KEY, Action::Unlink, &s).unwrap();
        assert_eq!(read(ROOT), "# later edit");
        for f in fs::read_dir(&dir).unwrap() {
            fs::remove_file(f.unwrap().path()).unwrap()
        }
        fs::remove_dir(dir).unwrap();
    }
}
