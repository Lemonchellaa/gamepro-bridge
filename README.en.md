<div align="center">

<a href="README.md">Русский</a> | <a href="README.uk.md">Українська</a> | <b>English</b>

<h1><img src="docs/images/cover.webp" width="835" alt="Stickmorph: PlayStation buttons turn into Xbox buttons"></h1>

Your PlayStation gamepad becomes an Xbox 360 controller in any Windows game.<br>With rumble, lighting and a touchpad that works as a mouse.

<a href="https://github.com/Lemonchellaa/stickmorph/releases/latest/download/Stickmorph.exe"><img src="docs/images/en/download.png" height="54" alt="Download for Windows"></a>

<sub>Windows 10 and 11. Free, a single 4.4 MB file.</sub>

[![version](https://img.shields.io/github/v/release/Lemonchellaa/stickmorph?label=version&color=4D8DFF)](https://github.com/Lemonchellaa/stickmorph/releases/latest)
[![downloads](https://img.shields.io/github/downloads/Lemonchellaa/stickmorph/total?label=downloads&color=4FB35A)](https://github.com/Lemonchellaa/stickmorph/releases)

</div>

Many Windows games only understand Xbox controllers. Stickmorph creates a virtual Xbox 360 controller, passes your gamepad’s buttons and sticks to it, and sends rumble from the game back. The model is detected automatically.

<div align="center">
<img src="docs/images/en/demo.webp" width="835" alt="The app window with a DualSense, a DualShock 4 and a DualSense Edge changes colors along with the light">
</div>

Not sure you need an app? Start with the [guide “Game not detecting your controller”](https://lemonchellaa.github.io/stickmorph/en/): a Steam setting is often enough.

## Gamepads

| Gamepad | Status |
| --- | --- |
| **DualSense**, **DualSense Edge** | experimental |
| **DualShock 4** | experimental |
| **DualShock 4 compatible** | GamePro GPS13B tested, others should be detected the same way |

You can connect over Bluetooth or USB.

“Experimental” means that buttons, rumble, light bar, touchpad and battery passed on a virtual gamepad sending the same reports, but nobody has tried the app with a real one yet. On the DualSense, adaptive triggers, the microphone button and the Edge paddles do not work yet.

> [!IMPORTANT]
> Do you have a DualShock 4 or a DualSense? [Tell us what works](https://github.com/Lemonchellaa/stickmorph/issues/new?template=gamepad-en.yml), it takes a couple of minutes. You can also open the form from the app by clicking the gamepad name.

Gamepads with an Xbox (XInput) mode do not need this app because games already see them.

## Installation

1. Download [Stickmorph.exe](https://github.com/Lemonchellaa/stickmorph/releases/latest/download/Stickmorph.exe) to a permanent folder such as `C:\Games\Stickmorph` and run it.
2. The app offers to install the USBip driver, which creates the virtual controller. Click “Install” and allow it when Windows asks.
3. Optionally install HidHide in the same place: with it, games will not see two gamepads at once.
4. Restart the computer.
5. Connect the gamepad with a cable or over Bluetooth. For Bluetooth, hold two buttons until the gamepad starts blinking, then choose it in Windows settings:

   | Gamepad | Buttons |
   | --- | --- |
   | DualSense | **Create + PS** |
   | DualShock 4 | **Share + PS** |
   | Compatible ones | usually **Share + Home** |

6. Open the app. Once the window says “Xbox 360”, you are ready to play.
7. If you installed HidHide, click “Xbox 360” and turn on “Hide the real gamepad from games”.

> [!TIP]
> The file is not code-signed, so Windows may show a warning. Click “More info”, then “Run anyway”.

> [!WARNING]
> Do not run it together with DS4Windows, or games will see two controllers.

<details>
<summary><b>More about the drivers</b></summary>

To open the driver list, click “Xbox 360” at the top of the window or open “Settings → Drivers”. The app installs tested versions from the authors’ pages, [usbip-win2](https://github.com/vadimgrn/usbip-win2) and [HidHide](https://github.com/nefarius/HidHide), and starts an installer only if its checksum matches. It never changes drivers that are already installed. You can also install them by hand.

While the gamepad is hidden, games cannot see it without the app. Turn the switch off if you want to play without the app or remove it.

Settings (`config.json`), the connection history (`history.json`) and the log (`bridge.log`) are stored next to the app.

</details>

## What it does

<table>
<tr>
<td width="50%" valign="top">

<img src="docs/images/en/main.png" alt="Rumble">

**Rumble**<br>Left and right motors work independently, strength goes from 0 to 150%. You can test them right in the settings.

</td>
<td width="50%" valign="top">

<img src="docs/images/en/panel-light.png" alt="Lighting">

**Lighting**<br>12 colors plus a custom hue, brightness, and modes: breathing, rainbow, battery, rumble. The window changes color with the gamepad.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/images/en/panel-touch.png" alt="Touchpad as a mouse">

**Touchpad as a mouse**<br>Move the cursor, click, drag, and scroll with two fingers. You can also steer the cursor with the gyroscope by tilting the gamepad.

</td>
<td width="50%" valign="top">

<img src="docs/images/en/remap.png" alt="Your own buttons">

**Your own buttons**<br>Remap any of them, including the triggers and the touchpad press.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/images/en/low.png" alt="Battery">

**Battery**<br>See the charge in the window. At 30% and below the light starts to pulse, and at 15% and 5% you get a warning.

</td>
<td width="50%" valign="top">

<img src="docs/images/en/hide.png" alt="One gamepad in games">

**One gamepad in games**<br>A single switch hides the real one, so games see only the Xbox 360.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/images/en/pet.png" alt="Sticky the pet">

**Sticky the pet**<br>Lives on the main screen: sleeps while the gamepad is off, cheers when you play and gets sad when the battery runs low. You can pet it.

</td>
<td width="50%" valign="top">

<img src="docs/images/en/games.png" alt="Game profiles">

**Game profiles**<br>Each game gets its own buttons, rumble, lighting and sticks. The profile turns on by itself when the game is running.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/images/en/check.png" alt="Gamepad test">

**Gamepad test**<br>Shows every button, stick and trigger live, measures stick drift and keeps a history of dropouts.

</td>
<td width="50%" valign="top">

<img src="docs/images/en/sticks.png" alt="Sticks and triggers">

**Sticks and triggers**<br>Sensitivity of each stick, the dead zone, and the point where a trigger counts as fully pressed.

</td>
</tr>
<tr>
<td colspan="2" valign="top">

<img src="docs/images/en/notify.png" alt="Gamepad notifications">

**Notifications**<br>When the gamepad connects or disconnects, a card with its name and battery level appears in the corner of the screen, in the colors of the light. It does not take focus from the game. To turn it off, open “Settings → App”.

</td>
</tr>
</table>

Also:

- games do not notice Bluetooth dropouts of up to 2 seconds because the virtual controller stays connected;
- a gamepad left idle turns itself off to save the battery, and you choose after how long;
- all settings and profiles can be saved to a file and moved to another computer;
- the app finds new versions by itself, installs them only when you agree, and restores the previous one if the new one fails to start;
- light and dark themes, English, Ukrainian and Russian, starting with Windows and running from the tray.

<details>
<summary><b>Touchpad gestures</b></summary>

| Gesture | Action |
| --- | --- |
| One finger | moves the cursor |
| Two fingers | scroll |
| Tap or press | left mouse button |
| Tap or press with two fingers | right mouse button |
| Press and move | drag |

</details>

<details>
<summary><b>More screenshots</b></summary>

<table>
<tr>
<td width="50%" valign="top">

<img src="docs/images/en/light.png" alt="Light theme">

Light theme

</td>
<td width="50%" valign="top">

<img src="docs/images/en/update.png" alt="What changed, before you update">

What changed, before you update

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/images/en/drivers.png" alt="Installing drivers">

Installing drivers

</td>
<td width="50%" valign="top">

<img src="docs/images/en/panel-pad.png" alt="About the gamepad">

About the gamepad

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/images/en/lang.png" alt="App settings">

Language, theme and other app settings

</td>
<td width="50%" valign="top">

<img src="docs/images/en/wait.png" alt="Waiting for the gamepad">

Waiting for the gamepad

</td>
</tr>
</table>

</details>

## Comparison with DS4Windows

| | Stickmorph | DS4Windows + VIIPER |
| --- | --- | --- |
| Memory in the tray | **2.5 MB** | 75 MB |
| Memory with the window open | **44–46 MB** | 73 MB |
| CPU in the tray, one core | **0.6%** | 28% |
| CPU with the window open, one core | **0.7%**, with the pet 3–6% | 16–31% |

DS4Windows does more: macros and several gamepads at once. Stickmorph is simpler and lighter.

<details>
<summary><b>How this was measured</b></summary>

- Stickmorph 0.9.0 was measured on December 29, 2026, DS4Windows Nexus v1 on December 28. The Windows 11 PC and the gamepad (a GPS13B over Bluetooth) were the same, and the apps ran one at a time. Measuring script: [tools/ram.ps1](tools/ram.ps1).
- Memory is shown as Task Manager reports it. The DS4Windows figure adds up two processes: the app itself and VIIPER, which creates the virtual controller.
- Stickmorph memory was measured right after starting, DS4Windows in the tray after minimizing its window. Once you close the Stickmorph window to the tray, Task Manager shows about 2 MB, but 60–70 MB stays committed. DS4Windows has 168 MB committed in the tray.
- Stickmorph CPU load was counted in processor cycles: the usual Windows time counter is too coarse for it and showed anything from 0 to 3%. DS4Windows was measured with that usual counter.
- The pet arrived in version 0.12.0 and was measured separately on January 2, 2027, without a gamepad. It only moves while the main screen is open and the window is in front. When a game covers the whole window, the app draws nothing.
- Each measurement lasted only 8 seconds, and results will differ on other PCs.

</details>

## FAQ

<details>
<summary><b>The game does not see the gamepad</b></summary>

Click the label to the right of the gamepad name and check that USBip is installed. A restart is needed after installing the driver. When everything is ready, the window says “Xbox 360”. The reason for an error is shown in the window and written to `bridge.log`.

</details>

<details>
<summary><b>The gamepad went silent after I pressed PS</b></summary>

The PS button acts as the Xbox button and opens the Windows Game Bar. While the bar is open, Windows may keep button presses from other apps, Stickmorph included. Close the bar with Win+G. To stop it from opening, turn off opening it with a controller in Settings → Gaming → Game Bar.

</details>

<details>
<summary><b>The cursor moves while I play</b></summary>

Open “Settings → Touchpad” and turn off “Mouse”.

</details>

<details>
<summary><b>The light changes color for a couple of seconds</b></summary>

Steam or a game recolors it when it sees the real gamepad. The app restores your color within 3 seconds. To prevent this completely, install HidHide and turn on “Hide the real gamepad from games” in the driver list.

</details>

<details>
<summary><b>Why does the charge change by 10% at once?</b></summary>

The gamepad does not report it any more precisely. Its reading wavers between two steps, and the app smooths that out.

</details>

<details>
<summary><b>The window calls my gamepad GPS13B, but it is a different model</b></summary>

Compatible gamepads introduce themselves as a DualShock 4, and the app cannot tell them apart. Open “Settings → Gamepad” and choose “Other”. This does not affect how it works.

</details>

<details>
<summary><b>How do I turn off the lights around the sticks on a GPS13B?</b></summary>

The gamepad controls them itself and the app cannot reach them. Hold **Options** and use the D-pad: down dims them until they go off, up makes them brighter, left or right changes the effect. This comes from the [manufacturer’s manual](https://gamepro.ua/wp-content/uploads/2025/03/instrukcziya-z-ekspluatacziyi-gps13b_t_w-ua.doc) (in Ukrainian).

</details>

<details>
<summary><b>Why is my file called GameProBridge.exe?</b></summary>

Before version 0.9.0 the app was called GamePro Bridge. If you updated from such a version, the file keeps its old name so that your shortcuts do not break. This does not affect the app or its updates.

</details>

## For developers

You only need Rust to build it.

```powershell
cargo build --release
```

How the app works, diagnostics, window screenshots and the release process are described in [docs/development.md](docs/development.md) (in Russian). The app is distributed under the [MIT license](LICENSE), the Roboto Flex font under the [OFL](assets/fonts/OFL.txt).

<sub>Unofficial app. DualShock, DualSense, PlayStation and Xbox are trademarks of their owners.</sub>
