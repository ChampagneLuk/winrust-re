//! The running job on the screen: the row of it at the right end of the status line (its label, how far, how fast, a bar, the buttons),
//! the panel over the line that says more (the file, the time left, what waits in the queue), how a job ended, and a failure with
//! Retry, which stays until it is answered. The sizes are the design's (Explorer.dc.html, "Copy progress").
use winrust_common::{t, tf};
use winrust_ui::{
    anim::{CubicBezier, LINEAR, SPRING, now_ms},
    frame::{Frame, Id},
    gfx::{Align, Canvas, Font, Rect, Rgba, Xf},
    widgets::scroll::{bar_down, bar_drag, bar_id, bar_up, scroll, wheel},
};

use super::{
    backend::{Do, How, JobEnd, JobView, Wait},
    draw::{HEAD_H, ROW_H, look_ring},
    look::{SMALL, T1, T2, T3, accent, ink},
    model::*,
    text,
};

const PAUSE: &str = "M9 6v12M15 6v12";
const RESUME: &str = "M8 5.5v13l10-6.5z";
const CROSS: &str = "M7 7l10 10M17 7L7 17";
const MORE: &str = "M6 15l6-6 6 6";
const FEWER: &str = "M6 9l6 6 6-6";
const TICK: &str = "M5 12.5l4.5 4.5L19 7.5";

/// The bar of a failure, and why a file did not go through.
const AMBER_BAR: Rgba = Rgba::pair(0xe5a23a, 0xe5a23a);
const WHY: Rgba = Rgba::pair(0xe8b15a, 0x8a5a00);

/// How long a job that ended stays in the line, ms: less when the next one runs already.
const ENDED_MS: u64 = 2000;
const ENDED_NEXT_MS: u64 = 500;
/// Under this width of the window the row has no bar and no speed.
const NARROW: f32 = 800.0;
const PAD: f32 = 20.0;
/// A row of the queue, and how many are seen at once.
const Q_ROW: f32 = 28.0;
const Q_ROWS: f32 = 5.0;
/// The lines of the panel's small print, and the most of the failures' list that is seen.
const LINE: f32 = 16.0;
const LINE_GAP: f32 = 4.0;
const ERRS_H: f32 = 72.0;

const BIG: Font = Font::new(16.0, 600);
const HEAD: Font = Font::new(13.0, 600);
const BTN: Font = Font::new(12.5, 500);

/// "·" between two things of a line.
fn dotted(parts: &[String]) -> String {
    parts.iter().filter(|p| !p.is_empty()).map(String::as_str).collect::<Vec<_>>().join(" \u{00B7} ")
}

fn percent(frac: Option<f32>) -> String {
    frac.map_or_else(String::new, |x| format!("{}%", (x * 100.0).round()))
}

fn paused_word() -> &'static str {
    t!("Приостановлено", "Paused", ja: "一時停止中", pt: "Em pausa", zh: "已暂停")
}

fn queued_text(n: usize) -> String {
    tf!("и ещё {}", "and {} more", ja: "ほか {} 件", pt: "e mais {}", zh: "还有 {} 个", n)
}

/// The words beside the label in the status line: how far and how fast.
pub(super) fn side_text(j: &JobView, narrow: bool) -> String {
    match (j.paused, j.frac) {
        (true, _) => dotted(&[paused_word().into(), percent(j.frac)]),
        (false, Some(_)) => dotted(&[percent(j.frac), if narrow || j.rate == 0 { String::new() } else { text::rate(j.rate) }]),
        (false, None) if narrow => String::new(),
        (false, None) => t!("Расчёт…", "Calculating…", ja: "計算中…", pt: "Calculando…", zh: "正在计算…").into(),
    }
}

/// The line of numbers of the panel: files, bytes, speed, the time left (a paused job has no speed and no time).
pub(super) fn meta_text(j: &JobView, narrow: bool) -> String {
    // a line that is too long breaks between two things, not inside one
    let dotted = |parts: &[String]| dotted(&parts.iter().map(|p| p.replace(' ', "\u{00A0}")).collect::<Vec<_>>());
    let wait = || t!("Расчёт оставшегося времени…", "Calculating remaining time…", ja: "残り時間を計算中…", pt: "Calculando o tempo restante…", zh: "正在计算剩余时间…").to_string();
    let files = if j.files.1 > 1 { text::files_of(j.files.0, j.files.1) } else { String::new() };
    let bytes = if j.bytes.1 > 0 { format!("{} / {}", text::size1(j.bytes.0), text::size1(j.bytes.1)) } else { String::new() };
    if j.paused {
        return dotted(&[files, bytes]);
    }
    if j.frac.is_none() {
        return wait();
    }
    let left = j.left.map_or_else(wait, |s| tf!("Осталось примерно: {}", "About {} remaining", ja: "残り約 {}", pt: "Cerca de {} restantes", zh: "大约剩余 {}", text::seconds(s)));
    dotted(&[files, bytes, if narrow || j.rate == 0 { String::new() } else { text::rate(j.rate) }, left])
}

