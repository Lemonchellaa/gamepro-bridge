//! Раздел «Игры»: у каждой игры свои настройки, здесь их заводят, выбирают и удаляют.

use super::*;
use stickmorph::config::Game;
use stickmorph::games::{self, file_of, Open};

/// Чей профиль сейчас правят и что открыто в разделе.
#[derive(Default)]
pub struct Profiles {
    /// Номер игры, чьи настройки лежат в `cfg`; `None` — общие.
    pub editing: Option<usize>,
    /// Общие настройки, пока в `cfg` лежат настройки игры.
    base: Tune,
    /// Игра, которая запущена сейчас.
    playing: Option<String>,
    /// Открытые программы, из которых выбирают новую игру.
    adding: Option<Vec<Open>>,
    /// Игра, про удаление которой переспрашивают.
    deleting: Option<usize>,
    renaming: Option<(usize, String)>,
    /// Файл, выбранный в окне Windows.
    picked: Arc<Mutex<Option<String>>>,
}

impl Profiles {
    pub fn busy(&self) -> bool {
        self.adding.is_some() || self.renaming.is_some()
    }

    /// Запущенная игра откроется заново, как только окно её увидит.
    pub fn forget_playing(&mut self) {
        self.playing = None;
    }

    /// Закрывает всё, что было начато в разделе.
    pub fn leave(&mut self) {
        (self.adding, self.deleting, self.renaming) = (None, None, None);
    }
}

impl App {
    /// Настройки целиком, как их хранит файл: правки игры на своём месте, общие на своём.
    pub(super) fn whole(&self) -> Config {
        let mut all = self.cfg.clone();
        if let Some(g) = self.profiles.editing.and_then(|i| all.games.get_mut(i)) {
            g.set = self.cfg.tune();
            all.put(&self.profiles.base);
        }
        all
    }

    /// Открывает для правки настройки игры или общие.
    pub(super) fn edit(&mut self, which: Option<usize>) {
        self.cfg = self.whole();
        self.profiles.base = self.cfg.tune();
        let which = which.filter(|i| *i < self.cfg.games.len());
        if let Some(i) = which {
            let set = self.cfg.games[i].set.clone();
            self.cfg.put(&set);
        }
        self.profiles.editing = which;
    }

    /// Игра, чей профиль правят.
    pub(super) fn game(&self) -> Option<&Game> {
        self.cfg.games.get(self.profiles.editing?)
    }

    /// Игра запустилась или закрылась: показываем те настройки, которые действуют.
    pub(super) fn follow_game(&mut self, st: &Status) {
        if st.game == self.profiles.playing {
            return;
        }
        let old = std::mem::replace(&mut self.profiles.playing, st.game.clone());
        let find = |exe: &Option<String>| self.cfg.games.iter().position(|g| Some(&g.exe) == exe.as_ref());
        match (find(&st.game), find(&old)) {
            (Some(i), _) => self.edit(Some(i)),
            // Закрытая игра уступает общим настройкам, но чужой профиль, открытый вручную, не трогаем.
            (None, was) if was.is_some() && was == self.profiles.editing => self.edit(None),
            _ => {}
        }
    }

    /// Чьи настройки открыты, коротко.
    pub(super) fn profile_name(&self) -> String {
        self.game().map_or(tr("Общие настройки").into(), |g| g.name.clone())
    }

    fn add_game(&mut self, name: String, exe: String) {
        self.profiles.leave();
        // Повторно выбранная игра просто открывается.
        let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        // У загруженного из файла профиля пути ещё нет, только имя программы.
        let known = self.cfg.games.iter().position(|g| same(&g.exe, &exe) || same(&g.exe, file_of(&exe)));
        if let Some(i) = known {
            self.cfg.games[i].exe = exe;
            return self.edit(Some(i));
        }
        // Новый профиль начинается с общих настроек.
        self.edit(None);
        let set = self.cfg.tune();
        self.cfg.games.push(Game { name, exe, set });
        self.edit(Some(self.cfg.games.len() - 1));
    }

    fn delete_game(&mut self, i: usize) {
        let now = self.profiles.editing;
        self.edit(None);
        self.cfg.games.remove(i);
        // Номера игр после удалённой сдвинулись.
        self.edit(now.filter(|n| *n != i).map(|n| if n > i { n - 1 } else { n }));
    }

