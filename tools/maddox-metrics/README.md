# Maddox Metrics

A Quest panel app that shows the headset's own performance stats live, like OVR Metrics Tool: FPS against the refresh rate, PRED (prediction time), CPU/GPU use and levels, temperature, app and frame times, stale frames, free memory, foveation, swap interval and battery. It also draws a 2-minute FPS + PRED graph and can record everything to a CSV file (saved under `Android/data/com.maddox.metrics/files/`).

The numbers come from the line Meta's runtime writes to the log under the `VrApi` tag once a second while a VR app runs. Reading another app's log lines needs the `READ_LOGS` permission, which Android only lets you grant over ADB, once:

```
adb shell pm grant com.maddox.metrics android.permission.READ_LOGS
```

`keystore/maddox-tools.jks` is a throwaway signing key for this sideloaded tool, kept in the repo so new versions install over old ones and keep that permission. Don't use it for anything published to a store.