/// What the panel over the status line shows.
enum Panel {
    Live(JobView),
    Failed(JobEnd),
}

impl Fm {
    /// A job ended (`WM_JOB`): a failure stays until it is answered, the rest is said in the line for a moment.
    pub fn job_ended(&mut self, end: JobEnd) {
        let next = self.job.is_some();
        if !next {
            self.job_open = false;
        }
        if end.how == How::Failed {
            self.job_errs = winrust_ui::widgets::scroll_model::Scroll::default();
            self.fails.push(end);
        } else {
            self.ended = Some((end, now_ms() + if next { ENDED_NEXT_MS } else { ENDED_MS }));
        }
    }

    /// The failure on the screen is let go.
    pub fn fail_close(&mut self) {
        if let Some(e) = self.fails.pop() {
            self.be.run(self.hwnd, Do::JobForget(e.id));
        }
    }

    /// The buttons of the job; true when `id` was one of them.
    pub fn job_click(&mut self, id: Id) -> bool {
        match id {
            ID_JOB_CANCEL => self.be.run(self.hwnd, Do::JobCancel),
            ID_JOB_PAUSE => {
                let on = self.job.as_ref().is_some_and(|j| !j.paused);
                self.be.run(self.hwnd, Do::JobPause(on));
                self.job = self.be.job();
            }
            ID_JOB_MORE => self.job_open = !self.job_open,
            ID_JOB_RETRY => {
                if let Some(e) = self.fails.pop() {
                    self.be.run(self.hwnd, Do::JobRetry(e.id));
                    self.job = self.be.job();
                }
            }
            ID_JOB_CLOSE => self.fail_close(),
            i if (ID_JOB_DROP..ID_UNPIN).contains(&i) => {
                if let Some(&q) = self.geo.queue.get((i - ID_JOB_DROP) as usize) {
                    self.be.run(self.hwnd, Do::JobDrop(q));
                }
            }
            _ => return false,
        }
        true
    }

    /// The pointer on the bars of the panel's two lists; true when `id` was one of them.
    pub fn job_bar(&mut self, id: Id, at: Bar) -> bool {
        let s = if id == bar_id(ID_JOB_ERRS) { &mut self.job_errs } else if id == bar_id(ID_JOB_QUEUE) { &mut self.job_queue } else { return false };
        match at {
            Bar::Down(y) => _ = bar_down(s, y, now_ms()),
            Bar::Drag(y) => bar_drag(s, y, now_ms()),
            Bar::Up => bar_up(s),
        }
        true
    }

    /// The wheel over one of the panel's lists.
    pub fn job_wheel(&mut self, pointer: Option<(f32, f32)>, dy: f32) -> bool {
        wheel(&mut self.job_errs, pointer, dy, LINE + LINE_GAP, now_ms()) || wheel(&mut self.job_queue, pointer, dy, Q_ROW, now_ms())
    }

    /// What the panel shows now: a failure before the job that runs (which has its row in the line meanwhile).
    fn panel(&self) -> Option<Panel> {
        match (self.fails.last(), &self.job) {
            (Some(e), _) => Some(Panel::Failed(e.clone())),
            (None, Some(j)) if self.job_open => Some(Panel::Live(j.clone())),
            _ => None,
        }
    }

