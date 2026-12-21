# System-Wide DSP on the Audiocular Spark

**System DSP** in the header means Vela is linked to the Spark's Windows playback endpoint through [Equalizer APO](https://sourceforge.net/projects/equalizerapo/files/1.4.2/). Changes to spatial audio, EQ, filters, balance, stereo width, and preamp apply to shared Windows audio routed to that endpoint. Quitting Vela leaves the reconnect default active if enabled, otherwise it leaves your last edit active. A track does not need to be open.

Vela keeps saved spatial controls when available. It turns spatial processing off for profiles created before spatial support.

## Launch flags

- `Vela.exe --spark-pulse` — targets the already linked Spark, sets Pulse, and opens the Spatial page. Leaves current EQ, gain, filters, and global bypass as they were.
- `Vela.exe --enable-spark` — links the detected Spark with Vela's current settings after Equalizer APO setup.

Quit any existing Vela instance before passing launch flags. Use the regular executable without flags to recall the last saved settings. Older builds may discard new settings or reject expanded EQ banks — use version 0.5.0 or later to edit Studio profiles.

## Everyday usage

- Choose **Speakers (Audiocular Spark)** in Windows and in any app with its own output selection. Use normal shared playback in Spotify, your browser, or a game. Check **Windows Settings → System → Sound → Audiocular Spark → Audio enhancements** if an effect is missing. Device effects must be enabled.
- **Parametric EQ** has an independent on/off switch. A flat curve, zero preamp, neutral stereo settings, and no pass filter produce no tonal change. Set the preamp low enough to leave headroom for boosts. The player meters show Vela's signal before the system effect.
- **DSP & Filters → Digital filter** selects one optional low-pass or high-pass stage. For lowest latency, use the standard EQ biquads with this stage off or choose IIR. The 257-tap linear-phase FIR has 128 samples of group delay, about 0.33 ms at 384 kHz or 2.67 ms at 48 kHz. These numbers exclude Windows buffers, driver processing, and hardware latency. Narrow low-frequency transitions may need a longer impulse.
- Turn off the **System DSP** header switch to bypass the linked effect temporarily. Changes are written automatically. Wait for **Syncing…** to clear before quitting. Use **DSP & Filters → System-wide DSP** to unlink the Spark. The last profile stays on disk. Unlinking removes Vela's active include and returns Vela playback to its own local processing.
- [Windows exclusive streams and ASIO](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/low-latency-audio) can bypass the Windows mix. Vela applies one local DSP pass to its own exclusive and ASIO streams. Another application's direct or hardware-offloaded route may bypass the effect.

## System dynamics on Spark

The Windows release includes **`VelaDynamics050.dll`**, a separate x64 stereo plug-in using the same processing code as Vela (`src-tauri/src/dsp/dynamics.rs`). With **Player** selected, dynamic bass, adaptive loudness, and limiting affect Vela only. During linked shared playback they run before the Spark system EQ. Vela runs the entire chain locally for exclusive or ASIO playback.

1. For a new installation, copy `VelaDynamics050.dll` into the **`VSTPlugins`** directory under the Equalizer APO installation, normally `C:\Program Files\EqualizerAPO\VSTPlugins`. Windows can request administrator approval. The app installer only places a copy alongside Vela. Select the DLL link in Studio to locate it. Use the supplied `SHA256SUMS.txt` to check your copy.
2. With the Spark linked and Windows enhancements enabled, select **Studio → Dynamics → Spark system**. Enable the limiter or raise either dynamic control. This places the plug-in after Vela’s EQ and filters in the Spark profile. The shared player skips the local copy. When all three controls are off the configuration omits the plug-in.
3. To uninstall, switch to **Player** and replace any reconnect preset that uses system dynamics. Wait for sync, quit Vela, and remove `VelaDynamics050.dll` from `VSTPlugins` when Windows releases it. Installing a DLL alone never activates a filter.

## First setup on another PC

The separate [Equalizer APO x64 installer](https://sourceforge.net/projects/equalizerapo/files/1.4.2/) requires administrator approval. Its [setup script](https://github.com/mirror/equalizerapo/blob/master/Setup/Setup.nsi) sets the machine-wide Windows value `DisableProtectedAudioDG` to `1`, which disables protected audio process mode. Review that change before installing. Vela's link and bypass switches do not change the setting or uninstall Equalizer APO.

In Equalizer APO Device Selector, select only the Spark under playback devices and let the installation test complete. Open Vela, select the Spark, and turn on **System-wide DSP** under **DSP & Filters**. Alternatively, launch `Vela.exe --enable-spark` after setup to link the detected Spark with Vela's current settings. No administrator rights are needed for normal profile edits with the default Equalizer APO configuration permissions.

Vela checks the Spark's USB hardware ID and Windows post-mix registration. The profile is scoped to the current endpoint GUID. Recheck Device Selector if Windows assigns a new GUID to the DAC after a driver change or USB port change. If an old Vela block remains, unlink it before changing ports or remove just the marked Vela block in the Equalizer APO configuration editor after taking a backup.

## Files and recovery

Vela reads Equalizer APO's registered configuration directory, normally `C:\Program Files\EqualizerAPO\config`.

| File | Purpose |
| --- | --- |
| `Vela-before-Spark.bak` | Backup of the original `config.txt` taken on first link |
| `Vela-Spark.txt` | Generated DSP configuration referenced by `config.txt` |
| `Vela-Spark-Preset-{endpoint GUID}.json` | Saved device-scoped preset (entered preset name never becomes a path) |

On first link, Vela replaces the exact factory bass-boost example or appends a marked block after an existing custom configuration. Existing custom filters may stack with Vela. To restore the original configuration exactly, unlink first, preserve any subsequent manual edits, and restore `Vela-before-Spark.bak` to `config.txt`. Removing Vela itself leaves the last system profile in place; Equalizer APO has its own uninstaller.

The [Equalizer APO configuration](https://sourceforge.net/p/equalizerapo/wiki/Configuration%20reference/) references `Vela-Spark.txt`, containing the saved controls and active commands. The native backend writes changes using a staged same-directory replacement. FIR impulses use alternate sets of mono float WAVs for supported rates so changes to the Windows mix rate select the matching impulse. Changes during slider drags are batched independently of the audio buffers.
