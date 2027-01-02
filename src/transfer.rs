//! Перенос настроек файлом: все сразу или профиль одной игры.

use crate::config::{Config, Game};
use crate::games::file_of;
use serde_json::{json, Value};

/// Настройки — это килобайты. Больше бывает, только если файл выбрали по ошибке.
pub const LARGEST: u64 = 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    All(Box<Config>),
    Game(Game),
}

fn pack(kind: &str, data: Value) -> String {
    serde_json::to_string_pretty(&json!({ "stickmorph": kind, "data": data })).unwrap_or_default()
}

pub fn all(c: &Config) -> String {
    pack("settings", json!(c))
}

/// Без пути к игре: на другом компьютере он другой, а в нём бывает имя пользователя.
pub fn game(g: &Game) -> String {
    pack("game", json!(Game { exe: file_of(&g.exe).into(), ..g.clone() }))
}

/// Понимает оба вида файлов и сам config.json; `None` — это что-то другое.
pub fn read(text: &str) -> Option<Found> {
    let text = text.trim_start_matches('\u{feff}');
    let mut file: Value = serde_json::from_str(text).ok()?;
    let data = file.get_mut("data").map(Value::take);
    match (file.get("stickmorph").and_then(Value::as_str), data) {
        (Some("settings"), Some(d)) => {
            d.is_object().then(|| Config::read(&d.to_string()))?.map(Box::new).map(Found::All)
        }
        (Some("game"), Some(d)) => Config::read(&json!({ "games": [d] }).to_string())?.games.pop().map(Found::Game),
        (None, None) if file.get("vibration").is_some() && file.get("deadzone").is_some() => {
            Config::read(text).map(Box::new).map(Found::All)
        }
        _ => None,
    }
}

impl Config {
    /// Берёт перенесённые настройки. Что относится к этому компьютеру и геймпаду, остаётся своим.
    pub fn take(&mut self, new: Config) {
        let (model, hide_pad, first_run) = (self.model, self.hide_pad, self.first_run);
        *self = Config { model, hide_pad, first_run, ..new };
    }

    /// Добавляет профиль или обновляет уже имеющийся той же игры. Возвращает его номер.
    pub fn take_game(&mut self, new: Game) -> usize {
        let file = |g: &Game| file_of(&g.exe).to_lowercase();
        if let Some(i) = self.games.iter().position(|g| file(g) == file(&new)) {
            self.games[i].set = new.set;
            return i;
        }
        self.games.push(new);
        self.games.len() - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Tune;

    fn hades() -> Game {
        Game {
            name: "Hades".into(),
            exe: r"C:\Users\Name\hades.exe".into(),
            set: Tune { vibration: 30, ..Default::default() },
        }
    }

    #[test]
    fn everything_survives_the_trip() {
        let c = Config { deadzone: 12, notify: false, games: vec![hades()], ..Default::default() };
        assert_eq!(read(&all(&c)), Some(Found::All(Box::new(c.clone()))));
        // Сам config.json тоже подходит.
        assert_eq!(read(&serde_json::to_string(&c).unwrap()), Some(Found::All(Box::new(c))));
    }

    #[test]
    fn profile_travels_without_the_path() {
        let text = game(&hades());
        assert!(!text.contains("Users") && text.contains("hades.exe"));
        let Some(Found::Game(g)) = read(&text) else { panic!("{text}") };
        // У нас эта игра уже есть: путь и название свои, настройки новые.
        let mut c = Config {
            games: vec![Game { exe: r"D:\Hades.exe".into(), name: "Моя".into(), set: Tune::default() }],
            ..Default::default()
        };
        assert_eq!(c.take_game(g.clone()), 0);
        assert_eq!((c.games.len(), c.games[0].name.as_str(), c.games[0].set.vibration), (1, "Моя", 30));
        assert_eq!(c.games[0].exe, r"D:\Hades.exe");
        assert_eq!(Config::default().take_game(g), 0);
    }

    #[test]
    fn this_computer_keeps_its_own() {
        let mut c = Config { hide_pad: true, ..Default::default() };
        c.take(Config { vibration: 50, first_run: true, ..Default::default() });
        assert!(c.hide_pad && c.vibration == 50 && !c.first_run);
    }

    #[test]
    fn strange_files_are_refused_and_damaged_ones_are_read() {
        for bad in [
            "",
            "{}",
            "[1]",
            "привет",
            r#"{"stickmorph":"game","data":5}"#,
            r#"{"stickmorph":"settings"}"#,
            r#"{"stickmorph":"settings","data":[]}"#,
            r#"{"name":"x","vibration":1}"#,
        ] {
            assert_eq!(read(bad), None, "{bad}");
        }
        let text = r#"{"stickmorph":"settings","data":{"vibration":900,"effect":"Disco","deadzone":9}}"#;
        let want = Config { vibration: 150, deadzone: 9, ..Default::default() };
        assert_eq!(read(text), Some(Found::All(Box::new(want))));
    }
}