    /// The panel, its lower edge at `bottom` in the content `r`; how high it is (0 when there is none).
    pub(super) fn job_panel(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect, bottom: f32) -> f32 {
        // a scroll area that is not drawn takes no wheel
        (self.job_errs.area, self.job_queue.area) = (Rect::default(), Rect::default());
        self.geo.queue.clear();
        let Some(panel) = self.panel() else {
            self.job_since = 0;
            return 0.0;
        };
        let narrow = f.size.0 < NARROW;
        if self.job_since == 0 {
            self.job_since = f.now;
        }
        let (head, big, frac, bar, meta) = match &panel {
            Panel::Live(j) => {
                let head = if j.paused { dotted(&[j.label.clone(), paused_word().into()]) } else { j.label.clone() };
                (head, percent(j.frac), j.frac, if j.paused { ink(0.3) } else { accent() }, meta_text(j, narrow))
            }
            Panel::Failed(e) => (e.title(), String::new(), Some(e.frac), AMBER_BAR, e.note.clone()),
        };
        // the buttons, at the right end
        let labels: Vec<(Id, &str, bool)> = match &panel {
            Panel::Live(j) => {
                let pause = if j.paused { t!("Продолжить", "Resume", ja: "再開", pt: "Retomar", zh: "继续") } else { t!("Пауза", "Pause", ja: "一時停止", pt: "Pausar", zh: "暂停") };
                let mut v = vec![(ID_JOB_CANCEL, t!("Отмена", "Cancel", ja: "キャンセル", pt: "Cancelar", zh: "取消"), false)];
                if j.can_pause { v.insert(0, (ID_JOB_PAUSE, pause, j.paused)); }
                v
            }
            Panel::Failed(e) => {
                let mut v = vec![(ID_JOB_CLOSE, t!("Закрыть", "Close", ja: "閉じる", pt: "Fechar", zh: "关闭"), false)];
                if e.retry { v.insert(0, (ID_JOB_RETRY, t!("Повторить", "Retry", ja: "再試行", pt: "Tentar novamente", zh: "重试"), true)); }
                v
            }
        };
        let widths: Vec<f32> = labels.iter().map(|b| c.measure(b.1, BTN).ceil() + 28.0).collect();
        let btns_w = widths.iter().sum::<f32>() + 8.0 * (widths.len() - 1) as f32;
        let (x, w) = (r.x + PAD, r.w - 2.0 * PAD);
        let left_w = (w - 16.0 - btns_w).max(80.0);
        // the left column: the file, the numbers (as many lines as they need), the files that did not go through
        let small = SMALL.tabular();
        let file = if let Panel::Live(j) = &panel { j.file.as_str() } else { "" };
        let meta_h = if meta.is_empty() { 0.0 } else { c.lines(&meta, small, left_w).clamp(1, 4) as f32 * LINE };
        let errs_n = if let Panel::Failed(e) = &panel { e.files.len() } else { 0 };
        let errs_all = errs_n as f32 * (LINE + LINE_GAP) - LINE_GAP;
        let errs_h = if errs_n > 0 { errs_all.min(ERRS_H) } else { 0.0 };
        let rows = [if file.is_empty() { 0.0 } else { LINE }, meta_h, errs_h];
        let col_h = rows.iter().filter(|h| **h > 0.0).map(|h| h + LINE_GAP).sum::<f32>() - LINE_GAP;
        let head_h = if big.is_empty() { 16.0 } else { 19.0 };
        let base = 1.0 + 14.0 + head_h + 8.0 + 6.0 + 10.0 + col_h.max(32.0) + 12.0;
        // the queue, as much of it as leaves the list two rows
        let queue: Vec<Wait> = if matches!(panel, Panel::Live(_)) { self.be.queue() } else { Vec::new() };
        let q_top = 12.0 + 1.0 + 8.0 + 19.0;
        let room = bottom - r.y - base - q_top - HEAD_H - 2.0 * ROW_H;
        let q_rows = (queue.len() as f32 * Q_ROW).min(Q_ROWS * Q_ROW).min(room.max(Q_ROW));
        let h = base + if queue.is_empty() { 0.0 } else { q_top + q_rows };

        let b = Rect::new(r.x, bottom - h, r.w, h);
        f.item(ID_JOB_PANEL, b); // a click on it is not one on the empty folder
        // it comes in from 8 DIPs below, over 200 ms
        let k = if f.still() { 1.0 } else { SPRING.ease((f.now.saturating_sub(self.job_since) as f32 / 200.0).clamp(0.0, 1.0)) };
        if k < 1.0 {
            f.due(f.now + 8);
        }
        c.faded(k, |c| c.transformed(b.cx(), b.cy(), 1.0, 0.0, 8.0 * (1.0 - k), |c| {
            c.fill(b, 0.0, ink(0.025));
            c.fill(Rect::new(b.x, b.y, b.w, 1.0), 0.0, ink(0.07));
            let mut y = b.y + 1.0 + 14.0;
            let bw = c.measure(&big, BIG.tabular()).ceil();
            c.text(&big, Rect::new(x + w - bw - 2.0, y, bw + 2.0, head_h), BIG.tabular(), T1, Align::End);
            c.text_fit(&head, Rect::new(x, y + head_h - 16.0, w - bw - 12.0, 16.0), HEAD, T1, Align::Start);
            y += head_h + 8.0;
            self.job_bar_draw(c, f, Rect::new(x, y, w, 6.0), frac, bar);
            y += 6.0 + 10.0;
            // the buttons
            let mut bx = x + w - btns_w;
            for ((id, label, main), bw) in labels.iter().zip(&widths) {
                let q = Rect::new(bx, y, *bw, 32.0);
                let hot = f.focusable(*id, q);
                f.hand();
                c.transformed(q.cx(), q.cy(), 1.0 - 0.03 * hot.press, 0.0, 0.0, |c| {
                    c.fill(q, 9.0, if *main { accent().alpha(0.26 + 0.06 * hot.hover) } else { ink(0.08 + 0.04 * hot.hover) });
                    c.text(label, q, BTN, T1, Align::Center);
                });
                if hot.focus {
                    c.ring(q.inset(-2.0), 11.0, 2.0, look_ring());
                }
                bx += bw + 8.0;
            }
            // the left column
            let mut ly = y;
            if !file.is_empty() {
                file_line(c, file, Rect::new(x, ly, left_w, LINE));
                ly += LINE + LINE_GAP;
            }
            if meta_h > 0.0 {
                c.text_wrapped(&meta, Rect::new(x, ly, left_w, meta_h), small, T3, LINE, 4);
                ly += meta_h + LINE_GAP;
            }
            if let Panel::Failed(e) = &panel && errs_n > 0 {
                let mut s = std::mem::take(&mut self.job_errs);
                scroll(c, f, ID_JOB_ERRS, Rect::new(x, ly, left_w, errs_h), &mut s, errs_all, |c, _f, v| {
                    let pitch = LINE + LINE_GAP;
                    let first = (v.y / pitch).max(0.0) as usize;
                    let last = ((v.bottom() / pitch).ceil().max(0.0) as usize).min(errs_n);
                    for (i, (name, why)) in e.files.iter().enumerate().take(last).skip(first) {
                        let ry = v.at(i as f32 * pitch);
                        let room = left_w - if errs_all > errs_h { 14.0 } else { 0.0 };
                        let ww = c.measure(why, SMALL).ceil().min(room * 0.6);
                        let nw = (c.measure(name, SMALL).ceil() + 1.0).min(room - ww - 8.0);
                        c.text_fit(name, Rect::new(x, ry, nw, LINE), SMALL, T1, Align::Start);
                        c.text_fit(why, Rect::new(x + nw + 8.0, ry, ww + 1.0, LINE), SMALL, WHY, Align::Start);
                    }
                });
                self.job_errs = s;
            }
            if !queue.is_empty() {
                self.queue_list(c, f, &queue, Rect::new(x - 8.0, b.y + base - 12.0, w + 16.0, q_top + q_rows));
            }
        }));
        h
    }

