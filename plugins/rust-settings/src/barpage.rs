//! The bar's own menu on the Right-click menu page: the menu itself as a list whose rows are dragged, moved, parted by a rule and
//! taken out, and under it what is not in the menu. The arrangement is `winrust_common::barmenu`'s file, which the bar reads when its
//! menu opens; how the list looks is draw/barmenu.rs, what a click and a drag do is app/barmenu.rs.
use std::cell::Cell;

use winrust_common::{
    barmenu::{Item, Menu},
    keys,
};

use crate::{Cmd, Extra, GAct, Group, Line, Op, Row, os::os};

thread_local! { static BAR: Cell<bool> = const { Cell::new(false) } } // the page shows the bar's menu, not the one of files and folders

#[must_use]
pub fn shown() -> bool {
    BAR.get()
}

pub fn show(bar: bool) {
    BAR.set(bar);
}

/// The two menus of the switch at the top of the page.
#[must_use]
pub fn whose() -> [&'static str; 2] {
    [t!("Файлы и папки", "Files and folders", ja: "ファイルとフォルダー", pt: "Arquivos e pastas", zh: "文件和文件夹"), t!("Панель", "Bar", ja: "バー", pt: "Barra", zh: "任务栏")]
}

/// A row of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BarRow {
    pub item: Item,
    pub rule: bool,
    /// What stands at its right: the shortcut, or that this bar does not have it.
    pub note: String,
    /// Its program is installed.
    pub here: bool,
}

/// "Which menu", over both of them.
pub(crate) fn pick() -> Group {
    // (the names of both are the line's value, so that the search finds the bar's menu by its name too)
    let mut l = Line::new(Row::Cycle(t!("Какое меню", "Which menu", ja: "どのメニュー", pt: "Qual menu", zh: "哪个菜单").into(), || whose().join(" \u{b7} "), Op::MenuOf)).key("menu-of");
    l.sub = if shown() {
        t!("Правый клик по пустому месту панели", "Right-click an empty part of the bar", ja: "バーの空いている部分を右クリック", pt: "Clique com o botão direito em um espaço vazio da barra", zh: "右键单击任务栏的空白处")
    } else {
        t!("Правый клик в файловом менеджере и на рабочем столе", "Right-click in File Explorer and on the desktop", ja: "エクスプローラーとデスクトップで右クリック", pt: "Clique com o botão direito no Explorador de Arquivos e na área de trabalho", zh: "在文件资源管理器和桌面上右键单击")
    }
    .into();
    Group::new("").rows(vec![l])
}

pub(crate) fn bar_rows() -> Vec<Group> {
    let o = os();
    let (menu, combos) = (o.bar_menu(), keys::Keys::parse(&o.keys_text()));
    let rows: Vec<BarRow> = menu
        .rows
        .iter()
        .map(|r| {
            let here = o.bar_has(r.item);
            let note = if !here {
                t!("на этой панели его нет", "not on this bar", ja: "このバーにはありません", pt: "não está nesta barra", zh: "此任务栏上没有").into()
            } else if menu.keys {
                keys::caps(r.item.combo(&combos)).join(" ")
            } else {
                String::new()
            };
            BarRow { item: r.item, rule: r.rule, note, here }
        })
        .collect();
    let out = menu.out();
    // only "Bar settings" may be left: English and Portuguese have a word of their own for one
    let count = if rows.len() == 1 { t!("Пунктов: 1", "1 item", ja: "1 項目", pt: "1 item", zh: "1 项").into() } else { tf!("Пунктов: {}", "{} items", ja: "{} 項目", pt: "{} itens", zh: "{} 项", rows.len()) };
    let mut list = Group::new(t!("Меню панели", "Bar menu", ja: "バーのメニュー", pt: "Menu da barra", zh: "任务栏菜单"))
        .note(count)
        .extra(Extra::BarMenu(rows));
    if menu.rows != Menu::default().rows {
        list = list.act(t!("Сбросить", "Reset", ja: "リセット", pt: "Redefinir", zh: "重置"), false, GAct::BarReset);
    }
    let mut rest = Group::new(t!("Вне меню", "Not in the menu", ja: "メニューにない項目", pt: "Fora do menu", zh: "不在菜单中"));
    rest = if out.is_empty() {
        rest.empty(t!("Все пункты в меню", "Every item is in the menu", ja: "すべての項目がメニューにあります", pt: "Todos os itens estão no menu", zh: "所有项目都在菜单中"))
    } else {
        rest.note(t!("Нажмите, чтобы вернуть", "Click to put it back", ja: "クリックすると戻ります", pt: "Clique para devolver", zh: "点击即可放回")).extra(Extra::BarOut(out))
    };
    let keys = Line::new(Row::Switch(t!("Сочетания клавиш в меню", "Keyboard shortcuts in the menu", ja: "メニューにショートカット キーを表示", pt: "Atalhos de teclado no menu", zh: "在菜单中显示键盘快捷键").into(), || Some(os().bar_menu().keys), Op::BarKeys));
    let win10 = Line::new(Row::Item(
        t!("Порядок как в Windows 10", "The order as in Windows 10", ja: "Windows 10 と同じ順序", pt: "A ordem do Windows 10", zh: "Windows 10 的顺序").into(),
        t!("Применить", "Use it", ja: "使用", pt: "Usar", zh: "使用").into(),
        Cmd::BarWin10,
    ))
    .subtitle(t!(
        "Сначала раскладки окон, затем диспетчер задач и настройки",
        "Window layouts first, then Task Manager and settings",
        ja: "先にウィンドウの配置、続いてタスク マネージャーと設定",
        pt: "Primeiro os layouts de janelas, depois o Gerenciador de Tarefas e as configurações",
        zh: "先是窗口布局，然后是任务管理器和设置"
    ));
    vec![list, rest, Group::new(t!("Параметры", "Options", ja: "オプション", pt: "Opções", zh: "选项")).rows(vec![keys, win10])]
}