//! One named full DSP preset per linked Spark endpoint. The live Equalizer
//! APO file is disposable. Neither player volume nor Windows volume is recalled.
use super::*;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

mod notifications;
pub use notifications::Monitor;

static EPOCH: AtomicU32 = AtomicU32::new(0);
static CLOSING: AtomicBool = AtomicBool::new(false);

pub(super) fn epoch() -> u32 {
    EPOCH.load(Ordering::Acquire)
}

pub(super) fn check_session(expected: u32) -> Result<()> {
    ensure!(
        !CLOSING.load(Ordering::Acquire) && expected == epoch(),
        "The Spark connection changed. Refresh before editing."
    );
    Ok(())
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Preset {
    version: u8,
    endpoint: String,
    name: String,
    auto: bool,
    settings: Settings,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Command {
    Save { name: String, auto: bool },
    Recall,
    SetDefault { enabled: bool },
}

fn file(dir: &Path, key: &str) -> PathBuf {
    dir.join(format!("Vela-Spark-Preset-{key}.json"))
}

impl Preset {
    fn check(&self, key: &str) -> Result<()> {
        ensure!(
            self.version == 1 && self.endpoint == key,
            "Saved preset belongs to a different endpoint or version."
        );
        ensure!(
            !self.name.trim().is_empty()
                && self.name.chars().count() <= 48
                && !self.name.chars().any(char::is_control),
            "Enter a preset name of 1 to 48 characters."
        );
        ensure!(
            self.settings.volume == 1. && !self.settings.muted,
            "Invalid preset volume."
        );
        validate(&self.settings)
    }

    fn store(&self, dir: &Path, key: &str) -> Result<()> {
        self.check(key)?;
        publish(&file(dir, key), &serde_json::to_vec_pretty(self)?)
    }
}

pub(super) fn read(dir: &Path, key: &str) -> Result<Option<Preset>> {
    let bytes = match fs::read(file(dir, key)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        other => other.context("Cannot read the Spark preset")?,
    };
    let saved: Preset = serde_json::from_slice(&bytes).context("Invalid Spark preset file")?;
    saved.check(key)?;
    Ok(Some(saved))
}

fn operate(dir: &Path, key: &str, command: Command) -> Result<()> {
    ensure!(
        fs::read_to_string(dir.join(ROOT))?.contains(&block(key)),
        "The Spark is no longer linked."
    );
    let previous = read(dir, key)?;
    match command {
        Command::Save { name, auto } => {
            // Snapshot exactly what has reached Windows. The UI drains any
            // outstanding slider writes before calling this command.
            let mut settings = stored(&fs::read_to_string(dir.join(PROFILE))?)
                .context("The live Spark profile is invalid.")?;
            settings.volume = 1.;
            settings.muted = false;
            let preset = Preset {
                version: 1,
                endpoint: key.into(),
                name: name.trim().into(),
                auto,
                settings,
            };
            preset.store(dir, key)
        }
        other => {
            let mut preset = previous.context("Save a Spark preset first.")?;
            if let Command::SetDefault { enabled } = other {
                if !enabled {
                    preset.auto = false;
                    return preset.store(dir, key);
                }
                apply(dir, key, Action::Update, &preset.settings)?;
                preset.auto = true;
                preset.store(dir, key)
            } else {
                apply(dir, key, Action::Update, &preset.settings)
            }
        }
    }
}

pub fn run(id: &str, command: Command, expected: u32) -> Result<Status> {
    let _guard = WRITES
        .lock()
        .map_err(|_| anyhow::anyhow!("Routing is busy"))?;
    check_session(expected)?;
    let key = guid(id).context("Invalid render endpoint ID")?;
    let hardware = devices::hardware_id(id);
    ensure!(
        spark(hardware.as_deref()) && attached(key),
        "Select a connected Spark with audio enhancements enabled."
    );
    let dir = directory().context("Cannot find Equalizer APO.")?;
    operate(&dir, key, command)?;
    inspect(id, hardware.as_deref()).context("Could not verify the saved preset")
}

// The marked route is the authority when the hardware has just gone away.
// Never create a link, adopt a different endpoint, or modify another route.
fn restore(dir: &Path, target: Option<&str>) -> Result<bool> {
    let root = fs::read_to_string(dir.join(ROOT))?;
    let Some(key) = root.lines().find_map(|line| line.strip_prefix(MARK)) else {
        return Ok(false);
    };
    let id = format!("{{0.0.0.00000000}}.{key}");
    if guid(&id) != Some(key)
        || !root.contains(&block(key))
        || target.is_some_and(|t| !t.eq_ignore_ascii_case(&id))
    {
        return Ok(false);
    }
    let Some(saved) = read(dir, key)?.filter(|p| p.auto) else {
        return Ok(false);
    };
    let existing = fs::read_to_string(dir.join(PROFILE))?;
    ensure!(
        stored(&existing).is_some(),
        "The live Spark profile is invalid."
    );
    apply(dir, key, Action::Update, &saved.settings)?;
    Ok(true)
}

pub fn restore_default(target: Option<&str>) -> Result<bool> {
    let _guard = WRITES
        .lock()
        .map_err(|_| anyhow::anyhow!("Routing is busy"))?;
    let Some(dir) = directory() else {
        return Ok(false);
    };
    let applied = restore(&dir, target)?;
    if applied {
        EPOCH.fetch_add(1, Ordering::AcqRel);
    }
    Ok(applied)
}

pub fn finish() {
    CLOSING.store(true, Ordering::Release);
    if let Err(e) = restore_default(None) {
        eprintln!("Could not stage Spark default: {e:#}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const KEY: &str = "{6268c4ad-3a45-457c-9bb9-73657aa46593}";
    #[test]
    #[ignore = "Exercises a copy of a linked Spark profile in the target directory"]
    fn verify_local_reconnect() {
        let source = directory().expect("Equalizer APO configuration required");
        let route = fs::read_to_string(source.join(ROOT)).unwrap();
        let key = route.lines().find_map(|l| l.strip_prefix(MARK)).unwrap();
        let id = format!("{{0.0.0.00000000}}.{key}");
        assert_eq!(guid(&id), Some(key));
        assert!(route.contains(&block(key)));
        let original = fs::read(source.join(PROFILE)).unwrap();
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("spark-reconnect-check");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(ROOT), block(key)).unwrap();
        fs::write(dir.join(PROFILE), &original).unwrap();
        let cmd = serde_json::from_str(
            r#"{"action":"save","name":"Custom space + Deep Punch","auto":true}"#,
        )
        .unwrap();
        operate(&dir, key, cmd).unwrap();
        let snapshot = fs::read(file(&dir, key)).unwrap();
        let mut preview = read(&dir, key).unwrap().unwrap().settings;
        preview.spatial.enabled = !preview.spatial.enabled;
        preview.bypass = !preview.bypass;
        preview.eq = !preview.eq;
        preview.preamp = -20.;
        for target in [Some(id.as_str()), None] {
            apply(&dir, key, Action::Update, &preview).unwrap();
            assert_ne!(fs::read(dir.join(PROFILE)).unwrap(), original);
            assert!(restore(&dir, target).unwrap());
            assert_eq!(fs::read(dir.join(PROFILE)).unwrap(), original);
            assert_eq!(fs::read(file(&dir, key)).unwrap(), snapshot);
        }
        assert_eq!(fs::read(source.join(PROFILE)).unwrap(), original);
        assert_eq!(fs::read_to_string(source.join(ROOT)).unwrap(), route);
    }
    #[test]
    fn full_preset_survives_edits_and_only_resets_the_linked_spark() {
        let dir = std::env::temp_dir().join(format!("vela-saved-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(ROOT), STOCK).unwrap();
        let mut current = super::super::tests::setup();
        current.spatial.enabled = true;
        current.spatial.separation = 0.88;
        current.spatial.depth = 0.5;
        current.preamp = -3.5;
        current.pass = Pass::Off;
        apply(&dir, KEY, Action::Link, &current).unwrap();
        let live = || fs::read(dir.join(PROFILE)).unwrap();
        let original = live();
        operate(
            &dir,
            KEY,
            Command::Save {
                name: "Custom space + Deep Punch".into(),
                auto: true,
            },
        )
        .unwrap();
        let saved = read(&dir, KEY).unwrap().unwrap();
        assert_eq!(saved.settings.volume, 1.);
        assert!(!saved.settings.muted);
        let unchanged = fs::read(file(&dir, KEY)).unwrap();
        current.spatial.enabled = false;
        current.preamp = -11.;
        current.balance = -0.4;
        current.width = 1.6;
        current.bands[0].gain = 4.5;
        current.eq = false;
        current.pass = Pass::High;
        current.method = Method::Fir;
        apply(&dir, KEY, Action::Update, &current).unwrap();
        let changed = live();
        assert_ne!(original, changed);
        assert!(!restore(&dir, Some("different device")).unwrap());
        assert_eq!(live(), changed);
        let id = format!("{{0.0.0.00000000}}.{KEY}");
        assert!(restore(&dir, Some(&id)).unwrap());
        assert_eq!(live(), original);
        assert_eq!(fs::read(file(&dir, KEY)).unwrap(), unchanged);
        operate(&dir, KEY, Command::SetDefault { enabled: false }).unwrap();
        apply(&dir, KEY, Action::Update, &current).unwrap();
        assert!(!restore(&dir, None).unwrap());
        assert_eq!(live(), changed);
        operate(&dir, KEY, Command::Recall).unwrap();
        assert_eq!(live(), original);
        assert!(!read(&dir, KEY).unwrap().unwrap().auto);
        operate(&dir, KEY, Command::SetDefault { enabled: true }).unwrap();
        apply(&dir, KEY, Action::Unlink, &current).unwrap();
        assert!(!restore(&dir, None).unwrap());
        let mut invalid = saved;
        invalid.settings.spatial.depth = 2.;
        assert!(invalid.store(&dir, KEY).is_err());
        for item in fs::read_dir(&dir).unwrap() {
            fs::remove_file(item.unwrap().path()).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }
}
