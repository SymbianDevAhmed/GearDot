# Device registry

This page is generated from `assets/devices/catalog.json`. Do not edit it by hand: run `GEARDOT_UPDATE_DOCS=1 cargo test` after changing the catalogue.

The registry holds 220 USB endpoints for 148 models. 1 models are verified on hardware, 1 more are partly verified, 26 are reported working and 120 are unverified.

- **Model code** is shared by every receiver and cable of one model.
- **Battery** names GearDot's built-in reader. *Shared readers* means the bundled BatteryHub, W.D.B.M or HeadsetControl readers, or Windows, supply the level; see [Device compatibility](device-support.md).
- **Status**: *Verified* was tested with GearDot on the device, *Reported* has an upstream or user report, and *Unverified* is listed from published IDs only. *Partly verified* means some of the model's USB IDs were tested.

Bluetooth devices are identified by radio identity and are not listed here.

## Mice

| Model | Model code | Receiver IDs | Cable IDs | Battery | Status |
|---|---|---|---|---|---|
| Akko Dash V9 Ultra | `akko-dash-v9-ultra` | `38EE:000F` | — | Shared readers | Reported |
| Akko V9 Dash Pro | `akko-v9-dash-pro` | `38EE:000C` | — | Shared readers | Reported |
| Ardor Gaming Phantom Pro | `ardor-gaming-phantom-pro` | `3554:F5C4` | — | Shared readers | Unverified |
| Ardor Gaming Phantom Pro V2 | `ardor-gaming-phantom-pro-v2` | `3554:F52D` | — | Shared readers | Unverified |
| Areson wireless mouse | `areson-wireless-mouse` | `25A7:FA07`, `25A7:FA08` | — | Shared readers | Unverified |
| ATK / VXE mouse | `atk-vxe-mouse` | `373B:10C9` | — | Shared readers | Unverified |
| ATK / VXE NK mouse | `atk-vxe-nk-mouse` | `373B:1216` | — | Shared readers | Unverified |
| ATK 8K mouse | `atk-8k-mouse` | `373B:101B`, `373B:11D9`, `373B:11FE`, `373B:1278` | — | Shared readers | Unverified |
| ATK X1 Ultimate 2.0+ | `atk-x1-ultimate-2-0` | `373B:1286` | — | Shared readers | Unverified |
| Attack Shark R11 Ultra | `attack-shark-r11-ultra` | `3554:FB44` | `3554:FB43` | Shared readers | Unverified |
| AULA 8K mouse | `aula-8k-mouse` | `320F:22A0` | — | Shared readers | Reported |
| BenQ ZOWIE DW series | `benq-zowie-dw-series` | `04A5:800A` | — | Shared readers | Unverified |
| BenQ ZOWIE U2 | `benq-zowie-u2` | `04A5:8008` | — | Shared readers | Unverified |
| CompX wireless mouse | `compx-wireless-mouse` | `3554:F5D5` | — | Shared readers | Reported |
| Corsair SABRE v3 PRO | `corsair-sabre-v3-pro` | `1B1C:2B42` | `1B1C:2B43` | Shared readers | Unverified |
| Dark Project ME5 Pro | `dark-project-me5-pro` | `3554:F5BC` | — | Shared readers | Unverified |
| Darmoshark M3 | `darmoshark-m3` | `248A:FF30` | — | Shared readers | Unverified |
| Darmoshark M3S | `darmoshark-m3s` | `248A:FF31` | — | Shared readers | Unverified |
| DriverCore wireless mouse | `drivercore-wireless-mouse` | `373E:0022` | — | Shared readers | Unverified |
| ELECOM BlueLED | `elecom-blueled` | — | `056E:00E5` | Shared readers | Unverified |
| Endgame Gear 4K mouse | `endgame-gear-4k-mouse` | `3367:1970` | — | Shared readers | Unverified |
| Endgame Gear OP1we | `endgame-gear-op1we` | `3367:1961` | — | Shared readers | Unverified |
| FNATIC BOLT | `fnatic-bolt` | `2F0E:0203` | `2F0E:0204` | Shared readers | Unverified |
| Force One Phantom PRO | `force-one-phantom-pro` | `3554:F5CC` | `3554:F5CA` | Shared readers | Unverified |
| Gravastar Mercury X | `gravastar-mercury-x` | `3554:F575` | — | Shared readers | Unverified |
| GravaStar Mercury X PRO | `gravastar-mercury-x-pro` | `3554:F54B` | — | Shared readers | Unverified |
| Hitscan Hyperlight | `hitscan-hyperlight` | `3770:0200`, `3770:0300` | `3770:0100` | Shared readers | Unverified |
| HyperX Pulsefire Haste 2 Wireless | `hyperx-pulsefire-haste-2-wireless` | `03F0:0D97`, `03F0:0F98` | — | Shared readers | Unverified |
| HyperX Pulsefire Haste Wireless | `hyperx-pulsefire-haste-wireless` | `03F0:028E` | — | Shared readers | Unverified |
| HyperX Pulsefire Saga Pro | `hyperx-pulsefire-saga-pro` | `03F0:06BF` | — | Shared readers | Reported |
| Inphic IO Nova SE | `inphic-io-nova-se` | — | `1D57:2015` | Shared readers | Unverified |
| IO Aurora | `io-aurora` | `3554:FB08` | — | Shared readers | Unverified |
| Keychron Nape Pro | `keychron-nape-pro` | `3434:D026` | `3434:0440` | Shared readers | Unverified |
| Kysona M600 | `kysona-m600` | `3554:F57C` | `3554:F57D` | Shared readers | Unverified |
| LAMZU mouse | `lamzu-mouse` | `3554:F50D`, `3554:F510` | `3554:F50F` | Shared readers | Unverified |
| MCHOSE G3 V2 series | `mchose-g3-v2-series` | `3837:4245` | `3837:418C` | Shared readers | Reported |
| MCHOSE K7 V2 Ultra+ | `mchose-k7-v2-ultra` | — | `3837:4028` | Shared readers | Reported |
| MCHOSE wireless mouse | `mchose-wireless-mouse` | `3837:1014`, `3837:1016`, `3837:1018`, `3837:102C`, `3837:102D` | — | Shared readers | Unverified |
| Ninjutso Sora V3 | `ninjutso-sora-v3` | `093A:EB02` | `093A:E010` | Shared readers | Unverified |
| NZXT Lift Elite Wireless | `nzxt-lift-elite-wireless` | `1E71:2101` | `1E71:2129` | Shared readers | Reported |
| Pulsar mouse | `pulsar-mouse` | `3554:F508`, `3554:F509` | `3554:F507` | Shared readers | Unverified |
| Pulsar XS-1 TenZ | `pulsar-xs-1-tenz` | `3710:5406` | `3710:3415` | Shared readers | Unverified |
| Rapoo VT3SE | `rapoo-vt3se` | `24AE:189F` | — | Shared readers | Unverified |
| Rapoo VT9 Air | `rapoo-vt9-air` | `24AE:1200` | — | Shared readers | Unverified |
| Rapoo VT9 PRO | `rapoo-vt9-pro` | `24AE:185A` | — | Shared readers | Unverified |
| RAWM HS receiver | `rawm-hs-receiver` | `1915:2346` | — | Shared readers | Reported |
| Red Square Kiro | `red-square-kiro` | `3554:FB5A` | — | Shared readers | Unverified |
| Redragon M916 / K1NG | `redragon-m916-k1ng` | `3554:F54F` | `3554:F54D` | Shared readers | Unverified |
| ROCCAT Kone Pro Air | `roccat-kone-pro-air` | `1E7D:2C8E` | `1E7D:2C92` | Shared readers | Unverified |
| Scyrox Turbo 8K receiver | `scyrox-turbo-8k-receiver` | `3554:F517` | — | Shared readers | Unverified |
| Scyrox V6 / V8 | `scyrox-v6-v8` | `3554:F5F7` | `3554:F5F6` | Shared readers | Unverified |
| SinoWealth wireless mouse | `sinowealth-wireless-mouse` | `258A:002F` | — | Shared readers | Reported |
| VAXEE 4K receiver | `vaxee-4k-receiver` | `3057:1002` | — | Shared readers | Unverified |
| VAXEE 8K receiver | `vaxee-8k-receiver` | `3057:2001`, `3057:2002` | — | Shared readers | Unverified |
| VAXEE ZYGEN NP-01S V2 | `vaxee-zygen-np-01s-v2` | — | `3057:1011` | Shared readers | Unverified |
| VGN Dragonfly 3 Turbo | `vgn-dragonfly-3-turbo` | `391D:1A20` | — | Shared readers | Unverified |
| VGN Dragonfly F2 Pro Max | `vgn-dragonfly-f2-pro-max` | `3554:FB3E` | — | Shared readers | Unverified |
| VGN Dragonfly F2 Ultra+ | `vgn-dragonfly-f2-ultra` | `3554:FB49` | — | Shared readers | Unverified |
| VGN Dragonfly mouse | `vgn-dragonfly-mouse` | `3554:F505` | `3554:F506` | Shared readers | Unverified |
| VXE Dragonfly R1 | `vxe-dragonfly-r1` | `3554:F58A` | `3554:F58C` | Shared readers | Unverified |
| VXE MAD R | `vxe-mad-r` | `373B:1040`, `373B:104D` | `373B:103F` | GearDot MAD R | Partly verified (2 of 3) |
| VXE R1 SE+ | `vxe-r1-se` | `3554:F58E`, `373B:1085` | `3554:F58F` | Shared readers | Unverified |
| Wireless gaming mouse | `wireless-gaming-mouse` | `25A7:FA7C` | `25A7:FA7B` | Shared readers | Unverified |
| WLMOUSE Beast X | `wlmouse-beast-x` | `36A7:A887` | — | Shared readers | Unverified |
| WLMOUSE Beast X Max | `wlmouse-beast-x-max` | `36A7:A880` | — | Shared readers | Unverified |
| WLMOUSE Beast X Mini | `wlmouse-beast-x-mini` | `36A7:A885` | — | Shared readers | Unverified |
| WLMOUSE Beast X Mini Pro | `wlmouse-beast-x-mini-pro` | `36A7:A868` | — | Shared readers | Unverified |
| Xenta wireless mouse | `xenta-wireless-mouse` | `1D57:FA60`, `1D57:FA65` | — | Shared readers | Unverified |
| YJX mouse | `yjx-mouse` | — | `A8A4:2255` | Shared readers | Unverified |
| YJX wireless mouse | `yjx-wireless-mouse` | `A8A5:2255` | — | Shared readers | Reported |
| Zaopin 1K mouse | `zaopin-1k-mouse` | `3554:F524` | `3554:F526` | Shared readers | Unverified |
| Zaopin 8K mouse | `zaopin-8k-mouse` | `3554:F527` | — | Shared readers | Unverified |

