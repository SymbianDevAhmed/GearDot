# Device reference audit

This is a catalogue cross-check of the two device lists supplied for GearDot. A row can cover multiple models and modes. The published identifiers shown below are a lookup aid. The catalogue column lists exact matches against GearDot’s device definitions. A match does not certify the specific model, firmware, interface, battery protocol, or physical connection. Some verified readers live outside the catalogue and recognise devices directly.

Bluetooth, generic HID and Windows gaming input can expose devices even where the catalogue has no entry. A missing percentage means the current connection has no supported battery reading. Shared IDs can refer to different receivers or firmware.

To verify a physical device, record its connection mode, compare it with the vendor app where available, and copy its individual GearDot diagnostic report. Test the battery, charging, reconnection, and sleep behaviours separately.

## Summary

| Source list | Rows reviewed | Rows with exact catalogue IDs |
|---|---:|---:|
| Listed by the reference | 125 | 78 |
| Reported as unsupported by the reference | 160 | 7 |

Exact ID matching checks only the fully written VID:PID pairs in the reference table. It excludes short IDs, interface usages in the FFxx range, and names alone.

## Listed by the reference

| Device or family | Reference VID:PID | Exact catalogue match |
|---|---|---|
| Logitech | — | — |
| SteelSeries | — | — |
| Razer | `1532:051C`, `1532:0555`, `1532:0574`, `1532:0579`, `1532:057A`, `1532:0A49`, `1532:1014` | `1532:051C`, `1532:0555`, `1532:0574`, `1532:0579`, `1532:057A` |
| Razer Barracuda X (2022) | `1532:0550`, `1532:0552` | `1532:0550`, `1532:0552` |
| RAWM | `1915:2346` | `1915:2346` |
| ASUS ROG Pelta | `0B05:1B82`, `0B05:1B84` | `0B05:1B82`, `0B05:1B84` |
| Redragon (Areson) | `25A7:FA07` | `25A7:FA07` |
| Corsair | `1B1C:0A4F` | `1B1C:0A4F` |
| Endgame Gear 4K | `3367:1970` | `3367:1970` |
| MCHOSE keyboards (3033 receiver) | `3837:3033` | `3837:3033` |
| SinoWealth receiver | `258A:002F` | `258A:002F` |
| Corsair (Bragi) | `1B1C:0A64`, `1B1C:0A6B`, `1B1C:0A97`, `1B1C:2A08`, `1B1C:2B22` | `1B1C:0A64`, `1B1C:0A6B`, `1B1C:0A97`, `1B1C:2A08` |
| ATK headsets (serial) | `373B:11CB` | `373B:11CB` |
| AULA / MCHOSE | `291D:385D`, `3554:FA09`, `3554:FB40`, `3837:1001`, `41E4:2001` | `3554:FA09`, `3554:FB40`, `41E4:2001` |
| ATK Mercury | `373B:107C` | `373B:107C` |
| ATK N9 V2 headsets | `373B:1262` | `373B:1262` |
| ATK / VXE | `373B:1216` | `373B:1216` |
| Darmoshark | `248A:FF30`, `248A:FF31` | `248A:FF30`, `248A:FF31` |
| VGN / VXE / ATK keyboards (Evision) | `320F:5055`, `320F:5088` | `320F:5055`, `320F:5088` |
| Pulsar / Kysona / VXE / LAMZU (CompX) | `3554:F505`, `3554:F507`, `3554:F510`, `3554:F58A`, `3554:F58F`, `3554:FB44`, `373B:1085` | `3554:F505`, `3554:F507`, `3554:F510`, `3554:F58A`, `3554:F58F`, `3554:FB44`, `373B:1085` |
| Pulsar XS-1 TenZ | `3710:3415`, `3710:5406` | `3710:3415`, `3710:5406` |
| Scyrox / ATK 8K (CompX) | `3554:F50D`, `3554:F52D`, `3554:F575`, `3554:F5C4`, `3554:F5F6`, `3554:F5F7`, `3554:FB08`, `3554:FB3E`, `3554:FB49`, `3554:FB5A`, `373B:101B`, `373B:11D9` | `3554:F50D`, `3554:F52D`, `3554:F575`, `3554:F5C4`, `3554:F5F6`, `3554:F5F7`, `3554:FB08`, `3554:FB3E`, `3554:FB49`, `3554:FB5A`, `373B:101B`, `373B:11D9` |
| More CompX mice | `3554:F517`, `3554:F54B`, `3554:F58E`, `373B:1286` | `3554:F517`, `3554:F54B`, `3554:F58E`, `373B:1286` |
| CompX mice, unconfirmed | `3554:F53E`, `3554:F5E4`, `3554:FB2A`, `3554:FB40`, `373B:11F4`, `379A:0CEC`, `379A:3319`, `379A:3328` | `3554:FB40` |
| HyperX Pulsefire Haste Wireless | `03F0:028E` | `03F0:028E` |
| VAXEE | `3057:2001` | `3057:2001` |
| Endgame Gear OP1we | `3367:1961` | `3367:1961` |
| LAMZU Paro Aurora / Maya | `37B0:000E` | — |
| AULA mice | `320F:22A0` | `320F:22A0` |
| MCHOSE (newer mice) | `3837:1014`, `3837:4028` | `3837:1014`, `3837:4028` |
| MCHOSE G3 V2 | `3837:418C`, `3837:4245` | `3837:418C`, `3837:4245` |
| AJAZZ AJ139 V2 MC; Smailwolf RS6; VGN Dragonfly 3 Pro | `391D:1A03`, `A8A4:2255`, `A8A5:2255` | `A8A4:2255`, `A8A5:2255` |
| JBL Quantum 800 | `0ECB:203E` | `0ECB:203E` |
| Jabra | `0B0E:2E50` | `0B0E:2E50` |
| Rongyuan receivers | `3151:402D`, `3151:5031` | — |
| SONiX keyboards | `05AC:024F`, `0C45:FDFD`, `0C45:FEFE` | `0C45:FDFD`, `0C45:FEFE` |
| WLMOUSE | `36A7:A886` | — |
| Ninjutso Sora V2 | `1915:AE11`, `1915:AE1C` | — |
| DriverCore mice (VID `373E`) | `373E:0022` | `373E:0022` |
| Flydigi | `37D7:2401`, `37D7:2502` | — |
| BEITONG KP70 | `20BC:5130` | — |
| Sony INZONE H5 | `054C:0EBF` | `054C:0EBF` |
| Sony INZONE H9 II | `054C:0FA8` | `054C:0FA8` |
| Sony PULSE 3D | `054C:0D5E` | — |
| Sony Gold / Platinum wireless headset | `12BA:0035`, `12BA:0050` | — |
| G-Wolves | `33E4:5317` | — |
| Hitscan | `3770:0100`, `3770:0136`, `3770:0200`, `3770:0300` | `3770:0100`, `3770:0200`, `3770:0300` |
| AJAZZ 8K mice, AM Infinity 8K | `3151:5007` | — |
| AJAZZ AJ200 / AJ200P NL AI mice | `363C:ED0A` | — |
| GameSir | `3537:1098`, `3537:10C5`, `3537:10C6` | `3537:1098`, `3537:10C5`, `3537:10C6` |
| HyperX | `03F0:02CC`, `03F0:03C6`, `03F0:06BE` | `03F0:02CC`, `03F0:03C6`, `03F0:06BE` |
| HyperX Cloud II Core Wireless, Cloud III Wireless | `03F0:05B7`, `03F0:0795`, `03F0:0995`, `03F0:0C9D` | `03F0:05B7`, `03F0:0795`, `03F0:0995`, `03F0:0C9D` |
| HyperX Cloud II Wireless | `03F0:018B`, `03F0:0696`, `0951:1718` | `03F0:018B`, `03F0:0696`, `0951:1718` |
| HyperX Pulsefire Saga Pro, Haste 2 Wireless | `03F0:06BF`, `03F0:0D97`, `03F0:0F98` | `03F0:06BF`, `03F0:0D97`, `03F0:0F98` |
| HyperX Cloud Flight | `0951:16C4`, `0951:1723` | `0951:16C4`, `0951:1723` |
| HyperX (older headsets) | `03F0:098D`, `03F0:0A93`, `03F0:0B93`, `0951:170B`, `0951:1713` | `03F0:098D`, `03F0:0A93`, `03F0:0B93`, `0951:170B`, `0951:1713` |
| Logitech G321 | `046D:0B39` | `046D:0B39` |
| Logitech G435 | `046D:0ACB`, `046D:0ADF` | `046D:0ADF` |
| Logitech G PRO X 2, G522, ASTRO A20 X | `046D:0AF7`, `046D:0B18`, `046D:0B35` | `046D:0AF7`, `046D:0B18`, `046D:0B35` |
| Logitech G533 | `046D:0A66` | `046D:0A66` |
| Logitech ASTRO A50 Gen 5 | `046D:0B1C` | `046D:0B1C` |
| ASTRO A50 (Gen 4) | `9886:002C` | `9886:002C` |
| ZOWIE | `04A5:8008`, `04A5:800A` | `04A5:8008`, `04A5:800A` |
| NZXT Lift Elite | `1E71:2101`, `1E71:2129` | `1E71:2101`, `1E71:2129` |
| Keychron | `3434:D030`, `3434:D031` | `3434:D030`, `3434:D031` |
| Keyboards on the "Wireless 2.4G Dongle" | `36B0:3002`, `36B0:3009` | `36B0:3002`, `36B0:3009` |
| Keychron Nape Pro | `3434:0440`, `3434:D026` | `3434:0440`, `3434:D026` |
| ROCCAT | `1E7D:3A3F` | `1E7D:3A3F` |
| FNATIC | `2F0E:0203`, `2F0E:0204` | `2F0E:0203`, `2F0E:0204` |
| Attack Shark / Delux / Inphic | `1D57:2015`, `1D57:FA60`, `1D57:FA65` | `1D57:2015`, `1D57:FA60`, `1D57:FA65` |
| Sony | — | — |
| Steam Controller (2026) | `28DE:1304`, `28DE:1305` | `28DE:1304`, `28DE:1305` |
| Apple | — | — |
| Motorola Moto Buds | — | — |
| JBL Go 3 (and other portable speakers) | — | — |
| Bluetooth | — | — |
| Phones (Bluetooth), **experimental** | — | — |
| Generic HID | — | — |
| Xbox | — | — |
| Logitech ASTRO A50 X | `046D:0B0B` | `046D:0B0B` |
| ATK ZERO and other mice on the "8k NANO dongle-L" | `373B:11FE` | `373B:11FE` |
| MCHOSE L7 Ultra+ | `5253:1020` | — |
| Machenike L7 Mix (L7 Arctic) | `248A:FF4C`, `248A:FF4E` | — |
| DAREU EK75 Pro | `260D:0042`, `260D:0046` | — |
| IPI PIAO mouse | `372E:1014` | — |
| MCHOSE X9 | `3837:6045` | `3837:6045` |
| AJAZZ AK820 MAX, AULA F87 Pro V2C | `0C45:FEFC` | `0C45:FEFC` |
| AJAZZ AJ159P, MEETION mice | `249A:5C2F` | — |
| Logitech G735 | `046D:0AD8` | `046D:0AD8` |
| HyperX Cloud Core Wireless | `0951:173F` | `0951:173F` |
| Audeze Maxwell, Maxwell 2 | `3329:4B19` | — |
| Fractal Design Scape | `36BC:0001` | — |
| Incott 8K receiver | `093A:522C` | — |
| ASUS ROG / TUF mice | `0B05:1949` | — |
| ASUS ROG mice and keyboards on the ROG OMNI RECEIVER | `0B05:1ACE` | — |
| Razer BlackShark V3 X | `1532:057D` | `1532:057D` |
| MCHOSE V9 Pro 2 | `3837:6011` | `3837:6011` |
| MCHOSE V9 Turbo+ | `3837:600A` | `3837:600A` |
| DAREU EM901X; Fantech Helios Go XD5 | `25A7:FA7C`, `260D:1074`, `260D:1090` | — |
| Mice on the Niceboy MW400 receiver | `248A:FA02` | — |
| Fantech Raigor III / II | `1EA7:0066` | — |
| Zaopin and ATK mice (CompX) | `3554:F524`, `3554:F527`, `373B:10C9`, `373B:1278` | `3554:F524`, `3554:F527`, `373B:10C9`, `373B:1278` |
| Razer Kraken V3 Pro | `1532:052C` | — |
| Rapoo VT9 PRO | `24AE:185A` | — |
| Rapoo VT3 Max Gen2 | `24AE:1417` | — |
| Rapoo VT3SE | `24AE:189F` | — |
| Dark Project ME5 Pro | `3554:F5BC` | `3554:F5BC` |
| EWEADN X23 Pro | `04F3:026F` | — |
| ARDOR GAMING Fury V2 | `1D57:FA60` | `1D57:FA60` |
| ROCCAT Kone Pro Air | `1E7D:2C8E`, `1E7D:2C92` | `1E7D:2C8E`, `1E7D:2C92` |
| Redragon M916 / K1NG | `3554:F54D`, `3554:F54F` | `3554:F54D`, `3554:F54F` |
| MCHOSE A5 Ultra | `0BDA:4762` | — |
| VGN Dragonfly Turbo | `391D:1A20` | `391D:1A20` |
| EWEADN S7 / S9 | `372E:1026` | — |
| Rapoo VT9 Air | `24AE:1200` | — |
| MACHENIKE L9 X1 / RK M3 | `372E:1019`, `372E:101F` | — |
| Rapoo VT7 | `24AE:1413`, `24AE:4613` | — |
| Akko 8K receivers | `38EE:000C`, `38EE:000F` | `38EE:000C`, `38EE:000F` |
| Keychron Ultra-Link 8K / M5 | `3434:D028`, `3434:D048` | — |
| HECATE G5 Max | `35BB:A00B`, `35BB:A211` | `35BB:A00B`, `35BB:A211` |
| 8BitDo Ultimate 2 Wireless (X-input dongle) | `2DC8:310B` | `2DC8:310B` |
| QCY H3 Pro (USB mode) | `3654:4A55` | `3654:4A55` |
| MOJHON gamepads | `E2B7:122C` | — |
| Baseus Eli 10i Fit | — | — |
| Force One Phantom PRO | `3554:F5CA`, `3554:F5CC` | `3554:F5CA`, `3554:F5CC` |