    /// The bar of a job in `r`: filled to `frac`, or a piece of it running across while that is not known.
    fn job_bar_draw(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect, frac: Option<f32>, fill: Rgba) {
        /// `cubic-bezier(.4, 0, .6, 1)` over 1.4 s.
        const RUN: CubicBezier = CubicBezier::new(0.4, 0.0, 0.6, 1.0);
        let radius = r.h / 2.0;
        c.fill(r, radius, ink(if r.h > 5.0 { 0.09 } else { 0.10 }));
        let (x, w) = match frac {
            Some(k) => (0.0, r.w * f.tween(ID_JOB_CANCEL, if r.h > 5.0 { 3 } else { 2 }, k, 200, LINEAR)),
            None if f.still() || self.job.as_ref().is_some_and(|j| j.paused) => (0.35 * r.w, 0.3 * r.w),
            None => {
                f.due(f.now + 16);
                ((-1.1 + 4.6 * RUN.ease((f.now % 1400) as f32 / 1400.0)) * 0.3 * r.w, 0.3 * r.w)
            }
        };
        let part = Rect::new(r.x + x, r.y, w, r.h);
        // (the piece that runs is cut by the bar's round ends)
        if frac.is_some() { c.clipped(r, |c| c.fill(part, radius, fill)) } else { c.masked(r, radius, Xf::NONE, |c| c.fill(part, radius, fill)) }
    }

