//! The Performance page: the list of devices and the chart, numbers and facts of the chosen one.
use super::*;

impl Tm {
    // -----------------------------------------------------------------------------------------------------------------
    // Performance

    fn perf_color(kind: PerfKind) -> Rgba {
        match kind {
            PerfKind::Cpu => accent(),
            PerfKind::Mem => MEM_C,
            PerfKind::Disk(_) => DISK_C,
            PerfKind::Nic(_) => NET_C,
            PerfKind::Gpu(_) => GPU_C,
        }
    }

    /// Points of a chart in `r`: the newest at the right edge, `span` seconds across; `ymax` is the top. Where several seconds share a
    /// step of the screen the highest of them is shown, so that a short peak is not lost.
    pub(crate) fn chart_points(q: &std::collections::VecDeque<f32>, r: Rect, span: usize, ymax: f32, pad: f32) -> Vec<(f32, f32)> {
        let step = r.w / (span as f32 - 1.0);
        let each = ((1.0 / step.max(0.001)).ceil() as usize).max(1);
        let last: Vec<f32> = recent(q, span).collect();
        let mut pts: Vec<(f32, f32)> = last
            .rchunks(each)
            .enumerate()
            .map(|(k, c)| {
                let v = c.iter().copied().fold(0.0, f32::max);
                (r.x + r.w - (k * each) as f32 * step, r.y + r.h - (v / ymax.max(0.001) * r.h).clamp(pad, r.h - pad))
            })
            .collect();
        pts.reverse();
        pts
    }

    /// The chart of a device: the grid, the line and what is under it, the top and the time across.
    fn chart(&self, c: &mut Canvas<'_>, it: &PerfItem<'_>, chart: Rect) {
        let col = Self::perf_color(it.kind);
        c.fill(chart, 12.0, WELL);
        c.clipped(chart, |c| {
            for k in 0..4 {
                c.fill(Rect::new(chart.x, chart.y + chart.h - 1.0 - k as f32 * chart.h / 4.0, chart.w, 1.0), 0.0, ink(0.04));
            }
            for k in 0..10 {
                c.fill(Rect::new(chart.x + k as f32 * chart.w / 10.0, chart.y, 1.0, chart.h), 0.0, ink(0.04));
            }
            if let Some(g) = it.graphs.first() {
                for (si, (q, _)) in g.series.iter().enumerate().take(2) {
                    let pts = Self::chart_points(q, chart, self.d.cfg.range, g.ymax, 2.0);
                    if pts.len() >= 2 {
                        if si == 0 {
                            c.area(&pts, chart.y + chart.h, col.alpha(0.18), col.alpha(0.18));
                        }
                        c.polyline(&pts, 2.0, if si == 0 { col } else { col.alpha(0.55) });
                    }
                }
            }
        });
        let ago = match self.d.cfg.range {
            300 => t!("5 мин назад", "5 min ago", ja: "5 分前", pt: "há 5 min", zh: "5 分钟前"),
            1800 => t!("30 мин назад", "30 min ago", ja: "30 分前", pt: "há 30 min", zh: "30 分钟前"),
            _ => t!("60 с назад", "60 s ago", ja: "60 秒前", pt: "há 60 s", zh: "60 秒前"),
        };
        c.text(&it.graphs.first().map_or(String::new(), |g| if g.right.is_empty() { "100%".into() } else { g.right.clone() }), Rect::new(chart.x + 10.0, chart.y + 8.0, 140.0, 16.0), F12.tabular(), T3, Align::Start);
        c.text(ago, Rect::new(chart.x + 10.0, chart.y + chart.h - 24.0, 140.0, 16.0), F12.tabular(), T3, Align::Start);
        c.text(t!("сейчас", "now", ja: "現在", pt: "agora", zh: "现在"), Rect::new(chart.x, chart.y + chart.h - 24.0, chart.w - 10.0, 16.0), F12.tabular(), T3, Align::End);
    }