## Keyboards

| Model | Model code | Receiver IDs | Cable IDs | Battery | Status |
|---|---|---|---|---|---|
| Akko Air 01 | `akko-air-01` | `3151:5006` | — | Shared readers | Reported |
| BY wireless keyboard | `by-wireless-keyboard` | `3554:FA09`, `3554:FB40`, `41E4:2001` | — | Shared readers | Unverified |
| CHERRY MX 3.0S Wireless | `cherry-mx-3-0s-wireless` | `046A:00EA` | `046A:00E3` | Shared readers | Reported |
| Evision keyboard | `evision-keyboard` | — | `320F:5055` | Shared readers | Unverified |
| Evision wireless keyboard | `evision-wireless-keyboard` | `320F:5088` | — | Shared readers | Reported |
| MCHOSE wireless keyboard | `mchose-wireless-keyboard` | `3837:3033` | — | Shared readers | Reported |
| PMO / VIA wireless keyboard | `pmo-via-wireless-keyboard` | `36B0:3002` | — | Shared readers | Reported |
| PMO Hub keyboard | `pmo-hub-keyboard` | — | `36B0:3004`, `36B0:3009`, `36B0:3012`, `36B0:302B` | Shared readers | Unverified |
| SONiX wireless keyboard | `sonix-wireless-keyboard` | `0C45:FDFD`, `0C45:FEFC`, `0C45:FEFE` | — | Shared readers | Unverified |
| Tezarre TK63 / Keycool KC-84 | `tezarre-tk63-keycool-kc-84` | `25A7:FA17` | — | Shared readers | Reported |

