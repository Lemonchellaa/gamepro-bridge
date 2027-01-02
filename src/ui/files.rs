//! Перенос настроек файлом: окна Windows и то, что после них.

use super::*;
use stickmorph::games::{ask_file, file_of};
use stickmorph::transfer::{self, Found, LARGEST};

/// Чем закончилось окно выбора файла.
pub enum Done {
    Saved(Result<String, String>),
    Loaded(Result<Found, String>),
}

pub type Files = Arc<Mutex<Option<Done>>>;

fn read(path: &str) -> Result<Found, String> {
    let bad = || tr("это не файл настроек Stickmorph").to_string();
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > LARGEST {
        return Err(bad());
    }
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    transfer::read(&String::from_utf8_lossy(&data)).ok_or_else(bad)
}

impl App {
    /// Спрашивает, куда сохранить `text`. Окно Windows ждёт ответа, поэтому живёт в своём потоке.
    fn ask_save(&self, ui: &Ui, name: &str, text: String) {
        // В имени файла нельзя то, что бывает в названии игры.
        let name: String = name.chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c) && !c.is_control()).collect();
        let (files, ctx, owner) = (self.files.clone(), ui.ctx().clone(), window::handle());
        std::thread::spawn(move || {
            if let Some(path) = ask_file(owner, tr("Настройки Stickmorph"), "*.json", Some(&format!("{name}.json")))
            {
                let r = std::fs::write(&path, text).map(|()| file_of(&path).to_string()).map_err(|e| e.to_string());
                *lock(&files) = Some(Done::Saved(r));
                ctx.request_repaint();
            }
        });
    }

    pub(super) fn save_all(&self, ui: &Ui) {
        self.ask_save(ui, tr("Настройки Stickmorph"), transfer::all(&self.whole()));
    }

    pub(super) fn save_game(&self, ui: &Ui) {
        let whole = self.whole();
        if let Some(g) = self.profiles.editing.and_then(|i| whole.games.get(i)) {
            self.ask_save(ui, &g.name, transfer::game(g));
        }
    }

    pub(super) fn ask_load(&self, ui: &Ui) {
        let (files, ctx, owner) = (self.files.clone(), ui.ctx().clone(), window::handle());
        std::thread::spawn(move || {
            if let Some(path) = ask_file(owner, tr("Настройки Stickmorph"), "*.json", None) {
                *lock(&files) = Some(Done::Loaded(read(&path)));
                ctx.request_repaint();
            }
        });
    }

    /// Применяет загруженное. Сообщение показывает после сохранения: оно убирает прежнее.
    pub(super) fn finish_file(&mut self) {
        let Some(done) = lock(&self.files).take() else { return };
        let text = match done {
            Done::Saved(Ok(name)) => trf("Сохранено: {}", &[&name]),
            Done::Saved(Err(e)) => trf("Файл не сохранился: {}", &[&e]),
            Done::Loaded(Err(e)) => trf("Не загрузилось: {}", &[&e]),
            Done::Loaded(Ok(found)) => {
                // Прежние настройки остаются рядом: этот файл тоже можно загрузить.
                if let Err(e) = self.keep_old() {
                    self.note = Some(trf("Не загрузилось: {}", &[&e]));
                    return;
                }
                self.profiles.leave();
                self.edit(None);
                match found {
                    Found::All(new) => {
                        self.cfg.take(*new);
                        self.cfg.apply_lang();
                        // Игра могла быть запущена всё это время: её профиль откроется заново.
                        self.profiles.forget_playing();
                        tr("Настройки загружены. Прежние лежат рядом с программой в config.old.json.").into()
                    }
                    Found::Game(g) => {
                        let i = self.cfg.take_game(g);
                        self.edit(Some(i));
                        self.page = Some(Section::Games);
                        trf("Профиль «{}» загружен.", &[&self.cfg.games[i].name])
                    }
                }
            }
        };
        #[cfg(not(feature = "demo"))]
        self.save();
        self.note = Some(text);
    }

    fn keep_old(&self) -> std::io::Result<()> {
        self.whole().save(&Config::path().with_file_name("config.old.json"))
    }
}
