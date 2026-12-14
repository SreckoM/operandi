//! The tool bar's width (Sylvain, 2026-12-02): Open keeps its width when
//! the window is resized, and narrows smoothly down to Compact's single
//! icon width, its rows wrapping and its names shortening on the way.
use crate::tests::draw;
use crate::toolbar_mode::ToolbarMode;
use crate::*;
use operandi_layout::Pane;

const SIZE: Vec2 = vec2(1440., 900.);

fn model() -> (Operandi, Context) {
    let root = crate::layouts_tests::data_root();
    let ctx = Context::default();
    let mut a = crate::layouts_tests::launch(&root, &ctx);
    // A box for the transform tools to work on.
    a.activate(Tool::Box);
    a.run(Command::Preview(Parameters {
        size: DVec3::splat(2.),
        ..Default::default()
    }));
    a.run(Command::Apply);
    a.run(Command::Drop);
    idle(&mut a, &ctx, SIZE);
    (a, ctx)
}

fn idle(a: &mut Operandi, ctx: &Context, size: Vec2) {
    for _ in 0..3 {
        draw(a, ctx, size, vec![]);
    }
}

fn leaf(a: &Operandi, pane: Pane) -> Rect {
    let tiles = &a.views.main.tiles;
    tiles.rect(tiles.find_pane(&pane).unwrap()).unwrap()
}

/// Drag the bar's grip until the bar is `width` wide.
fn drag_to_width(a: &mut Operandi, ctx: &Context, width: f32) {
    let from = a.toolbox_rects["Tool tab strip edge"].center();
    let to = pos2(leaf(a, Pane::Toolbox).left() + width, from.y);
    draw(a, ctx, SIZE, vec![Event::PointerMoved(from)]);
    let press = |at, down| vec![crate::tests::pointer(at, down, Modifiers::NONE)];
    draw(a, ctx, SIZE, press(from, true));
    for step in 1..=10 {
        let at = from.lerp(to, step as f32 / 10.);
        draw(a, ctx, SIZE, vec![Event::PointerMoved(at)]);
    }
    draw(a, ctx, SIZE, press(to, false));
    idle(a, ctx, SIZE);
}

#[test]
fn open_keeps_its_width_when_the_window_is_resized() {
    let (mut a, ctx) = model();
    let bar = leaf(&a, Pane::Toolbox).width();
    let view = leaf(&a, Pane::Viewport(a.active_view)).width();
    for size in [vec2(1100., 900.), vec2(1800., 900.), SIZE] {
        idle(&mut a, &ctx, size);
        let now = leaf(&a, Pane::Toolbox).width();
        assert!((now - bar).abs() < 1., "{size:?}: {now} not {bar}");
    }
    assert!((leaf(&a, Pane::Viewport(a.active_view)).width() - view).abs() < 1.5);
}

#[test]
fn open_narrows_smoothly_down_to_compact() {
    let (mut a, ctx) = model();
    // Well under the old narrowest Open (200 pt): still Open, as wide as
    // dragged, every button inside the bar.
    drag_to_width(&mut a, &ctx, 110.);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Open, "{}", a.status);
    let bar = leaf(&a, Pane::Toolbox);
    assert!((bar.width() - 110.).abs() < 3., "{bar:?}");
    let drawer = a.toolbox_rects[crate::tool_tab_cycle::DRAWER].expand(1.);
    let buttons: Vec<Rect> = a
        .form_rects
        .values()
        .copied()
        .filter(|r| r.top() < drawer.bottom() && r.bottom() > drawer.top())
        .collect();
    assert!(buttons.len() > 5);
    for r in &buttons {
        assert!(
            r.left() >= drawer.left() && r.right() <= drawer.right(),
            "{r:?} outside {drawer:?}"
        );
        // A button is never narrower than one icon.
        assert!(r.width() >= crate::toolbox::cell_height() - 0.5, "{r:?}");
    }
    // Further in, it becomes Compact at Compact's width.
    drag_to_width(&mut a, &ctx, 50.);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Compact);
    let compact = a.compact_bar_width();
    assert!((leaf(&a, Pane::Toolbox).width() - compact).abs() < 1.5);
}

#[test]
fn the_shared_rows_wrap_then_hide() {
    let (mut a, ctx) = model();
    let rects =
        |a: &Operandi| ["Transform", "Move", "Rotate"].map(|k| a.toolbox_rects.get(k).copied());
    let [t, m, r] = rects(&a).map(Option::unwrap);
    assert!(t.top() == m.top() && m.top() == r.top(), "four across");
    drag_to_width(&mut a, &ctx, 120.);
    let [t, m, r] = rects(&a).map(Option::unwrap);
    assert_eq!(t.top(), m.top(), "two to a row");
    assert!(r.top() > t.bottom() - 0.5, "Rotate wraps");
    drag_to_width(&mut a, &ctx, 72.);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Open);
    assert_eq!(rects(&a), [None; 3], "hidden, as in Compact");
}

