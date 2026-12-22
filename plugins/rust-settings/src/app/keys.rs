//! The Shortcuts page: a line waits for a combination, takes it or says why not; a key goes back to its default, or off.

use super::*;
use crate::keyspage::{self, Do};
use winrust_common::keys::{self, ACTIONS, Act, Keys, NONE};

/// A line that waits this long for a combination stops waiting (as the bar's own capture key does).
const RECORD_MS: u64 = 15_000;

impl Settings {
    fn keys_state(&self) -> (String, Keys, keyspage::Env) {
        let (text, env) = (os().keys_text(), os().keys_env());
        let k = keyspage::keys_of(&text, &env);
        (text, k, env)
    }

    fn key_flat(&self, act: Act) -> Option<usize> {
        self.flat_of(|l| matches!(l.row, Row::Key(_, a, _) if a == act))
    }

    /// `id` is a part of the line that waits, or that says why a key was not taken.
    pub(super) fn key_line_has(&self, id: Id) -> bool {
        let act = self.rec.map(|r| r.0).or(self.rec_err.as_ref().map(|e| e.0));
        act.and_then(|a| self.key_flat(a)).is_some_and(|f| (ID_ROW..ID_HIT).contains(&id) && (id - ID_ROW) / 32 == f as Id)
    }

    /// The buttons of the line of `act`, as it is now.
    #[must_use]
    pub fn key_buttons(&self, act: Act, l: &Line) -> Vec<Do> {
        keyspage::buttons(act, l.cur.unwrap_or(0) as u32, l.on == Some(true), self.rec.is_some_and(|(a, _)| a == act))
    }

    /// A click on button `i` of the line of `act`.
    pub(super) fn key_press(&mut self, act: Act, i: usize, cx: &mut Cx) {
        let Some(b) = self.key_flat(act).and_then(|f| self.line(f)).and_then(|l| self.key_buttons(act, l).get(i).copied()) else { return };
        self.rec_stop();
        match b {
            Do::Record => {
                self.rec = Some((act, anim::now_ms() + RECORD_MS));
                os().keys_record(self.hwnd, true);
            }
            Do::Cancel => {}
            Do::Disable => _ = self.key_write(act, NONE, cx),
            Do::Reset => {
                let (_, k, _) = self.keys_state();
                let def = act.action().key;
                match k.owner(act, def).filter(|_| def != 0) {
                    Some(o) => self.rec_err = Some((act, keyspage::default_taken_text(def, o))),
                    None => _ = self.key_write(act, if def == 0 { NONE } else { def }, cx),
                }
            }
        }
        self.read_page();
        self.key_focus(act, cx);
        cx.invalidate();
    }

    /// The buttons of the line have changed under the focus: it goes to the harmless one (Cancel, or Change), never to Disable.
    fn key_focus(&self, act: Act, cx: &mut Cx) {
        if let Some(flat) = self.key_flat(act)
            && let Some(l) = self.line(flat)
        {
            cx.focus(row_id(flat, P_CTL + self.key_buttons(act, l).len().saturating_sub(1) as Id));
        }
    }

    /// No line waits any more, and none says why something was not taken.
    pub fn rec_stop(&mut self) {
        if self.rec.take().is_some() {
            os().keys_record(self.hwnd, false);
        }
        self.rec_err = None;
    }

    /// `combo` was pressed while a line waited: Esc ends it, a combination that can be had is written, any other is explained and the
    /// line goes on waiting.
    pub fn key_caught(&mut self, combo: u32, cx: &mut Cx) {
        const ESC: u32 = 0x1B;
        let Some((act, _)) = self.rec else { return };
        let (_, k, _) = self.keys_state();
        let refused = keys::refuse(act, combo).map(|no| keyspage::no_text(no, combo)).or_else(|| k.owner(act, combo).map(|o| keyspage::taken_text(combo, o)));
        match refused {
            Some(why) if combo != ESC => {
                self.rec = Some((act, anim::now_ms() + RECORD_MS)); // each try has its time
                self.rec_err = Some((act, why));
            }
            _ => {
                self.rec_stop();
                if combo != ESC && self.key_write(act, combo, cx) {
                    self.say(format!("{}: {}", keyspage::name(act), keys::shown(combo)), cx);
                }
                self.read_page();
                self.key_focus(act, cx);
            }
        }
        cx.invalidate();
    }

    /// Writes the combination of `act`; the default is no line at all, unless the bar's own settings say something else.
    fn key_write(&mut self, act: Act, combo: u32, cx: &mut Cx) -> bool {
        let (text, _, env) = self.keys_state();
        let default = Keys::DEFAULT.of(act);
        let line = (combo != default || env.elsewhere(act).is_some_and(|c| c != default)).then(|| keys::written(combo));
        self.keys_save(&keys::with(&text, act.action().id, line.as_deref()), cx)
    }

    pub(super) fn keys_save(&mut self, text: &str, cx: &mut Cx) -> bool {
        let ok = os().keys_save(text);
        if !ok {
            self.say(t!("Не удалось сохранить сочетания клавиш", "Could not save the shortcuts", ja: "ショートカットを保存できませんでした", pt: "Não foi possível salvar os atalhos", zh: "无法保存快捷键"), cx);
        }
        ok
    }

    /// "Reset all": the first click asks for a second.
    pub(super) fn keys_reset(&mut self, cx: &mut Cx) {
        self.rec_stop();
        if !self.once_more(keyspage::RESET_ALL) {
            self.armed_until = Some(anim::now_ms() + keyspage::RESET_MS);
            return;
        }
        let (text, _, env) = self.keys_state();
        let mut text = keys::without_keys(&text);
        for a in ACTIONS.iter().filter(|a| env.elsewhere(a.act).is_some()) {
            text = keys::with(&text, a.id, Some(&keys::written(a.key)));
        }
        if self.keys_save(&text, cx) {
            self.say(t!("Все сочетания снова стандартные", "All shortcuts are back to the defaults", ja: "すべてのショートカットを既定に戻しました", pt: "Todos os atalhos voltaram ao padrão", zh: "所有快捷键已恢复默认"), cx);
        }
    }
}
