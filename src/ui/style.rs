//! The stylesheet. Colors come from `@tl_*` names that [`crate::theme`]
//! defines, so a theme change only replaces those definitions.

/// Room around the launcher, in logical pixels. The launcher has no drop
/// shadow: a layer surface clips the shadow at its edge, which looks bad.
pub const SHADOW_MARGIN: i32 = 0;

pub const BASE_CSS: &str = r"
window.tmploc-window,
window.tmploc-window.background {
  background: transparent;
}

.tmploc-root {
  background-color: @tl_glass;
  /* GTK gives each window a background effect surface. Then Hyprland blurs only the area that
     backdrop-filter marks, and does not use the blur of its layer rule. */
  backdrop-filter: blur(12px);
  color: @tl_foreground;
  border: 1px solid alpha(@tl_foreground, 0.1);
  border-radius: 16px;
}

.tmploc-search,
.tmploc-search:focus,
.tmploc-search:focus-within {
  background: transparent;
  border: none;
  box-shadow: none;
  outline: none;
  min-height: 30px;
  padding: 13px 18px 13px 20px;
  font-size: 17px;
  color: @tl_foreground;
  caret-color: @tl_accent;
}

.tmploc-search.tmploc-search-in-view {
  padding-left: 10px;
}

.tmploc-search > text > placeholder {
  color: @tl_foreground_muted;
}

.tmploc-search > text > selection {
  background-color: alpha(@tl_accent, 0.35);
}

.tmploc-search > image {
  color: @tl_foreground_muted;
  margin-right: 8px;
}

.tmploc-count {
  color: @tl_foreground_muted;
  font-size: 11px;
  margin-right: 20px;
}

.tmploc-view {
  background-color: alpha(@tl_accent, 0.16);
  color: @tl_accent;
  border-radius: 6px;
  padding: 2px 8px;
  margin-left: 16px;
  font-size: 0.85em;
  font-weight: 600;
}

.tmploc-glyph {
  font-size: 22px;
}

.tmploc-divider {
  background-color: alpha(@tl_foreground, 0.1);
  min-height: 1px;
}

scrolledwindow.tmploc-scroll {
  background: transparent;
}

scrolledwindow.tmploc-scroll scrollbar {
  background: transparent;
  border: none;
}

scrolledwindow.tmploc-scroll scrollbar slider {
  background-color: alpha(@tl_foreground, 0.18);
  min-width: 4px;
  border-radius: 4px;
}

list.tmploc-results {
  background: transparent;
  padding: 8px;
}

list.tmploc-results > row {
  border-radius: 8px;
  padding: 6px 10px;
  margin: 1px 0;
  background: transparent;
  outline: none;
  color: @tl_foreground;
}

list.tmploc-results > row:hover {
  background-color: alpha(@tl_foreground, 0.04);
}

list.tmploc-results > row:selected {
  background-color: alpha(@tl_foreground, 0.07);
}

.tmploc-title {
  font-weight: 500;
}

.tmploc-section {
  color: @tl_foreground_muted;
  font-size: 11px;
  font-weight: 600;
  padding: 12px 10px 4px 10px;
}

.tmploc-section-first {
  padding-top: 2px;
}

.tmploc-subtitle {
  color: @tl_foreground_muted;
  font-size: 0.85em;
}

.tmploc-confirm {
  color: @tl_warning;
}

.tmploc-calc-result {
  font-size: 1.35em;
  font-weight: 600;
  color: @tl_accent;
}

.tmploc-calc-error {
  color: @tl_error;
}

.tmploc-empty {
  color: @tl_foreground_muted;
  padding: 36px;
}

.tmploc-footer {
  border-top: 1px solid alpha(@tl_foreground, 0.1);
  padding: 8px 20px;
  font-size: 0.85em;
  color: @tl_foreground_muted;
}

.tmploc-status-error {
  color: @tl_error;
}

.tmploc-status-ok {
  color: @tl_success;
}

.tmploc-hint {
  color: @tl_foreground;
}

.tmploc-key {
  background-color: @tl_surface_elevated;
  border: 1px solid @tl_border;
  border-radius: 5px;
  padding: 0 6px;
  min-width: 10px;
  color: @tl_foreground_muted;
  font-size: 0.92em;
}

.tmploc-actions {
  background-color: @tl_glass_elevated;
  border: 1px solid alpha(@tl_foreground, 0.1);
  border-radius: 12px;
  box-shadow: 0 6px 16px alpha(black, 0.22);
  padding: 5px;
  margin: 0 10px 10px 0;
  color: @tl_foreground;
}

.tmploc-actions-title {
  color: @tl_foreground_muted;
  font-size: 0.8em;
  padding: 4px 9px 5px 9px;
}

.tmploc-actions list {
  background: transparent;
}

.tmploc-actions list > row {
  border-radius: 7px;
  padding: 6px 9px;
  background: transparent;
  outline: none;
}

.tmploc-actions list > row:selected {
  background-color: alpha(@tl_foreground, 0.07);
}
";
