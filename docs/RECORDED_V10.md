# VEYRA Recorded V10 experimental build
This side-by-side test uses the sounds of a real Lamborghini Huracán LP610-4,
recorded by Pole Position Production, from the officially free Sonniss
GameAudioGDC 2019 collection. It is **not** an engine recording of the game's
fictional twin-turbo 1001 CV Black Panther; the base 5.2 L V10 car is a real
standard LP610-4. No endorsement is implied.

## Rights and reproducibility

Source library: https://sonniss.com/sound-effects/lamborghini-huracan-2014/
Free original subset and official track list:
https://sonniss.com/gameaudiogdc/
https://docs.google.com/spreadsheets/d/1-McgwdktLVmctBrI4OGbgIBxeCp0A4KyKJzxOOTP6FY/edit?usp=sharing
Licensed archive mirror listed by Sonniss for 2019:
https://ftpmirror.your.org/pub/misc/sonniss2019/individual/Pole%20Position%20-%20Lamborghini%20Huracan%202014/
License: https://sonniss.com/gdc-bundle-license/ (v2.0, 27 August 2026).
The license permits commercial and personal finished games and adaptation,
but prohibits distributing original or adapted audio as effects/sample banks.
No raw audio or prepared PCM bank is included in this repository.
The native APK contains the private prepared bank solely within the
finished playable game. No stand-alone SFX download is offered.

Retrieve the following two source files yourself from the original archive
under the linked terms. Both are stereo 24-bit 96 kHz actual field recordings.

* lamborghini_huracan_t10_ext_bys_gearshifts_left_turn_point_XY_MKH8040.wav (169.748 s)
* lamborghini_huracan_t12_ext_start_idle_blips_off_XY_RSM191.wav (58.158 s)

The preparation script verifies the exact SHA256 of each source. Provide
their containing directory (outside the repo) and a destination outside the
repo; requires ffmpeg, numpy and scipy.

```sh
python3 tools/prepare_recorded_v10.py /local/your-licensed-wavs /local/private/veyra-recorded-bank.pcm
export VEYRA_RECORDED_V10_BANK=/local/private/veyra-recorded-bank.pcm
cargo test --release --locked --features recorded-v10 --lib
VEYRA_EXTRA_FEATURES=recorded-v10 VEYRA_SIDE_BY_SIDE=1 \
VEYRA_DEVICE_TEST_ID=huracan_recorded_v10_20270102 \
VEYRA_DEVICE_TEST_LABEL='VEYRA Recorded V10 Test' VEYRA_COMPRESSED_NATIVE=1 \
bash tools/android.sh
```

No synthetic primary engine tone or artificial backfire is used in the
recorded engine. Source fragments are high-passed for DC/wind, downmixed,
slightly resampled to hold bank frequency stable, overlapped at a matching
engine phase, and gain-normalized. The runtime pitch and level track game
RPM, load, throttle, gear cuts and camera perspective. RPM values are
**estimates** from the continuous V10 bank firing order (2.5/rev), not direct
tachometer measurements; the passing exterior recording may have
Doppler shift. The final 8500 simulated RPM uses modest upward resampling
from the ~7500 estimated recorded anchor. Full-throttle anchors are
recorded driving and release anchors are recorded decreasing RPMs.
Gear/release transients are actual short excerpts of gear-shifts or
blip tails. Do not represent them as individually verified exhaust explosions.
No music, separate sound-effects downloads or model/physics/graphics changes.

The test feature is explicit; builds without it retain the preceding
experimental sound. Existing V8, road, surface, tire, wind, and collision
paths remain unchanged. The official 0.9.13 installation is not touched.