## Mice and keyboards on shared receivers

| Model | Model code | Receiver IDs | Cable IDs | Battery | Status |
|---|---|---|---|---|---|
| Keychron Link receiver | `keychron-link-receiver` | `3434:D030`, `3434:D031` | — | Shared readers | Unverified |

## Headsets and earbuds

| Model | Model code | Receiver IDs | Cable IDs | Battery | Status |
|---|---|---|---|---|---|
| ASTRO A50 Gen 4 | `astro-a50-gen-4` | `9886:002C` | — | Shared readers | Reported |
| ASUS ROG Pelta | `asus-rog-pelta` | `0B05:1B84` | `0B05:1B82` | Shared readers | Unverified |
| ATK Mercury I / M1 | `atk-mercury-i-m1` | `373B:107C` | — | Shared readers | Unverified |
| ATK N9 Pro | `atk-n9-pro` | `373B:11CB` | `373B:11CA` | Shared readers | Unverified |
| ATK N9 Ultra | `atk-n9-ultra` | `373B:1204` | `373B:1203` | Shared readers | Unverified |
| ATK N9 V2 Pro | `atk-n9-v2-pro` | `373B:12D4` | — | Shared readers | Unverified |
| ATK N9 V2 Ultimate | `atk-n9-v2-ultimate` | `373B:1262` | — | Shared readers | Unverified |
| ATK N9 V2 Ultra | `atk-n9-v2-ultra` | `373B:12D6` | — | Shared readers | Unverified |
| Corsair HS70 Pro Wireless | `corsair-hs70-pro-wireless` | `1B1C:0A4F` | — | Shared readers | Unverified |
| Corsair HS80 MAX Wireless | `corsair-hs80-max-wireless` | `1B1C:0A97` | — | Shared readers | Unverified |
| Corsair HS80 RGB Wireless | `corsair-hs80-rgb-wireless` | `1B1C:0A6B` | — | Shared readers | Unverified |
| Corsair Virtuoso RGB Wireless XT | `corsair-virtuoso-rgb-wireless-xt` | `1B1C:0A64` | — | Shared readers | Unverified |
| Corsair Void Wireless v2 | `corsair-void-wireless-v2` | `1B1C:2A08` | — | Shared readers | Unverified |
| Corsair wireless headset | `corsair-wireless-headset` | `1B1C:0A3D`, `1B1C:0A3E`, `1B1C:0A62` | — | Shared readers | Unverified |
| HECATE G5 Max | `hecate-g5-max` | `35BB:A00B` | `35BB:A211` | Shared readers | Unverified |
| HyperX Cloud Alpha Wireless | `hyperx-cloud-alpha-wireless` | `03F0:098D` | — | Shared readers | Unverified |
| HyperX Cloud Core Wireless | `hyperx-cloud-core-wireless` | `0951:173F` | — | Shared readers | Reported |
| HyperX Cloud Flight | `hyperx-cloud-flight` | `0951:16C4`, `0951:1723` | — | Shared readers | Unverified |
| HyperX Cloud II Core Wireless | `hyperx-cloud-ii-core-wireless` | `03F0:0795`, `03F0:0995` | — | Shared readers | Unverified |
| HyperX Cloud II Wireless | `hyperx-cloud-ii-wireless` | `03F0:018B`, `03F0:0696`, `0951:1718` | — | Shared readers | Unverified |
| HyperX Cloud III S Wireless | `hyperx-cloud-iii-s-wireless` | `03F0:02CC`, `03F0:06BE` | — | Shared readers | Unverified |
| HyperX Cloud III Wireless | `hyperx-cloud-iii-wireless` | `03F0:05B7`, `03F0:0C9D` | — | Shared readers | Unverified |
| HyperX Cloud Stinger 3 Wireless | `hyperx-cloud-stinger-3-wireless` | `03F0:03C6` | — | Shared readers | Unverified |
| HyperX Cloud Stinger Core Wireless | `hyperx-cloud-stinger-core-wireless` | `03F0:0A93`, `03F0:0B93`, `0951:170B`, `0951:1713` | — | Shared readers | Unverified |
| Jabra Link 390 | `jabra-link-390` | `0B0E:2E50`, `0B0E:2E51`, `0B0E:2E56`, `0B0E:2E57` | — | Shared readers | Unverified |
| JBL Quantum 800 | `jbl-quantum-800` | `0ECB:203E` | — | Shared readers | Unverified |
| Logitech ASTRO A20 X | `logitech-astro-a20-x` | `046D:0B35` | — | Shared readers | Reported |
| Logitech ASTRO A50 Gen 5 | `logitech-astro-a50-gen-5` | `046D:0B1C` | — | Shared readers | Unverified |
| Logitech Astro A50 X | `logitech-astro-a50-x` | `046D:0B0B` | — | Shared readers | Reported |
| Logitech G321 LIGHTSPEED | `logitech-g321-lightspeed` | `046D:0B39` | — | Shared readers | Unverified |
| Logitech G325 LIGHTSPEED | `logitech-g325-lightspeed` | `046D:0B21` | — | Shared readers | Unverified |
| Logitech G435 | `logitech-g435` | `046D:0ADF` | — | GearDot G435 | Verified |
| Logitech G522 LIGHTSPEED | `logitech-g522-lightspeed` | `046D:0B18` | — | Shared readers | Unverified |
| Logitech G533 | `logitech-g533` | `046D:0A66` | — | Shared readers | Unverified |
| Logitech G735 | `logitech-g735` | `046D:0AD8` | — | Shared readers | Unverified |
| Logitech PRO X 2 LIGHTSPEED | `logitech-pro-x-2-lightspeed` | `046D:0AF7` | — | Shared readers | Unverified |
| MCHOSE V9 Pro 2 | `mchose-v9-pro-2` | `3837:6011` | — | Shared readers | Reported |
| MCHOSE V9 Turbo+ | `mchose-v9-turbo` | `3837:600A` | — | Shared readers | Unverified |
| MCHOSE X9 | `mchose-x9` | `3837:6045` | — | Shared readers | Unverified |
| MOONDROP GM01 Pro | `moondrop-gm01-pro` | `35D8:0133` | — | Shared readers | Reported |
| QCY H3 Pro | `qcy-h3-pro` | — | `3654:4A55` | Shared readers | Unverified |
| Razer Barracuda X (2022) | `razer-barracuda-x-2022` | `1532:0550`, `1532:0552` | — | Shared readers | Unverified |
| Razer Barracuda X Chroma | `razer-barracuda-x-chroma` | `1532:0574` | — | Shared readers | Unverified |
| Razer BlackShark V2 Pro (2023) | `razer-blackshark-v2-pro-2023` | `1532:0555` | — | Shared readers | Unverified |
| Razer BlackShark V3 | `razer-blackshark-v3` | `1532:057A` | `1532:0579` | Shared readers | Unverified |
| Razer BlackShark V3 X | `razer-blackshark-v3-x` | `1532:057D` | `1532:057C` | Shared readers | Unverified |
| Razer Nari | `razer-nari` | `1532:051C` | — | Shared readers | Unverified |
| RIG WX1 | `rig-wx1` | `047F:C05F` | — | Shared readers | Unverified |
| ROCCAT Syn Max Air | `roccat-syn-max-air` | `1E7D:3A3F` | — | Shared readers | Unverified |
| Sony Gold Wireless | `sony-gold-wireless` | `12BA:0035` | — | Shared readers | Unverified |
| Sony INZONE Buds | `sony-inzone-buds` | `054C:0EC2` | — | Shared readers | Unverified |
| Sony INZONE H5 | `sony-inzone-h5` | `054C:0EBF` | — | Shared readers | Unverified |
| Sony INZONE H9 II | `sony-inzone-h9-ii` | `054C:0FA8` | — | Shared readers | Unverified |
| Sony Platinum Wireless | `sony-platinum-wireless` | `12BA:0050` | — | Shared readers | Unverified |
| SteelSeries Arctis GameBuds | `steelseries-arctis-gamebuds` | `1038:230A` | — | Shared readers | Unverified |
| SteelSeries Arctis GameBuds X | `steelseries-arctis-gamebuds-x` | `1038:2317` | — | Shared readers | Unverified |