#[test]
fn a_narrow_open_bar_shows_tool_properties_as_a_popover() {
    let (mut a, ctx) = model();
    a.activate(Tool::Move);
    idle(&mut a, &ctx, SIZE);
    assert!(a.toolbar.popout_rect.is_none(), "below the tools when wide");
    assert!(a.tool_is_active());
    drag_to_width(&mut a, &ctx, crate::toolbar_mode::PROPS_MIN_BAR - 30.);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Open);
    let popout = a.toolbar.popout_rect.expect("Tool Properties pops out");
    assert!(popout.left() >= leaf(&a, Pane::Toolbox).right() - 1.);
    // As wide as it was before Open could narrow (Sylvain, 2026-12-02),
    // not as narrow as the bar.
    assert!(
        popout.width() >= crate::toolbar_mode::OPEN_DEFAULT - 0.5,
        "{popout:?}"
    );
}

#[test]
fn open_is_never_dragged_wider_than_its_buttons_need() {
    // Sylvain, 2026-12-02: wider than every button whole (icon, full
    // name, key; each row on one line) only adds empty space.
    let (mut a, ctx) = model();
    let full = a.open_full_width(&ctx);
    assert!(full > crate::toolbar_mode::PROPS_MIN_BAR, "{full}");
    drag_to_width(&mut a, &ctx, full + 300.);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Open);
    let bar = leaf(&a, Pane::Toolbox).width();
    assert!((bar - full).abs() < 1.5, "{bar} not {full}");
    // Narrower than that is still free.
    drag_to_width(&mut a, &ctx, full - 40.);
    let bar = leaf(&a, Pane::Toolbox).width();
    assert!((bar - (full - 40.)).abs() < 3., "{bar}");
}

#[test]
fn collapsed_draws_one_grip() {
    // Sylvain, 2026-12-02: its strip's grip only, not the bar's as well.
    let (mut a, ctx) = model();
    a.execute("operandi.toolbox.mode collapsed");
    idle(&mut a, &ctx, SIZE);
    assert!(a.toolbox_rects.contains_key("Collapsed strip edge"));
    assert!(!a.toolbox_rects.contains_key("Tool bar grip"));
}

/// GitHub #398 (astnll): a panel docked into the bar's column (Properties
/// over Tool Properties) stopped the bar from collapsing.
#[test]
fn a_panel_docked_into_the_bar_column_still_lets_it_collapse() {
    use crate::floating::Panel;
    use crate::panel_dot::{DockTarget, Dot, Zone};
    let (mut a, ctx) = model();
    let target = DockTarget::Compass(Dot::ToolProperties, Zone::Edge(operandi_layout::Side::Top));
    a.dots.build_mode = true;
    a.apply_dock_target(Dot::Side(Panel::Properties), target)
        .unwrap();
    a.dots.build_mode = false;
    idle(&mut a, &ctx, SIZE);
    let bar = crate::toolbar_mode::bar_column(&a.views.main).expect("still the bar's column");
    assert_eq!(bar.extras.len(), 1, "Properties docked in it");
    // The grip drags it down to Compact, as without it.
    drag_to_width(&mut a, &ctx, 50.);
    assert_eq!(a.toolbar_mode(), ToolbarMode::Compact, "{}", a.status);
    let compact = a.compact_bar_width();
    assert!((leaf(&a, Pane::Toolbox).width() - compact).abs() < 1.5);
    // Narrow, the docked panel hides with Tool Properties ...
    assert!(!a.views.main.tiles.is_visible(bar.extras[0]) || a.toolbar.narrow_frame);
    // ... and is back when the bar is Open again.
    a.execute("operandi.toolbox.mode open");
    idle(&mut a, &ctx, SIZE);
    let properties = leaf(&a, Pane::Properties);
    assert!(
        properties.width() > 100. && properties.height() > 40.,
        "{properties:?}"
    );
}

/// #747 (Simone): narrowing the tool bar never throws the bottom mode bar
/// to the right. It used to follow Tool Properties' right edge left, then
/// jump right to a fixed spot when Tool Properties popped out (Compact).
/// Now it follows only down to the message line's least width and stays
/// there in every mode.
#[test]
fn narrowing_the_tool_bar_never_throws_the_mode_bar_right() {
    let (mut a, ctx) = model();
    // The bar ships at the top (Jason, 2026-12-14); this is about the bottom.
    a.dock_mode_bar(true);
    idle(&mut a, &ctx, SIZE);
    assert!(a.layouts.mixed_dock && a.layouts.mode_bar_bottom);
    let mut lefts = vec![a.layouts.mode_bar_rect.unwrap().left()];
    for width in [230., 200., 170., 155., 140., 100., 60.] {
        drag_to_width(&mut a, &ctx, width);
        lefts.push(a.layouts.mode_bar_rect.unwrap().left());
    }
    for mode in ["compact", "collapsed"] {
        a.execute(&format!("operandi.toolbox.mode {mode}"));
        idle(&mut a, &ctx, SIZE);
        lefts.push(a.layouts.mode_bar_rect.unwrap().left());
    }
    for pair in lefts.windows(2) {
        assert!(
            pair[1] <= pair[0] + 0.5,
            "the mode bar moved right: {lefts:?}"
        );
    }
    let last = *lefts.last().unwrap();
    assert!(
        lefts[1..].iter().all(|&x| (x - last).abs() < 0.5),
        "once narrower than the message line, it stays put: {lefts:?}"
    );
}
