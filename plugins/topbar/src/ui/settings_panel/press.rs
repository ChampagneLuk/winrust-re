//! What a click does: the frame of the panel, then every row by its id.
use super::*;

impl SettingsPanel {
    pub(super) fn press(&mut self, id: i32, cx: &mut Cx) {
        let act = self.info.act;
        if self.ren.is_some() && id != NAME_FIELD && !self.rename(cx) {
            return; // (the field lost the focus: the name is kept, unless another template has it)
        }
        if id < TPL_ACT || id >= TPL_ACT + 3 * MAX_TEMPLATES as i32 {
            self.arm = None;
        }
        if id != SEARCH_FIELD && id != CLEAR {
            self.search_focus = false;
            self.search_all = false;
        }
        match id {
            BACK => self.go(frame::parent(self.page).unwrap_or(self.page), Way::Back),
            CLOSE => cx.close(),
            DEFAULTS => {
                self.put_defaults();
                self.relook(cx);
            }
            UNDO_RESET => {
                self.undo_defaults();
                self.relook(cx);
            }
            i if (SECT..SECT + frame::SECS.len() as i32).contains(&i) => self.go(self.last[(i - SECT) as usize], Way::Nav),
            i if (TAB..TAB + 4).contains(&i) => {
                if let Some(&page) = frame::SECS[frame::section(self.page)].pages.get((i - TAB) as usize) {
                    self.go(page, Way::Nav);
                }
            }
            i if (REL..REL + 4).contains(&i) => {
                if let Some(&page) = frame::links(self.page).get((i - REL) as usize) {
                    self.go(page, if frame::is_tab(page) { Way::Nav } else { Way::Fwd });
                }
            }
            i if (FOUND..FOUND + 20).contains(&i) => {
                if let Some(&page) = pages::ROWS.iter().find(|&&p| p as i32 == i - FOUND) {
                    self.go(page, Way::Nav);
                }
            }
            STRIP => {
                Self::set_search(usize::from(Self::search_now() == 0));
                self.relook(cx);
            }
            i if (STRIP..STRIP + 13).contains(&i) => {
                let f = stage::strip_flags()[(i - STRIP) as usize];
                f.set(!f.get());
                self.relook(cx);
            }
            i if (GHOST..GHOST + 3).contains(&i) => {
                style::set_side([Side::Bottom, Side::Left, Side::Right][(i - GHOST) as usize]);
                self.relook(cx);
            }
            SEARCH_FIELD => {
                self.search_focus = true;
                self.search_all = false;
            }
            CLEAR => {
                self.query.clear();
                self.search_all = false;
                self.search_focus = true;
            }
            i if (THEME..THEME + 3).contains(&i) => {
                style::set_style(style::ALL[(i - THEME) as usize]);
                self.relook(cx);
            }
            i if (ACCENT..ACCENT + 5).contains(&i) => {
                style::set_accent(Accent::ALL[(i - ACCENT) as usize]);
                self.relook(cx);
            }
            i if (APPEARANCE..APPEARANCE + 3).contains(&i) => {
                // the bar's own pick; Windows' setting stays as it is (Auto follows it)
                if style::set_mode_pref(ModePref::ALL[(i - APPEARANCE) as usize]) {
                    cx.run(move || act(Act::Mode));
                }
            }
            GO_LOOK => self.go(Page::Look, Way::Nav),
            GO_TEMPLATES => self.go(Page::Templates, Way::Nav),
            GO_LANG => self.go(Page::Lang, Way::Nav),
            GO_SHOT => self.go(Page::Shot, Way::Nav),
            GO_UPD => self.go(Page::Upd, Way::Nav),
            GO_CAL => self.go(Page::Calendar, Way::Fwd),
            GO_RESET => self.go(Page::Reset, Way::Fwd),
            REMOVE => self.go(Page::Rollback, Way::Fwd),
            i if (GLASS_ON..GLASS_FLAG + 4).contains(&i) => {
                use style::{DOCK_LABEL, DOCK_LIFT, GLASS, GLASS_BATTERY, GLASS_RIM};
                let f = [&GLASS, &GLASS, &GLASS_RIM, &GLASS_BATTERY, &DOCK_LIFT, &DOCK_LABEL][(i - GLASS_ON) as usize];
                f.set(!f.get());
                self.relook(cx);
            }
            i if (GLASS_DENSITY..GLASS_DENSITY + 3).contains(&i) => {
                style::set_glass_density(style::GlassDensity::ALL[(i - GLASS_DENSITY) as usize]);
                self.relook(cx);
            }
            i if (GLASS_TINT..GLASS_TINT + 3).contains(&i) => {
                style::set_glass_tint(style::GlassTint::ALL[(i - GLASS_TINT) as usize]);
                self.relook(cx);
            }
            i if (DOCK_ICON..DOCK_ICON + 4).contains(&i) => {
                style::set_dock_icon(style::DockIcon::ALL[(i - DOCK_ICON) as usize]);
                self.relook(cx);
            }
            i if (DOCK_SEARCH..DOCK_SEARCH + 3).contains(&i) => {
                Self::set_search((i - DOCK_SEARCH) as usize);
                self.relook(cx);
            }
            i if (DOCK_FULL..DOCK_FULL + 3).contains(&i) => {
                style::set_dock_full(style::DockFull::ALL[(i - DOCK_FULL) as usize]);
                self.relook(cx);
            }
            i if self.page == Page::Calendar && (cal_page::ADD..cal_page::END).contains(&i) => self.cal.press(i, cx),
            i if self.page == Page::Shot && (shot_page::KEY..shot_page::QUALITY + 6).contains(&i) => {
                if let Some(a) = self.shot.press(i) {
                    cx.run(move || act(a));
                }
            }
            TILE => {
                self.tiled = true;
                cx.run(move || act(Act::Tile));
            }
            i if (COLOR_ROW..COLOR_ROW + 7).contains(&i) => {
                let row = (i - COLOR_ROW) as usize;
                self.open = if self.open == Some(row) { None } else { Some(row) };
                self.open_at = None;
            }
            i if (CHIP..CHIP + 140).contains(&i) => {
                let (row, k) = (((i - CHIP) / 20) as usize, ((i - CHIP) % 20) as usize);
                style::set_custom_color(row, CHIPS.get(k).map(|&h| colorref(chip(h))));
                self.relook(cx);
            }
            i if (OPACITY..OPACITY + OPACITIES.len() as i32).contains(&i) => {
                style::set_bar_opacity(OPACITIES[(i - OPACITY) as usize]);
                self.relook(cx);
            }
            RESET_COLORS => {
                style::reset_custom();
                self.open = None;
                self.relook(cx);
            }
            i if (TEMPLATE..TEMPLATE + MAX_TEMPLATES as i32).contains(&i) => {
                let n = (i - TEMPLATE) as usize;
                if n >= self.themes.len() {
                    return;
                }
                self.themes[n].apply();
                self.relook(cx);
                self.follow = style::follow();
            }
            i if (TPL_ACT..TPL_ACT + 3 * MAX_TEMPLATES as i32).contains(&i) => {
                let n = ((i - TPL_ACT) / 3) as usize;
                let armed = self.arm.take().is_some_and(|a| a.0 == n);
                let Some(t) = self.themes.get(n) else { return };
                match (i - TPL_ACT) % 3 {
                    0 => self.ren = Some((n, t.name.clone())),
                    1 => cx.run(move || act(Act::LookExport(n))),
                    _ if !armed => self.arm = Some((n, None)),
                    _ => {
                        self.themes.remove(n);
                        style::save_themes(&self.themes);
                        // one of the pair that follows Windows: the fixed look is back
                        if style::follow_sync() {
                            self.relook(cx);
                        }
                        self.follow = style::follow();
                    }
                }
            }
            FOLLOW | FOLLOW_DARK => {
                // the next saved template, round and round
                let light = id == FOLLOW;
                let cur = if light { &self.follow.light } else { &self.follow.dark };
                let next = self.themes.iter().position(|t| t.name == *cur).map_or(0, |n| (n + 1) % self.themes.len());
                if let Some(t) = self.themes.get(next) {
                    style::set_follow(light, &t.name);
                    self.follow = style::follow();
                    self.relook(cx);
                }
            }
            FIXED => {
                style::follow_off();
                self.follow = style::follow();
                self.relook(cx);
            }
            SAVE if self.themes.len() >= MAX_TEMPLATES => {} // a full list: the new one would have no row to be pressed on
            SAVE => {
                let name = |n: usize| format!("{} {n}", t!("Шаблон", "Template", ja: "テンプレート", pt: "Modelo", zh: "模板"));
                let n = (1..).find(|&n| !self.themes.iter().any(|t| t.name == name(n))).unwrap_or(1);
                self.themes.push(Theme::current(&name(n)));
                style::save_themes(&self.themes);
            }
            IMPORT => cx.run(move || act(Act::LooksImport)),
            i if (LANG..LANG + 5).contains(&i) => {
                let l = [Lang::En, Lang::Ru, Lang::Ja, Lang::Pt, Lang::Zh][(i - LANG) as usize];
                winrust_common::set_lang(l);
                cx.run(move || act(Act::Language));
            }
            i if (SIDE..SIDE + 3).contains(&i) => {
                style::set_side([Side::Bottom, Side::Left, Side::Right][(i - SIDE) as usize]);
                self.relook(cx);
            }
            i if (SIZE..SIZE + 4).contains(&i) => {
                style::set_bar_size(style::BAR_SIZES[(i - SIZE) as usize]);
                self.relook(cx);
            }
            i if (BEHAVIOR..BEHAVIOR + SWITCHES).contains(&i) => self.toggle((i - BEHAVIOR) as usize, cx),
            SHOW_ALL => {
                let on = !style::bar_on_all_displays();
                style::set_bar_on_all_displays(on);
                self.say(cx, if on {
                    t!("Панель на каждом дисплее", "A bar on every display", ja: "すべてのディスプレイにバーを表示します", pt: "Uma barra em cada monitor", zh: "每个显示器上都有任务栏")
                } else {
                    t!("Панель только на главном дисплее", "The bar stays on the main display", ja: "メイン ディスプレイのみにバーを表示します", pt: "A barra fica só no monitor principal", zh: "任务栏仅在主显示器上")
                });
            }
            CAPTURE_KEYS | RECYCLE | CLOCK_SEC => {
                let f = match id {
                    CAPTURE_KEYS => &style::CAPTURE_KEYS,
                    RECYCLE => &style::SHOW_RECYCLE,
                    _ => &style::CLOCK_SECONDS,
                };
                f.set(!f.get());
                self.relook(cx);
            }
            DRAG_SNAP => {
                let on = !crate::drag_snap();
                crate::set_drag_snap(on);
                self.say(cx, if on {
                    t!("Окно у края экрана встаёт на место", "A window dropped on a screen edge snaps", ja: "画面端にドロップしたウィンドウはスナップします", pt: "A janela solta na borda da tela encaixa", zh: "拖到屏幕边缘的窗口会吸附")
                } else {
                    t!("Окно остаётся там, где его отпустили", "A window stays where it is dropped", ja: "ウィンドウはドロップした場所に残ります", pt: "A janela fica onde é solta", zh: "窗口停留在放开的位置")
                });
            }
            i if (ICON_GAP..ICON_GAP + style::ICON_GAPS.len() as i32).contains(&i) => {
                style::set_icon_gap(style::ICON_GAPS[(i - ICON_GAP) as usize]);
                self.relook(cx);
            }
            i if (TRAY_PX..TRAY_PX + style::TRAY_ICON_SIZES.len() as i32).contains(&i) => {
                style::set_tray_icon(style::TRAY_ICON_SIZES[(i - TRAY_PX) as usize]);
                self.relook(cx);
            }
            i if (GROUP_CLICK..GROUP_CLICK + 3).contains(&i) => {
                style::set_group_click(style::GroupClick::ALL[(i - GROUP_CLICK) as usize]);
                self.relook(cx);
            }
            i if (BAR_HOST..BAR_HOST + 6).contains(&i) => {
                let key = match (i - BAR_HOST) as usize {
                    0 => String::new(),
                    n => self.other_displays().nth(n - 1).map(|d| d.key.clone()).unwrap_or_default(),
                };
                let _ = winrust_common::bar_displays::set_main_choice(&key);
                self.displays = (self.info.displays)(); // which row is the main bar's now
                self.relook(cx);
            }
            i if (BAR_MON..BAR_MON + 8).contains(&i) => {
                // the display's bar goes or comes: the list is the bar's to read (it follows it at once, `Act::Relook`)
                if let Some(d) = self.displays.get_mut((i - BAR_MON) as usize).filter(|d| !d.main) {
                    d.on = !d.on;
                    let _ = winrust_common::bar_displays::set_hidden(&d.key, !d.on);
                }
                self.relook(cx);
            }
            i if (MON_PIC..MON_PIC + 8).contains(&i) => {
                // its picture: with "Bar on every display" off the first click gives this display a bar, then it comes and goes
                let first = !style::bar_on_all_displays();
                if let Some(d) = self.displays.get_mut((i - MON_PIC) as usize).filter(|d| !d.main) {
                    if first {
                        style::set_bar_on_all_displays(true);
                    }
                    if !first || !d.on {
                        d.on = !d.on;
                        let _ = winrust_common::bar_displays::set_hidden(&d.key, !d.on);
                    }
                }
                self.relook(cx);
            }
            SHOW_TRAY | ISLAND | ISLAND_FOLD | ISLAND_KEEP | DISCORD | ATT_DOT | NET | GPU | FIT | SHRINK | MIDDLE_NEW | HIBERNATE | SECOND_START | SECOND_PINS | SECOND_CLOCK | TRAY_DOT | ISLAND_FULL | ISLAND_PC | BAR_OVER => {
                let f = match id {
                    SHOW_TRAY => &style::SHOW_TRAY,
                    ISLAND => &style::ISLAND,
                    BAR_OVER => &style::BAR_OVER,
                    ISLAND_FULL => &style::ISLAND_FULL,
                    ISLAND_PC => &style::ISLAND_PC,
                    TRAY_DOT => &style::TRAY_DOT,
                    SECOND_START => &style::SECOND_START,
                    SECOND_PINS => &style::SECOND_PINS,
                    SECOND_CLOCK => &style::SECOND_CLOCK,
                    HIBERNATE => &style::SHOW_HIBERNATE,
                    MIDDLE_NEW => &style::MIDDLE_NEW,
                    ISLAND_FOLD => &style::ISLAND_THIN,
                    ISLAND_KEEP => &style::ISLAND_KEEP,
                    DISCORD => &style::DISCORD_COUNT,
                    ATT_DOT => &style::ATTENTION_DOT,
                    NET => &style::NET_WIDGET,
                    GPU => &style::GPU_WIDGET,
                    SHRINK => &style::SHRINK_ICONS,
                    _ => &style::FIT_CONTENT,
                };
                f.set(!f.get());
                self.relook(cx);
            }
            i if (ISLAND_DELAY..ISLAND_DELAY + 3).contains(&i) => {
                style::set_island_delay(style::IslandDelay::ALL[(i - ISLAND_DELAY) as usize]);
                self.relook(cx);
            }
            i if (DEV_BATTERY..DEV_BATTERY + 3).contains(&i) => {
                style::set_device_battery(style::DeviceBattery::ALL[(i - DEV_BATTERY) as usize]);
                self.relook(cx);
            }
            i if (ISLAND_MAX..ISLAND_MAX + 3).contains(&i) => {
                style::set_island_max(style::IslandMax::ALL[(i - ISLAND_MAX) as usize]);
                self.relook(cx);
            }
            i if (MARK..MARK + 3).contains(&i) => {
                style::set_mark(style::Mark::ALL[(i - MARK) as usize]);
                self.relook(cx);
            }
            i if (START_SIZE..START_SIZE + 2).contains(&i) => {
                style::START_COMPACT.set(i > START_SIZE);
                self.relook(cx);
            }
            START_FOLD => {
                style::START_FOLDERS.set(!style::START_FOLDERS.get());
                self.relook(cx);
            }
            i if (WIN_D..WIN_D + 2).contains(&i) => {
                style::DESKTOP_PRIMARY.set(i > WIN_D);
                self.relook(cx);
            }
            i if (WIN_I..WIN_I + 2).contains(&i) => {
                style::WIN_I_WINDOWS.set(i > WIN_I);
                if !cfg!(test) {
                    winrust_common::keys::forget(winrust_common::keys::WIN_I); // (a test never writes the user's file)
                }
                self.relook(cx);
            }
            i if (ISLAND_SHAPE..ISLAND_SHAPE + 2).contains(&i) => {
                style::ISLAND_NOTCH.set(i > ISLAND_SHAPE);
                self.relook(cx);
            }
            i if (APPS_ON..APPS_ON + 2).contains(&i) => {
                style::set_apps_on(style::AppsOn::ALL[(i - APPS_ON) as usize]);
                self.relook(cx);
            }
            i if (OTHER_BARS..OTHER_BARS + 2).contains(&i) => {
                style::set_other_bars(style::OtherBars::ALL[(i - OTHER_BARS) as usize]);
                self.relook(cx);
            }
            i if (APP_ICON..APP_ICON + style::APP_ICON_SIZES.len() as i32).contains(&i) => {
                style::set_app_icon(style::APP_ICON_SIZES[(i - APP_ICON) as usize]);
                self.relook(cx);
            }
            i if (AUTOHIDE..AUTOHIDE + 3).contains(&i) => {
                let mode = style::AutoHide::ALL[(i - AUTOHIDE) as usize];
                style::set_autohide(mode);
                self.say(cx, match mode {
                    style::AutoHide::Off => t!("Панель всегда на виду", "The bar stays visible", ja: "バーを常に表示", pt: "A barra fica visível", zh: "任务栏始终显示"),
                    style::AutoHide::Smart => t!("Панель прячется под окнами — наведите на край экрана", "The bar hides under windows — point at the screen edge", ja: "バーはウィンドウの下に隠れます — 画面の端にポインターを", pt: "A barra se oculta sob janelas — aponte para a borda", zh: "任务栏被窗口遮挡时隐藏 — 指向屏幕边缘"),
                    style::AutoHide::Always => t!("Панель прячется — наведите на край экрана", "The bar hides — point at the screen edge", ja: "バーが隠れます — 画面の端にポインターを", pt: "A barra se oculta — aponte para a borda", zh: "任务栏已隐藏 — 指向屏幕边缘"),
                });
            }
            CANCEL => self.go(Page::Help, Way::Back),
            YES => {
                style::reset_all();
                if !cfg!(test) {
                    crate::shot::reset(); // the capture key, the folder, the name and the format; the server's address stays, switched off
                    self.shot.reload();
                }
                crate::ui::qs_order::reset(); // the quick settings tiles go back to the design's order too
                crate::reset_shown(); // the tray icons kept on the bar: none
                crate::set_stick(false); // windows do not stick to edges
                crate::set_drag_snap(true); // and a window dropped on an edge snaps
                winrust_common::bar_displays::clear(); // every display has its bar again
                self.displays.iter_mut().for_each(|d| d.on = true);
                self.tiled = false;
                self.before = None;
                self.go(Page::Look, Way::Nav);
                self.relook(cx);
            }
            i if (ANIM..ANIM + 3).contains(&i) => style::set_anim(Anim::ALL[(i - ANIM) as usize]),
            ALT_SPACE => {
                let on = !self.sys.search_on();
                (self.sys.search_key, self.sys.keys) = (on, self.sys.keys.without(keys::Act::Search)); // as `set_alt_space` leaves them
                cx.run(move || act(Act::AltSpace(on)));
            }
            OPEN_LOG => cx.run(move || act(Act::OpenLog)),
            RESTART => cx.close_then(move || act(Act::Restart)),
            CHECK_NOW => {
                if !matches!(self.upd, Upd::Busy(_)) {
                    self.upd = Upd::Busy(None);
                    cx.run(move || act(Act::CheckUpdate));
                }
            }
            AUTO_UPDATE => {
                if let Some(on) = (self.info.auto)() {
                    cx.run(move || act(Act::AutoUpdate(!on)));
                }
            }
            UNDO => self.go(Page::Help, Way::Back),
            REMOVE_YES => {
                self.go(Page::Help, Way::Back);
                cx.run(move || act(Act::Remove));
            }
            _ => {}
        }
        if self.before.as_ref().is_some_and(|b| self.changed(b.page)) {
            self.before = None; // the page was changed after "Defaults": there is nothing to take back to
        }
    }