    /// What waits: "Queued: 3", then a row for each with where it goes and a cross that takes it out.
    fn queue_list(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, queue: &[Wait], r: Rect) {
        c.fill(Rect::new(r.x, r.y + 12.0, r.w, 1.0), 0.0, ink(0.06));
        c.text(&tf!("В очереди: {}", "Queued: {}", ja: "待機中: {}", pt: "Na fila: {}", zh: "排队中: {}", queue.len()), Rect::new(r.x + 8.0, r.y + 21.0, r.w - 16.0, 15.0), Font::new(12.0, 500), T2, Align::Start);
        let area = Rect::new(r.x, r.y + 40.0, r.w, r.h - 40.0);
        let all = queue.len() as f32 * Q_ROW;
        let bar = if all > area.h { 14.0 } else { 0.0 };
        // (an id for each cross: up to ID_LIST)
        self.geo.queue = queue.iter().take((ID_UNPIN - ID_JOB_DROP) as usize).map(|q| q.id).collect();
        let to: Vec<String> = queue.iter().map(|q| if q.to.as_os_str().is_empty() { String::new() } else { format!("\u{2192} {}", self.label_of(&q.to)) }).collect();
        let mut s = std::mem::take(&mut self.job_queue);
        scroll(c, f, ID_JOB_QUEUE, area, &mut s, all, |c, f, v| {
            let first = (v.y / Q_ROW).max(0.0) as usize;
            let last = ((v.bottom() / Q_ROW).ceil().max(0.0) as usize).min(queue.len());
            for (i, q) in queue.iter().enumerate().take(last).skip(first) {
                let row = Rect::new(area.x, v.at(i as f32 * Q_ROW), area.w - bar, Q_ROW);
                let x = Rect::new(row.x + row.w - 2.0 - 24.0, row.y + 2.0, 24.0, 24.0);
                let room = x.x - 8.0 - row.x - 8.0;
                let nw = (c.measure(&q.label, SMALL).ceil() + 1.0).min(room);
                c.text_fit(&q.label, Rect::new(row.x + 8.0, row.y, nw, row.h), SMALL, T1, Align::Start);
                c.text_fit(&to[i], Rect::new(row.x + 8.0 + nw + 8.0, row.y, (room - nw - 8.0).max(0.0), row.h), SMALL, T3, Align::Start);
                if ID_JOB_DROP + (i as Id) < ID_UNPIN {
                    small_button(c, f, ID_JOB_DROP + i as Id, x, (CROSS, 11.0, 2.4), T3, t!("Убрать из очереди", "Remove from the queue", ja: "待機リストから外す", pt: "Remover da fila", zh: "从队列中移除"));
                }
            }
        });
        self.job_queue = s;
    }

