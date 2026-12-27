# Earbud battery coverage

GearDot shows Left, Case and Right in the Earbuds page. No reading means there is no separate reading for that component. Overall battery is shown separately when only a combined level is available. Firmware and connection mode affect which readings a reader receives. A tilde (~) marks a percentage derived from a reported step, such as 10-point Apple proximity levels or 20-point Soundcore levels.

| Brand and models | Connection | GearDot battery coverage |
|---|---|---|
| Apple AirPods and AirPods Pro with supported proximity broadcasts | Bluetooth LE | Left, right and case when broadcast. Broadcast values are stepped. AirPods Max has one battery. |
| Compatible Beats models | Bluetooth LE or Windows battery report | Models such as Beats Flex report one battery. Component readings depend on the individual TWS model and its advertisement. |
| Samsung Galaxy Buds, Buds+, Live, Pro, Buds2, Buds2 Pro, FE, Core, Buds3, Buds3 Pro and Buds3 FE | Bluetooth RFCOMM | Left, right and case when a supported status frame supplies them. Older models can report fewer components. |
| Nothing Ear, Ear (2), Ear (a), Ear (3a) and compatible CMF Buds | Bluetooth RFCOMM | Left, right and case when the model responds with those readings. |
| Sony INZONE Buds | USB receiver, 054C:0EC2 | Left, right and case when the receiver responds. |
| SteelSeries Arctis GameBuds and GameBuds X | USB receivers, 1038:230A and 1038:2317 | Left and right when reported. The reader does not expose the case. |
| Motorola Moto Buds, Buds+ and Buds Bass | Compatible Bluetooth service | Left, right and case when reported. |
| Baseus Eli 10i Fit | Compatible Bluetooth LE service | Left, right and case when reported. |
| HUAWEI FreeArc, FreeBuds 6i, FreeBuds Pro 4 and FreeBuds Pro 5 | Bluetooth RFCOMM | Left, right and case when the device reports them. The Pro readers require live GearDot verification on Windows. |
| Soundcore Life P2 Mini (A3944) | Bluetooth RFCOMM | Experimental Windows reader for stepped left and right readings, shown in 20-point increments. Its documented state response has no case value. |
| Soundcore K20i (A3994) | Windows Bluetooth report, experimental RFCOMM query | Overall battery is available. The experimental reader accepts only a valid two-component reply and labels its levels as approximate. No numeric case reader. |
| Google Pixel Buds and models from Jabra, JBL, Bose, Sony and other brands that emit compatible Fast Pair battery data | Bluetooth LE | Left, right and case only when the reader receives and identifies compatible component notifications from the paired device. |

Other earbuds can use the Windows overall battery report if available. Liberty, Space A40, Life P3, A20i, P20i and Sport X20 are candidates for additional Soundcore readers. The OpenSCQ30 model list is a starting point. Each variant needs a model-specific battery response and transport check.

## Earbud controls

Pin is shared with the Devices page. Disconnect asks the Windows Bluetooth stack to drop the selected classic Bluetooth connection and keeps the pairing. FreeBuds 6i, FreeBuds Pro 4 and FreeBuds Pro 5 have experimental Off, Awareness and Noise canceling controls, named as in the Huawei app. The selected mode is shown after a confirmed response. While the Earbuds page is open and in use, GearDot reads the mode every 10 seconds, so a change made on the phone or the earbuds shows too. The Huawei mode implementation follows the [HuaweiPods command reference](https://github.com/Nshpiter/HuaweiPods/blob/main/app/src/main/java/moe/chenxy/huaweipods/pods/HuaweiAncPackets.kt). The modes are also in the right-click menu of the GearDot icon while one such pair is connected. These Windows actions require live hardware verification.

Samsung Galaxy Buds2, Buds2 Pro, Buds FE, Buds3, Buds3 FE, Buds3 Pro, Buds4 and Buds4 Pro have the same experimental controls with Samsung's names: Off, Ambient sound and Noise canceling, plus Adaptive on Buds3 Pro, Buds4 and Buds4 Pro. GearDot recognises them by their Bluetooth name, such as "Galaxy Buds3 Pro" or "Ahmed's Buds3 Pro", and sends a command only after the earbuds have described themselves in Samsung's own format. The messages follow [GalaxyBudsClient](https://github.com/timschneeb/GalaxyBudsClient) and [BudsControl](https://github.com/gevichiatto/BudsControl), which confirmed them on Buds2 Pro; Adaptive is listed in [this overview](https://github.com/SimonSchubert/omalauncher/issues/542). A user [confirmed the modes on Buds3 Pro](https://github.com/SymbianDevAhmed/GearDot/issues/20#issuecomment-8123550120); the other models have not been tried with GearDot. Earbuds can miss a command shortly after they connect to the PC, so GearDot sends it once more when they do not report the new mode, and writes the reason for a failure to `monitor.log`. Buds+, Buds Live and Buds Pro are left out: they use other messages or another connection.

## References

- [OpenFreebuds FreeBuds Pro 4 Windows support](https://github.com/melianmiko/OpenFreebuds/blob/main/docs/devices/HUAWEI_FreeBuds_Pro_4.md)
- [HuaweiPods device capabilities](https://github.com/Nshpiter/HuaweiPods/blob/main/app/src/main/java/moe/chenxy/huaweipods/pods/DeviceCapabilities.kt)
- [OpenSCQ30 model list](https://github.com/Oppzippy/OpenSCQ30/blob/master/README.md#supported-devices)
- [OpenSCQ30 A3944 five-step battery configuration](https://github.com/Oppzippy/OpenSCQ30/blob/master/lib/src/devices/soundcore/a3944.rs)
- [OpenSCQ30 A3944 state fields](https://github.com/Oppzippy/OpenSCQ30/blob/master/lib/src/devices/soundcore/a3944/packets/inbound/state_update.rs)
- [Soundcore K20i case indicators](https://service.soundcore.com/article-description/soundcore-K20i-Earbuds-FAQ)
- [Google Fast Pair component notifications](https://developers.google.com/nearby/fast-pair/specifications/extensions/batterynotification)
- [Bundled vendor readers](../vendor/wdbm-cpp/src/drivers)

## Verified on hardware

These Bluetooth devices were tested with GearDot 1.0.0 (`main` at `cb421ba`) on Windows on 2026-12-21. Each showed the right name, the Bluetooth connection and a battery level, and the levels matched the vendor apps.

| Device | Battery source | Parts reported |
|---|---|---|
| HUAWEI FreeArc | Device | Overall, left, right, case |
| HUAWEI FreeBuds 6i | Device | Overall, left, right, case |
| soundcore K20i | Device | Overall |
| Soundcore Life P2 Mini | Device or Windows | Overall |
| Logitech G435 (Bluetooth) | Device | Overall, charging state |
| HUAWEI MOUSE CD23 | Windows | Overall |

USB devices tested in the same session are marked *Verified* in the [device registry](device-registry.md).
