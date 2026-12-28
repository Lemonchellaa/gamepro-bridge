<div align="center">

<b>Русский</b> | <a href="README.uk.md">Українська</a> | <a href="README.en.md">English</a>

# GamePro Bridge

Геймпад **GamePro GPS13B** как **Xbox 360** в любой игре для Windows: с вибрацией, подсветкой и тачпадом-мышью.

[![версия](https://img.shields.io/github/v/release/Lemonchellaa/gamepro-bridge?label=%D0%B2%D0%B5%D1%80%D1%81%D0%B8%D1%8F&color=4D8DFF)](https://github.com/Lemonchellaa/gamepro-bridge/releases/latest)
[![скачиваний](https://img.shields.io/github/downloads/Lemonchellaa/gamepro-bridge/total?label=%D1%81%D0%BA%D0%B0%D1%87%D0%B8%D0%B2%D0%B0%D0%BD%D0%B8%D0%B9&color=4FB35A)](https://github.com/Lemonchellaa/gamepro-bridge/releases)
![Windows 10 / 11](https://img.shields.io/badge/Windows-10%20%7C%2011-22B8B0)
![Rust](https://img.shields.io/badge/Rust-2021-E09A2B)

<a href="https://github.com/Lemonchellaa/gamepro-bridge/releases/latest/download/GameProBridge.exe"><b>Скачать GameProBridge.exe</b></a>

<img src="docs/images/demo.webp" width="835" alt="Окно программы меняет цвета вслед за подсветкой геймпада">

</div>

GPS13B подключается к компьютеру как геймпад PlayStation 4, а многие игры понимают только Xbox. GamePro Bridge создаёт виртуальный Xbox 360, передаёт на него кнопки и стики, а вибрацию из игры возвращает на геймпад. Это лёгкая замена DS4Windows на Rust: один файл на 3,6 МБ, а в трее он занимает меньше 1 % одного ядра процессора.

## Возможности

- **Вибрация.** Левый и правый моторы работают отдельно, сила от 0 до 150 %, проверка прямо из окна.
- **Кнопки.** Любую можно переназначить, включая курки и нажатие тачпада. Мёртвая зона стиков настраивается.
- **Подсветка.** 12 цветов и свой оттенок, яркость и шесть режимов: «Постоянно», «Дыхание», «Радуга», «Заряд», «Вибрация», «Выключена».
- **Тачпад как мышь.** Курсор, щелчки, перетаскивание и прокрутка двумя пальцами.
- **Заряд.** Процент в окне, а при 30 % и ниже подсветка начинает пульсировать.
- **Связь.** Bluetooth и USB. Обрыв до 15 секунд игра не заметит: виртуальный геймпад остаётся на месте.
- **Окно.** Material 3 Expressive, светлая и тёмная темы, цвета следуют за подсветкой.
- **Обновления.** Программа находит новую версию сама, ставит только с вашего согласия и возвращает прежнюю, если новая не запустилась.

## Скриншоты

<table>
<tr>
<td width="50%" valign="top">

<img src="docs/images/main.png" alt="Главное окно">

**Главное окно**<br>Кнопки, касания и вибрация видны на рисунке геймпада.

</td>
<td width="50%" valign="top">

<img src="docs/images/light.png" alt="Светлая тема">

**Светлая тема**<br>Переключается значком вверху окна.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/images/panel-light.png" alt="Настройка подсветки">

**Подсветка**<br>Яркость, скорость эффекта, свой оттенок и пульсация.

</td>
<td width="50%" valign="top">

<img src="docs/images/panel-touch.png" alt="Настройка тачпада">

**Тачпад**<br>Скорость курсора, щелчок касанием и список жестов.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/images/remap.png" alt="Выбор кнопки Xbox">

**Переназначение**<br>Выберите кнопку на рисунке и её замену в игре.

</td>
<td width="50%" valign="top">

<img src="docs/images/update.png" alt="Окно «Что нового»">

**Обновление**<br>Список изменений видно до установки.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/images/low.png" alt="Низкий заряд">

**Низкий заряд**<br>Индикатор краснеет, подсветка пульсирует.

</td>
<td width="50%" valign="top">

<img src="docs/images/wait.png" alt="Ожидание геймпада">

**Ожидание**<br>Программа подключит геймпад, как только он включится.

</td>
</tr>
</table>

## Установка

1. Установите драйвер [usbip-win2](https://github.com/vadimgrn/usbip-win2/releases). Он создаёт виртуальный геймпад.
2. По желанию установите [HidHide](https://github.com/nefarius/HidHide/releases) и скройте в нём настоящий геймпад, чтобы игры не видели сразу два. В список разрешённых программа добавит себя сама.
3. Скачайте [GameProBridge.exe](https://github.com/Lemonchellaa/gamepro-bridge/releases/latest/download/GameProBridge.exe) в постоянную папку, например `C:\Games\GameProBridge`. Рядом появятся настройки `config.json` и журнал `bridge.log`.
4. Подключите геймпад по Bluetooth: удерживайте **Share + Home**, пока он не начнёт мигать, и выберите «Wireless Controller» в настройках Windows.
5. Запустите программу. Когда в окне появится «Xbox 360», можно играть.

> [!TIP]
> Файл не подписан сертификатом, поэтому Windows может показать предупреждение. Нажмите «Подробнее», затем «Выполнить в любом случае».

> [!WARNING]
> Не запускайте одновременно с DS4Windows: игры увидят два геймпада.

## Жесты тачпада

| Жест | Действие |
| --- | --- |
| Один палец | двигает курсор |
| Два пальца | прокручивают |
| Касание или нажатие | левая кнопка мыши |
| Касание или нажатие двумя пальцами | правая кнопка мыши |
| Нажать и вести | перетаскивание |

## Вопросы

<details>
<summary><b>Как выключить диоды вокруг стиков?</b></summary>

Ими управляет сам геймпад, программе они недоступны. Удерживайте **Options** и нажимайте на крестовине: вниз, чтобы убавить яркость до нуля, вверх, чтобы прибавить, влево или вправо, чтобы сменить эффект. Так написано в [инструкции производителя](https://gamepro.ua/wp-content/uploads/2025/03/instrukcziya-z-ekspluatacziyi-gps13b_t_w-ua.doc).

</details>

<details>
<summary><b>Почему заряд меняется сразу на 10 %?</b></summary>

Точнее геймпад не сообщает. На границе делений его значение колеблется, и программа эти скачки сглаживает.

</details>

<details>
<summary><b>Курсор двигается во время игры</b></summary>

Откройте плитку «Тачпад» и выключите «Мышь».

</details>

<details>
<summary><b>Подойдёт ли другой геймпад?</b></summary>

Программа проверена только на GPS13B по Bluetooth. Она найдёт и другие геймпады, которые представляются как DualShock 4, но их работа не проверялась.

</details>

<details>
<summary><b>Игра не видит геймпад</b></summary>

Убедитесь, что установлен usbip-win2 и в окне написано «Xbox 360». Причина ошибки показана в окне и записана в `bridge.log`.

</details>

## Для разработчиков

Нужен Rust, других зависимостей для сборки нет.

```powershell
cargo build --release
```

Диагностика, снимки окна и выпуск версий описаны в [docs/development.md](docs/development.md). Шрифт Roboto Flex распространяется по лицензии [OFL](assets/fonts/OFL.txt).