    /// The job at the right end of the status line `r`: from the right its buttons, the bar, the numbers, the label. Gives where what
    /// is left of the line ends.
    pub(super) fn job_row(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, r: Rect) -> f32 {
        let mut right = r.x + r.w - 8.0;
        // the job that has just ended, unless the next one is looked at in the panel
        let live = self.job.clone();
        let open = live.is_some() && self.job_open && self.fails.is_empty();
        if self.ended.as_ref().is_some_and(|(_, until)| f.now >= *until) {
            self.ended = None;
        }
        if let Some((end, until)) = self.ended.clone().filter(|_| !open) {
            if until != u64::MAX {
                f.due(until);
            }
            let title = end.title();
            let tick = if end.how == How::Done { 24.0 } else { 0.0 };
            let w = (c.measure(&title, SMALL).ceil() + 2.0).min(right - r.x - 120.0 - tick);
            c.text_fit(&title, Rect::new(right - w, r.y, w, r.h), SMALL, T2, Align::Start);
            if tick > 0.0 {
                c.icon(TICK, (right - w - 10.0 - 7.0, r.cy()), 14.0, 2.4, accent(), 0.0);
            }
            return right - w - tick - 12.0;
        }
        let Some(j) = live else { return right - 8.0 };
        let narrow = f.size.0 < NARROW;
        let mut buttons: Vec<(Id, &'static str, &'static str)> = Vec::new();
        if open {
            buttons.push((ID_JOB_MORE, FEWER, t!("Свернуть", "Fewer details", ja: "詳細を隠す", pt: "Menos detalhes", zh: "收起")));
        } else {
            if j.can_pause {
                buttons.push(if j.paused { (ID_JOB_PAUSE, RESUME, t!("Продолжить", "Resume", ja: "再開", pt: "Retomar", zh: "继续")) } else { (ID_JOB_PAUSE, PAUSE, t!("Пауза", "Pause", ja: "一時停止", pt: "Pausar", zh: "暂停")) });
            }
            buttons.push((ID_JOB_CANCEL, CROSS, t!("Отмена", "Cancel", ja: "キャンセル", pt: "Cancelar", zh: "取消")));
            // the place of the details is a failure's for now
            if self.fails.is_empty() {
                buttons.push((ID_JOB_MORE, MORE, t!("Подробнее", "More details", ja: "詳細", pt: "Mais detalhes", zh: "详细信息")));
            }
        }
        for (id, d, tip) in buttons.into_iter().rev() {
            let b = Rect::new(right - 24.0, r.cy() - 12.0, 24.0, 24.0);
            small_button(c, f, id, b, (d, 14.0, 2.2), T2, tip);
            right = b.x - 4.0;
        }
        if open {
            return right - 8.0;
        }
        if !narrow {
            let track = Rect::new(right - 120.0, r.cy() - 2.0, 120.0, 4.0);
            self.job_bar_draw(c, f, track, j.frac, if j.paused { ink(0.3) } else { accent() });
            right = track.x;
        }
        right -= if narrow { 0.0 } else { 10.0 };
        let small = SMALL.tabular();
        let waiting = self.be.queue().len();
        for s in [if waiting > 0 { queued_text(waiting) } else { String::new() }, side_text(&j, narrow)] {
            if s.is_empty() { continue; }
            let w = c.measure(&s, small).ceil() + 1.0;
            c.text(&s, Rect::new(right - w, r.y, w, r.h), small, T3, Align::Start);
            right -= w + 10.0;
        }
        let w = (c.measure(&j.label, SMALL).ceil() + 2.0).min(right - r.x - 120.0).max(40.0);
        c.text_fit(&j.label, Rect::new(right - w, r.y, w, r.h), SMALL, T2, Align::Start);
        right - w - 12.0
    }
}

/// "Current file: folder\folder\name": the folders give way, the name stays.
fn file_line(c: &mut Canvas<'_>, file: &str, r: Rect) {
    let label = t!("Текущий файл:", "Current file:", ja: "現在のファイル:", pt: "Arquivo atual:", zh: "当前文件:");
    let lw = c.measure(label, SMALL).ceil() + 4.0;
    c.text(label, Rect::new(r.x, r.y, lw, r.h), SMALL, T3, Align::Start);
    let cut = file.rfind('\\').map_or(0, |i| i + 1);
    let (dir, name) = file.split_at(cut);
    let room = (r.w - lw).max(0.0);
    let nw = (c.measure(name, SMALL).ceil() + 1.0).min(room);
    let dw = c.measure(dir, SMALL).ceil().min(room - nw);
    // too little for even a letter of the folders: the name alone
    let dw = if dw < 16.0 && !dir.is_empty() { 0.0 } else { dw };
    if dw > 0.0 {
        c.text_fit(dir, Rect::new(r.x + lw, r.y, dw + 1.0, r.h), SMALL, T2, Align::Start);
    }
    c.text_fit(name, Rect::new(r.x + lw + dw, r.y, nw, r.h), SMALL, T2, Align::Start);
}

/// A 24 x 24 button with a stroked icon: (path, size, stroke).
fn small_button(c: &mut Canvas<'_>, f: &mut Frame<'_>, id: Id, r: Rect, (d, size, stroke): (&'static str, f32, f32), col: Rgba, tip: &'static str) {
    let hot = f.focusable(id, r);
    f.hand();
    f.tip(tip);
    c.fill(r, 7.0, ink(0.08 * hot.hover));
    c.icon(d, (r.cx(), r.cy()), size, stroke, col.mix(T1, hot.hover), 0.0);
    if hot.focus {
        c.ring(r.inset(-1.0), 8.0, 2.0, look_ring());
    }
}

/// What the pointer does on a scroll bar (`y` on the window).
#[derive(Clone, Copy)]
pub enum Bar {
    Down(f32),
    Drag(f32),
    Up,
}