    pub(super) fn games(&mut self, ui: &mut Ui, r: Rect) {
        let pal = self.pal;
        let picked = lock(&self.profiles.picked).take();
        if let Some(exe) = picked {
            self.add_game(games::name_of(&exe, None), exe);
        }
        let about = match (&self.profiles.adding, self.game()) {
            (Some(_), _) => tr("Выберите игру среди открытых программ. Если её нет в списке, запустите её или укажите файл.").into(),
            (_, Some(g)) => trf("Открыт профиль «{}». Меняйте что угодно в остальных разделах и кнопки на главном экране: это останется только для этой игры.", &[&g.name]),
            _ => tr("Своими могут быть кнопки, подсветка, вибрация, стики, курки, тачпад и гироскоп. Профиль включается сам, когда игра запущена.").to_string(),
        };
        let g = ui.painter().layout(about, plain(14.0), c(pal.dim), r.width());
        ui.painter().galley(r.min + vec2(0.0, 64.0), g, c(pal.dim));

        let list = Rect::from_min_max(r.min + vec2(-6.0, 112.0), pos2(r.right() + 6.0, r.bottom() - 74.0));
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            ui.set_clip_rect(list);
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.profiles.adding.clone() {
                Some(open) => self.open_list(ui, &open),
                None => self.game_list(ui),
            });
        });
        self.game_buttons(ui, Rect::from_min_size(pos2(r.left(), r.bottom() - 62.0), vec2(r.width(), 42.0)));
    }

    fn game_buttons(&mut self, ui: &mut Ui, row: Rect) {
        let pal = self.pal;
        let adding = self.profiles.adding.is_some();
        let first = if adding { tr("Отмена") } else { tr("Добавить игру") };
        let wide = |s: &str| ui.painter().layout_no_wrap(s.into(), bold(14.5), Color32::WHITE).size().x + 44.0;
        let a = row.with_max_x(row.left() + wide(first));
        let (fill, ink) = if adding { (pal.sec_box, pal.on_sec_box) } else { (pal.pri, pal.on_pri) };
        if w::pill(ui, &mut self.motion, a, first, c(fill), c(ink), 21.0, 21.0).clicked() {
            let open = (!adding).then(games::open_windows);
            self.profiles.leave();
            self.profiles.adding = open;
        }
        if !adding {
            let mut x = a.right() + 8.0;
            // Сохранить можно открытый профиль, загрузить — любой.
            let all = [(tr("Загрузить…"), true), (tr("Сохранить профиль…"), self.game().is_some())];
            for (i, (name, _)) in all.into_iter().enumerate().filter(|(_, b)| b.1) {
                let b = Rect::from_min_size(pos2(x, row.top()), vec2(wide(name), row.height()));
                x = b.right() + 8.0;
                if w::pill(ui, &mut self.motion, b, name, c(pal.sec_box), c(pal.on_sec_box), 21.0, 21.0).clicked() {
                    if i == 0 {
                        self.ask_load(ui);
                    } else {
                        self.save_game(ui);
                    }
                }
            }
        }
        if adding {
            let name = tr("Указать файл…");
            let b = Rect::from_min_size(pos2(a.right() + 8.0, row.top()), vec2(wide(name), row.height()));
            if w::pill(ui, &mut self.motion, b, name, c(pal.pri), c(pal.on_pri), 21.0, 21.0).clicked() {
                let (picked, ctx) = (self.profiles.picked.clone(), ui.ctx().clone());
                let (owner, filter) = (window::handle(), tr("Программы"));
                std::thread::spawn(move || {
                    *lock(&picked) = games::ask_file(owner, filter, "*.exe", None);
                    ctx.request_repaint();
                });
            }
        }
    }

    /// Открытые программы.
    fn open_list(&mut self, ui: &mut Ui, open: &[Open]) {
        let pal = self.pal;
        if open.is_empty() {
            let (at, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            let text = tr("Открытых программ не видно.");
            ui.painter().text(at.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, text, plain(14.5), c(pal.dim));
        }
        for (i, o) in open.iter().enumerate() {
            let rect = line(ui);
            let r = w::hit(ui, rect, ("open", i), w::info(&o.name), 18.0);
            let ink = c(pal.on_sec_box);
            ui.painter().rect_filled(rect, 18.0, w::state(&mut self.motion, &r, c(pal.sec_box), ink));
            two_lines(ui, rect, rect.right() - 50.0, &o.name, file_of(&o.exe), ink);
            w::icon(ui.painter(), pos2(rect.right() - 26.0, rect.center().y), 20.0, 2.0, ink, Icon::Plus, 0.0);
            if r.clicked() {
                self.add_game(o.name.clone(), o.exe.clone());
            }
        }
    }

    /// Общие настройки и профили.
    fn game_list(&mut self, ui: &mut Ui) {
        let pal = self.pal;
        let rows: Vec<Option<(String, String, String)>> = std::iter::once(None)
            .chain(self.cfg.games.iter().map(|g| Some((g.name.clone(), file_of(&g.exe).to_string(), g.exe.clone()))))
            .collect();
        for (n, row) in rows.into_iter().enumerate() {
            let which = n.checked_sub(1);
            let (name, about, exe) = match &row {
                Some((name, file, exe)) => (name.as_str(), file.as_str(), Some(exe)),
                None => (tr("Общие настройки"), tr("для всех остальных игр и программ"), None),
            };
            let rect = line(ui);
            let on = which == self.profiles.editing;
            let info = WidgetInfo::selected(WidgetType::RadioButton, true, on, name);
            let r = w::hit(ui, rect, ("game", n), info, 18.0);
            let k = self.motion.on((r.id, "on"), on, FAST);
            let ink = mix(c(pal.on_sec_box), c(pal.on_pri), k);
            let fill = w::state(&mut self.motion, &r, mix(c(pal.sec_box), c(pal.pri), k), ink);
            ui.painter().rect_filled(rect, lerp(18.0..=26.0, k), fill);
            let playing = exe == self.profiles.playing.as_ref();
            let mut right = rect.right() - 12.0;
            if let Some(i) = which {
                if self.profiles.deleting == Some(i) {
                    let label = tr("Удалить");
                    let width = ui.painter().layout_no_wrap(label.into(), bold(14.5), ink).size().x + 32.0;
                    let b = Rect::from_min_max(pos2(right - width, rect.top() + 8.0), pos2(right, rect.bottom() - 8.0));
                    let yes = ui.push_id(i, |ui| {
                        w::pill(ui, &mut self.motion, b, label, c(pal.err), c(pal.on_err), 18.0, 18.0)
                    });
                    if yes.inner.clicked() {
                        self.profiles.leave();
                        return self.delete_game(i);
                    }
                    if yes.inner.clicked_elsewhere() {
                        self.profiles.deleting = None;
                    }
                    right -= width + 12.0;
                } else {
                    for (icon, label) in [(Icon::Trash, tr("Удалить профиль")), (Icon::Pencil, tr("Переименовать"))]
                    {
                        let at = pos2(right - 14.0, rect.center().y);
                        let area = Rect::from_center_size(at, Vec2::splat(34.0));
                        let b = w::hit(ui, area, (label, i), w::info(label), 17.0).on_hover_text(label);
                        let back = w::state(&mut self.motion, &b, fill, ink);
                        ui.painter().circle_filled(at, 17.0, back);
                        w::icon(ui.painter(), at, 19.0, 1.8, ink, icon, 0.0);
                        if b.clicked() {
                            self.profiles.leave();
                            match icon {
                                Icon::Trash => self.profiles.deleting = Some(i),
                                _ => self.profiles.renaming = Some((i, name.to_string())),
                            }
                        }
                        right -= 38.0;
                    }
                }
            }
            if playing && exe.is_some() {
                let g = ui.painter().layout_no_wrap(tr("запущена").into(), bold(13.8), c(pal.on_ter_box));
                let chip = Rect::from_center_size(
                    pos2(right - g.size().x / 2.0 - 14.0, rect.center().y),
                    g.size() + vec2(24.0, 12.0),
                );
                ui.painter().rect_filled(chip, chip.height() / 2.0, c(pal.ter_box));
                ui.painter().galley(chip.center() - g.size() / 2.0, g, c(pal.on_ter_box));
                right = chip.left() - 8.0;
            }
            if which.is_some() && self.profiles.renaming.as_ref().map(|x| x.0) == which {
                self.rename(ui, rect.with_max_x(right));
                continue;
            }
            two_lines(ui, rect, right, name, about, ink);
            if r.clicked() && !on {
                self.edit(which);
                self.turns += 1;
            }
        }
    }

    fn rename(&mut self, ui: &mut Ui, rect: Rect) {
        let pal = self.pal;
        let Some((i, mut text)) = self.profiles.renaming.take() else { return };
        let area = Rect::from_min_max(rect.min + vec2(10.0, 9.0), rect.max - vec2(6.0, 9.0));
        ui.painter().rect_filled(area, 12.0, c(pal.menu));
        let edit = TextEdit::singleline(&mut text)
            .id(Id::new("rename"))
            .font(bold(14.5))
            .text_color(c(pal.ink))
            .char_limit(40)
            .frame(false);
        let inner = area.shrink2(vec2(12.0, 6.0));
        // Отдельная область: поле не должно сдвигать строки под собой.
        let r = ui.new_child(UiBuilder::new().max_rect(inner)).add_sized(inner.size(), edit);
        if r.lost_focus() {
            // Escape оставляет прежнее имя.
            let name = text.trim();
            if !name.is_empty() && !ui.input(|i| i.key_pressed(Key::Escape)) {
                self.cfg.games[i].name = name.into();
            }
            return;
        }
        r.request_focus();
        self.profiles.renaming = Some((i, text));
    }
}

/// Место под строку списка.
fn line(ui: &mut Ui) -> Rect {
    ui.spacing_mut().item_spacing.y = 6.0;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
    rect.shrink2(vec2(6.0, 0.0))
}

/// Название и подпись под ним, обрезанные по `right`.
fn two_lines(ui: &Ui, rect: Rect, right: f32, name: &str, about: &str, ink: Color32) {
    for (text, font, dy) in [(name, bold(14.5), -10.0), (about, plain(13.8), 10.0)] {
        let mut job = text::LayoutJob::simple_singleline(text.into(), font, ink);
        job.wrap = text::TextWrapping::truncate_at_width(right - rect.left() - 24.0);
        let g = ui.painter().layout_job(job);
        ui.painter().galley(pos2(rect.left() + 18.0, rect.center().y + dy - g.size().y / 2.0), g, ink);
    }
}
