//! Where the parts of the bar of one screen go, and what opens next to it.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::layout::{fit_apps, spread, Item};
use smooth_core::{rect, Rect};

/// Between the bar's ends and what is on it, and on both sides of the apps.
const PAD: f32 = 6.0;
/// What floats keeps this far from the edges of the screen.
pub const MARGIN: f32 = 8.0;
/// How far panels stay away from the bar.
const LIFT: f32 = 12.0;
/// The bar itself, and the strip kept free for it.
pub const STRIP: f32 = bar::H;

/// The bar from edge to edge.
pub fn strip(st: &State, ctx: Ctx) -> Rect {
    rect(0.0, if st.cfg.bar.edge == Edge::Bottom { ctx.h - STRIP } else { 0.0 }, ctx.w, STRIP)
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx) -> Vec<(Island, Rect)> {
    let order: Vec<_> = st.cfg.bar.order.iter().copied().filter(|i| *i != Island::Pill).collect();
    let mid = order.iter().position(|i| *i == Island::Apps).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| i.kind != Island::Tray || i.w > 0.0);
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w).sum();
        let (least, room) = (2.0 * bar::APPS_PAD + bar::SLOT, ctx.w - PAD * 4.0 - others);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from them go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    // The button for the desktop has all of its corner, where Windows has its own.
    let corner = items.last().is_some_and(|i| i.kind == Island::ShowDesktop);
    let line = strip(st, *ctx);
    let mut out: Vec<_> = spread(&items, Island::Apps, ctx.w, (PAD, if corner { 0.0 } else { PAD }), PAD).into_iter().map(|p| (p.kind, rect(p.x, line.y, p.w, line.h))).collect();
    if st.pill().passing() {
        // It floats above the bar and takes nobody's place.
        let (w, h) = bar::size(st, sh, *ctx, Island::Pill);
        let y = if st.cfg.bar.edge == Edge::Bottom { line.y - MARGIN - h } else { line.bottom() + MARGIN };
        out.push((Island::Pill, rect(((ctx.w - w) / 2.0).round(), y, w, h)));
    }
    out
}

/// The pill steps aside for a panel that is open where it would be.
pub fn beside(ctx: Ctx, pill: Rect, panel: Rect) -> Rect {
    let apart = pill.right() <= panel.x || panel.right() <= pill.x || pill.bottom() <= panel.y || panel.bottom() <= pill.y;
    let (right, left) = (panel.right() + MARGIN, panel.x - MARGIN - pill.w);
    let x = match () {
        _ if apart => pill.x,
        _ if right + pill.w <= ctx.w - MARGIN => right,
        _ if left >= MARGIN => left,
        _ => pill.x,
    };
    rect(x, pill.y, pill.w, pill.h)
}

/// A panel over the button it belongs to, clear of the bar.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let inset = STRIP + LIFT;
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let line = strip(st, ctx);
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(line.y + 3.0) - gap - s.1 } else { from.bottom().max(line.bottom() - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    if if bottom { y > ctx.h - STRIP } else { y < STRIP } {
        return above(st, ctx, rect(x, if bottom { ctx.h - STRIP } else { STRIP }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    fn toast(st: &mut State) {
        let note = smooth_platform::notify::Note { id: 1, app: "Mail".into(), aumid: String::new(), title: "Ada".into(), body: "The boat leaves at eight".into(), at: 0, face: None, link: None };
        st.toast = Some(crate::state::Toast { note, until: std::time::Instant::now() + std::time::Duration::from_secs(60), to: crate::state::To::Sender });
    }
    #[test]
    fn the_bar_reaches_from_edge_to_edge() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for edge in [Edge::Bottom, Edge::Top] {
                let (mut ctx, mut st) = screen(w, h);
                st.cfg.bar.edge = edge;
                let v = islands(&st, &sh, &mut ctx);
                let line = strip(&st, ctx);
                assert_eq!((line.x, line.w, line.h), (0.0, w, STRIP));
                assert_eq!(v.last().unwrap().0, Island::Status, "the clock is at the end");
                assert!((v[0].1.x, v.last().unwrap().1.right()) == (PAD, v.last().unwrap().1.right()) && w - PAD - v.last().unwrap().1.right() < 1.0);
                for (i, r) in &v {
                    assert_eq!((r.y, r.h), (line.y, line.h), "{i:?}");
                }
                assert!(v.windows(2).all(|p| p[0].1.right() <= p[1].1.x + 0.01), "{v:?}");
            }
        }
    }
    #[test]
    fn the_pill_only_comes_for_a_moment_and_moves_nobody() {
        let sh = shared();
        for edge in [Edge::Bottom, Edge::Top] {
            let (mut ctx, mut st) = screen(1920.0, 1080.0);
            st.cfg.bar.edge = edge;
            let rest = islands(&st, &sh, &mut ctx);
            assert!(rest.iter().all(|i| i.0 != Island::Pill));
            // What goes on for longer stays in the home panel.
            st.timer = Some(crate::state::Timer { total: 600, ends: std::time::Instant::now() + std::time::Duration::from_secs(600), paused: None, focus: false });
            assert_eq!(islands(&st, &sh, &mut ctx), rest);
            toast(&mut st);
            let mut with = islands(&st, &sh, &mut ctx);
            let (i, r) = with.pop().unwrap();
            assert_eq!((i, &with), (Island::Pill, &rest));
            let line = strip(&st, ctx);
            assert!(r.bottom() <= line.y || r.y >= line.bottom());
            // Beside an open panel, not under it.
            let panel = popover(&st, ctx, rect(940.0, line.y, 40.0, line.h), (640.0, 740.0));
            let b = beside(ctx, r, panel);
            assert!(b.x >= panel.right() && b.right() <= ctx.w - MARGIN);
            assert_eq!(beside(ctx, r, rect(8.0, r.y, 300.0, 40.0)), r);
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, st) = screen(1920.0, 1080.0);
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - STRIP - LIFT);
        }
    }
    #[test]
    fn the_button_for_the_desktop_has_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let (i, r) = islands(&st, &sh, &mut ctx).pop().unwrap();
        assert_eq!(i, Island::ShowDesktop);
        assert!((ctx.w - 1.0..=ctx.w).contains(&r.right()) && r.bottom() == ctx.h);
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx);
            for must in [Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            assert!(v.windows(2).all(|p| p[0].1.right() <= p[1].1.x + 0.01), "{v:?} on {w}");
            assert!(v[0].1.x >= PAD && v[v.len() - 1].1.right() <= w, "{v:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