    /// The name, the model and the number of a device over its chart, 49 high at `(x, y)`, `w` wide.
    fn chart_head(c: &mut Canvas<'_>, it: &PerfItem<'_>, x: f32, y: f32, w: f32) {
        let big = match it.graphs.first().and_then(|g| g.series.first()).and_then(|s| s.0.back().copied()) {
            Some(v) if matches!(it.kind, PerfKind::Nic(_)) => format!("{:.1}", v / 1000.0),
            Some(v) => format!("{v:.0}%"),
            None => String::new(),
        };
        let big_font = Font::new(40.0, 600).tracking(-0.03).tabular();
        c.text(&it.big_title, Rect::new(x, y + 5.0, w - 156.0, 24.0), Font::new(20.0, 600).tracking(-0.01), T1, Align::Start);
        let device_w = (w - 196.0).max(w - c.measure(&big, big_font) - 12.0);
        c.text_fit(&it.device, Rect::new(x, y + 33.0, device_w, 16.0), F13, T3, Align::Start);
        c.text(&big, Rect::new(x, y, w, 49.0), big_font, Self::perf_color(it.kind), Align::End);
    }

    /// The chart of the chosen device with its head as a picture: the pixels of 720 x 400 at twice the size.
    pub fn perf_picture(&self) -> Option<(Vec<u32>, u32, u32)> {
        const S: f32 = 2.0;
        let (w, h) = (720.0, 400.0);
        let items = self.perf_list();
        let it = items.iter().find(|i| i.kind == self.perf_sel).or_else(|| items.first())?;
        let (mut g, mut surf) = (winrust_ui::gfx::Gfx::new(S).ok()?, winrust_ui::gfx::Surface::new());
        g.paint(&mut surf, (w * S) as i32, (h * S) as i32, |c| {
            c.fill(Rect::new(0.0, 0.0, w, h), 0.0, CARD);
            Self::chart_head(c, it, 22.0, 20.0, w - 44.0);
            self.chart(c, it, Rect::new(22.0, 85.0, w - 44.0, h - 85.0 - 22.0));
        })
        .ok()?;
        Some((surf.pixels().to_vec(), (w * S) as u32, (h * S) as u32))
    }

    pub(super) fn page_perf(&mut self, c: &mut Canvas<'_>, f: &mut Frame<'_>, body: Rect) {
        let (mut card_sc, mut list_sc) = (std::mem::take(&mut self.perf_sc), std::mem::take(&mut self.perf_list_sc));
        self.perf_body(c, f, body, &mut card_sc, &mut list_sc);
        (self.perf_sc, self.perf_list_sc) = (card_sc, list_sc);
    }

