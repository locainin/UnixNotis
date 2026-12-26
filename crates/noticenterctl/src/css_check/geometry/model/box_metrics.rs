//! One CSS box per widget, shared by panel width and media height checks

use super::super::parse::{parse_border_width, parse_single_length, CssCustomProperties, Edges};

#[derive(Clone, Copy, Default)]
pub(in super::super) struct BoxMetrics {
    width: Option<f32>,
    min_width: Option<f32>,
    height: Option<f32>,
    min_height: Option<f32>,
    margin: Edges,
    padding: Edges,
    border: Edges,
}

impl BoxMetrics {
    pub(in super::super) fn apply_property(
        &mut self,
        name: &str,
        value: &str,
        properties: &CssCustomProperties,
    ) {
        let length = || parse_single_length(value, properties);
        let set_side = |side: &mut f32| {
            let width = match name {
                "border-top" | "border-bottom" | "border-left" | "border-right" => {
                    parse_border_width(value, properties)
                }
                _ => length(),
            };
            if let Some(width) = width {
                *side = width;
            }
        };
        match name {
            "width" => self.width = length(),
            "min-width" => self.min_width = length(),
            "height" => self.height = length(),
            "min-height" => self.min_height = length(),
            "margin" | "padding" | "border-width" => {
                if let Some(edges) = Edges::parse(value, properties) {
                    match name {
                        "margin" => self.margin = edges,
                        "padding" => self.padding = edges,
                        _ => self.border = edges,
                    }
                }
            }
            "border" => {
                if let Some(width) = parse_border_width(value, properties) {
                    self.border = Edges::uniform(width);
                }
            }
            "margin-left" => set_side(&mut self.margin.left),
            "margin-right" => set_side(&mut self.margin.right),
            "margin-top" => set_side(&mut self.margin.top),
            "margin-bottom" => set_side(&mut self.margin.bottom),
            "padding-left" => set_side(&mut self.padding.left),
            "padding-right" => set_side(&mut self.padding.right),
            "padding-top" => set_side(&mut self.padding.top),
            "padding-bottom" => set_side(&mut self.padding.bottom),
            "border-left" | "border-left-width" => set_side(&mut self.border.left),
            "border-right" | "border-right-width" => set_side(&mut self.border.right),
            "border-top" | "border-top-width" => set_side(&mut self.border.top),
            "border-bottom" | "border-bottom-width" => set_side(&mut self.border.bottom),
            _ => {}
        }
    }

    pub(in super::super) fn outer_width_px(&self, fallback_px: i64) -> i64 {
        content_size(self.width, self.min_width, fallback_px) + self.outer_insets_px()
    }

    // CSS minima can grow a container but cannot shrink the grid inside it
    pub(super) fn enclosing_width_px(&self, children: i64) -> i64 {
        self.outer_width_px(0)
            .max(children + self.outer_insets_px())
    }

    pub(in super::super) fn outer_insets_px(&self) -> i64 {
        self.margin.horizontal() + self.inner_insets_px()
    }

    pub(in super::super) fn inner_insets_px(&self) -> i64 {
        self.padding.horizontal() + self.border.horizontal()
    }

    pub(in super::super) fn outer_height_px(&self, fallback_px: i64) -> i64 {
        content_size(self.height, self.min_height, fallback_px)
            + self.margin.vertical()
            + self.padding.vertical()
            + self.border.vertical()
    }
}

impl Edges {
    // Round each pair once to retain fractional widths from CSS calculations
    fn horizontal(self) -> i64 {
        pixels(self.left + self.right)
    }

    fn vertical(self) -> i64 {
        pixels(self.top + self.bottom)
    }
}

// An individual GTK allocation fits i32, but its edges, siblings and nested
// containers can exceed that limit when measuring an arbitrary stylesheet
const fn pixels(value: f32) -> i64 {
    value.round() as i32 as i64
}

const fn content_size(size: Option<f32>, minimum: Option<f32>, fallback: i64) -> i64 {
    match (size, minimum) {
        (Some(value), Some(min)) => pixels(value.max(min)),
        (Some(value), None) | (None, Some(value)) => pixels(value),
        (None, None) => fallback,
    }
}