    /// The search on the bar: 0 none, 1 the button, 2 the field of the glass bar.
    pub(super) fn set_search(n: usize) {
        style::SHOW_SEARCH.set(n > 0);
        if n > 0 {
            style::set_dock_search(style::DockSearch::ALL[n]);
        }
    }

    /// The typed name becomes the template's (an empty one leaves the old one). False: another template has it, and the field
    /// stays with a word about that.
    pub(super) fn rename(&mut self, cx: &mut Cx) -> bool {
        let Some((n, text)) = &self.ren else { return true };
        if !style::rename_theme(&mut self.themes, *n, &style::look_name(text)) {
            self.say(cx, t!("Шаблон с таким именем уже есть", "There is a template with this name already", ja: "同じ名前のテンプレートがあります", pt: "Já existe um modelo com este nome", zh: "已有同名模板"));
            return false;
        }
        self.ren = None;
        self.follow = style::follow();
        true
    }

    /// One of the switches of the pages (`BEHAVIOR + n`); the ones the bar shows at once say so in a toast.
    pub(super) fn toggle(&mut self, n: usize, cx: &mut Cx) {
        use style::{ALTTAB_HOVER, CPU_WIDGET, LOAD_GRAPH, PREVIEW_ON_CLICK, PRTSC_REGION, RAM_WIDGET, TRAY_OTHER_MONITORS};
        let text: &'static str = match n {
            0 => return, // was "Hide automatically": the AUTOHIDE row now
            1 => {
                let on = !style::align_left();
                style::set_align_left(on);
                if on {
                    t!("Кнопки прижаты влево", "Buttons are on the left", ja: "ボタンを左に配置しました", pt: "Botões à esquerda", zh: "按钮已靠左")
                } else {
                    t!("Кнопки по центру", "Buttons are centered", ja: "ボタンを中央に配置しました", pt: "Botões centralizados", zh: "按钮已居中")
                }
            }
            2 => {
                let on = !style::start_left();
                style::set_start_left(on);
                if on {
                    t!("Кнопка «Пуск» в левом углу", "Start is in the left corner", ja: "スタートを左端に配置しました", pt: "Iniciar no canto esquerdo", zh: "开始按钮已移到左角")
                } else {
                    t!("Кнопка «Пуск» среди кнопок", "Start is among the buttons", ja: "スタートをボタンの間に戻しました", pt: "Iniciar entre os botões", zh: "开始按钮回到按钮之间")
                }
            }
            3 => {
                let on = !style::alttab_per_monitor();
                style::set_alttab_per_monitor(on);
                if on {
                    t!("Alt+Tab покажет окна только этого монитора", "Alt+Tab lists windows from this monitor only", ja: "Alt+Tab はこのモニターのウィンドウのみ", pt: "Alt+Tab mostra só as janelas deste monitor", zh: "Alt+Tab 仅显示此显示器的窗口")
                } else {
                    t!("Alt+Tab покажет окна всех мониторов", "Alt+Tab lists windows from every monitor", ja: "Alt+Tab はすべてのモニターのウィンドウ", pt: "Alt+Tab mostra as janelas de todos os monitores", zh: "Alt+Tab 显示所有显示器的窗口")
                }
            }
            5..=10 => {
                let f = [&ALTTAB_HOVER, &PREVIEW_ON_CLICK, &PRTSC_REGION, &CPU_WIDGET, &RAM_WIDGET, &LOAD_GRAPH][n - 5];
                f.set(!f.get());
                return self.relook(cx);
            }
            11 if style::other_bars() == style::OtherBars::Same => {
                style::SECOND_TRAY.set(!style::SECOND_TRAY.get());
                return self.relook(cx);
            }
            11 => {
                let on = !TRAY_OTHER_MONITORS.get();
                TRAY_OTHER_MONITORS.set(on);
                if on {
                    t!("Выберите значки в меню «⌃» на втором мониторе", "Pick the icons in the “⌃” menu on the second monitor", ja: "2 台目のモニターの「⌃」で選択", pt: "Escolha os ícones no “⌃” do segundo monitor", zh: "在第二台显示器的“⌃”菜单中选择图标")
                } else {
                    t!("На других мониторах трей скрыт", "The tray is hidden on other monitors", ja: "ほかのモニターではトレイを非表示", pt: "Bandeja oculta nos outros monitores", zh: "其他显示器上已隐藏托盘")
                }
            }
            12..=17 => {
                let f = style::BAR_BUTTONS[n - 12];
                f.set(!f.get());
                return self.relook(cx);
            }
            18 => {
                style::NEVER_COMBINE.set(!style::NEVER_COMBINE.get());
                return self.relook(cx);
            }
            19 => {
                style::SHOW_KILL.set(!style::SHOW_KILL.get());
                return self.relook(cx);
            }
            _ => {
                let on = !crate::stick();
                crate::set_stick(on);
                if on {
                    t!("Окна прилипают к краям и друг к другу", "Windows snap to edges and each other", ja: "ウィンドウが端やほかのウィンドウに吸着します", pt: "As janelas grudam nas bordas", zh: "窗口会吸附到边缘和其他窗口")
                } else {
                    t!("Окна двигаются свободно", "Windows move freely", ja: "ウィンドウは自由に移動します", pt: "As janelas se movem livremente", zh: "窗口可自由移动")
                }
            }
        };
        self.say(cx, text);
    }
}
