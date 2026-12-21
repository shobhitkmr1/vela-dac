# Vela User Guide

Vela is an MIT-licensed Windows 11 x64 USB DAC controller and stereo player. It runs locally and starts with playback stopped. Version 0.5.1 keeps Vela accessible from the taskbar and the notification area.

## Start listening

Run **Vela.exe** from the portable release directory, or run **Vela_0.5.1_x64-setup.exe** for a per-user installation. Both use Microsoft Edge WebView2. Local builds are unsigned.

1. Select a playback endpoint from the device name on the dashboard. The DAC picture is illustrative. Vela remembers the selected Windows endpoint and prefers an active USB output on first launch.
2. Start in **WASAPI Shared**. Check the Windows volume under **Devices** before listening. The large dial controls Vela alone. Drag vertically or use the arrow keys. Vela caps restored player volume at 65% on launch.
3. Use the folder button to open a stereo or mono WAV, FLAC, MP3, Ogg Vorbis, AAC or M4A file. The source menu also offers 100, 440 and 1,000 Hz sine waves. They run for 15 seconds at −30 dBFS before gain and DSP. Space toggles playback when the page has focus.
4. Use **Equalizer** for frequency, gain, Q and filter type. Drag points in the chart, double-click to zero a band or select a frequency tile for numeric editing. Switch to **11–20** to edit the second bank. The save icon stores both banks when used. The chart shows the combined EQ response before the separate filter and preamp.
5. Choose **DSP & Filters** to set stereo width, balance, digital gain, low-pass or high-pass processing. The default Warm detail profile includes −5 dB of preamp headroom. Reduce preamp gain if the meters reach full scale. The top DSP switch bypasses processing while preserving player volume and mute.

## Windows taskbar and tray

**Keep on taskbar** is the default. Use the title-bar × or `Alt+F4` to minimize Vela. Click the taskbar button to bring it back. Starting Vela again restores the existing window without opening another audio session or reloading the saved preset. If you use launch flags such as `--spark-pulse`, quit the existing instance first.

Right-click the Vela icon beside the clock or in the hidden icons menu for shortcuts to Equalizer, Spatial audio, Sound studio, DSP & Filters, Devices and Settings. Left-click the icon to restore your last view. **Hide to tray** removes the running window from the taskbar until you reopen it. Windows keeps a pinned shortcut available after you quit. To pin on another computer, right-click Vela’s running taskbar button and choose **Pin to taskbar**.

**Settings → When I close Vela** offers Keep on taskbar, Hide to tray and Quit Vela. Minimizing or hiding keeps player audio and live Spark changes active. The optional Windows mix monitor stops in the background. Choose **Quit Vela** in Settings or the tray menu to exit, release the audio stream and restore an enabled reconnect preset. Vela does not automatically start at sign-in. Quit before installing a newer build.

## Sound studio

Your existing Spark preset loads with all new Studio controls neutral. Open **Studio** to adjust the sound. When the Spark is linked, the imaging, headphone profile and both EQ banks go to Windows shared audio. **Reset studio** clears imaging and dynamics while keeping the headphone profile, spatial scene and EQ. Use **Restore** to return to the saved Spark preset. Choose **Save** or **Update** only when you want to replace the reconnect sound.

### A starting point for Custom space + Deep Punch

Try **Bass center** at 65%, **Vocal clarity** at 25%, **Instrument detail** at 30% and **Binaural 3D** at 15%. These are suggestions for listening tests. The factory defaults for these controls remain zero. Compare at similar volumes. If your headphones already have a strong upper midrange, reduce Vocal clarity first.

