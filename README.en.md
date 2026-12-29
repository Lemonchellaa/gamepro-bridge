<div align="center">

<a href="README.md">Русский</a> | <a href="README.uk.md">Українська</a> | <b>English</b>

# Stickmorph

Use your **GamePro GPS13B** gamepad as an **Xbox 360** controller in any Windows game, with rumble, lighting and a touchpad mouse.

[![version](https://img.shields.io/github/v/release/Lemonchellaa/stickmorph?label=version&color=4D8DFF)](https://github.com/Lemonchellaa/stickmorph/releases/latest)
[![downloads](https://img.shields.io/github/downloads/Lemonchellaa/stickmorph/total?label=downloads&color=4FB35A)](https://github.com/Lemonchellaa/stickmorph/releases)
![Windows 10 / 11](https://img.shields.io/badge/Windows-10%20%7C%2011-22B8B0)
![Rust](https://img.shields.io/badge/Rust-2021-E09A2B)

<a href="https://github.com/Lemonchellaa/stickmorph/releases/latest/download/Stickmorph.exe"><b>Download Stickmorph.exe</b></a>

<img src="docs/images/en/demo.webp" width="835" alt="The app window changes colors along with the gamepad light">

<sub>Before version 0.9.0 the app was called GamePro Bridge.</sub>

</div>

The GPS13B connects to a PC as a PlayStation 4 gamepad, but many games only understand Xbox controllers. Stickmorph creates a virtual Xbox 360 controller, passes buttons and sticks to it, and sends rumble from the game back to the gamepad. It is a lightweight DS4Windows alternative written in Rust: a single 3.6 MB file that uses less than 1% of one CPU core in the tray.

## Features

- **Rumble.** Left and right motors work independently, strength goes from 0 to 150%, and you can test them from the window.
- **Gamepads.** The model is detected automatically. The GPS13B is tested; DualShock 4, DualSense and DualSense Edge support is experimental for now.
- **Buttons.** Remap any of them, including the triggers and the touchpad press. Stick dead zone is adjustable.
- **Lighting.** 12 colors plus a custom hue, brightness, and six modes: steady, breathing, rainbow, battery, rumble and off.
- **Touchpad as a mouse.** Move the cursor, click, drag, and scroll with two fingers.
- **Battery.** See the charge in the window. At 30% and below the light starts to pulse.
- **Connection.** Bluetooth and USB. Games do not notice dropouts of up to 15 seconds because the virtual controller stays connected.
- **Window.** Material 3 Expressive with light and dark themes. Its colors follow the gamepad light.
- **Languages.** English, Ukrainian and Russian, switched with the globe icon.
- **Drivers.** What you need is installed with a button right in the window, no need to look for installers.
- **One gamepad in games.** A single switch hides the real one, so games see only the Xbox 360.
- **Updates.** The app finds new versions by itself, installs them only when you agree, and restores the previous one if the new one fails to start.

## Comparison with DS4Windows

| | Stickmorph 0.4.2 (GamePro Bridge at the time) | DS4Windows Nexus v1 + VIIPER |
| --- | --- | --- |
| Memory in the tray | **2.5 MB** | 75 MB |
| Memory with the window open | **45–53 MB** | 73 MB |
| CPU in the tray, one core | **0.2–1%** | 28% |
| CPU with the window open, one core | **0.4–1.8%** | 16–31% |

<details>
<summary><b>How this was measured</b></summary>

- One Windows 11 PC and one GPS13B over Bluetooth, with the apps run one at a time. Measuring script: [tools/ram.ps1](tools/ram.ps1).
- Memory is shown as Task Manager reports it. The DS4Windows figure adds up two processes: the app itself and VIIPER, which creates the virtual controller.
- Stickmorph was measured in the tray right after starting there, DS4Windows after minimizing its window. Once you open and close the Stickmorph window, about 68 MB stays committed, compared with 168 MB for DS4Windows in the tray.
- Each measurement lasted only 8 seconds, and results will differ on other PCs.
- DS4Windows does more: gyro, macros, profiles and multiple gamepads.

</details>

## Screenshots

<table>
<tr>
<td width="50%" valign="top">

<img src="docs/images/en/main.png" alt="Main window">

**Main window**<br>Buttons, touches and rumble show up on the gamepad drawing.

</td>
<td width="50%" valign="top">

<img src="docs/images/en/light.png" alt="Light theme">

**Light theme**<br>Switch it with the icon at the top of the window.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/images/en/panel-light.png" alt="Lighting settings">

**Lighting**<br>Brightness, effect speed, custom hue and low battery pulse.

</td>
<td width="50%" valign="top">

<img src="docs/images/en/panel-touch.png" alt="Touchpad settings">

**Touchpad**<br>Cursor speed, tap to click and the list of gestures.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/images/en/remap.png" alt="Choosing an Xbox button">

**Remapping**<br>Pick a button on the drawing, then what it does in the game.

</td>
<td width="50%" valign="top">

<img src="docs/images/en/update.png" alt="List of changes">

**Updates**<br>Read what changed before you install.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/images/en/low.png" alt="Low battery">

**Low battery**<br>The indicator turns red and the light pulses.

</td>
<td width="50%" valign="top">

<img src="docs/images/en/wait.png" alt="Waiting for the gamepad">

**Waiting**<br>The gamepad connects as soon as you turn it on.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/images/en/panel-pad.png" alt="About the gamepad">

**About the gamepad**<br>Click the name to correct it or to report what works.

</td>
<td width="50%" valign="top">

<img src="docs/images/en/lang.png" alt="Languages">

**Languages**<br>English, Ukrainian and Russian.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/images/en/drivers.png" alt="Drivers">

**Drivers**<br>The app downloads and installs what is missing.

</td>
<td width="50%" valign="top">

<img src="docs/images/en/hide.png" alt="Hiding the gamepad">

**One gamepad in games**<br>A single switch hides the real one from games.

</td>
</tr>
</table>

## Installation

1. Download [Stickmorph.exe](https://github.com/Lemonchellaa/stickmorph/releases/latest/download/Stickmorph.exe) to a permanent folder such as `C:\Games\Stickmorph`. Settings (`config.json`) and the log (`bridge.log`) are stored next to it.
2. Run the app. If the USBip driver is missing, the app offers to install it: click “Install” and allow it when Windows asks. This driver creates the virtual controller.
3. Optionally install HidHide in the same place: with it, games will not see two gamepads at once.
4. Restart the computer.
5. Pair the gamepad over Bluetooth: hold **Share + Home** until it starts blinking, then choose “Wireless Controller” in Windows settings.
6. Open the app. Once the window says “Xbox 360”, you are ready to play.
7. If you installed HidHide, click “Xbox 360” and turn on “Hide the real gamepad from games”.

While the gamepad is hidden, games cannot see it without the app. Turn the switch off if you want to play without the app or remove it.

To open the driver list at any time, click “Xbox 360” at the top of the window. The app installs tested versions from the authors' pages, [usbip-win2](https://github.com/vadimgrn/usbip-win2) and [HidHide](https://github.com/nefarius/HidHide), and starts an installer only if its checksum matches. It never changes drivers that are already installed. You can also install them by hand.

> [!TIP]
> The file is not code-signed, so Windows may show a warning. Click “More info”, then “Run anyway”.

> [!WARNING]
> Do not run it together with DS4Windows, or games will see two controllers.

## Touchpad gestures

| Gesture | Action |
| --- | --- |
| One finger | moves the cursor |
| Two fingers | scroll |
| Tap or press | left mouse button |
| Tap or press with two fingers | right mouse button |
| Press and move | drag |

## Supported gamepads

| Gamepad | Bluetooth | USB |
| --- | --- | --- |
| GamePro GPS13B | tested | battery and rumble tested |
| DualShock 4 and lookalikes | not tested | virtual gamepad only |
| DualSense, DualSense Edge | not tested | virtual gamepad only |

“Virtual gamepad only” means that Windows saw a fake gamepad sending the same reports. Buttons, rumble, light bar, touchpad and battery passed, but a real one may behave differently. On the DualSense, adaptive triggers, the microphone button and the Edge paddles do not work yet.

Do you have one of these? [Tell us what works](https://github.com/Lemonchellaa/stickmorph/issues/new?template=gamepad-en.yml). You can also open the form from the app by clicking the gamepad name.

## FAQ

<details>
<summary><b>How do I turn off the lights around the sticks?</b></summary>

The gamepad controls them itself and the app cannot reach them. Hold **Options** and use the D-pad: down dims them until they go off, up makes them brighter, left or right changes the effect. This comes from the [manufacturer’s manual](https://gamepro.ua/wp-content/uploads/2025/03/instrukcziya-z-ekspluatacziyi-gps13b_t_w-ua.doc) (in Ukrainian).

</details>

<details>
<summary><b>Why does the charge change by 10% at once?</b></summary>

The gamepad does not report it any more precisely. Its reading wavers between two steps, and the app smooths that out.

</details>

<details>
<summary><b>The cursor moves while I play</b></summary>

Open the “Touchpad” tile and turn off “Mouse”.

</details>

<details>
<summary><b>Will another gamepad work?</b></summary>

See [Supported gamepads](#supported-gamepads). Gamepads with an Xbox (XInput) mode do not need this app because games already see them.

</details>

<details>
<summary><b>The light changes color for a couple of seconds</b></summary>

Steam or a game recolors it when it sees the real gamepad. The app restores your color within 3 seconds. To prevent this completely, install HidHide and turn on “Hide the real gamepad from games” in the driver list.

</details>

<details>
<summary><b>The game does not see the gamepad</b></summary>

Click the label to the right of the gamepad name and check that USBip is installed. A restart is needed after installing the driver. When everything is ready, the window says “Xbox 360”. The reason for an error is shown in the window and written to `bridge.log`.

</details>

<details>
<summary><b>Why is my file called GameProBridge.exe</b></summary>

Before version 0.9.0 the app was called GamePro Bridge. If you updated from such a version, the file keeps its old name so that your shortcuts do not break. This does not affect the app or its updates.

</details>

## For developers

You only need Rust to build it.

```powershell
cargo build --release
```

Diagnostics, window screenshots and the release process are described in [docs/development.md](docs/development.md) (in Russian). The Roboto Flex font is distributed under the [OFL](assets/fonts/OFL.txt).