    fn perf_body(&self, c: &mut Canvas<'_>, f: &mut Frame<'_>, body: Rect, card_sc: &mut Scroll, list_sc: &mut Scroll) {
        let items = self.perf_list();
        if items.is_empty() {
            return;
        }
        let cur = items.iter().position(|i| i.kind == self.perf_sel).unwrap_or(0);
        let inner = Rect::new(body.x + 20.0, body.y + 4.0, body.w - 40.0, body.h - 4.0 - 20.0);
        // the list: 240 wide, a tab of 68 for each; the graph summary view has none (the card takes the whole page)
        let summary = self.d.cfg.summary;
        let n = items.len() as f32;
        // a tab keeps its two lines: when the devices do not fit at that height, the list scrolls (#730)
        // (the small window: 200 wide, tabs of 60)
        let small = self.small();
        let (list_w, tab_pad, spark_w) = if small { (200.0, 10.0, 48.0) } else { (240.0, 12.0, 64.0) };
        let tab_h = if small { 60.0f32 } else { 68.0 }.min((inner.h - 6.0 * (n - 1.0)) / n).max(52.0);
        let tabs_h = n * (tab_h + 6.0) - 6.0;
        let tabs = |c: &mut Canvas<'_>, f: &mut Frame<'_>, top: f32| for (k, it) in items.iter().enumerate() {
            let col = Self::perf_color(it.kind);
            let r = Rect::new(inner.x, top + k as f32 * (tab_h + 6.0), list_w, tab_h);
            let on = k == cur;
            let hot = f.focusable(ID_PERF + k as Id, r);
            f.hand();
            let t = f.tween(ID_PERF + k as Id, 2, f32::from(on), 160, EASE);
            c.fill(r, 12.0, ink(0.03 + 0.03 * hot.hover * (1.0 - t)).mix(col.alpha(0.12), t));
            if t > 0.0 {
                c.ring(r, 12.0, 1.0, col.alpha(0.5 * t));
            }
            let sp = Rect::new(r.x + tab_pad, r.y + (r.h - 36.0) / 2.0, spark_w, 36.0);
            c.fill(sp, 6.0, ink(0.04));
            if let Some(g) = it.graphs.first()
                && let Some((q, _)) = g.series.first()
            {
                let pts = Self::chart_points(q, sp, CAP, g.ymax, 2.0);
                c.clipped(sp, |c| c.polyline(&pts, 1.6, col));
            }
            let tx = sp.x + sp.w + tab_pad;
            c.text(&it.title, Rect::new(tx, r.cy() - 17.0, r.x + r.w - tx - 8.0, 18.0), F13M, T1, Align::Start);
            let sub = if it.line2.is_empty() { it.line1.replace("  ", " · ") } else { format!("{} · {}", it.line1.replace("  ", " · "), it.line2) };
            c.text_fit(&sub, Rect::new(tx, r.cy() + 1.0, r.x + r.w - tx - 8.0, 17.0), F12.tabular(), T3, Align::Start);
        };
        if !summary && tabs_h > inner.h {
            // the bar stands in the gap between the list and the card
            scroll(c, f, ID_SCROLL_PERF_LIST, Rect::new(inner.x, inner.y, list_w + 12.0, inner.h), list_sc, tabs_h, |c, f, v| tabs(c, f, v.at(0.0)));
        } else {
            *list_sc = Scroll::default();
            if !summary {
                tabs(c, f, inner.y);
            }
        }
        // the card
        let card = if summary { inner } else { Rect::new(inner.x + list_w + 12.0, inner.y, inner.w - list_w - 12.0, inner.h) };
        c.fill(card, 16.0, CARD);
        c.ring(card, 16.0, 1.0, ink(0.05));
        // the tiles under the chart: 4 to a line (2 in a narrow card), 62 high
        let it = &items[cur];
        let tiles: Vec<(String, String)> = it.stats.iter().chain(it.facts.iter()).take(12).map(|(k, v)| (k.trim_end_matches(':').to_string(), v.clone())).collect();
        // the card's padding, and the space between its three parts
        let (px, py, gap) = if small { (18.0, 16.0, 12.0) } else { (22.0, 20.0, 16.0) };
        let wide = card.w - 2.0 * px;
        let cols = if small { 2 } else { tile_cols(wide) };
        let lines = tiles.len().div_ceil(cols).max(1) as f32;
        let tiles_h = lines * 62.0 + (lines - 1.0) * 8.0;
        // what the card needs with the chart at its smallest: more than the window gives, and the card scrolls
        let need = py + 49.0 + gap + 120.0 + gap + tiles_h + py;
        let content = |c: &mut Canvas<'_>, f: &mut Frame<'_>, top: f32| {
            f.item(ID_PERF_CARD, card); // before the chart: the chart is on top of it
            Self::chart_head(c, it, card.x + px, top + py, wide);
            let chart_h = (card.h - 2.0 * py - 49.0 - 2.0 * gap - tiles_h).max(120.0);
            let chart = Rect::new(card.x + px, top + py + 49.0 + gap, wide, chart_h);
            f.item(ID_CHART, chart);
            if let Some(g) = it.graphs.first() {
                f.tip(g.label.clone());
            }
            self.chart(c, it, chart);
            let tw = (chart.w - (cols as f32 - 1.0) * 8.0) / cols as f32;
            for (k, (label, v)) in tiles.iter().enumerate() {
                let (col_i, row_i) = ((k % cols) as f32, (k / cols) as f32);
                let r = Rect::new(chart.x + col_i * (tw + 8.0), chart.y + chart.h + gap + row_i * 70.0, tw, 62.0);
                c.fill(r, 12.0, ink(0.04));
                c.text_fit(label, Rect::new(r.x + 14.0, r.y + 12.0, r.w - 28.0, 15.0), F12, T3, Align::Start);
                c.text_fit(v, Rect::new(r.x + 14.0, r.y + 31.0, r.w - 28.0, 19.0), Font::new(15.0, 600).tabular(), T1, Align::Start);
            }
        };
        if need > card.h {
            scroll(c, f, ID_SCROLL_PERF, card, card_sc, need, |c, f, v| content(c, f, v.at(0.0)));
        } else {
            *card_sc = Scroll::default();
            content(c, f, card.y);
        }
    }
}
