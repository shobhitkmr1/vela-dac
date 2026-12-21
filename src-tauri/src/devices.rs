use anyhow::{bail, ensure, Result};
use serde::{Deserialize, Serialize};
use std::ptr;
use windows::{
    core::{HSTRING, PWSTR},
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, FunctionDiscovery::*},
        Foundation::PROPERTYKEY,
        Media::{
            Audio::{Endpoints::IAudioEndpointVolume, *},
            KernelStreaming::KSDATAFORMAT_SUBTYPE_PCM,
            Multimedia::KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
        },
        System::Com::{StructuredStorage::*, *},
    },
};

pub struct Apartment;
impl Apartment {
    pub fn open() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Format {
    pub rate: u32,
    pub bits: u16,
    pub container: u16,
    pub float: bool,
    pub channels: u16,
}

#[derive(Serialize, Debug)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub usb: bool,
    pub hardware: Option<String>,
    pub default: bool,
    pub mix: Option<Format>,
    pub volume: Option<Volume>,
    pub spark: Option<crate::apo::Status>,
}

#[derive(Serialize, Debug)]
pub struct Inventory {
    pub devices: Vec<Device>,
    asio: Vec<String>,
    ports: Vec<String>,
}

#[derive(Serialize, Debug)]
pub struct Volume {
    scalar: f32,
    muted: bool,
    db: f32,
    hardware: bool,
}

#[derive(Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Shared,
    Exclusive,
    Asio,
}

pub fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe { Ok(CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?) }
}

pub fn device(id: &str) -> Result<IMMDevice> {
    unsafe { Ok(enumerator()?.GetDevice(&HSTRING::from(id))?) }
}

pub fn client(d: &IMMDevice) -> Result<IAudioClient> {
    unsafe { Ok(d.Activate(CLSCTX_ALL, None)?) }
}

// All callers pass strings allocated by the MMDevice or PROPVARIANT APIs.
unsafe fn take_string(p: PWSTR) -> String {
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.as_ptr().cast()));
    s
}

fn property(d: &IMMDevice, key: &PROPERTYKEY) -> Option<String> {
    unsafe {
        let mut prop = d.OpenPropertyStore(STGM_READ).ok()?.GetValue(key).ok()?;
        let value = PropVariantToStringAlloc(&prop).ok().map(|p| take_string(p));
        let _ = PropVariantClear(&mut prop);
        value.filter(|s| !s.is_empty())
    }
}

pub fn hardware_id(id: &str) -> Option<String> {
    unsafe {
        let mut node = 0;
        if CM_Locate_DevNodeW(
            &mut node,
            &HSTRING::from(format!(r"SWD\MMDEVAPI\{id}")),
            CM_LOCATE_DEVNODE_NORMAL,
        ) != CR_SUCCESS
        {
            return None;
        }
        let mut first = None;
        for _ in 0..12 {
            let mut parent = 0;
            if CM_Get_Parent(&mut parent, node, 0) != CR_SUCCESS {
                break;
            }
            node = parent;
            let mut buf = [0u16; 512];
            if CM_Get_Device_IDW(node, &mut buf, 0) != CR_SUCCESS {
                break;
            }
            let s = String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0)?])
                .to_ascii_uppercase();
            // Retain bus and model, excluding the unique serial/instance.
            let model = s.split('\\').take(2).collect::<Vec<_>>().join("\\");
            if model.starts_with(r"USB\VID_") {
                return Some(model);
            }
            if model.starts_with(r"BTH") || model.starts_with(r"PCI\") {
                break;
            }
            if first.is_none() {
                first = Some(model);
            }
        }
        first
    }
}

pub fn volume(d: &IMMDevice, scalar: Option<f32>, muted: Option<bool>) -> Result<Volume> {
    unsafe {
        let v: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None)?;
        if let Some(x) = scalar {
            ensure!((0.0..=1.0).contains(&x), "Invalid endpoint level");
            v.SetMasterVolumeLevelScalar(x, ptr::null())?;
        }
        if let Some(m) = muted {
            v.SetMute(m, ptr::null())?;
        }
        Ok(Volume {
            scalar: v.GetMasterVolumeLevelScalar()?,
            muted: v.GetMute()?.as_bool(),
            db: v.GetMasterVolumeLevel()?,
            hardware: v.QueryHardwareSupport().unwrap_or(0) & 1 != 0,
        })
    }
}

