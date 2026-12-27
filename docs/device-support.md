# Device compatibility

GearDot identifies the active connection when Windows or the hardware supplies enough evidence. **Wired** indicates a cable-connected controller or a verified wired-only model. **USB** indicates that Windows sees a USB device, while GearDot has not identified it as a receiver. **Dongle** is used for an identified receiver, and **Bluetooth** requires a Bluetooth report. **Wireless** means that wireless operation is reported but the exact radio link is unknown.

GearDot uses descriptive Windows names and falls back to the hardware catalogue for generic names. The catalogue identifies verified cable and receiver endpoints by USB vendor and product ID. A shared receiver gets a family name until Windows or a matching battery reply identifies the model. Generic Bluetooth and HID battery reporting also covers compatible devices outside the catalogue.

Each entry below applies only to the listed connection. A device may be detected without a battery reading. Batteries on wireless devices can still be reported while charging over USB if that model implements it. Wired-only hardware has no battery level to show.

See the [device reference audit](device-reference-audit.md) for the supplied model lists and exact catalogue ID matches.

The [device registry](device-registry.md) lists every catalogued USB ID with its model code and verification status. To report a device, open a [device report](../../../issues/new?template=device-report.yml) with its diagnostic report.

## Newly matched endpoints

- Force One Phantom PRO over its `3554:F5CC` receiver and `3554:F5CA` cable uses the [existing CompX report-8 protocol](https://github.com/ferloom/Wireless-Device-Battery-Monitor/pull/624).
- ROCCAT Kone Pro Air uses the documented read-only battery request on `1E7D:2C8E` (receiver) and `1E7D:2C92` (cable).
- Additional exact CompX IDs cover the Dark Project ME5 Pro, Scyrox Turbo 8K, GravaStar Mercury X PRO, Redragon M916 / K1NG, selected ATK receivers, VXE R1 SE+, and Zaopin 1K endpoints. Readings require the known HID collection and a valid response.
- See [earbud battery coverage](earbud-support.md) for brand, model, connection and component limits.

## Added readers in the current source

| Model | Battery connection |
|---|---|
| Motorola Moto Buds, Baseus Eli 10i Fit | Compatible Bluetooth service. Left, right and case levels appear when the device reports each one. |
| HUAWEI FreeArc, FreeBuds 6i, FreeBuds Pro 4 and Pro 5 | Experimental Bluetooth RFCOMM reader for connected units. Shows left, right and case levels when reported. |
| Sony Gold, Platinum and PULSE 3D | Receiver `12BA:0035`, `12BA:0050` and `054C:0D5E`, respectively. Passive status reports may arrive only when a control, power state or battery level changes. |
| Nintendo Joy-Con L/R | Bluetooth HID `057E:2006` and `057E:2007`. Reports a stepped battery level. |
| NVIDIA SHIELD Controller | HID `0955:7210` and `0955:7214`. Reports the battery in steps of 20%. |
| ELECOM BlueLED, Ninjutso Sora V3 | ELECOM Bluetooth `056E:00E5`. Sora V3 receiver `093A:EB02` or cable `093A:E010`. |
| Corsair SABRE v3 PRO, Logitech G325 LIGHTSPEED | Corsair receiver `1B1C:2B42` or cable `1B1C:2B43`. Logitech receiver `046D:0B21`. |
| Rapoo VT9 PRO 1K, VT9 Air and VT3SE | Receivers `24AE:185A`, `24AE:1200` and `24AE:189F`. |
| ATK Holtek and NearLink | Holtek `373B:10F0`, `10F1`, `1178`. NearLink `373B:108B`, `108C`, `1156`, `1179`, `11B5`. |
| Pulsar Fusion2 | Receiver `3710:5402`, `5403`, `5404` or cable `3710:3401`, `3409`, `3410`. |
| MCHOSE A5 Pro, A5 Pro Max | Receiver `2023:F013`, `F015`, `F018` or cable `2023:F017`, `F019`. |
| VGN V98 Pro V3, V87 V2, N75 V2, V108 | Compatible HID on `258A:024F`, `027F`, `027B` and `391D:2A01`, `2A02`. |
| Selected Rongyuan receivers | Added the `391D:2A07` and `391D:2A0F` receiver IDs to the existing keyboard and mouse reader. |

These implementations are based on the listed HID or Bluetooth protocols. Individual hardware and firmware revisions still require verification. The LAMZU reader on `373E` and `37B0` retries slow feature replies and preserves the explicit receiver sleep status. The bundled HeadsetControl fallback includes the BlackShark V2 Pro PlayStation model on `1532:1014`, subject to a valid numeric battery report.

**Diagnostics → HID battery calibration (advanced)** verifies a direct percentage field on a vendor-defined HID input collection. Enter a percentage from the device or its official app and record a second sample after the battery changes by at least five percentage points. GearDot saves a local calibration only when both samples point to one field in the same collection and report. The monitor also requires repeat reports before displaying a calibrated percentage. Charge state remains unavailable for these readings.

When connection types share a Windows device container, GearDot can use one card and prefer the connection with a current battery reading. A shared model name across USB, a receiver and Bluetooth is insufficient to join the cards. Manual linking remains useful when Windows assigns different device containers.

**Settings → Display settings** enables separate taskbar and edge slider settings for each display. Windows controls the location of native notification-area icons when the indicator falls back to them.

## Controllers

| Brand | Model | Connection and battery support |
|---|---|---|
| GameSir | G7 SE | Wired USB. Detected by its reported model name. No battery. |
| GameSir | G7 Pro 8K PC | 2.4 GHz receiver `3537:10C6` or USB `3537:10C5`, XInput mode. |
| GameSir | Cyclone 2, Nova 2 Lite | Supported 2.4 GHz receiver or USB modes. Check the diagnostic report for the active mode. |
| Redragon | G821 Tophis | USB-C or 2.4 GHz receiver. Named detection when Windows exposes G821 or Tophis. A Windows-reported battery level may be available in XInput mode. Model-specific battery reporting and receiver IDs are pending verification. |
| Microsoft | Xbox wireless controllers | Bluetooth or supported wireless adapter. A precise reading requires a matching Windows battery report. XInput can provide coarse levels. |
| Sony | DualSense, DualSense Edge, DualShock 4 | Supported USB and Bluetooth reports. |
| Nintendo | Switch Pro Controller | Supported Switch Pro HID mode. Generic modes depend on what Windows exposes. |
| Flydigi | Vader 5 Pro, Apex 5, Apex 6 and Apex 6 Pro | Supported USB or receiver IDs and controller modes. |
| 8BitDo | Ultimate 2 Wireless | XInput receiver `2DC8:310B`. Supported D-input USB or Bluetooth modes require matching firmware. |
| 8BitDo | Ultimate 2C Wireless | Supported receiver and controller mode. |
| Valve | Steam Controller (2015) | 2.4 GHz receiver `28DE:1142`, with a live battery report. |
| Amazon | Luna Controller | Bluetooth endpoint `0171:0419`. |
| Hand Held Legend and compatible SInput pads | ProGCC and other supported SInput IDs | HID input reports. Connection is shown when identified independently. |
| Valve | Steam Controller (2026) | Puck receivers `28DE:1304` and `28DE:1305`. A reading depends on the controller sending a battery report. |
| MOJHON / BIGBIGWON | Compatible Storm 2 / Gale 2 | HID reports on `E2B7:122C`. The cable and receiver share the ID. |
| BEITONG | KP20, KP70 | Supported 2.4 GHz receivers. |

## Mice and keyboards

| Brand | Model or family | Connection for battery readings |
|---|---|---|
| Logitech | HID++ mice and keyboards, including compatible MX and G models | Compatible Bluetooth, USB, Bolt, Unifying, LIGHTSPEED or Nano endpoints. |
| VXE | MAD R series (MAD R, MAD R+, MAD R Major, MAD R Major+) | Battery reader for the MAD 1K receiver `373B:104D`, MAD 8K receiver `373B:1040`, and USB endpoint `373B:103F`. It requires the compatible battery response. Select the exact model in the device profile when the shared IDs cannot distinguish the four variants. |
| VXE, ATK | Dragonfly R1 variants, selected NearLink and CompX models, Z87 and V75X keyboards | Supported receiver IDs or cable where implemented. |
| Razer | Compatible Basilisk, Naga, Orochi and BlackWidow models | Supported wireless receivers and cable endpoints. |
| SteelSeries | Aerox 3/5/9, Prime Wireless, Rival 650 and Rival Pro; Apex Pro TKL and Mini Wireless | Supported receivers or USB cables depending on the model. |
| HyperX | Pulsefire Haste 2 Wireless and compatible Haste variants | Supported 2.4 GHz receivers. |
| Corsair | Compatible Dark Core, Ironclaw, Harpoon, Katar, M65, M75 and Scimitar mice; compatible K65, K70 and K100 keyboards | Supported Slipstream receiver or USB cable, depending on the model. |
| ASUS | Selected ROG Gladius, Chakram, Harpe, Keris, Spatha, Azoth and Falchion models | Supported ASUS receiver, OMNI receiver or USB cable. |
| MCHOSE | Selected A, G and K series mice; G75 V2, G87 V2, K99 V3 | Supported mouse receivers and model-specific cables. Listed keyboards can use the shared `3837:3033` receiver. |
| Redragon | M602-KS, M690 Pro, M913 Impact Elite, M915RGB-WL, M916 Pro and K1NG M999 | Supported SinoWealth, Areson, CompX or Evision receivers, depending on the model. |
| VAXEE | Compatible wireless mice | Supported 4K or 8K receiver. |
| Endgame Gear | OP1w 4k v1/v2, XM2w 4k v1/v2 and XM2we | OP1w/XM2w 4k receiver `3367:1970`. XM2we uses its own receiver. |
| Glorious, LAMZU, WLMouse, Pulsar, G-Wolves | Compatible Model O/D, Maya/Atlantis/Thorn, Beast X, X2/Xlite and HTS families | Supported receiver or USB cable, depending on the model. |
| Ninjutso, Rapoo | Sora V2, Ten Air, VT7, VT9 and VT3 Max variants | Supported receiver or cable with the matching model and firmware. |
| AJAZZ | AK820 MAX, AK980 V2, AK992, AJ139 V2 MC, AJ159 APEX, AJ179 Pro and AJ200 Pro | Supported receiver for each model. Selected mice can also report on USB. |
| AULA, EPOMAKER | F75, F87 Pro, F99, F108 Pro and EA75 | Matching 2.4 GHz receiver. |
| Akko | Compatible mice on the Akko 8K receiver | Supported 2.4 GHz receiver. |
| CHERRY | MX 3.0S Wireless | 2.4 GHz receiver `046A:00EA` or USB `046A:00E3`. |
| Keychron | Compatible M-series mice and K5 Max | Compatible Link receiver. K5 Max cable or dongle readings may require specific firmware. |
| VGN | Compatible Dragonfly mice, including Turbo on matching KC2 receivers, S99, V98 and N75 keyboards | Matching receiver or cable on selected models. |
| EWEADN | S9, X23 | Matching receiver and firmware. |
| Cooler Master, NZXT | MM712, MM731, Lift Elite Wireless | Supported receiver or USB cable. |
| HECATE, Darmoshark, DAREU | G5M Pro, selected M3/M3S, EM901X and A980 Pro | Supported receiver or model-specific USB cable. |
| RAWM | Leviathan V4 and compatible mice | RAWM HS receiver `1915:2346`. |
| BenQ ZOWIE | U2 and compatible DW mice (FK2-DW, U2-DW, S2-DW, EC-DW) | U2 receiver `04A5:8008` or DW receiver `04A5:800A`. Level estimated from voltage. |
| FNATIC | BOLT | Receiver `2F0E:0203`. Cable `2F0E:0204` can indicate charging. |
| AULA | X9 Ultra, V9, V9 Max+ | AULA 8K mouse receiver `320F:22A0`. |
| Attack Shark, Delux, Inphic | Compatible X1, X6, R1, X11, M900 Pro, IO Nova SE and IN10 (R) MAX variants | Xenta receivers `1D57:FA60` and `1D57:FA65`. IO Nova SE also has a supported `1D57:2015` cable. |
| Pulsar, Kysona | X2 V2, X2H, X2A, Xlite V3, XS-1 TenZ and M600 | Supported CompX receiver or USB endpoint, including TenZ receiver `3710:5406` and cable `3710:3415`. |
| Scyrox | V6, V8 | 8K receiver `3554:F5F7` or USB cable `3554:F5F6`. |
| Gravastar, IO, Red Square, Ardor Gaming | Mercury X, Aurora, Kiro, Phantom Pro and Phantom Pro V2 | Supported CompX receivers. |
| Smailwolf | RS6 | Compatible YJX 2.4 GHz receiver `A8A5:2255`. |
| Keychron | Nape Pro trackball | Link-KM receiver `3434:D026` or USB cable `3434:0440`. |
| PMO, WOBKEY, CIDOO, URX | Wave 75, Aurora 80, P75, PMO 80, QK61 V2, Core75 and compatible EVO80 | Shared `36B0:3002` 2.4 GHz receiver. Supported PMO cable IDs are `3004`, `3009`, `3012` and `302B` under vendor `36B0`. |
| VGN, VXE, ATK, Feker | S99, V98 Pro, V98pro V2, N75 Pro, VXE75 V2, V87, V75X and Alice80 | Compatible Evision receiver `320F:5088` or cable `320F:5055`. |

Shared chipsets such as CompX, Rongyuan, SONiX and Telink can expose the same USB IDs across multiple brands. The chipset name alone is insufficient to confirm the model or the battery protocol.

## Headsets and earbuds

| Brand | Model or family | Connection for battery readings |
|---|---|---|
| Logitech | G321, G435, G533, G735 and G PRO X 2 | Matching LIGHTSPEED receiver. G435 `046D:0ADF` is a voltage-based estimate. The older G435 receiver `046D:0ACB` is read only after turning on **Read Logitech G435 battery** in Settings, because each read pauses its sound for a second or two. |
| ASTRO | A50 Gen 3/4/5 and A50 X | Supported base station in PC mode. |
| Sony | INZONE H5, H9 II and INZONE Buds | Supported 2.4 GHz receivers. |
| SteelSeries | Arctis 1/7/7+/9, Nova 3P/5/7/Pro Wireless/Pro Omni/Elite and GameBuds / GameBuds X | Supported receiver or base station. GameBuds receivers `1038:230A` and `1038:2317`. |
| HyperX | Cloud Alpha, Cloud Alpha 2, Cloud Core, Cloud Flight, Cloud II and Cloud III wireless families | Supported USB receiver. |
| Corsair | Void, Void Wireless v2, HS70, HS80 and Virtuoso wireless families | Supported USB receiver. Selected models report while plugged in. |
| Razer | Compatible BlackShark, Barracuda, Kraken and Nari models | Supported receiver or USB mode, depending on the specific variant. |
| Audeze | Maxwell and Maxwell 2 | Supported USB cable or receiver, depending on the model. |
| ASUS, JBL | Selected ROG headsets including Pelta, Quantum 350 and Quantum 800 | Matching 2.4 GHz receiver. Pelta also supports USB cable `0B05:1B82`. |
| Jabra, Poly | Compatible Link and Voyager models | Matching Jabra Link or Poly BT600 adapter. |
| ATK, MCHOSE | Selected N9, N9 V2, Mercury I/M1, V9 and X9 headsets | Matching receiver and firmware. First-generation N9 Pro and N9 Ultra also have supported cable endpoints. |
| ROCCAT | Syn Max Air | Receiver `1E7D:3A3F`, voltage-based level. |
| HECATE | G5 Max Wireless | Receiver `35BB:A00B` or USB cable `35BB:A211`. |
| Apple, Beats, Huawei, Soundcore, Samsung, Nothing, CMF | Compatible AirPods and Beats; FreeArc, FreeBuds 6i, FreeBuds Pro 4 and Pro 5, Life P2 Mini, K20i, Galaxy Buds2 Pro, Buds FE, Ear (a), Ear (2), CMF Buds | Bluetooth, with a connected-device battery report. |

Dedicated battery readings remain unconfirmed in GearDot for Flydigi Vader 4 Pro and some headset and keyboard variants. Windows may still detect them through Bluetooth or USB.

GearDot can display other connected Bluetooth accessories when Windows reports their battery level. For an unlisted cable or receiver model, share **Diagnostics → Copy diagnostic report**, the model name, and whether it was connected by cable, Bluetooth or receiver.

## Manufacturer specifications

Connection options and battery reporting in Windows are separate. For example, the Logitech MX Master 3S USB-C cable is for charging while the mouse connects through Bluetooth LE or Logi Bolt. The GameSir G7 SE is wired, while other models in the G7 family have different connections.

- [Logitech MX Master 3S specifications](https://support.logi.com/hc/en-us/articles/5218070669847-Specification-MX-Master-3S)
- [GameSir G7 SE manual](https://gamesir.com/support/manuals/gamesir-g7-se) and [G7 Pro connection FAQ](https://gamesir.com/pages/faq-questions-about-g7-pro)
- [Redragon G821 Tophis specifications](https://novo.redragon.com.br/produto/tophis)
- [VXE MAD R series specifications](https://www.atk.store/products/vxe-mad-r-series-wireless-mouse)

## Connection and battery validation

| Scenario | Automated check |
|---|---|
| Bluetooth peripheral behind a USB Bluetooth radio | The nearest Bluetooth device node establishes the connection type. |
| USB endpoint with “Wireless” in the model name | The name does not turn the USB endpoint into a receiver. |
| Matching USB and Bluetooth model IDs | A USB record cannot consume the Bluetooth battery report. |
| Two identical attached devices | An ambiguous battery reading is left unassigned. |
| A verified receiver with a useful Windows name | The receiver connection and the Windows name survive the battery merge. |
| Controller moves from USB to a dongle | The previous connection's cached battery is not reused. |
| Wired GameSir G7 SE plus an unconfirmed GameSir report | The unconfirmed battery report cannot create another card. |

These checks exercise the connection and battery matching logic with fixtures. Each hardware and firmware combination still requires a physical test.

**Settings → Screen-edge slider** turns on a battery strip at the edge of the screen. Point at a device on the strip and its detail card slides out beside it. **Hover delay** sets how long to point at the edge before the slider opens. With the slider on, point at the preview in the same section to try it.

GearDot matches Bluetooth records by radio identity or Windows device container across the native, BatteryHub and W.D.B.M readers. For uniquely matched readers that omit the container, GearDot can also match the Windows device name.

The Huawei battery reader is based on the [HuaweiPods captured-response tests](https://github.com/Nshpiter/HuaweiPods/blob/main/app/src/test/java/moe/chenxy/huaweipods/pods/HuaweiRfcommResponseParserTest.kt) and [OpenFreebuds’ FreeBuds 6i transport notes](https://github.com/melianmiko/OpenFreebuds/blob/main/docs/devices/HUAWEI_FreeBuds_6i.md). See the [earbud guide](earbud-support.md) for model-specific readers and physical verification status.
