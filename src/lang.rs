//! Языки окна. Ключ перевода — русская надпись, поэтому в коде виден обычный текст.

use serde::{Deserialize, Serialize};
use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    Ru,
    Uk,
    En,
}

impl Lang {
    /// Язык и его название, как его пишут носители.
    pub const ALL: [(Lang, &'static str); 3] = [(Lang::Ru, "Русский"), (Lang::Uk, "Українська"), (Lang::En, "English")];

    /// Язык Windows; для остальных языков — английский.
    pub fn system() -> Self {
        Self::from_id(unsafe { GetUserDefaultUILanguage() })
    }

    fn from_id(id: u16) -> Self {
        match id & 0x3FF {
            0x22 => Lang::Uk,
            0x19 => Lang::Ru,
            _ => Lang::En,
        }
    }
}

static NOW: AtomicU8 = AtomicU8::new(0);

pub fn set(l: Lang) {
    NOW.store(l as u8, Relaxed);
}

pub fn get() -> Lang {
    Lang::ALL[NOW.load(Relaxed) as usize].0
}

fn find(ru: &str, l: Lang) -> Option<&'static str> {
    let row = TEXT.iter().find(|r| r[0] == ru)?;
    Some(row[l as usize])
}

/// Одно из трёх по выбранному языку: русский, украинский, английский.
pub fn pick<T: Copy>(all: [T; 3]) -> T {
    all[get() as usize]
}

/// Надпись на выбранном языке. Чего нет в таблице, остаётся как есть.
pub fn tr(ru: &'static str) -> &'static str {
    match get() {
        Lang::Ru => ru,
        l => find(ru, l).unwrap_or(ru),
    }
}

/// То же с подстановкой значений вместо `{}` по порядку.
pub fn trf(ru: &'static str, values: &[&dyn Display]) -> String {
    let mut parts = tr(ru).split("{}");
    let mut out = parts.next().unwrap_or_default().to_string();
    let mut values = values.iter();
    for p in parts {
        if let Some(v) = values.next() {
            out += &v.to_string();
        }
        out += p;
    }
    out
}

/// Русский, украинский, английский.
#[rustfmt::skip]
const TEXT: &[[&str; 3]] = &[
    // Цвета
    ["Красный", "Червоний", "Red"],
    ["Оранжевый", "Помаранчевий", "Orange"],
    ["Янтарный", "Бурштиновий", "Amber"],
    ["Жёлтый", "Жовтий", "Yellow"],
    ["Салатовый", "Салатовий", "Lime"],
    ["Зелёный", "Зелений", "Green"],
    ["Бирюзовый", "Бірюзовий", "Teal"],
    ["Голубой", "Блакитний", "Sky blue"],
    ["Синий", "Синій", "Blue"],
    ["Фиолетовый", "Фіолетовий", "Purple"],
    ["Розовый", "Рожевий", "Pink"],
    ["Белый", "Білий", "White"],
    ["Свой цвет", "Власний колір", "Custom color"],
    // Кнопки геймпада
    ["Крестовина вверх", "Хрестовина вгору", "D-pad up"],
    ["Крестовина вниз", "Хрестовина вниз", "D-pad down"],
    ["Крестовина влево", "Хрестовина вліво", "D-pad left"],
    ["Крестовина вправо", "Хрестовина вправо", "D-pad right"],
    ["Треугольник", "Трикутник", "Triangle"],
    ["Крестик", "Хрестик", "Cross"],
    ["Квадрат", "Квадрат", "Square"],
    ["Круг", "Коло", "Circle"],
    ["Тачпад", "Тачпад", "Touchpad"],
    ["Левый стик", "Лівий стік", "Left stick"],
    ["Правый стик", "Правий стік", "Right stick"],
    // Кнопки Xbox
    ["Вверх", "Вгору", "Up"],
    ["Вниз", "Вниз", "Down"],
    ["Влево", "Вліво", "Left"],
    ["Вправо", "Вправо", "Right"],
    ["Не назначена", "Не призначено", "Not assigned"],
    ["Ничего", "Нічого", "None"],
    ["{} в игре", "{} у грі", "{} in game"],
    ["{} в игре: {}", "{} у грі: {}", "{} in game: {}"],
    ["Вернуть", "Повернути", "Undo"],
    ["Вернуть как было", "Повернути як було", "Restore default"],
    // Заголовок и обновления
    ["Язык", "Мова", "Language"],
    ["Проверить обновления", "Перевірити оновлення", "Check for updates"],
    ["Проверяю обновления…", "Перевіряю оновлення…", "Checking for updates…"],
    ["Последняя версия", "Остання версія", "Up to date"],
    ["Обновляется через winget", "Оновлюється через winget", "Updated through winget"],
    ["Не удалось проверить", "Не вдалося перевірити", "Could not check"],
    ["Свернуть", "Згорнути", "Minimize"],
    ["Закрыть", "Закрити", "Close"],
    ["Вышла версия {}", "Вийшла версія {}", "Version {} is out"],
    ["Скачиваю версию {}…", "Завантажую версію {}…", "Downloading version {}…"],
    ["Перезапускаюсь…", "Перезапускаюся…", "Restarting…"],
    ["Что нового", "Що нового", "What’s new"],
    ["Обновить", "Оновити", "Update"],
    ["Версия {}", "Версія {}", "Version {}"],
    ["Геймпад отключится на несколько секунд. Лучше обновляться не во время игры.",
     "Геймпад відключиться на кілька секунд. Краще оновлюватися не під час гри.",
     "The gamepad will disconnect for a few seconds. It is best not to update while playing."],
    ["Позже", "Пізніше", "Later"],
    ["Программа обновлена до версии {}", "Програму оновлено до версії {}", "Updated to version {}"],
    ["Обновление не установилось, работает прежняя версия. Подробности в bridge.log",
     "Оновлення не встановилося, працює попередня версія. Подробиці в bridge.log",
     "The update was not installed, the previous version is running. See bridge.log for details"],
    // Главное окно
    ["Настройки не сохранились: {}", "Налаштування не збереглися: {}", "Settings were not saved: {}"],
    ["Скрыть", "Приховати", "Hide"],
    ["Подключаю Xbox 360…", "Підключаю Xbox 360…", "Connecting Xbox 360…"],
    ["Подключён", "Підключено", "Connected"],
    ["Отключён", "Відключено", "Disconnected"],
    ["Уведомления", "Сповіщення", "Notifications"],
    ["Когда геймпад подключился или отключился", "Коли геймпад підключився або відключився", "When the gamepad connects or disconnects"],
    ["Не подключён", "Не підключено", "Not connected"],
    // Окошко о геймпаде
    ["Геймпад", "Геймпад", "Gamepad"],
    ["О геймпаде", "Про геймпад", "About the gamepad"],
    ["Другой", "Інший", "Other"],
    ["Как он называется", "Як він називається", "What it is called"],
    ["Эти геймпады представляются компьютеру одинаково. Если название неверное, поправьте его.",
     "Ці геймпади називають себе комп’ютеру однаково. Якщо назва хибна, виправте її.",
     "These gamepads look the same to a computer. If the name is wrong, change it."],
    ["Модель проверена", "Модель перевірено", "Tested model"],
    ["Программу делали и проверяли на этом геймпаде.",
     "Програму створено й перевірено на цьому геймпаді.",
     "The app was made for this gamepad and tested on it."],
    ["Экспериментальная поддержка", "Експериментальна підтримка", "Experimental support"],
    ["На настоящем геймпаде этой модели программу ещё не проверяли. Попробуйте кнопки, вибрацию и подсветку и расскажите, что работает.",
     "На справжньому геймпаді цієї моделі програму ще не перевіряли. Спробуйте кнопки, вібрацію та підсвічування й розкажіть, що працює.",
     "The app has not been tested on a real gamepad of this model yet. Try the buttons, rumble and lighting and tell us what works."],
    ["Рассказать на GitHub", "Розповісти на GitHub", "Report on GitHub"],
    ["Откроется страница с формой. Отправите её вы сами.",
     "Відкриється сторінка з формою. Надішлете її ви самі.",
     "A page with a form will open. Nothing is sent until you submit it."],
    ["Нажмите PS", "Натисніть PS", "Press PS"],
    ["чтобы подключить геймпад", "щоб підключити геймпад", "to connect the gamepad"],
    ["заряжается", "заряджається", "charging"],
    ["Вибрация", "Вібрація", "Rumble"],
    ["Левый мотор", "Лівий мотор", "Left motor"],
    ["Правый мотор", "Правий мотор", "Right motor"],
    ["Мёртвая зона", "Мертва зона", "Dead zone"],
    ["Автозапуск", "Автозапуск", "Autostart"],
    ["С Windows", "З Windows", "With Windows"],
    ["Автозапуск не изменился: {}", "Автозапуск не змінився: {}", "Autostart was not changed: {}"],
    ["В трей", "У трей", "To tray"],
    ["При закрытии", "Після закриття", "On close"],
    ["Курсор {}%", "Курсор {}%", "Cursor {}%"],
    ["Выключен", "Вимкнено", "Off"],
    ["Сбросить всё", "Скинути все", "Reset all"],
    // Подсветка
    ["Подсветка", "Підсвічування", "Lighting"],
    ["Настроить", "Налаштувати", "Customize"],
    ["Постоянно", "Постійно", "Steady"],
    ["Дыхание", "Дихання", "Breathing"],
    ["Радуга", "Веселка", "Rainbow"],
    ["Заряд", "Заряд", "Battery"],
    ["Выключена", "Вимкнено", "Off"],
    ["Готово", "Готово", "Done"],
    ["Яркость", "Яскравість", "Brightness"],
    ["Скорость эффекта", "Швидкість ефекту", "Effect speed"],
    ["Свой оттенок", "Власний відтінок", "Custom hue"],
    ["Пульсация", "Пульсація", "Pulse"],
    ["От 30% и ниже", "Від 30% і нижче", "At 30% and below"],
    ["Диоды вокруг стиков настраиваются на геймпаде",
     "Діоди навколо стіків налаштовуються на геймпаді",
     "The lights around the sticks are set on the gamepad"],
    ["Options + вниз", "Options + вниз", "Options + down"],
    ["Options + вверх", "Options + вгору", "Options + up"],
    ["Options + влево, вправо", "Options + вліво, вправо", "Options + left, right"],
    ["тускнеют, в конце гаснут совсем", "тьмяніють, наприкінці гаснуть зовсім", "dimmer, then completely off"],
    ["светят ярче", "світять яскравіше", "brighter"],
    ["меняют эффект", "змінюють ефект", "change the effect"],
    ["Стрелки на крестовине. Нажатия увидит и игра.",
     "Стрілки на хрестовині. Натискання побачить і гра.",
     "Use the D-pad. The game sees these presses too."],
    // Тачпад
    ["Мышь", "Миша", "Mouse"],
    ["Тачпад двигает курсор", "Тачпад рухає курсор", "Touchpad moves the cursor"],
    ["Касание", "Дотик", "Tap"],
    ["Коснуться, чтобы щёлкнуть", "Торкнутися, щоб клацнути", "Tap to click"],
    ["Скорость курсора", "Швидкість курсора", "Cursor speed"],
    ["Скорость прокрутки", "Швидкість прокручування", "Scroll speed"],
    ["Жесты", "Жести", "Gestures"],
    ["Один палец", "Один палець", "One finger"],
    ["двигает курсор", "рухає курсор", "moves the cursor"],
    ["Два пальца", "Два пальці", "Two fingers"],
    ["прокручивают", "прокручують", "scroll"],
    ["Нажать", "Натиснути", "Press"],
    ["левая кнопка, можно перетаскивать", "ліва кнопка, можна перетягувати", "left button, hold to drag"],
    ["занято кнопкой {} в игре", "зайнято кнопкою {} у грі", "used as {} in game"],
    ["Нажать двумя пальцами", "Натиснути двома пальцями", "Press with two fingers"],
    ["правая кнопка", "права кнопка", "right button"],
    ["то же самое", "те саме", "same as above"],
    ["Коснуться двумя", "Торкнутися двома", "Tap with two fingers"],
    ["выключено", "вимкнено", "off"],
    // Настройки
    ["Настройки", "Налаштування", "Settings"],
    ["Назад", "Назад", "Back"],
    ["Программа", "Програма", "App"],
    ["Не установлены", "Не встановлено", "Not installed"],
    ["Подключите геймпад, и здесь появятся сведения о нём.", "Підключіть геймпад, і тут з’являться відомості про нього.", "Connect a gamepad to see its details here."],
    ["Тема", "Тема", "Theme"],
    ["Как в Windows", "Як у Windows", "Same as Windows"],
    ["Светлая", "Світла", "Light"],
    ["Тёмная", "Темна", "Dark"],
    // Профили, проверка, стики и гироскоп
    ["Игры", "Ігри", "Games"],
    ["Стики и курки", "Стіки й курки", "Sticks and triggers"],
    ["Гироскоп", "Гіроскоп", "Gyroscope"],
    ["Проверка", "Перевірка", "Test"],
    ["Нет профилей", "Немає профілів", "No profiles"],
    ["Профилей: {}", "Профілів: {}", "Profiles: {}"],
    ["Мёртвая зона {}%", "Мертва зона {}%", "Dead zone {}%"],
    ["Язык, тема", "Мова, тема", "Language, theme"],
    ["Выбрать профиль", "Вибрати профіль", "Choose a profile"],
    ["Общие настройки", "Загальні налаштування", "Shared settings"],
    ["для всех остальных игр и программ", "для всіх інших ігор і програм", "for all other games and apps"],
    ["Выберите игру среди открытых программ. Если её нет в списке, запустите её или укажите файл.", "Виберіть гру серед відкритих програм. Якщо її немає у списку, запустіть її або вкажіть файл.", "Pick the game among the open apps. If it is not listed, start it or choose its file."],
    ["Открыт профиль «{}». Меняйте что угодно в остальных разделах и кнопки на главном экране: это останется только для этой игры.", "Відкрито профіль «{}». Змінюйте будь-що в інших розділах і кнопки на головному екрані: це залишиться лише для цієї гри.", "The “{}” profile is open. Change anything in the other sections and the buttons on the main screen: it will apply to this game only."],
    ["Своими могут быть кнопки, подсветка, вибрация, стики, курки, тачпад и гироскоп. Профиль включается сам, когда игра запущена.", "Своїми можуть бути кнопки, підсвічування, вібрація, стіки, курки, тачпад і гіроскоп. Профіль вмикається сам, коли гру запущено.", "A game can have its own buttons, lighting, rumble, sticks, triggers, touchpad and gyroscope. The profile turns on by itself while the game is running."],
    ["Отмена", "Скасувати", "Cancel"],
    ["Добавить игру", "Додати гру", "Add a game"],
    ["Указать файл…", "Вказати файл…", "Choose a file…"],
    ["Программы", "Програми", "Applications"],
    ["Открытых программ не видно.", "Відкритих програм не видно.", "No open apps found."],
    ["Удалить", "Видалити", "Delete"],
    ["Удалить профиль", "Видалити профіль", "Delete the profile"],
    ["Переименовать", "Перейменувати", "Rename"],
    ["запущена", "запущено", "running"],
    ["Подключите геймпад, и здесь будут видны нажатия и стики.", "Підключіть геймпад, і тут буде видно натискання та стіки.", "Connect a gamepad to see its buttons and sticks here."],
    ["Все кнопки и курки работают.", "Усі кнопки й курки працюють.", "All buttons and triggers work."],
    ["Нажмите каждую кнопку и оба курка. Осталось: {}", "Натисніть кожну кнопку й обидва курки. Залишилося: {}", "Press every button and both triggers. Left: {}"],
    ["от середины {}%", "від середини {}%", "{}% off center"],
    ["Дрейф стиков", "Дрейф стіків", "Stick drift"],
    ["Не трогайте стики, замеряю…", "Не чіпайте стіки, вимірюю…", "Do not touch the sticks, measuring…"],
    ["Отпустите оба стика и нажмите «Замерить». Покажу, уходят ли они от середины сами.", "Відпустіть обидва стіки й натисніть «Виміряти». Покажу, чи відходять вони від середини самі.", "Release both sticks and click “Measure” to see whether they move off center on their own."],
    ["Мёртвая зона это скрывает, всё в порядке.", "Мертва зона це приховує, усе гаразд.", "The dead zone hides this, all is well."],
    ["Слишком много, стик пора чинить. Большая мёртвая зона поможет лишь отчасти.", "Забагато, стік час ремонтувати. Велика мертва зона допоможе лише частково.", "This is too much, the stick needs repair. A large dead zone will only help in part."],
    ["Увеличьте мёртвую зону, и в игре этого не будет.", "Збільште мертву зону, і у грі цього не буде.", "Increase the dead zone and games will not see it."],
    ["Левый уходит на {}%, правый на {}%.", "Лівий відходить на {}%, правий на {}%.", "Left is off by {}%, right by {}%."],
    ["Стик сдвинулся во время замера. Отпустите оба и попробуйте ещё раз.", "Стік зрушив під час вимірювання. Відпустіть обидва й спробуйте ще раз.", "A stick moved during the measurement. Release both and try again."],
    ["Ещё раз", "Ще раз", "Again"],
    ["Замерить", "Виміряти", "Measure"],
    ["Поставить {}%", "Встановити {}%", "Set to {}%"],
    ["обычный", "звичайний", "normal"],
    ["точнее на {}%", "точніше на {}%", "{}% finer"],
    ["резче на {}%", "різкіше на {}%", "{}% sharper"],
    ["Курок начинает с", "Курок починає з", "Trigger starts at"],
    ["Курок нажат полностью на", "Курок натиснуто повністю на", "Trigger is full at"],
    ["Если стик сам уводит в сторону, увеличьте мёртвую зону. Замер есть в разделе «Проверка».", "Якщо стік сам веде вбік, збільште мертву зону. Вимірювання є в розділі «Перевірка».", "If a stick drifts on its own, increase the dead zone. Measure the drift in the “Test” section."],
    ["Поворот геймпада двигает курсор", "Поворот геймпада рухає курсор", "Turning the gamepad moves the cursor"],
    ["Вверх и вниз наоборот", "Вгору та вниз навпаки", "Swap up and down"],
    ["Перевернуть", "Перевернути", "Invert"],
    ["Работает, пока держу", "Працює, поки тримаю", "Works while I hold"],
    ["Всегда", "Завжди", "Always"],
    ["Повернуть влево, вправо", "Повернути вліво, вправо", "Turn left, right"],
    ["курсор идёт в ту же сторону", "курсор іде в той самий бік", "the cursor goes the same way"],
    ["Наклонить от себя, на себя", "Нахилити від себе, до себе", "Tilt away, toward you"],
    ["курсор идёт вниз и вверх", "курсор іде вниз і вгору", "the cursor goes down and up"],
    ["Курсор ползёт сам", "Курсор повзе сам", "Cursor moves on its own"],
    ["положите геймпад на стол на пару секунд", "покладіть геймпад на стіл на кілька секунд", "put the gamepad on a table for a few seconds"],
    ["Как пользоваться", "Як користуватися", "How to use"],
    ["Этот геймпад не присылает данные гироскопа.", "Цей геймпад не надсилає даних гіроскопа.", "This gamepad does not send gyroscope data."],
    ["В игре это помогает целиться, если она понимает мышь и геймпад одновременно.", "У грі це допомагає цілитися, якщо вона розуміє мишу й геймпад одночасно.", "It helps with aiming in games that accept mouse and gamepad together."],
    ["Предупредить при 15% и при 5%", "Попередити за 15% і за 5%", "Warn at 15% and at 5%"],
    ["Разрядка", "Розряджання", "Low battery"],
    ["Вернёт к начальным настройки и кнопки профиля «{}». Общие и другие игры останутся.", "Поверне до початкових налаштування й кнопки профілю «{}». Загальні та інші ігри залишаться.", "Restores the settings and buttons of the “{}” profile. Shared settings and other games stay."],
    ["Вернёт все разделы и кнопки к начальным. Язык, тема, автозапуск и профили игр останутся.", "Поверне всі розділи й кнопки до початкових. Мова, тема, автозапуск і профілі ігор залишаться.", "Restores every section and button. Language, theme, startup and game profiles stay."],
    ["Скоро разрядится, поставьте на зарядку", "Скоро розрядиться, поставте на зарядку", "Battery is low, plug it in"],
    // Трей
    ["Открыть", "Відкрити", "Open"],
    ["Выход", "Вихід", "Exit"],
    ["{}: доступна версия {}", "{}: доступна версія {}", "{}: version {} is available"],
    ["Обновить до версии {}…", "Оновити до версії {}…", "Update to version {}…"],
    // Ошибки
    ["Геймпад занят другой программой: {}", "Геймпад зайнятий іншою програмою: {}", "The gamepad is used by another program: {}"],
    ["HidHide не пускает к геймпаду: {}", "HidHide не пускає до геймпада: {}", "HidHide blocks access to the gamepad: {}"],
    ["Не удалось открыть геймпад: {}", "Не вдалося відкрити геймпад: {}", "Could not open the gamepad: {}"],
    ["HidHide не установлен", "HidHide не встановлено", "HidHide is not installed"],
    ["не удалось запустить {}", "не вдалося запустити {}", "could not start {}"],
    ["{} не ответил за {} с", "{} не відповів за {} с", "{} did not respond within {} s"],
    ["не установлен драйвер USBip (usbip-win2)", "не встановлено драйвер USBip (usbip-win2)", "the USBip driver (usbip-win2) is not installed"],
    ["USBip не подключил виртуальный геймпад", "USBip не підключив віртуальний геймпад", "USBip did not connect the virtual gamepad"],
    ["драйвер USBip не подключился к программе", "драйвер USBip не підключився до програми", "the USBip driver did not connect to the app"],
    ["непонятный ответ GitHub", "незрозуміла відповідь GitHub", "unexpected response from GitHub"],
    ["в релизе нет программы", "у релізі немає програми", "the release does not contain the app"],
    ["у релиза нет контрольной суммы", "реліз не має контрольної суми", "the release has no checksum"],
    ["GitHub недоступен или нет доступа к релизам", "GitHub недоступний або немає доступу до релізів", "GitHub is unavailable or releases cannot be accessed"],
    ["файл скачался не полностью", "файл завантажився не повністю", "the file was not fully downloaded"],
    ["скачанный файл не программа", "завантажений файл не є програмою", "the downloaded file is not an app"],
    ["контрольная сумма не совпала", "контрольна сума не збіглася", "the checksum does not match"],
    ["новая версия не запускается", "нова версія не запускається", "the new version does not start"],
    // Связь, автовыключение, перенос настроек и первый запуск
    ["Выключен, чтобы беречь заряд", "Вимкнено, щоб берегти заряд", "Turned off to save battery"],
    ["Выключен: лежал без дела", "Вимкнено: лежав без діла", "Turned off: was idle"],
    ["Кнопки, стики, связь", "Кнопки, стики, зв’язок", "Buttons, sticks, link"],
    ["Кнопки и стики", "Кнопки й стики", "Buttons and sticks"],
    ["Связь", "Зв’язок", "Connection"],
    ["Записей пока нет", "Записів поки немає", "No records yet"],
    ["Здесь появятся подключения и обрывы связи. Записи хранятся только на этом компьютере.", "Тут з’являться підключення й обриви зв’язку. Записи зберігаються лише на цьому комп’ютері.", "Connections and dropouts will appear here. The records stay on this computer."],
    ["За неделю связь не обрывалась", "За тиждень зв’язок не обривався", "No dropouts this week"],
    ["Обрыв — это когда геймпад пропал сам и вернулся меньше чем за минуту.", "Обрив — це коли геймпад зник сам і повернувся менш ніж за хвилину.", "A dropout is when the gamepad vanished by itself and came back within a minute."],
    ["Обрывов за неделю: {}", "Обривів за тиждень: {}", "Dropouts this week: {}"],
    ["Чаще всего аккумулятор был почти пуст. Зарядите геймпад и посмотрите, повторится ли.", "Найчастіше акумулятор був майже порожній. Зарядіть геймпад і подивіться, чи повториться.", "The battery was nearly empty most of the time. Charge the gamepad and see if it happens again."],
    ["Заряда хватало. Подвиньте адаптер Bluetooth ближе к геймпаду, подальше от роутера и устройств USB 3.0.", "Заряду вистачало. Посуньте адаптер Bluetooth ближче до геймпада, подалі від роутера й пристроїв USB 3.0.", "The battery was fine. Move the Bluetooth adapter closer to the gamepad, away from the router and USB 3.0 devices."],
    ["Связь пропала на {} с", "Зв’язок зник на {} с", "Connection lost for {} s"],
    ["Кабель отключён", "Кабель від’єднано", "Cable unplugged"],
    ["заряд {}%", "заряд {}%", "battery {}%"],
    ["сегодня {}", "сьогодні {}", "today {}"],
    ["Выключать, если не трогают", "Вимикати, якщо не чіпають", "Turn off when not in use"],
    ["Никогда", "Ніколи", "Never"],
    ["{} мин", "{} хв", "{} min"],
    ["Бережёт заряд по Bluetooth. Геймпад в руках не выключится, даже если кнопки не нажимать. Включает его снова кнопка PS.", "Береже заряд через Bluetooth. Геймпад у руках не вимкнеться, навіть якщо кнопки не натискати. Вмикає його знову кнопка PS.", "Saves battery over Bluetooth. A gamepad in your hands stays on even if you press nothing. The PS button turns it back on."],
    ["Сохранить в файл…", "Зберегти у файл…", "Save to file…"],
    ["Загрузить из файла…", "Завантажити з файлу…", "Load from file…"],
    ["Загрузить…", "Завантажити…", "Load…"],
    ["Сохранить профиль…", "Зберегти профіль…", "Save profile…"],
    ["Все настройки и профили игр.", "Усі налаштування й профілі ігор.", "All settings and game profiles."],
    ["Настройки Stickmorph", "Налаштування Stickmorph", "Stickmorph settings"],
    ["это не файл настроек Stickmorph", "це не файл налаштувань Stickmorph", "this is not a Stickmorph settings file"],
    ["Сохранено: {}", "Збережено: {}", "Saved: {}"],
    ["Файл не сохранился: {}", "Файл не зберігся: {}", "The file was not saved: {}"],
    ["Не загрузилось: {}", "Не завантажилося: {}", "Not loaded: {}"],
    ["Настройки загружены. Прежние лежат рядом с программой в config.old.json.", "Налаштування завантажено. Попередні лежать поруч із програмою в config.old.json.", "Settings loaded. The previous ones are next to the app in config.old.json."],
    ["Профиль «{}» загружен.", "Профіль «{}» завантажено.", "Profile “{}” loaded."],
    ["Привет!", "Привіт!", "Hello!"],
    ["Stickmorph показывает играм геймпад PlayStation как Xbox 360. Сейчас всё настроим, это займёт пару минут.", "Stickmorph показує іграм геймпад PlayStation як Xbox 360. Зараз усе налаштуємо, це займе кілька хвилин.", "Stickmorph shows your PlayStation gamepad to games as an Xbox 360 one. Let's set it up, it takes a couple of minutes."],
    ["Программе нужен USBip, без него игры не увидят геймпад. HidHide ставьте, если игра видит сразу два геймпада.", "Програмі потрібен USBip, без нього ігри не побачать геймпад. HidHide ставте, якщо гра бачить одразу два геймпади.", "The app needs USBip: without it games will not see the gamepad. Add HidHide if a game sees two gamepads at once."],
    ["Перезагрузка", "Перезавантаження", "Restart"],
    ["Новый драйвер заработает после перезагрузки. Программа сама откроется и продолжит отсюда.", "Новий драйвер запрацює після перезавантаження. Програма сама відкриється й продовжить звідси.", "The new driver will work after a restart. The app will open by itself and continue from here."],
    ["Сначала сохраните открытые документы: компьютер перезагрузится сразу после нажатия.", "Спершу збережіть відкриті документи: комп’ютер перезавантажиться одразу після натискання.", "Save your open documents first: the computer restarts as soon as you click."],
    ["Перезагрузить сейчас", "Перезавантажити зараз", "Restart now"],
    ["Подключите геймпад", "Підключіть геймпад", "Connect the gamepad"],
    ["Кабелем USB или по Bluetooth, как удобнее.", "Кабелем USB або через Bluetooth, як зручніше.", "With a USB cable or over Bluetooth, whichever you like."],
    ["Всё готово", "Усе готово", "All set"],
    ["Можно запускать игру. Закрытое окно прячется в трей, геймпад продолжает работать.", "Можна запускати гру. Закрите вікно ховається в трей, геймпад працює далі.", "You can start a game. The closed window goes to the tray and the gamepad keeps working."],
    ["Дальше", "Далі", "Next"],
    ["Начать", "Почати", "Start"],
    ["Пропустить", "Пропустити", "Skip"],
    ["Не получается", "Не виходить", "Something is wrong"],
    ["Подключён, {}", "Підключено, {}", "Connected, {}"],
    ["Жду геймпад…", "Чекаю на геймпад…", "Waiting for the gamepad…"],
    ["Он появится здесь сам", "Він з’явиться тут сам", "It will show up here by itself"],
    ["DualShock 4, GPS13B", "DualShock 4, GPS13B", "DualShock 4, GPS13B"],
    ["держите Share и PS, пока не замигает", "тримайте Share і PS, доки не заблимає", "hold Share and PS until it blinks"],
    ["держите Create и PS, пока не замигает", "тримайте Create і PS, доки не заблимає", "hold Create and PS until it blinks"],
    ["DualSense", "DualSense", "DualSense"],
    ["В Windows", "У Windows", "In Windows"],
    ["добавьте устройство Bluetooth", "додайте пристрій Bluetooth", "add a Bluetooth device"],
    ["Первый раз по Bluetooth", "Перший раз через Bluetooth", "First time over Bluetooth"],
    ["Открыть Bluetooth в Windows", "Відкрити Bluetooth у Windows", "Open Bluetooth in Windows"],
    ["Беречь заряд", "Берегти заряд", "Save battery"],
    ["Выключать геймпад, если его не трогают 10 минут", "Вимикати геймпад, якщо його не чіпають 10 хвилин", "Turn the gamepad off after 10 idle minutes"],
    // Питомец
    ["Стик", "Стік", "Sticky"],
    ["Погладить", "Погладити", "Pet"],
    ["Спит. Нажмите PS, и он проснётся", "Спить. Натисніть PS, і він прокинеться", "Asleep. Press PS to wake him up"],
    ["Задремал, пока геймпад лежит", "Задрімав, поки геймпад лежить", "Dozed off while the gamepad rests"],
    ["Ждёт, когда начнём играть", "Чекає, коли почнемо грати", "Waiting for us to play"],
    ["Ура, играем!", "Ура, граємо!", "Yay, we are playing!"],
    ["Ого, вот это трясёт!", "Ого, оце трясе!", "Whoa, what a rumble!"],
    ["Совсем без сил, поставьте геймпад на зарядку", "Зовсім без сил, поставте геймпад на зарядку", "Worn out, put the gamepad on charge"],
    ["Подкрепляется, пока геймпад заряжается", "Підкріплюється, поки геймпад заряджається", "Having a snack while the gamepad charges"],
    ["Мур! Ему нравится", "Мур! Йому подобається", "Purr! He likes it"],
    // Драйверы
    ["Драйверы", "Драйвери", "Drivers"],
    ["Установить", "Встановити", "Install"],
    ["Установлен", "Встановлено", "Installed"],
    ["Повторить", "Повторити", "Try again"],
    ["Нужен драйвер USBip: без него игры не увидят геймпад.", "Потрібен драйвер USBip: без нього ігри не побачать геймпад.", "The USBip driver is required: without it games will not see the gamepad."],
    ["Создаёт виртуальный Xbox 360. Без него игры не увидят геймпад.", "Створює віртуальний Xbox 360. Без нього ігри не побачать геймпад.", "Creates the virtual Xbox 360. Without it games will not see the gamepad."],
    ["Прячет настоящий геймпад, чтобы игры не видели сразу два. Ставить не обязательно.", "Ховає справжній геймпад, щоб ігри не бачили одразу два. Встановлювати не обов’язково.", "Hides the real gamepad so that games do not see two at once. Optional."],
    ["Скачиваю: {}%", "Завантажую: {}%", "Downloading: {}%"],
    ["Устанавливаю. Если Windows спросит разрешение, нажмите «Да».", "Встановлюю. Якщо Windows запитає дозвіл, натисніть «Так».", "Installing. If Windows asks for permission, click “Yes”."],
    ["Установлен. Перезагрузите компьютер, чтобы драйвер заработал.", "Встановлено. Перезавантажте комп’ютер, щоб драйвер запрацював.", "Installed. Restart the computer for the driver to work."],
    ["Не установился: {}.", "Не встановився: {}.", "Not installed: {}."],
    ["Установщики скачиваются со страниц авторов на GitHub и сверяются по контрольной сумме. Перед установкой Windows спросит разрешение.", "Інсталятори завантажуються зі сторінок авторів на GitHub і звіряються за контрольною сумою. Перед встановленням Windows запитає дозвіл.", "Installers are downloaded from their authors' GitHub pages and checked by checksum. Windows will ask for permission before installing."],
    ["Скрывать настоящий геймпад от игр", "Приховувати справжній геймпад від ігор", "Hide the real gamepad from games"],
    ["Проверяю…", "Перевіряю…", "Checking…"],
    ["Меняю настройку HidHide…", "Змінюю налаштування HidHide…", "Changing the HidHide setting…"],
    ["Не вышло: {}", "Не вийшло: {}", "Failed: {}"],
    ["Готово. Если игра уже открыта, перезапустите её.", "Готово. Якщо гра вже відкрита, перезапустіть її.", "Done. If a game is already open, restart it."],
    ["Игры видят только Xbox 360. Без программы геймпад им не виден.", "Ігри бачать лише Xbox 360. Без програми геймпад їм не видно.", "Games see only the Xbox 360. Without this app they see no gamepad."],
    ["Готово. Геймпад снова виден всем программам.", "Готово. Геймпад знову видно всім програмам.", "Done. All programs can see the gamepad again."],
    ["Сейчас игры могут видеть сразу два геймпада.", "Зараз ігри можуть бачити одразу два геймпади.", "Games may see two gamepads right now."],
    ["в HidHide включён обратный список программ, выключите его там", "у HidHide увімкнено зворотний список програм, вимкніть його там", "HidHide uses an inverse application list, turn it off there"],
    ["HidHide не принял настройку", "HidHide не прийняв налаштування", "HidHide did not accept the setting"],
    ["установщик закончил, но драйвер не появился", "інсталятор завершив роботу, але драйвер не з’явився", "the installer finished but the driver did not appear"],
    ["не удалось скачать, проверьте интернет", "не вдалося завантажити, перевірте інтернет", "the download failed, check your internet connection"],
    ["Windows не получила разрешение на установку", "Windows не отримала дозвіл на встановлення", "Windows did not get permission to install"],
    ["установщик не запустился, код {}", "інсталятор не запустився, код {}", "the installer did not start, code {}"],
    ["Windows сейчас устанавливает другую программу, попробуйте позже", "Windows зараз встановлює іншу програму, спробуйте пізніше", "Windows is installing another app, try again later"],
    ["установщик сообщил об ошибке, код {}", "інсталятор повідомив про помилку, код {}", "the installer reported an error, code {}"],
    ["Обновление не установилось: {}", "Оновлення не встановилося: {}", "The update was not installed: {}"],
];

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCES: [&str; 22] = [
        include_str!("ui.rs"),
        include_str!("ui/settings.rs"),
        include_str!("ui/games.rs"),
        include_str!("ui/check.rs"),
        include_str!("ui/sticks.rs"),
        include_str!("ui/files.rs"),
        include_str!("ui/link.rs"),
        include_str!("ui/pet.rs"),
        include_str!("ui/wizard.rs"),
        include_str!("toast.rs"),
        include_str!("tray.rs"),
        include_str!("main.rs"),
        include_str!("config.rs"),
        include_str!("light.rs"),
        include_str!("engine.rs"),
        include_str!("hidhide.rs"),
        include_str!("run.rs"),
        include_str!("update.rs"),
        include_str!("usbip.rs"),
        include_str!("model.rs"),
        include_str!("setup.rs"),
        include_str!("games.rs"),
    ];

    /// Строки в кавычках из кода без комментариев и тестов.
    fn literals(code: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
        let code = code.split("#[cfg(test)]").next().unwrap();
        let lines = code.lines().filter(|l| !l.trim_start().starts_with("//") && !l.contains("log("));
        lines.flat_map(|l| l.split('"').skip(1).step_by(2).map(move |s| (l, s)))
    }

    #[test]
    fn everything_shown_is_translated() {
        let russian = |s: &str| s.chars().any(|c| matches!(c, 'А'..='я' | 'ё' | 'Ё'));
        let mut seen = 0;
        for (i, code) in SOURCES.into_iter().enumerate() {
            for (line, s) in literals(code) {
                // В окне и трее видна каждая надпись, в остальных файлах только то, что передано в tr.
                let shown = i < 11 || line.contains("tr(") || line.contains("trf(");
                if shown && russian(s) && !line.contains(".expect(") {
                    assert!(find(s, Lang::En).is_some(), "нет перевода: {s}");
                    seen += 1;
                }
            }
        }
        assert!(seen > 100, "{seen}");
        for (_, name) in crate::light::Effect::ALL {
            assert!(find(name, Lang::Uk).is_some(), "{name}");
        }
    }

    #[test]
    fn table_is_consistent() {
        for (i, row) in TEXT.iter().enumerate() {
            assert!(row.iter().all(|t| !t.is_empty()));
            let holes = row.map(|t| t.matches("{}").count());
            assert!(holes.iter().all(|h| *h == holes[0]), "{row:?}");
            assert!(TEXT[..i].iter().all(|r| r[0] != row[0]), "дважды: {}", row[0]);
            // Русские буквы в чужом столбце — забытый перевод.
            assert!(!row[1].contains(['ы', 'э', 'ё', 'ъ', 'Э', 'Ё']), "{}", row[1]);
            assert!(row[2].chars().all(|c| !matches!(c, '\u{400}'..='\u{4FF}')), "{}", row[2]);
        }
    }

    #[test]
    fn windows_language_picks_ours() {
        assert_eq!([0x0422, 0x0419, 0x0409, 0x0407].map(Lang::from_id), [Lang::Uk, Lang::Ru, Lang::En, Lang::En]);
    }

    #[test]
    fn values_go_in_order() {
        assert_eq!(trf("{} не ответил за {} с", &[&"a", &5]), "a не ответил за 5 с");
    }
}
