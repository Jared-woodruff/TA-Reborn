//! What the keyboard and the gamepad find on the interface, written down for checking the pages:
//! with `TA_UI_WALK=<file.jsonl>` (and `TA_UI_KEYS` or `TA_UI_PAD` moving the focus) a line each time
//! the focus moves, or the control that has it does, or the controls that take it change: the frame,
//! the control that has it, and all of them, each with its role and name as a screen reader is given
//! them, its place and the part of it in view, in the window's pixels.

use std::io::Write;
use std::sync::{Mutex, OnceLock};

struct Walk {
    file: std::fs::File,
    /// The focus with its place, and the controls, as last written down.
    last: (Option<(egui::Id, Option<egui::Rect>)>, Vec<egui::Id>),
}

/// The frame `frame` of `ctx`'s interface has been laid out, `output` come of it.
pub fn frame(ctx: &egui::Context, output: &egui::FullOutput, frame: u32) {
    static WALK: OnceLock<Option<Mutex<Walk>>> = OnceLock::new();
    let walk = WALK.get_or_init(|| {
        let path = std::env::var_os("TA_UI_WALK")?;
        let file = std::fs::File::create(&path).map_err(|e| log::warn!("TA_UI_WALK: {e}")).ok()?;
        // (The names come with what a screen reader is told.)
        ctx.enable_accesskit();
        Some(Mutex::new(Walk { file, last: (None, Vec::new()) }))
    });
    let Some(mut walk) = walk.as_ref().and_then(|walk| walk.lock().ok()) else { return };
    let focus = ctx.memory(|m| m.focused());
    let controls: Vec<egui::WidgetRect> = ctx.viewport(|v| {
        let widgets = &v.prev_pass.widgets;
        widgets.layers().flat_map(|(_, widgets)| widgets.iter()).filter(|w| w.enabled && w.sense.is_focusable()).copied().collect()
    });
    // (Those under a dialog are out of the keys' reach.)
    let controls: Vec<_> = controls.into_iter().filter(|w| ctx.memory(|m| m.allows_interaction(w.layer_id))).collect();
    // (The layers come in any order.)
    let mut ids: Vec<egui::Id> = controls.iter().map(|w| w.id).collect();
    ids.sort_unstable_by_key(|id| id.value());
    let now = (focus.map(|id| (id, controls.iter().find(|w| w.id == id).map(|w| w.interact_rect))), ids);
    if walk.last == now {
        return;
    }
    walk.last = now;
    let nodes = output.platform_output.accesskit_update.as_ref();
    let ppp = ctx.pixels_per_point();
    let lines: Vec<serde_json::Value> = controls
        .iter()
        .map(|w| {
            let to_window = ctx.layer_transform_to_global(w.layer_id).unwrap_or_default();
            let place = |rect: egui::Rect| {
                let r = to_window * rect;
                [r.left(), r.top(), r.right(), r.bottom()].map(|v| (v * ppp).round())
            };
            let node = nodes.and_then(|tree| tree.nodes.iter().find(|(id, _)| *id == w.id.accesskit_id())).map(|(_, node)| node);
            let name = node.and_then(|n| n.label().or(n.placeholder()).or(n.value())).unwrap_or_default();
            serde_json::json!({
                "id": format!("{:?}", w.id),
                "role": node.map_or(String::new(), |n| format!("{:?}", n.role())),
                "name": name,
                "layer": w.layer_id.short_debug_format(),
                "at": place(w.rect),
                "seen": place(w.interact_rect),
            })
        })
        .collect();
    let line = serde_json::json!({ "frame": frame, "focus": focus.map(|id| format!("{id:?}")), "controls": lines });
    if let Err(e) = writeln!(walk.file, "{line}") {
        log::warn!("TA_UI_WALK: {e}");
    }
}