## Controllers

| Model | Model code | Receiver IDs | Cable IDs | Battery | Status |
|---|---|---|---|---|---|
| 8BitDo Ultimate 2 Wireless | `8bitdo-ultimate-2-wireless` | `2DC8:310B` | — | Shared readers | Reported |
| DualSense | `dualsense` | — | `054C:0CE6` | GearDot DualSense USB | Unverified |
| DualSense Edge | `dualsense-edge` | — | `054C:0DF2` | GearDot DualSense USB | Unverified |
| GameSir Cyclone 2 | `gamesir-cyclone-2` | — | `3537:100B` | Shared readers | Reported |
| GameSir G7 Pro 8K PC | `gamesir-g7-pro-8k-pc` | `3537:10C6` | `3537:10C5` | Shared readers | Reported |
| GameSir Nova family | `gamesir-nova-family` | `3537:1098` | — | Shared readers | Unverified |
| NVIDIA SHIELD Controller | `nvidia-shield-controller` | — | `0955:7210`, `0955:7214` | Shared readers | Unverified |
| Steam Controller (2015) | `steam-controller-2015` | `28DE:1142` | — | Shared readers | Unverified |
| Steam Controller (2026) | `steam-controller-2026` | `28DE:1304`, `28DE:1305` | `28DE:1302` | Shared readers | Unverified |