- **Binaural 3D** models virtual speakers at ±38° using a spherical head, a delayed far-ear path and a high-frequency shadow. It is a generic approximation. Its direct path has no added delay. Use it gently with existing spatial scenes and leave it at zero with another binaural renderer.
- **Bass center** attenuates low-frequency differences between left and right. **Vocal clarity** cuts 310 Hz and lifts 2.48 kHz in the center. **Instrument detail** enhances the side signal around 3.8 kHz. A static trim compensates for the larger of the two boosts. The effect depends on the mix and cannot isolate individual instruments.
- **Dynamic bass** reduces its lift as bass energy increases. **Adaptive loudness** adds bass and treble as program level falls. It follows the signal at the processing stage, independent of any downstream analog volume dial. **Smart limiter** uses linked instantaneous gain reduction and an 85 ms recovery constant with a −1 dBFS sample ceiling. Inter-sample peaks and later processing can exceed that ceiling. Only the signal at this stage is limited.
- Vela renders supported fixed-layout **5.1 and 7.1 files** to headphones during decoding. The center and LFE feed both ears equally. Side and rear feeds use direction-dependent delay, shadow and rear spectral cues. This downmix still runs when downstream DSP is bypassed. A stereo Windows endpoint receives the mix applications send to it. It cannot recover discrete channels or Atmos objects from a stereo signal.

