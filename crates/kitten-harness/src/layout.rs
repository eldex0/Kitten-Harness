use super::*;
use std::path::Path;

#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LayoutState {
    position: Option<[f32; 2]>,
    size: Option<[f32; 2]>,
    scale: f32,
    maximized: bool,
    pub left: [Option<f32>; 6],
    pub right: [Option<f32>; 3],
}
impl LayoutState {
    pub fn load(root: &Path) -> Self {
        storage::read_bounded(&root.join("runs/layout.json"), 64 * 1024)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, root: &Path) -> anyhow::Result<()> {
        history::store(&root.join("runs/layout.json"), self)
    }
    pub fn capture(&mut self, ctx: &Context) {
        let scale = ctx.pixels_per_point();
        ctx.input(|i| {
            let v = i.viewport();
            if v.minimized == Some(true) {
                return;
            }
            self.maximized = v.maximized.unwrap_or(false);
            if self.maximized {
                return;
            }
            if let (Some(inner), Some(outer)) = (v.inner_rect, v.outer_rect)
                && inner.width() >= 839.
                && inner.height() >= 539.
                && outer.min.x > -30000.
                && outer.min.y > -30000.
            {
                self.position = Some([outer.min.x, outer.min.y]);
                self.size = Some([inner.width(), inner.height()]);
                self.scale = scale;
            }
        });
    }
    pub fn viewport(&self) -> (ViewportBuilder, bool) {
        let size = self
            .size
            .filter(|[w, h]| (839.0..=16384.).contains(w) && (539.0..=16384.).contains(h))
            .unwrap_or([1350., 780.]);
        let mut view = ViewportBuilder::default()
            .with_inner_size(size)
            .with_maximized(self.maximized);
        if let Some([x, y]) = self.position
            && visible_title(x, y, size[0], self.scale)
        {
            view = view.with_position([x, y]);
            return (view, false);
        }
        (view, true)
    }
}
#[cfg(windows)]
fn visible_title(x: f32, y: f32, width: f32, scale: f32) -> bool {
    use windows_sys::Win32::{
        Foundation::POINT,
        Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromPoint},
    };
    if !(0.5..=8.).contains(&scale) {
        return false;
    }
    let point = POINT {
        x: ((x + width / 2.) * scale) as i32,
        y: ((y + 16.) * scale) as i32,
    };
    // MonitorFromPoint only queries the display containing the title handle.
    unsafe { !MonitorFromPoint(point, MONITOR_DEFAULTTONULL).is_null() }
}
#[cfg(not(windows))]
fn visible_title(_: f32, _: f32, _: f32, _: f32) -> bool {
    false
}

#[test]
fn restores_widths_and_centers_when_screen_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let mut layout = LayoutState {
        position: Some([900000., 0.]),
        size: Some([1030., 630.]),
        scale: 1.,
        ..Default::default()
    };
    layout.left[1] = Some(328.);
    layout.save(dir.path()).unwrap();
    let restored = LayoutState::load(dir.path());
    assert_eq!(restored.left[1], Some(328.));
    assert!(restored.viewport().1);
    assert_eq!(restored.viewport().0.inner_size, Some(vec2(1030., 630.)));
}
