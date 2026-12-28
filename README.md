# Maddox Link

PC VR streaming for the **Pico 4** and **Quest 2**, with a **Ground** tab: predictions, world scale, arm length, a velocity boundary mover and space drag.

Maddox Link is its own version of [ALVR](https://github.com/alvr-org/ALVR): the same streaming engine, renamed, with Ground built into the streamer. There are two parts:

| Part | What it is |
|---|---|
| **Maddox Link (PC)** | `Maddox Link.exe` plus the SteamVR driver. It streams SteamVR to the headset and has the Ground tab. |
| **Maddox Link (Pico 4 / Quest 2)** | `MaddoxLink.apk`, the same file for both headsets. It shows up as *Maddox Link* in the headset's app library. |

Both parts must come from the same build.

## Download
Get both files from the latest release on the **[Releases page](../../releases/latest)**:
- `MaddoxLink-Windows.zip` for the PC
- `MaddoxLink.apk` for the Pico 4 or Quest 2

Every push to `main` builds a new release automatically (about 25 minutes).

## Set up the PC
1. Install **SteamVR** from Steam.
2. Unzip **MaddoxLink-Windows** into a folder with a plain path, for example `C:\MaddoxLink`.
3. Run **Maddox Link.exe**. The setup wizard opens the first time: let it add the firewall rules and register the driver with SteamVR.

## Set up the Pico 4
1. On the headset: **Settings → General → About**, tap **Software Version** 7 times, then turn on **USB debugging** in the new **Developer** section.
2. Plug the headset into the PC and accept the USB debugging prompt inside the headset.
3. Install the app: `adb install -r MaddoxLink.apk` (or drag the APK into SideQuest).
4. Open **Maddox Link** on the headset. The first time, click **Trust** next to the headset on the **Devices** tab on the PC.

## Set up the Quest 2
1. Turn on **Developer Mode**: in the Meta Horizon phone app, go to **Menu → Devices → your headset → Headset settings → Developer mode**. (It needs a free Meta developer account.)
2. Plug the Quest into the PC and accept the **Allow USB debugging** prompt inside the headset.
3. Install the app: drag `MaddoxLink.apk` into SideQuest, or run `adb install -r MaddoxLink.apk`.
4. On the headset, open your **App Library**, choose **Unknown Sources** from the filter at the top, and open **Maddox Link**. The first time, click **Trust** next to the headset on the **Devices** tab on the PC.

Use 5 GHz Wi-Fi or Wi-Fi 6, with the PC on a cable to the router if you can.

## Smooth on bad Wi-Fi
Maddox Link starts tuned for a weak connection. When the Wi-Fi struggles it lowers sharpness rather than stuttering:

- **Wi-Fi dip protection:** when frames suddenly take longer to arrive, the bitrate is cut within a few frames (ALVR waits up to a second), then climbs back gently over a few seconds. If the Wi-Fi dips again while it's climbing back, it waits twice as long next time (up to 8×), so a flaky connection stops see-sawing between sharp and stuttery.
- **Adaptive bitrate with headroom:** it uses about 80% of what the connection can carry, between 8 and 90 Mbps, and keeps each frame's travel time under 10 ms.
- **HEVC:** a sharper picture than H.264 at the low bitrates bad Wi-Fi allows.
- **Video and audio over TCP, tracking over UDP:** no smeared frames from lost packets, and a late packet never delays your head or hand tracking.
- **No lag build-up:** at most about 80 ms of video can queue on the PC. Past that it skips to a fresh frame.
- **A slightly bigger jitter buffer on the headset** (3 frames), plus a priority tag that routers with WMM use to send the stream first.

Switch profiles in the **Ground** tab (Connection card) or **Settings → Presets → Wi-Fi**:

| Profile | Use it when |
|---|---|
| **Terrible Wi-Fi (most stable)** | Bad Wi-Fi still stutters. 5–50 Mbps using about 65% of the connection, each frame's travel time kept under 6 ms, a 4-frame buffer on the headset, a faster and deeper cut when the Wi-Fi dips, a longer wait (1.5 s, growing up to 10 s if it keeps dipping) before sharpening again, and at most one keyframe every 300 ms so recovering from a dip doesn't cause the next one. Blurrier, but it keeps moving. |
| **Bad Wi-Fi (smooth)** | The default. |
| **Good Wi-Fi (sharpest)** | Your router is close and fast. Everything on UDP, higher bitrate, less buffering. |
| **USB cable** | The headset is plugged into the PC. Turn on **Wired Connection** in the Devices tab too. This is the one that really feels like a link cable. |

No software can make a weak Wi-Fi signal carry as much as a cable. What helps most physically: 5 GHz or Wi-Fi 6, the router in the same room as you, the PC plugged into the router with an Ethernet cable, and nobody else streaming on the network.

If Bad Wi-Fi still stutters, try Terrible Wi-Fi. If it feels laggy rather than stuttery, try Good Wi-Fi, which uses UDP. The Statistics tab shows the bitrate and latency as you play.

## The Ground tab
| Control | What it does |
|---|---|
| **Predictions** (0–150 ms) | Pushes your controllers ahead along their swing. |
| **World scale** (0.5–2×) | Above 1× the world looks bigger and you feel smaller. Below 1× you feel bigger. |
| **Arm length** (0.5–2×) | Moves your hands further from (or closer to) your head. |
| **Velocity boundary mover** | When a controller goes faster than the **threshold**, your headset jumps **distance** metres (up to 5 m) the way it's facing, like a quick teleport. **Cooldown** limits how often. **Stop drag-back** (on by default) keeps your hands where they are until they swing forward through the air, so games like Gorilla Tag don't pull you back through a hand touching the ground. **Follow head up/down** also moves you vertically when you look up or down. You can also pick the hand (Either / Left / Right / Both at once) and other directions (**Push-off**, **Swing direction**). |
| **Space drag** | Hold the chosen button and pull the world like you're grabbing it. |
| **Reset position** | Puts you back where the boundary mover and space drag started. |
| **Connection** | The Wi-Fi profiles from the section above, so you can switch without leaving the tab. |

Everything applies instantly while you play, and the live panel shows each hand's speed against the threshold and a top-down map of how far you've been moved.

Your headset's own boundary still protects you. SteamVR's chaperone won't line up with your room after you've been moved, so use **Reset position** to snap back. Ground changes how you move in every game, so games with anti-cheat may see it as cheating: private lobbies are the safe place to use it.

## What changed from ALVR
- `alvr/server_core/src/tracking/ground.rs`: the Ground logic. It runs on every tracking packet, after recentering and before poses go to SteamVR.
- `alvr/dashboard/src/dashboard/components/ground.rs`: the Ground tab.
- `alvr/session/src/settings.rs`: the `ground` settings (all real-time), Wi-Fi dip protection, and defaults tuned for bad Wi-Fi.
- `alvr/server_core/src/bitrate.rs`: Wi-Fi dip protection (`DipGuard`).
- `alvr/dashboard/.../presets/builtin_schema.rs`: the Wi-Fi preset.
- Name, icons and app ID (`com.maddox.link`), so it installs next to ALVR instead of replacing it.
- `.github/workflows/build-maddox-link.yml`: builds the PC zip and the headset APK.

ALVR's own readme is in [README-ALVR.md](README-ALVR.md). Maddox Link keeps ALVR's MIT licence ([LICENSE](LICENSE)).