For system-wide dynamics setup on the Audiocular Spark (`VelaDynamics050.dll`), see [SPARK_SYSTEM_DSP.md](SPARK_SYSTEM_DSP.md#system-dynamics-on-spark).

### Headphone correction and metering

Use **Import .txt** for the matching headphone model’s AutoEq `ParametricEQ.txt`. Review the name, filter count and trim, then select **Apply profile**. The profile lives alongside your creative EQ. Vela accepts 1–20 enabled `PK`, `LSC` or `HSC` filters with Q 0.2–10, 20–20,000 Hz and gain within ±12 dB. It accepts a single preamp in the range −30 to 0 dB. It may lower this trim for headroom. Code, includes and other configuration commands are rejected.

- **Player** displays Vela’s render signal. In linked shared mode this is upstream of Equalizer APO. **Windows mix** opens a WASAPI loopback meter only for the selected shared render endpoint while Studio is visible. Its position relative to device effects depends on the driver. Leaving Studio or hiding the app stops monitoring. No audio is stored on disk, sent to a network or read from a microphone.
- Spectrum bars show stereo energy on a −90 to 0 dBFS scale. Solid and dotted lines show mid and side EQ including headphone filters and imaging tone adjustments, before trims. They omit pass filters, crossfeed, room taps, dynamics and physical headphone response. The wireframe animates with audio energy and room settings. It illustrates stereo information, without tracking individual instruments.
- L/R correlation approaches +1 for identical channels and −1 for opposite polarity. Silence and one silent channel display a dash. **Player render** measures elapsed render work divided by block duration, including format conversion. **Buffer** shows the reported player buffer duration. **FIR delay** is the selected filter’s group delay. These are individual components of latency. Windows, other APOs and the DAC can add more time.
- **Settings** offers OLED black, four accent colors and compact mode. Preferences stay on this device.

## Spatial listening

Use stereo headphones or IEMs. Open **Spatial** and select a mode. Each mode turns on spatial audio and changes two controls. **Separation** brings out left and right details above the bass range. **Room depth** mixes in quiet, short reflections. The wireframe reflects width, depth and Vela player activity.

| Mode | Separation | Room depth | Suggested EQ | Listen for |
| --- | ---: | ---: | --- | --- |
| Pulse | 72% | 22% | Beat detail | Kick and snare in the middle, hats and plucks on either side |
| Studio | 35% | 10% | Acoustic | Smaller changes to the existing stereo image |
| Live | 62% | 94% | Live stage | More audible reflections in live recordings |
| Cinema | 88% | 72% | Cinema impact | Wide effects and clear centered dialogue |
| Gaming | 54% | 0% | Footsteps | Side detail without room reflections |

Selecting a mode keeps the current EQ. Use **Try Beat detail** or the equivalent suggestion to pair a curve, or choose any of 24 built-in profiles from the EQ menu. Selecting an EQ curve can lower the preamp to allow for overlapping boosts. It never raises an existing lower preamp. The spatial stage applies its own level trim, shown below the diagram. These adjustments reduce clipping risk but cannot prevent every peak. The spatial switch restores the previous stereo path without changing EQ. Disable Vela spatial audio when another headphone virtualizer or a game's binaural mode is active.

**Play beat demo** starts a quiet 15-second stereo loop and replaces the current player source. Listen for a centered kick with alternating plucked notes and cymbals. The source selector can return to your loaded file. The demo never starts automatically. Use the spatial switch to compare against stereo while listening. A mono source has no lateral detail to separate. The depth control can still add ambience.

The effect uses the existing stereo mix. It does not extract stems, decode [Dolby Atmos objects](https://professionalsupport.dolby.com/s/article/What-are-Beds-and-Objects-in-Dolby-Atmos), or track head movement. The direct path has no added sample delay. Filtered side information, a 0.375 ms delayed shadow signal and early reflections from 5.125 to 13.125 ms mix in parallel. A mono fold-down cancels these spatial additions at neutral balance, apart from the level trim. Total playback latency depends on the driver, Windows, and any other filters.

## Save and recall a complete Spark preset

With **System DSP** linked to the Spark, open **Spatial → Save Spark preset**. One named preset per linked Windows endpoint stores all EQ bands, their Q and filter types, EQ and bypass switches, spatial processing, separation, room depth, preamp, width, balance and the optional digital filter. It leaves player volume, mute and Windows volume alone. The save icon on the Equalizer page still saves just an EQ curve.

Enable **Use on reconnect** to make the combined preset the Spark default. Edits take effect immediately without changing your saved preset. **Restore** recalls the complete sound, and **Update preset** replaces it after confirmation. You can also recall it in the **Spark · EQ and spatial audio** section of the EQ menu. Turn off **Use on reconnect** to keep live edits across sessions and retain the saved preset for manual recall.

When automatic recall is enabled, Vela stages the saved profile on unplug and on normal app exit. It also reloads it on the matching endpoint's return and on app startup. The default works with Vela closed through the existing Equalizer APO route. No startup task or permanent Vela process is needed. A forced exit, a power failure during temporary edits or a profile change from an older Vela build can leave the last edit active until Vela reopens. A USB port change that gives the Spark a new Windows endpoint ID requires relinking and saving a default for that endpoint.

Vela stores the preset in `Vela-Spark-Preset-{endpoint GUID}.json` in the Equalizer APO configuration directory. The name you enter never becomes a path. Unlinking suspends automatic recall and keeps the preset. Restore the link and use **Restore** to load it again.

## Which controls affect which audio?

| Control | Scope |
| --- | --- |
| Devices → Windows volume | Changes the selected Windows endpoint and can affect other applications. The hardware label reflects the endpoint's reported support. |
| Player volume and mute | Vela playback only. |
| Spatial, preamp, EQ, width, balance, FIR and IIR | Shared Spark audio when linked. Vela playback only on other outputs. Preamp is digital gain. |
| Studio imaging and headphone correction | Shared Spark audio when linked, and local playback on other outputs. |
| Adaptive loudness, dynamic bass and smart limiter | Vela playback by default. Select Spark system to run them on the linked shared output with Vela Dynamics installed. |
| Windows mix monitor | Optional visualization of the selected shared playback endpoint. Monitoring has no effect on processing. |
| WASAPI Shared | Uses the current Windows mix format. A reported 32-bit float mix describes the Windows engine, not the DAC's physical converter precision. |
| WASAPI Exclusive | Probes stereo PCM combinations at 16, 24 and 32 bits. The rate and depth selectors show driver-accepted combinations. Opening can still fail when another app owns the endpoint or exclusive mode is disabled. |
| ASIO | Opens an installed matching 64-bit driver on demand. Uses outputs 1 and 2, the negotiated sample rate, driver sample type and preferred buffer size. Stop playback before opening the driver panel. |
| RME hardware filter | Sends a line-output D/A filter command to the explicitly selected ADI-2 MIDI port. It operates independently of Vela playback. |

Vela enumerates active Windows render endpoints and walks their Plug and Play ancestry for USB device IDs. It also checks endpoint names for USB hints. A device must expose a working Windows audio endpoint or an accessible ASIO driver. Manufacturer-specific USB controls require a documented protocol and a matching adapter. Vela cannot promise compatibility with arbitrary firmware.

Opening the exclusive format list can take several seconds. Vela caches the results until refresh or disconnect. Changing output mode or format stops playback. Pausing releases the stream and resumes from the last reported position. Vela never changes the Windows default device or persistent mix format.

ASIO and exclusive streams can bypass Windows software volume. Start with the device output low. Vela processes audio as floating point, resamples when needed and clamps the output to full scale. This version does not claim bit-perfect playback, support native DSD, or correct clock drift across multiple DACs.