pub fn scan() -> Result<Inventory> {
    let _com = Apartment::open()?;
    let mut devices = vec![];
    unsafe {
        let e = enumerator()?;
        let default = e
            .GetDefaultAudioEndpoint(eRender, eMultimedia)
            .and_then(|d| d.GetId())
            .map(|p| take_string(p))
            .unwrap_or_default();
        let list = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..list.GetCount()? {
            let Ok(d) = list.Item(i) else { continue };
            let Ok(p) = d.GetId() else { continue };
            let id = take_string(p);
            let name = property(&d, &PKEY_Device_FriendlyName)
                .or_else(|| property(&d, &PKEY_DeviceInterface_FriendlyName))
                .unwrap_or_else(|| format!("Audio output {}", i + 1));
            let hardware = hardware_id(&id);
            let usb = hardware.as_ref().is_some_and(|s| s.starts_with(r"USB\"))
                || name.to_uppercase().contains("USB");
            let mix = client(&d).and_then(|c| mix_format(&c)).map(|(_, f)| f).ok();
            devices.push(Device {
                spark: crate::apo::inspect(&id, hardware.as_deref()),
                default: id == default,
                id,
                name,
                usb,
                hardware,
                mix,
                volume: volume(&d, None, None).ok(),
            });
        }
    }
    devices.sort_by_key(|d| (!d.usb, !d.default));
    let asio = maolan_asio::drivers()
        .unwrap_or_default()
        .into_iter()
        .map(|d| d.name)
        .collect();
    Ok(Inventory {
        devices,
        asio,
        ports: crate::hardware::ports(),
    })
}

pub fn mix_format(c: &IAudioClient) -> Result<(WAVEFORMATEXTENSIBLE, Format)> {
    unsafe {
        let p = c.GetMixFormat()?;
        let mut wave = WAVEFORMATEXTENSIBLE {
            Format: *p,
            ..Default::default()
        };
        let ext = wave.Format.wFormatTag == 0xfffe && wave.Format.cbSize >= 22;
        if ext {
            wave = ptr::read_unaligned(p.cast());
        }
        CoTaskMemFree(Some(p.cast()));
        let w = wave.Format;
        let float = match w.wFormatTag {
            3 => true,
            1 => false,
            0xfffe if ext && { wave.SubFormat } == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT => true,
            0xfffe if ext && { wave.SubFormat } == KSDATAFORMAT_SUBTYPE_PCM => false,
            _ => bail!("The Windows mix format is not linear PCM"),
        };
        let container = w.wBitsPerSample;
        let valid = if ext {
            wave.Samples.wValidBitsPerSample
        } else {
            0
        };
        let bits = if valid == 0 { container } else { valid };
        ensure!(
            matches!(container, 16 | 24 | 32)
                && bits <= container
                && (!float || container == 32)
                && (1..=32).contains(&{ w.nChannels })
                && w.nBlockAlign == w.nChannels * (container / 8),
            "Unsupported Windows mix layout"
        );
        Ok((
            wave,
            Format {
                rate: w.nSamplesPerSec,
                bits,
                container,
                float,
                channels: w.nChannels,
            },
        ))
    }
}

pub const RATES: [u32; 12] = [
    32000, 44100, 48000, 88200, 96000, 176400, 192000, 352800, 384000, 705600, 768000, 22050,
];

fn pcm(rate: u32, bits: u16, container: u16, basic: bool) -> WAVEFORMATEXTENSIBLE {
    let align = container / 4;
    let mut w = WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX {
            wFormatTag: if basic { 1 } else { 0xfffe },
            nChannels: 2,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: rate * align as u32,
            nBlockAlign: align,
            wBitsPerSample: container,
            cbSize: if basic { 0 } else { 22 },
        },
        dwChannelMask: 3,
        SubFormat: KSDATAFORMAT_SUBTYPE_PCM,
        ..Default::default()
    };
    w.Samples.wValidBitsPerSample = bits;
    w
}

pub fn exclusive(c: &IAudioClient, rate: u32, bits: u16) -> Result<(WAVEFORMATEXTENSIBLE, Format)> {
    ensure!(
        RATES.contains(&rate) && matches!(bits, 16 | 24 | 32),
        "Unsupported PCM request"
    );
    let layouts = [(bits, false), (bits, true), (32, false)];
    for &(container, basic) in &layouts[..if bits == 24 { 3 } else { 2 }] {
        let w = pcm(rate, bits, container, basic);
        if unsafe { c.IsFormatSupported(AUDCLNT_SHAREMODE_EXCLUSIVE, &w.Format, None) }.0 == 0 {
            return Ok((
                w,
                Format {
                    rate,
                    bits,
                    container,
                    float: false,
                    channels: 2,
                },
            ));
        }
    }
    bail!("This endpoint rejected the selected exclusive format")
}

pub fn formats(id: &str) -> Result<Vec<Format>> {
    let _com = Apartment::open()?;
    let c = client(&device(id)?)?;
    let mut list = vec![];
    for rate in RATES {
        for bits in [16, 24, 32] {
            if let Ok((_, f)) = exclusive(&c, rate, bits) {
                list.push(f)
            }
        }
    }
    list.sort_by_key(|f| f.rate);
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pcm_layout() {
        let wave = pcm(192000, 24, 32, false);
        assert_eq!({ wave.Format.nBlockAlign }, 8);
        assert_eq!({ wave.Format.nAvgBytesPerSec }, 1536000);
        assert_eq!(unsafe { wave.Samples.wValidBitsPerSample }, 24);
    }
    #[test]
    #[ignore = "Requires Windows audio service"]
    fn enumerate_host() {
        let outputs = scan().unwrap();
        println!("{outputs:#?}");
        for d in outputs.devices {
            println!("{}: {:?}", d.name, formats(&d.id).unwrap());
        }
    }
}