## Reported as unsupported by the reference

| Device or family | Reference VID:PID | Exact catalogue match |
|---|---|---|
| Havit Fuxi-H3 and the same dongle in Redragon / Rexus / Ardor headsets | `040B:0897` | — |
| Mad Dog GH750K, IO Graphite 2 Pro Wireless (JieLi dongle), "GAMING HEADSET B2", unbranded G435 look-alike, Attack Shark L80 Pro, "TA3000" headset | `3634:4155`, `4C4A:4155` | — |
| DP-HS-1015 headset | `10D6:B011` | — |
| Bloody MR710 headset | `10D6:4801` | — |
| 8BitDo Ultimate 2C Wireless in X-input mode | `2DC8:310A` | — |
| UGREEN 2.4 GHz receiver | `2B89:0043` | — |
| 8BitDo Retro Mechanical Keyboard receiver | `2DC8:5201` | — |
| Rapoo VT9PRO 4K | `24AE:1211` | — |
| Edifier HECATE G5 Wireless | `35BB:A008` | — |
| "RS 8" / ELECFOX keyboards on `36B0:3005` | `36B0:3005` | — |
| "2.4G Wireless Device" keyboard | `1A2C:7FFF` | — |
| Maono DM40 / DM40 Pro wireless microphone (receiver) | `352F:0405` | — |
| Royal Kludge RK96 (2.4G Wireless Receiver) | `25A7:FA70` | — |
| Unbranded "2.4G Wireless Receiver" mice | `260D:1026`, `3151:3020` | — |
| Mice and keyboards on the "BY" receiver that do not answer the AULA read (e.g. AULA F65, some F75, Redragon K673) | `3554:FA09` | `3554:FA09` |
| Sinowealth "Gaming Keyboard" | `258A:010C` | — |
| Dark Project ALU87A Onionite Wireless ("ONIONITE87_2.4G") | `342D:E411` | — |
| Bloody R36 Ultra | `1956:3001` | — |
| ThinkPad X1 Presenter Mouse, ProtoArc EM11 NL (Bluetooth) | — | — |
| Glorious GHS Wireless InfinitePlay headset | `3794:D005` | — |
| Keychron Q6 HE (and other Keychron QMK keyboards on the cable) | `3434:0B60` | — |
| Corsair Sabre v3 Pro Wireless (Slipstream V2 receiver) | `1B1C:2B42` | — |
| Keychron keyboards on the Keychron Link receiver (stock firmware), e.g. Q1 HE | `3434:D030` | `3434:D030` |
| L90 headset (C-Media dongle) | `0D8C:0371` | — |
| ONIKUMA GT808 headset | `3206:0861` | — |
| "2.4G Wireless Device" mouse | `25A7:FA17` | — |
| Akko Verge S9 Ultra headset | `36EB:1087` | — |
| EKSA E1000 WT headset | `3206:109D` | — |
| HATOR Pulsar 3 Wireless | `379A:3907` | — |
| beyerdynamic MMX 200 Wireless | `2E50:002F` | — |
| Zoom75 Wireless (Meletrix) | `6D66:8888` | — |
| T87 keyboard | `056D:C077` | — |
| Keychron TurboLink 8K receiver | `3434:D05A` | — |
| AJAZZ NJ07 (Bluetooth LE) | — | — |
| VXE V1 (VGN Siren V1) headset | `10D6:0016` | — |
| MCHOSE G11 headset | `3554:FD01` | — |
| Bloody R72 Pro | — | — |
| Logitech G325 LIGHTSPEED headset | `046D:0B21` | — |
| HyperX Cloud Stinger 2 Wireless | `03F0:0D93` | — |
| HyperX Pulsefire Haste 2 S | `03F0:0BB8` | — |
| Razer BlackShark V3 Pro | `1532:0577` | — |
| Ninjutso Sora V3 | `093A:EB02` | — |
| K68 keyboard (Ziyoulang) | `1EA7:0002` | — |
| Royal Kludge S98-ES | `258A:0150` | — |
| AULA Kunlun X5 | `38A6:28F9` | — |
| HATOR Rockfall 3 Wireless | `379A:0300` | — |
| HELLYBERRY HM47 | `379A:A202` | — |
| Corsair K63 Wireless | `1B1C:1B50` | — |
| ASTRO A30 | `9886:0050` | — |
| Poly BT700 adapter | `047F:02E6` | — |
| "GAMING HEADSET B100" | `1024:8087` | — |
| RS322 ROX headset | `4C49:4255` | — |
| SteelSeries Apex Pro Mini Wireless | `1038:1624` | — |
| Keychron K8 Pro (Bluetooth) | — | — |
| IO Airox | `249A:5C2F` | — |
| Keychron Q1 Max | `320F:5088` | `320F:5088` |
| Lenovo Legion M410 Wireless | `17EF:6197` | — |
| Apple Watch Magnetic Charging Cable | `05AC:1392` | — |
| KRUX Plasma Wireless | — | — |
| Ardor Gaming Edge Wireless, Redragon Arrow H858 | `3206:0881` | — |
| ASUS ROG Delta II (2.4 GHz) | `0B05:1AFA` | — |
| Rapoo gaming receiver | `24AE:1416` | — |
| H2015 Pro headset | `3206:0871` | — |
| ATK Phantom ("Wireless mouse 8k dongle-M1") | `373B:12F5` | — |
| RAINY 75 PRO keyboard | `320F:5088` | `320F:5088` |
| AJAZZ AK966 | `320F:5055`, `320F:5088` | `320F:5055`, `320F:5088` |
| HyeKu mouse receiver | `276D:1101` | — |
| HyperX Cloud Flight S | `0951:16EA` | — |
| SteelSeries Prime Mini Wireless | `1038:184A` | — |
| "2.4G Receiver" mouse | `25A7:FA61` | — |
| L30 PRO headset (C-Media dongle) | `0D8C:0370` | — |
| "2.4G Mouse" (Telink receiver) | `248A:FF43` | — |
| MCHOSE G7 Max | `41E4:1001` | — |
| MCHOSE K87 V3 | `3837:1015` | — |
| Ulu Games Reload | `3554:FB35` | — |
| iKF V11 Pro headset | `0E6A:0110` | — |
| XIBERIA K06S headset | `36F9:F002` | — |
| Genius wireless mouse | `0458:0189` | — |
| Keychron B1 Pro (Keychron receiver) | `3434:D027` | — |
| Fantech Kanata WG9 | `32C2:001A` | — |
| 2.4G receivers on `32C2` | `32C2:0018`, `32C2:0066` | — |
| ATK A98 Pro | `373B:1152` | — |
| 8BitDo Ultimate Wireless (X-input dongle) | `2DC8:3106` | — |
| Xbox 360-style controller (Zeroplus dongle) | `0C12:1F12` | — |
| VGN Dragonfly 3 Master+ | `391D:1A05` | — |
| G03 Ultra 8K | `363C:FF9E` | — |
| Keychron C100 HE 8K | `3434:044A` | — |
| "2.4G Wireless Receiver" mouse | `3554:F53C` | — |
| Keyboards on `05AC:024F` without the SONiX channel (e.g. Ardor Gaming KATANA) | `05AC:024F` | — |
| ATK A9 Ultra | `373B:1119` | — |
| Red Square Kiro | `3554:F511` | — |
| "Wireless-Receiver" (Telink) | `248A:5B2F` | — |
| BTP-KP20D controller (X-input dongle) | `20BC:5159` | — |
| OnePlus Buds 3 | — | — |
| HyperX Cloud III Wireless on `0FCC` | `03F0:0FCC` | — |
| AJAZZ NJ07 (Bluetooth) | — | — |
| LAMZU ORCUS | `37B0:0042` | — |
| ASUS ROG Azoth | `0B05:1A83` | — |
| AJAZZ AK820 (`0C45:8009`) | `0C45:8009` | — |
| HATOR Phoenix 2 | `379A:6303` | — |
| H838 headset (Weltrend dongle) | `040B:0802` | — |
| Lunacy One mouse | — | — |
| "Wireless Receiver" mouse (Telink) | `248A:8514` | — |
| SteelSeries Apex Pro TKL Wireless | `1038:1632` | — |
| fifine microphone | `3142:0006` | — |
| Rapoo 2.4G keyboard | `24AE:2015` | — |
| "2.4G Wireless Receiver" mouse (Areson) | `25A7:FA11` | — |
| Crave Pro Wireless headset | `3299:2725` | — |
| Sony INZONE H9 / H7 | `054C:0E53` | — |
| Maono wireless microphone receiver | `352F:041A` | — |
| Plasma 2.4 mouse | `3299:2724` | — |
| ASUS ROG Claymore II | `0B05:196B` | — |
| GT808 gaming headset | `062D:3637` | — |
| Dell Pro KM5221W (keyboard and mouse) | `413C:2514` | — |
| Dell Pro 5 KB526 / MS526 | — | — |
| Razer BlackShark V3 Pro (Xbox) | `1532:0A55` | — |
| Glorious Model D 2 PRO (1K receiver) | `258A:2034` | — |
| ME5 1K Receiver | `3554:F5B9` | — |
| "2.4G Wireless Receiver" mouse | `3554:F548` | — |
| EWEADN Z7 | `3554:F515` | — |
| AULA F75Max | `0C45:800A` | — |
| ATK / NK mice on the 8K NANO dongles | `373B:111A`, `373B:111B`, `373B:11DC` | — |
| MAD68 HE V2, MAD 8K dongle | `373B:1040`, `373B:1125` | `373B:1040` |
| Zircon 660, 660 Pro, 500 G2 | `331A:502D`, `331A:502E`, `331A:503C` | — |
| Redragon ARROW PRO H858 headset | — | — |
| TMKB-M1 | `32C2:0025` | — |
| LED 8K Dongle Gen.2 | `3710:5502` | — |
| Razer Barracuda X (older dongle) | `1532:054E` | — |
| ENDORFY Celeris 1800 | `3738:00BB` | — |
| ENDORFY LIV Plus Wireless | `3299:00A7` | — |
| Machenike G5 Pro | `2345:E02F` | — |
| Razer Nari Ultimate | `1532:051A` | — |
| DAREU A950 PRO | `260D:1114` | — |
| Keychron Q5 Max (on the cable) | `3434:0850` | — |
| Razer Raiju V3 Pro | — | — |
| HyperX Cloud Jet | `03F0:03C0` | — |
| NUBWO NKB108 | `046D:C232` | — |
| Zifriend H61K Pro | `3151:6000` | — |
| "Gaming Keyboard" | `258A:0049` | — |
| 8BitDo controller | `2DC8:3012` | — |
| Lenovo Wireless Mouse | `17EF:60FF` | — |
| AULA SC580 EVO, Fantech KANATA WG9RD | `B6A4:40A1`, `B6A4:40C1` | — |
| AULA S609 | `10D6:DD00` | — |
| Machenike G6 V2 controller | `045E:028E` | — |
| G3M PRO | `320F:706E` | — |
| EGA GH3 Wireless | `0BDA:8752` | — |
| DaiLing G3 | `3654:5055` | — |
| Dekay Orbit M7 | `276D:1902` | — |
| HATOR receiver | `379A:6300` | — |
| Redragon M801P-RGB | `25A7:FA09` | — |
| lunacy one | `C019:1234` | — |
| RAWM HS Receiver | `1915:232B` | — |
| Epomaker HE108 | `3151:5038` | — |
| "2.4G Wireless Receiver" | `3485:103A` | — |
| HyperX Cloud Flight for PS | `03F0:0C8C` | — |
| BenQ ZOWIE mouse | `04A5:8006` | — |
| Ardor Gaming Phantom on `25A7:FA7C` | `25A7:FA7C` | — |
| Gaming headset (Bluetooth and dongle) | — | — |
| HAVİT LİFE NC02H | — | — |
| Epomaker G84 on the "Wireless 2.4G Dongle" | `36B0:3002` | `36B0:3002` |
