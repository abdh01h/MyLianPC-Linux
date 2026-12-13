//! Reusable UI building blocks and the small canvas previews.
//!
//! The visual language is defined in `style.css` and `docs/design-system.md`.
//! These helpers keep spacing, typography and component states consistent
//! across every page.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use gtk4 as gtk;
use gtk::glib;
use gtk::prelude::*;
use gtk::{Box as GtkBox, Button, DrawingArea, Entry, Image, Label, Orientation, ScrolledWindow};

use mylianpc_core::color::RgbColor;
use mylianpc_core::effect::{self, ZoneLighting};
use mylianpc_core::fan::CurvePoint;

pub const PAGE_X: i32 = 28;
pub const PAGE_TOP: i32 = 24;
pub const PAGE_BOTTOM: i32 = 28;
pub const SECTION_GAP: i32 = 16;
pub const CONTROL_GAP: i32 = 8;

// ---------------------------------------------------------------------------
// Text
// ---------------------------------------------------------------------------

/// A left-aligned label. `class` may hold several space-separated classes.
pub fn label(text: &str, class: &str) -> Label {
    let label = Label::new(Some(text));
    label.set_xalign(0.0);
    for class in class.split_whitespace() {
        label.add_css_class(class);
    }
    label
}

/// A wrapping label for descriptions and hints. It is not selectable:
/// selectable labels take keyboard focus, and GTK then shows their whole text
/// selected when a page opens.
pub fn wrapped(text: &str, class: &str) -> Label {
    let label = label(text, class);
    label.set_wrap(true);
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    // Caps the natural width only; the label still fills a wider allocation.
    // Without it a long sentence asks for its full one-line width, and
    // GtkFlowBox (which flows by natural width) drops to one column.
    label.set_max_width_chars(42);
    label
}

/// A wrapping label whose text the user may want to copy (paths, errors).
pub fn selectable(text: &str, class: &str) -> Label {
    let label = wrapped(text, class);
    label.set_selectable(true);
    label.set_focusable(false);
    label
}

pub fn icon(name: &str, size: i32) -> Image {
    let image = Image::from_icon_name(name);
    image.set_pixel_size(size);
    image
}

pub fn spacer() -> GtkBox {
    let spacer = GtkBox::new(Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    spacer
}

// ---------------------------------------------------------------------------
// Page and card structure
// ---------------------------------------------------------------------------

/// Page header + scrollable content column.
pub fn page(title: &str, subtitle: &str) -> (ScrolledWindow, GtkBox) {
    let (scroller, content, _) = page_with_actions(title, subtitle);
    (scroller, content)
}

/// Page header with a slot for page-level actions on the right, plus the
/// scrollable content column.
pub fn page_with_actions(title: &str, subtitle: &str) -> (ScrolledWindow, GtkBox, GtkBox) {
    let root = GtkBox::new(Orientation::Vertical, 0);
    root.add_css_class("page");

    let header = GtkBox::new(Orientation::Horizontal, 16);
    header.add_css_class("page-header");
    header.set_margin_top(PAGE_TOP);
    header.set_margin_start(PAGE_X);
    header.set_margin_end(PAGE_X);
    let titles = GtkBox::new(Orientation::Vertical, 4);
    titles.set_hexpand(true);
    titles.append(&label(title, "page-title"));
    let subtitle_label = wrapped(subtitle, "page-subtitle");
    titles.append(&subtitle_label);
    header.append(&titles);
    let actions = GtkBox::new(Orientation::Horizontal, CONTROL_GAP);
    actions.set_valign(gtk::Align::Center);
    header.append(&actions);
    root.append(&header);

    let content = GtkBox::new(Orientation::Vertical, SECTION_GAP);
    content.set_margin_top(20);
    content.set_margin_bottom(PAGE_BOTTOM);
    content.set_margin_start(PAGE_X);
    content.set_margin_end(PAGE_X);
    root.append(&content);

    let scroller = ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&root)
        .build();
    (scroller, content, actions)
}

/// A card whose header holds a title, an optional one-line description and a
/// right-aligned action slot.
pub fn card_with_header(title: &str, subtitle: Option<&str>) -> (GtkBox, GtkBox, GtkBox) {
    let card = GtkBox::new(Orientation::Vertical, 14);
    card.add_css_class("card");
    let header = GtkBox::new(Orientation::Horizontal, 12);
    let titles = GtkBox::new(Orientation::Vertical, 2);
    titles.set_hexpand(true);
    titles.set_valign(gtk::Align::Center);
    titles.append(&label(title, "card-title"));
    if let Some(subtitle) = subtitle {
        titles.append(&wrapped(subtitle, "card-subtitle"));
    }
    header.append(&titles);
    let actions = GtkBox::new(Orientation::Horizontal, 6);
    actions.set_valign(gtk::Align::Center);
    header.append(&actions);
    card.append(&header);
    let body = GtkBox::new(Orientation::Vertical, 12);
    card.append(&body);
    (card, body, actions)
}

/// A wrapping action row: buttons flow to the next line when the window is
/// narrow instead of forcing the page wider.
pub fn toolbar() -> WrapBox {
    WrapBox::new(CONTROL_GAP, CONTROL_GAP)
}

/// A wrapping action row whose buttons sit on the right, the conventional
/// place for a form's confirm action.
pub fn action_bar() -> WrapBox {
    let bar = WrapBox::new(CONTROL_GAP, CONTROL_GAP);
    bar.set_align_end(true);
    bar.add_css_class("action-bar");
    bar
}

/// Two side-by-side regions that stack when the content is narrower than
/// `threshold`. Unlike a horizontal GtkBox, the stacked layout is also the
/// minimum size, so the window can always shrink far enough to stack.
pub fn adaptive_columns(threshold: i32) -> CardGrid {
    let grid = CardGrid::new(2, (threshold - SECTION_GAP) / 2, SECTION_GAP);
    grid.set_stretch(false);
    grid
}

/// Equal-width cards that reflow from `max` columns down to one.
pub fn card_grid(max: u32) -> CardGrid {
    CardGrid::new(max, 250, SECTION_GAP)
}

// ---------------------------------------------------------------------------
// Wrap box: chips and buttons that wrap like text
// ---------------------------------------------------------------------------

mod wrap_imp {
    use std::cell::Cell;

    use gtk4 as gtk;
    use gtk::glib;
    use gtk::prelude::*;
    use gtk::subclass::prelude::*;

    #[derive(Default)]
    pub struct WrapBox {
        pub column_spacing: Cell<i32>,
        pub row_spacing: Cell<i32>,
        pub align_end: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for WrapBox {
        const NAME: &'static str = "MyLianPCWrapBox";
        type Type = super::WrapBox;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("wrapbox");
        }
    }

    impl ObjectImpl for WrapBox {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    pub struct Placement {
        pub child: gtk::Widget,
        pub x: i32,
        pub line: usize,
        pub width: i32,
        pub height: i32,
    }

    impl WrapBox {
        fn children(&self) -> Vec<gtk::Widget> {
            let mut children = Vec::new();
            let mut child = self.obj().first_child();
            while let Some(widget) = child {
                if widget.should_layout() {
                    children.push(widget.clone());
                }
                child = widget.next_sibling();
            }
            children
        }

        /// Places children left to right, starting a new line when the next
        /// one would overflow `width`. Returns placements and line heights.
        pub fn layout(&self, width: i32) -> (Vec<Placement>, Vec<i32>) {
            let gap = self.column_spacing.get();
            let mut placements = Vec::new();
            let mut lines: Vec<i32> = Vec::new();
            let mut x = 0;
            for child in self.children() {
                let (min, natural, _, _) = child.measure(gtk::Orientation::Horizontal, -1);
                let child_width = natural.min(width.max(min)).max(min);
                if !lines.is_empty() && x > 0 && x + child_width > width {
                    lines.push(0);
                    x = 0;
                }
                if lines.is_empty() {
                    lines.push(0);
                }
                let (_, height, _, _) = child.measure(gtk::Orientation::Vertical, child_width);
                let line = lines.len() - 1;
                lines[line] = lines[line].max(height);
                placements.push(Placement {
                    child,
                    x,
                    line,
                    width: child_width,
                    height,
                });
                x += child_width + gap;
            }
            (placements, lines)
        }
    }

    impl WidgetImpl for WrapBox {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            if orientation == gtk::Orientation::Horizontal {
                let gap = self.column_spacing.get();
                let mut minimum = 0;
                let mut natural = 0;
                for (index, child) in self.children().iter().enumerate() {
                    let (child_min, child_nat, _, _) =
                        child.measure(gtk::Orientation::Horizontal, -1);
                    minimum = minimum.max(child_min);
                    natural += child_nat + if index > 0 { gap } else { 0 };
                }
                (minimum, natural, -1, -1)
            } else {
                let width = if for_size < 0 { i32::MAX / 4 } else { for_size };
                let (_, lines) = self.layout(width);
                let gaps = self.row_spacing.get() * (lines.len() as i32 - 1).max(0);
                let height = lines.iter().sum::<i32>() + gaps;
                (height, height, -1, -1)
            }
        }

        fn size_allocate(&self, width: i32, _height: i32, _baseline: i32) {
            let (placements, lines) = self.layout(width);
            let row_gap = self.row_spacing.get();
            let mut tops = Vec::with_capacity(lines.len());
            let mut y = 0;
            for height in &lines {
                tops.push(y);
                y += height + row_gap;
            }
            let mut line_right = vec![0; lines.len()];
            for placement in &placements {
                line_right[placement.line] = placement.x + placement.width;
            }
            for placement in placements {
                let shift = if self.align_end.get() {
                    (width - line_right[placement.line]).max(0)
                } else {
                    0
                };
                let line_height = lines[placement.line];
                let top = tops[placement.line] + (line_height - placement.height) / 2;
                placement.child.size_allocate(
                    &gtk::Allocation::new(placement.x + shift, top, placement.width, placement.height),
                    -1,
                );
            }
        }
    }
}

glib::wrapper! {
    /// Lays children out in lines, wrapping like text. Unlike GtkFlowBox it
    /// does not align children into columns, so chips keep their own widths
    /// and never spread out with large gaps.
    pub struct WrapBox(ObjectSubclass<wrap_imp::WrapBox>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl WrapBox {
    pub fn new(column_spacing: i32, row_spacing: i32) -> Self {
        let wrap: Self = gtk::glib::Object::new();
        use gtk::subclass::prelude::ObjectSubclassIsExt;
        wrap.imp().column_spacing.set(column_spacing);
        wrap.imp().row_spacing.set(row_spacing);
        wrap
    }

    pub fn append(&self, child: &impl IsA<gtk::Widget>) {
        child.set_parent(self);
        self.queue_resize();
    }

    /// Compatibility with the FlowBox-based toolbars.
    pub fn insert(&self, child: &impl IsA<gtk::Widget>, _position: i32) {
        self.append(child);
    }

    pub fn remove_all(&self) {
        while let Some(child) = self.first_child() {
            child.unparent();
        }
        self.queue_resize();
    }

    pub fn set_align_end(&self, align_end: bool) {
        use gtk::subclass::prelude::ObjectSubclassIsExt;
        self.imp().align_end.set(align_end);
        self.queue_allocate();
    }
}

// ---------------------------------------------------------------------------
// Card grid: equal columns chosen from a minimum card width
// ---------------------------------------------------------------------------

mod grid_imp {
    use std::cell::Cell;

    use gtk4 as gtk;
    use gtk::glib;
    use gtk::prelude::*;
    use gtk::subclass::prelude::*;

    #[derive(Default)]
    pub struct CardGrid {
        pub max_columns: Cell<u32>,
        pub min_column_width: Cell<i32>,
        pub spacing: Cell<i32>,
        /// When set, the first of two columns has this fixed width.
        pub lead_width: Cell<i32>,
        /// Whether cards in a row share the tallest card's height.
        pub no_stretch: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for CardGrid {
        const NAME: &'static str = "MyLianPCCardGrid";
        type Type = super::CardGrid;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("cardgrid");
        }
    }

    impl ObjectImpl for CardGrid {
        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl CardGrid {
        fn children(&self) -> Vec<gtk::Widget> {
            let mut children = Vec::new();
            let mut child = self.obj().first_child();
            while let Some(widget) = child {
                if widget.should_layout() {
                    children.push(widget.clone());
                }
                child = widget.next_sibling();
            }
            children
        }

        fn min_column(&self, children: &[gtk::Widget]) -> i32 {
            children
                .iter()
                .map(|child| child.measure(gtk::Orientation::Horizontal, -1).0)
                .fold(self.min_column_width.get(), i32::max)
        }

        /// The widths of the columns that fit `width`.
        pub fn columns(&self, width: i32, children: &[gtk::Widget]) -> Vec<i32> {
            let gap = self.spacing.get();
            let min = self.min_column(children).max(1);
            let max = (self.max_columns.get().max(1) as usize).min(children.len().max(1));
            let lead = match children.first() {
                Some(first) if self.lead_width.get() > 0 => self
                    .lead_width
                    .get()
                    .max(first.measure(gtk::Orientation::Horizontal, -1).0),
                _ => 0,
            };
            if lead > 0 && max >= 2 {
                return if width >= lead + gap + min {
                    vec![lead, width - lead - gap]
                } else {
                    vec![width.max(min)]
                };
            }
            let fit = ((width + gap) / (min + gap)).max(1) as usize;
            let columns = fit.min(max);
            let column_width = ((width - gap * (columns as i32 - 1)) / columns as i32).max(min);
            vec![column_width; columns]
        }

        /// Row heights for children laid out in `columns`.
        fn rows(&self, children: &[gtk::Widget], columns: &[i32]) -> Vec<Vec<i32>> {
            children
                .chunks(columns.len())
                .map(|row| {
                    row.iter()
                        .zip(columns)
                        .map(|(child, width)| {
                            let (min, nat, _, _) =
                                child.measure(gtk::Orientation::Vertical, *width);
                            nat.max(min)
                        })
                        .collect()
                })
                .collect()
        }
    }

    impl WidgetImpl for CardGrid {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let children = self.children();
            if children.is_empty() {
                return (0, 0, -1, -1);
            }
            let gap = self.spacing.get();
            if orientation == gtk::Orientation::Horizontal {
                let min = self.min_column(&children);
                let natural = children
                    .iter()
                    .map(|child| child.measure(gtk::Orientation::Horizontal, -1).1)
                    .max()
                    .unwrap_or(min)
                    .max(min);
                let columns = (self.max_columns.get().max(1) as usize).min(children.len()) as i32;
                (min, natural * columns + gap * (columns - 1), -1, -1)
            } else {
                let width = if for_size < 0 {
                    self.min_column(&children)
                } else {
                    for_size
                };
                let columns = self.columns(width, &children);
                let rows = self.rows(&children, &columns);
                let height = rows
                    .iter()
                    .map(|row| row.iter().copied().max().unwrap_or(0))
                    .sum::<i32>()
                    + gap * (rows.len() as i32 - 1).max(0);
                (height, height, -1, -1)
            }
        }

        fn size_allocate(&self, width: i32, _height: i32, _baseline: i32) {
            let children = self.children();
            if children.is_empty() {
                return;
            }
            let gap = self.spacing.get();
            let columns = self.columns(width, &children);
            let rows = self.rows(&children, &columns);
            let stretch = !self.no_stretch.get();
            let mut y = 0;
            for (row_index, row) in children.chunks(columns.len()).enumerate() {
                let heights = &rows[row_index];
                let tallest = heights.iter().copied().max().unwrap_or(0);
                let mut x = 0;
                for (column, child) in row.iter().enumerate() {
                    let height = if stretch { tallest } else { heights[column] };
                    child.size_allocate(
                        &gtk::Allocation::new(x, y, columns[column], height),
                        -1,
                    );
                    x += columns[column] + gap;
                }
                y += tallest + gap;
            }
        }
    }
}

glib::wrapper! {
    /// A responsive grid of equal columns. The column count comes from a
    /// minimum card width, not from natural widths (GtkFlowBox's behaviour),
    /// so long text never collapses the grid; cards in a row share a height.
    pub struct CardGrid(ObjectSubclass<grid_imp::CardGrid>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl CardGrid {
    pub fn new(max_columns: u32, min_column_width: i32, spacing: i32) -> Self {
        use gtk::subclass::prelude::ObjectSubclassIsExt;
        let grid: Self = glib::Object::new();
        grid.imp().max_columns.set(max_columns);
        grid.imp().min_column_width.set(min_column_width);
        grid.imp().spacing.set(spacing);
        grid
    }

    pub fn append(&self, child: &impl IsA<gtk::Widget>) {
        child.set_parent(self);
        self.queue_resize();
    }

    pub fn insert(&self, child: &impl IsA<gtk::Widget>, _position: i32) {
        self.append(child);
    }

    /// Fixes the first of two columns at `width`; the second fills the rest
    /// and must be at least the minimum column width.
    pub fn set_lead_width(&self, width: i32) {
        use gtk::subclass::prelude::ObjectSubclassIsExt;
        self.imp().lead_width.set(width);
        self.queue_resize();
    }

    pub fn set_stretch(&self, stretch: bool) {
        use gtk::subclass::prelude::ObjectSubclassIsExt;
        self.imp().no_stretch.set(!stretch);
        self.queue_resize();
    }
}

// ---------------------------------------------------------------------------
// Form fields and rows
// ---------------------------------------------------------------------------

pub fn field(label_text: &str, widget: &impl IsA<gtk::Widget>) -> GtkBox {
    let box_ = GtkBox::new(Orientation::Vertical, 6);
    let text = label(label_text, "field-label");
    text.set_wrap(true);
    text.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    box_.append(&text);
    box_.append(widget);
    box_
}

pub fn field_with_hint(
    label_text: &str,
    hint: &str,
    widget: &impl IsA<gtk::Widget>,
) -> GtkBox {
    let box_ = field(label_text, widget);
    box_.append(&wrapped(hint, "field-hint"));
    box_
}

/// A settings row: title and description on the left, the control on the
/// right. Rows stack inside a card and are separated by hairlines.
pub fn setting_row(title: &str, hint: &str, control: &impl IsA<gtk::Widget>) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 20);
    row.add_css_class("setting-row");
    let text = GtkBox::new(Orientation::Vertical, 3);
    text.set_hexpand(true);
    text.set_valign(gtk::Align::Center);
    text.append(&wrapped(title, "setting-title"));
    if !hint.is_empty() {
        text.append(&wrapped(hint, "field-hint"));
    }
    row.append(&text);
    control.set_valign(gtk::Align::Center);
    row.append(control);
    row
}

/// A slider with a title on the left and its live value on the right.
pub fn slider_field(title: &str, scale: &gtk::Scale, value: &Label) -> GtkBox {
    let box_ = GtkBox::new(Orientation::Vertical, 2);
    let head = GtkBox::new(Orientation::Horizontal, 8);
    head.append(&label(title, "field-label"));
    head.append(&spacer());
    value.add_css_class("field-value");
    head.append(value);
    box_.append(&head);
    scale.set_hexpand(true);
    box_.append(scale);
    box_
}

/// A small caption-over-value statistic.
pub fn stat(caption: &str) -> (GtkBox, Label) {
    let box_ = GtkBox::new(Orientation::Vertical, 2);
    box_.add_css_class("stat");
    let caption = label(caption, "stat-caption");
    caption.set_ellipsize(gtk::pango::EllipsizeMode::End);
    box_.append(&caption);
    let value = label("—", "stat-small");
    value.set_ellipsize(gtk::pango::EllipsizeMode::End);
    box_.append(&value);
    (box_, value)
}

/// A row of equal-width statistics.
pub fn stat_row(captions: &[&str]) -> (GtkBox, Vec<Label>) {
    let row = GtkBox::new(Orientation::Horizontal, 12);
    row.set_homogeneous(true);
    row.add_css_class("stat-row");
    let mut values = Vec::new();
    for caption in captions {
        let (box_, value) = stat(caption);
        row.append(&box_);
        values.push(value);
    }
    (row, values)
}

pub fn separator() -> GtkBox {
    let line = GtkBox::new(Orientation::Vertical, 0);
    line.add_css_class("divider");
    line
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

fn button(text: &str, kind: &str) -> Button {
    let button = Button::with_label(text);
    button.add_css_class("btn");
    button.add_css_class(kind);
    button
}

pub fn primary_button(text: &str) -> Button {
    button(text, "btn-primary")
}

pub fn secondary_button(text: &str) -> Button {
    button(text, "btn-secondary")
}

pub fn ghost_button(text: &str) -> Button {
    button(text, "btn-ghost")
}

/// A button with a leading symbolic icon.
pub fn icon_label_button(icon_name: &str, text: &str, kind: &str) -> Button {
    let button = Button::new();
    button.add_css_class("btn");
    button.add_css_class(kind);
    let content = GtkBox::new(Orientation::Horizontal, 7);
    content.set_halign(gtk::Align::Center);
    content.append(&icon(icon_name, 16));
    content.append(&Label::new(Some(text)));
    button.set_child(Some(&content));
    button
}

/// A square icon-only button; the tooltip doubles as its accessible name.
pub fn icon_button(icon_name: &str, tooltip: &str) -> Button {
    let button = Button::from_icon_name(icon_name);
    button.add_css_class("btn");
    button.add_css_class("btn-ghost");
    button.add_css_class("btn-icon");
    button.set_tooltip_text(Some(tooltip));
    button.update_property(&[gtk::accessible::Property::Label(tooltip)]);
    button
}

/// A small coloured square button that picks a colour.
pub fn swatch_button(name: &str, color: RgbColor) -> Button {
    let area = DrawingArea::new();
    area.set_content_width(22);
    area.set_content_height(22);
    area.set_draw_func(move |_, context, width, height| {
        context.set_source_rgb(
            color.r as f64 / 255.0,
            color.g as f64 / 255.0,
            color.b as f64 / 255.0,
        );
        context.rectangle(0.0, 0.0, width as f64, height as f64);
        let _ = context.fill();
        if color == RgbColor::BLACK {
            // "Off": a diagonal slash so it is not mistaken for a dark colour.
            context.set_source_rgba(1.0, 0.33, 0.37, 0.95);
            context.set_line_width(2.0);
            context.move_to(3.0, height as f64 - 3.0);
            context.line_to(width as f64 - 3.0, 3.0);
            let _ = context.stroke();
        }
    });
    let button = Button::new();
    button.add_css_class("swatch-chip");
    button.set_child(Some(&area));
    button.set_tooltip_text(Some(name));
    button.update_property(&[gtk::accessible::Property::Label(name)]);
    button
}

// ---------------------------------------------------------------------------
// Status
// ---------------------------------------------------------------------------

pub fn pill(text: &str, kind: &str) -> Label {
    let label = Label::new(Some(text));
    label.add_css_class("pill");
    label.add_css_class(kind);
    label.set_halign(gtk::Align::Start);
    label.set_valign(gtk::Align::Center);
    label
}

/// A chip with a coloured status dot and a word, so state never relies on
/// colour alone.
pub fn status_chip(text: &str, kind: &str) -> GtkBox {
    let chip = GtkBox::new(Orientation::Horizontal, 7);
    chip.add_css_class("chip");
    chip.set_valign(gtk::Align::Center);
    chip.append(&status_dot(kind));
    chip.append(&label(text, "chip-label"));
    chip
}

pub fn status_dot(kind: &str) -> GtkBox {
    let dot = GtkBox::new(Orientation::Horizontal, 0);
    dot.add_css_class("dot");
    dot.add_css_class(kind);
    dot.set_valign(gtk::Align::Center);
    dot
}

pub fn set_dot_kind(dot: &GtkBox, kind: &str) {
    for class in ["dot-ok", "dot-warn", "dot-error", "dot-muted"] {
        dot.remove_css_class(class);
    }
    dot.add_css_class(kind);
}

/// Maps a device state to a label and a status class suffix
/// (`ok`, `warn`, `error` or `muted`).
pub fn state_words(state: &str) -> (&'static str, &'static str) {
    match state {
        "connected" => ("Connected", "ok"),
        "not-found" | "disconnected" => ("Not found", "muted"),
        "busy" => ("In use", "warn"),
        "needs-driver" | "needsdriver" => ("Driver missing", "warn"),
        "unresponsive" => ("Not responding", "error"),
        "error" => ("Error", "error"),
        _ => ("Unknown", "muted"),
    }
}

pub fn pill_for_state(state: &str) -> Label {
    let (text, kind) = state_words(state);
    pill(text, &format!("pill-{kind}"))
}

/// An inline notice with an icon: `kind` is `info`, `warning` or `error`.
pub fn notice(kind: &str, text: &str) -> GtkBox {
    let box_ = GtkBox::new(Orientation::Horizontal, 10);
    box_.add_css_class("notice");
    box_.add_css_class(&format!("notice-{kind}"));
    let image = icon(&format!("mylianpc-{kind}-symbolic"), 16);
    image.set_valign(gtk::Align::Start);
    image.add_css_class("notice-icon");
    box_.append(&image);
    let text = wrapped(text, "notice-text");
    text.set_hexpand(true);
    box_.append(&text);
    box_
}

/// The full-width state shown when a page cannot load its data.
pub fn unavailable(title: &str, error: &str) -> GtkBox {
    let box_ = GtkBox::new(Orientation::Vertical, 10);
    box_.add_css_class("empty-state");
    let image = icon("mylianpc-error-symbolic", 32);
    image.add_css_class("empty-icon");
    image.set_halign(gtk::Align::Start);
    box_.append(&image);
    box_.append(&label(title, "empty-title"));
    box_.append(&selectable(error, "value-muted"));
    box_.append(&wrapped(
        "Make sure the MyLianPC service is running: sudo systemctl start mylianpc",
        "field-hint",
    ));
    box_
}

// ---------------------------------------------------------------------------
// Toasts
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Info,
    Success,
    Error,
}

type Toaster = Rc<dyn Fn(&str, Tone)>;

thread_local! {
    static TOASTER: RefCell<Option<Toaster>> = const { RefCell::new(None) };
}

/// Installs the window's toast presenter.
pub fn set_toaster(toaster: impl Fn(&str, Tone) + 'static) {
    TOASTER.with(|slot| *slot.borrow_mut() = Some(Rc::new(toaster)));
}

/// Shows a short message at the bottom of the window.
pub fn toast(message: &str, tone: Tone) {
    let toaster = TOASTER.with(|slot| slot.borrow().clone());
    if let Some(toaster) = toaster {
        toaster(message, tone);
    }
}

pub fn toast_result(result: &Result<String, String>) {
    match result {
        Ok(message) => toast(message, Tone::Success),
        Err(message) => toast(message, Tone::Error),
    }
}

fn application() -> Option<gtk::Application> {
    gtk::gio::Application::default().and_then(|app| app.downcast::<gtk::Application>().ok())
}

/// The visible application window, used to parent native dialogs.
pub fn active_window() -> Option<gtk::Window> {
    application().and_then(|app| app.active_window())
}

fn rgb(context: &gtk::cairo::Context, color: RgbColor, alpha: f64) {
    context.set_source_rgba(
        color.r as f64 / 255.0,
        color.g as f64 / 255.0,
        color.b as f64 / 255.0,
        alpha,
    );
}

/// Greyscale text antialiasing: subpixel rendering leaves coloured fringes on
/// small canvas labels.
fn text_options(context: &gtk::cairo::Context) {
    if let Ok(mut options) = gtk::cairo::FontOptions::new() {
        options.set_antialias(gtk::cairo::Antialias::Gray);
        context.set_font_options(&options);
    }
}

/// The widget's current text colour, so canvas text and grid lines follow
/// the light or dark theme.
fn ink(widget: &impl IsA<gtk::Widget>, context: &gtk::cairo::Context, alpha: f64) {
    let color = widget.as_ref().color();
    context.set_source_rgba(
        color.red() as f64,
        color.green() as f64,
        color.blue() as f64,
        color.alpha() as f64 * alpha,
    );
}

// ---------------------------------------------------------------------------
// Colour field with a native picker
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct ColorField {
    pub entry: Entry,
    pub button: Button,
    preview: DrawingArea,
    current: Rc<Cell<RgbColor>>,
}

impl ColorField {
    pub fn new(initial: RgbColor) -> Self {
        let current = Rc::new(Cell::new(initial));
        let preview = DrawingArea::new();
        preview.set_content_width(24);
        preview.set_content_height(24);
        {
            let current = Rc::clone(&current);
            preview.set_draw_func(move |_, context, width, height| {
                rgb(context, current.get(), 1.0);
                context.rectangle(0.0, 0.0, width as f64, height as f64);
                let _ = context.fill();
            });
        }
        let button = Button::new();
        button.add_css_class("color-swatch");
        button.set_child(Some(&preview));
        button.set_tooltip_text(Some("Choose a colour"));
        button.update_property(&[gtk::accessible::Property::Label("Choose a colour")]);
        let entry = Entry::new();
        entry.set_text(&initial.to_hex());
        entry.set_width_chars(8);
        entry.set_max_length(7);
        entry.add_css_class("hex-entry");
        let field = Self {
            entry,
            button,
            preview,
            current,
        };
        {
            let field = field.clone();
            field.entry.connect_changed(move |entry| {
                match RgbColor::try_parse_hex(&entry.text()) {
                    Some(color) => {
                        entry.remove_css_class("invalid");
                        field.current.set(color);
                        field.preview.queue_draw();
                    }
                    None => entry.add_css_class("invalid"),
                }
            });
        }
        {
            let button = field.button.clone();
            let field = field.clone();
            button.connect_clicked(move |_| {
                let color = field.current.get();
                let rgba = gtk::gdk::RGBA::new(
                    color.r as f32 / 255.0,
                    color.g as f32 / 255.0,
                    color.b as f32 / 255.0,
                    1.0,
                );
                #[allow(deprecated)]
                {
                    let parent = active_window();
                    let dialog = gtk::ColorChooserDialog::new(
                        Some("Pick a Color"),
                        parent.as_ref(),
                    );
                    dialog.set_modal(true);
                    // Show the palette and the colour editor together; the
                    // editor is hidden by default, which leaves only a short
                    // palette and forces a scrollbar for the full controls.
                    dialog.set_show_editor(true);
                    // GtkColorChooserDialog ignores set_default_size (it
                    // always maps at its tiny natural size, which scrolls the
                    // editor), so force a size that fits the full editor.
                    dialog.set_size_request(450, 460);
                    dialog.set_resizable(true);
                    dialog.set_rgba(&rgba);
                    // GTK owns windows through the application; a local-only
                    // dialog would be destroyed as soon as this handler returns.
                    if let Some(app) = application() {
                        app.add_window(&dialog);
                    }
                    let field = field.clone();
                    dialog.connect_response(move |dialog, response| {
                        if response == gtk::ResponseType::Ok {
                            let rgba = dialog.rgba();
                            field.set_color(RgbColor::new(
                                (rgba.red() * 255.0).round() as u8,
                                (rgba.green() * 255.0).round() as u8,
                                (rgba.blue() * 255.0).round() as u8,
                            ));
                        }
                        dialog.close();
                    });
                    dialog.present();
                }
            });
        }
        field
    }

    pub fn set_color(&self, color: RgbColor) {
        self.current.set(color);
        self.entry.set_text(&color.to_hex());
        self.preview.queue_draw();
    }

    pub fn color(&self) -> Option<RgbColor> {
        RgbColor::try_parse_hex(&self.entry.text())
    }

    pub fn row(&self) -> GtkBox {
        let row = GtkBox::new(Orientation::Horizontal, 0);
        row.add_css_class("color-field");
        row.append(&self.button);
        row.append(&self.entry);
        row
    }
}

/// A compact colour row: name + swatch + hex entry.
pub fn color_row(text: &str, field: &ColorField) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 10);
    let label = label(text, "field-label");
    label.set_width_chars(11);
    row.append(&label);
    row.append(&field.row());
    row
}

// ---------------------------------------------------------------------------
// LED strip preview
// ---------------------------------------------------------------------------

struct LedModel {
    frames: Vec<Vec<RgbColor>>,
    interval_ms: u32,
    index: usize,
}

/// A live, animated preview of one lighting zone. Frames are generated once
/// per change with the same code that drives the hardware, then played back
/// only while the preview is on screen.
#[derive(Clone)]
pub struct LedPreview {
    model: Rc<RefCell<LedModel>>,
    area: DrawingArea,
    caption: Label,
    generation: Rc<Cell<u64>>,
}

impl LedPreview {
    pub fn new() -> (Self, GtkBox) {
        let model = Rc::new(RefCell::new(LedModel {
            frames: vec![vec![RgbColor::BLACK; 12]],
            interval_ms: 100,
            index: 0,
        }));
        let area = DrawingArea::new();
        area.set_content_height(64);
        area.set_hexpand(true);
        area.add_css_class("led-strip");
        {
            let model = Rc::clone(&model);
            area.set_draw_func(move |_, context, width, height| {
                let model = model.borrow();
                let frame = &model.frames[model.index.min(model.frames.len() - 1)];
                draw_strip(context, width as f64, height as f64, frame);
            });
        }
        let caption = label("", "field-hint");
        caption.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let box_ = GtkBox::new(Orientation::Vertical, 8);
        box_.append(&area);
        box_.append(&caption);
        (
            Self {
                model,
                area,
                caption,
                generation: Rc::new(Cell::new(0)),
            },
            box_,
        )
    }

    pub fn update(&self, lighting: ZoneLighting, led_count: usize, zone_name: &str) {
        let animation = effect::generate(&lighting, led_count);
        let animated = animation.frames.len() > 1;
        {
            let mut model = self.model.borrow_mut();
            model.frames = if animation.frames.is_empty() {
                vec![effect::preview_frame(&lighting, led_count)]
            } else {
                animation.frames
            };
            model.interval_ms = animation.frame_interval_ms.max(30);
            model.index = 0;
        }
        self.caption.set_text(&format!(
            "{zone_name} · {} LEDs · {} · {}% brightness{}",
            led_count.max(1),
            format_effect(lighting.effect),
            lighting.brightness,
            if animated { " · animated preview" } else { "" }
        ));
        self.area.queue_draw();
        let generation = self.generation.get().wrapping_add(1);
        self.generation.set(generation);
        if animated {
            self.play(generation);
        }
    }

    fn play(&self, generation: u64) {
        let interval = self.model.borrow().interval_ms;
        let this = self.clone();
        gtk::glib::timeout_add_local(
            std::time::Duration::from_millis(interval as u64),
            move || {
                if this.generation.get() != generation {
                    return gtk::glib::ControlFlow::Break;
                }
                if this.area.is_mapped() {
                    let mut model = this.model.borrow_mut();
                    model.index = (model.index + 1) % model.frames.len().max(1);
                    drop(model);
                    this.area.queue_draw();
                }
                gtk::glib::ControlFlow::Continue
            },
        );
    }
}

fn draw_strip(context: &gtk::cairo::Context, width: f64, height: f64, frame: &[RgbColor]) {
    // The strip is always drawn on a dark panel: LEDs read as light, and a
    // light theme background would wash them out.
    context.set_source_rgb(0.035, 0.045, 0.065);
    context.rectangle(0.0, 0.0, width, height);
    let _ = context.fill();
    let count = frame.len().max(1) as f64;
    let margin = 14.0;
    let usable = (width - margin * 2.0).max(1.0);
    let pitch = usable / count;
    let led = (pitch * 0.62).clamp(2.0, 14.0);
    let center_y = height / 2.0;
    for (index, color) in frame.iter().enumerate() {
        let center_x = margin + pitch * (index as f64 + 0.5);
        let glow = (pitch * 1.4).max(led * 1.6);
        let gradient = gtk::cairo::RadialGradient::new(
            center_x, center_y, 0.0, center_x, center_y, glow,
        );
        let (r, g, b) = (
            color.r as f64 / 255.0,
            color.g as f64 / 255.0,
            color.b as f64 / 255.0,
        );
        gradient.add_color_stop_rgba(0.0, r, g, b, 0.55);
        gradient.add_color_stop_rgba(1.0, r, g, b, 0.0);
        let _ = context.set_source(&gradient);
        context.arc(center_x, center_y, glow, 0.0, std::f64::consts::TAU);
        let _ = context.fill();
    }
    for (index, color) in frame.iter().enumerate() {
        let center_x = margin + pitch * (index as f64 + 0.5);
        // An unlit LED is still visible as a dim cell.
        context.set_source_rgba(1.0, 1.0, 1.0, 0.07);
        context.rectangle(center_x - led / 2.0, center_y - led / 2.0, led, led);
        let _ = context.fill();
        rgb(context, *color, 1.0);
        context.rectangle(center_x - led / 2.0, center_y - led / 2.0, led, led);
        let _ = context.fill();
    }
}

pub fn format_effect(effect: mylianpc_core::effect::LightingEffect) -> &'static str {
    use mylianpc_core::effect::LightingEffect;
    match effect {
        LightingEffect::Off => "Off",
        LightingEffect::Static => "Static",
        LightingEffect::Breathing => "Breathing",
        LightingEffect::Flash => "Flash",
        LightingEffect::ColorCycle => "Colour cycle",
        LightingEffect::Rainbow => "Rainbow",
        LightingEffect::RainbowWave => "Rainbow wave",
        LightingEffect::Wave => "Wave",
        LightingEffect::Gradient => "Gradient",
    }
}

// ---------------------------------------------------------------------------
// Fan-curve preview
// ---------------------------------------------------------------------------

const CURVE: RgbColor = RgbColor { r: 0x00, g: 0xC8, b: 0x9C };
const MARKER: RgbColor = RgbColor { r: 0x8A, g: 0x6C, b: 0xFF };

/// Points, current temperature and minimum duty.
type CurveModel = (Vec<CurvePoint>, Option<f64>, i32);

#[derive(Clone)]
pub struct CurvePreview {
    model: Rc<RefCell<CurveModel>>,
    area: DrawingArea,
}

impl CurvePreview {
    pub fn new() -> (Self, DrawingArea) {
        let model: Rc<RefCell<CurveModel>> = Rc::new(RefCell::new((Vec::new(), None, 0)));
        let area = DrawingArea::new();
        area.set_content_height(240);
        area.set_hexpand(true);
        area.set_vexpand(true);
        {
            let model = Rc::clone(&model);
            area.set_draw_func(move |area, context, width, height| {
                let (points, current, minimum) = model.borrow().clone();
                draw_curve(area, context, width as f64, height as f64, &points, current, minimum);
            });
        }
        (
            Self {
                model,
                area: area.clone(),
            },
            area,
        )
    }

    /// Keeps the current-temperature marker while the points change.
    pub fn update_points(&self, points: Vec<CurvePoint>, minimum_duty: i32) {
        let current = self.model.borrow().1;
        *self.model.borrow_mut() = (points, current, minimum_duty);
        self.area.queue_draw();
    }

    pub fn update_current(&self, current: Option<f64>) {
        self.model.borrow_mut().1 = current;
        self.area.queue_draw();
    }
}

fn duty_at(points: &[CurvePoint], minimum: i32, temperature: f64) -> f64 {
    let Some(first) = points.first() else {
        return 100.0;
    };
    let raw = if temperature <= first.temperature_c {
        first.duty_percent as f64
    } else {
        let mut value = points.last().map(|p| p.duty_percent as f64).unwrap_or(100.0);
        for pair in points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if temperature <= b.temperature_c {
                let span = (b.temperature_c - a.temperature_c).max(0.001);
                let f = (temperature - a.temperature_c) / span;
                value = a.duty_percent as f64 + f * (b.duty_percent - a.duty_percent) as f64;
                break;
            }
        }
        value
    };
    raw.max(minimum as f64).clamp(0.0, 100.0)
}

fn draw_curve(
    area: &DrawingArea,
    context: &gtk::cairo::Context,
    width: f64,
    height: f64,
    points: &[CurvePoint],
    current: Option<f64>,
    minimum: i32,
) {
    let left = 42.0;
    let right = 14.0;
    let top = 12.0;
    let bottom = 26.0;
    let plot_w = (width - left - right).max(1.0);
    let plot_h = (height - top - bottom).max(1.0);
    let max_temp = 100.0f64;
    let x_of = |temperature: f64| left + (temperature / max_temp).clamp(0.0, 1.0) * plot_w;
    let y_of = |duty: f64| top + (1.0 - duty / 100.0) * plot_h;

    text_options(context);
    context.set_font_size(11.0);
    context.set_line_width(1.0);
    for step in 0..=4 {
        let duty = 100.0 - step as f64 * 25.0;
        let y = y_of(duty).round() + 0.5;
        ink(area, context, 0.10);
        context.move_to(left, y);
        context.line_to(left + plot_w, y);
        let _ = context.stroke();
        ink(area, context, 0.55);
        let text = format!("{duty:.0}%");
        let extents = context.text_extents(&text).ok();
        let text_w = extents.map(|e| e.width()).unwrap_or(24.0);
        context.move_to(left - 8.0 - text_w, y + 4.0);
        let _ = context.show_text(&text);
    }
    for temperature in [0, 20, 40, 60, 80, 100] {
        let x = x_of(temperature as f64).round() + 0.5;
        ink(area, context, 0.06);
        context.move_to(x, top);
        context.line_to(x, top + plot_h);
        let _ = context.stroke();
        ink(area, context, 0.55);
        let text = format!("{temperature}°");
        let text_w = context.text_extents(&text).map(|e| e.width()).unwrap_or(16.0);
        context.move_to(x - text_w / 2.0, height - 7.0);
        let _ = context.show_text(&text);
    }

    // The critical zone: every curve must reach 100 % by 90 °C.
    context.set_source_rgba(1.0, 0.30, 0.37, 0.07);
    context.rectangle(x_of(90.0), top, x_of(100.0) - x_of(90.0), plot_h);
    let _ = context.fill();

    if points.len() < 2 {
        return;
    }
    let mut path = Vec::new();
    path.push((0.0, duty_at(points, minimum, 0.0)));
    for p in points {
        path.push((p.temperature_c.clamp(0.0, max_temp), duty_at(points, minimum, p.temperature_c)));
    }
    path.push((max_temp, duty_at(points, minimum, max_temp)));

    let fill = gtk::cairo::LinearGradient::new(0.0, top, 0.0, top + plot_h);
    fill.add_color_stop_rgba(0.0, CURVE.r as f64 / 255.0, CURVE.g as f64 / 255.0, CURVE.b as f64 / 255.0, 0.30);
    fill.add_color_stop_rgba(1.0, CURVE.r as f64 / 255.0, CURVE.g as f64 / 255.0, CURVE.b as f64 / 255.0, 0.02);
    context.move_to(x_of(0.0), top + plot_h);
    for (temperature, duty) in &path {
        context.line_to(x_of(*temperature), y_of(*duty));
    }
    context.line_to(x_of(max_temp), top + plot_h);
    context.close_path();
    let _ = context.set_source(&fill);
    let _ = context.fill();

    rgb(context, CURVE, 1.0);
    context.set_line_width(2.0);
    context.set_line_join(gtk::cairo::LineJoin::Round);
    for (index, (temperature, duty)) in path.iter().enumerate() {
        if index == 0 {
            context.move_to(x_of(*temperature), y_of(*duty));
        } else {
            context.line_to(x_of(*temperature), y_of(*duty));
        }
    }
    let _ = context.stroke();
    for p in points {
        let (x, y) = (x_of(p.temperature_c), y_of(duty_at(points, minimum, p.temperature_c)));
        context.set_source_rgb(0.05, 0.07, 0.10);
        context.arc(x, y, 4.5, 0.0, std::f64::consts::TAU);
        let _ = context.fill();
        rgb(context, CURVE, 1.0);
        context.arc(x, y, 3.0, 0.0, std::f64::consts::TAU);
        let _ = context.fill();
    }

    if let Some(current) = current {
        let x = x_of(current).round() + 0.5;
        let duty = duty_at(points, minimum, current);
        rgb(context, MARKER, 0.9);
        context.set_line_width(1.5);
        context.set_dash(&[4.0, 3.0], 0.0);
        context.move_to(x, top);
        context.line_to(x, top + plot_h);
        let _ = context.stroke();
        context.set_dash(&[], 0.0);
        context.arc(x, y_of(duty), 4.5, 0.0, std::f64::consts::TAU);
        let _ = context.fill();
        let text = format!("{current:.0} °C · {duty:.0}%");
        context.set_font_size(11.0);
        let text_w = context.text_extents(&text).map(|e| e.width()).unwrap_or(60.0);
        let label_x = if x + 8.0 + text_w > left + plot_w {
            x - 8.0 - text_w
        } else {
            x + 8.0
        };
        rgb(context, MARKER, 1.0);
        context.move_to(label_x, top + 14.0);
        let _ = context.show_text(&text);
    }
}

// ---------------------------------------------------------------------------
// History chart
// ---------------------------------------------------------------------------

pub struct Series {
    pub name: String,
    pub color: RgbColor,
    points: VecDeque<f64>,
}

/// A rolling multi-series line chart with a light grid and axis labels.
#[derive(Clone)]
pub struct LineChart {
    series: Rc<RefCell<Vec<Series>>>,
    area: DrawingArea,
}

const HISTORY: usize = 120;

impl LineChart {
    /// `format` turns an axis value into a label; `fixed_range` pins the
    /// axis, otherwise it follows the data.
    pub fn new(
        series: &[(&str, RgbColor)],
        fixed_range: Option<(f64, f64)>,
        format: impl Fn(f64) -> String + 'static,
    ) -> (Self, DrawingArea) {
        let series = Rc::new(RefCell::new(
            series
                .iter()
                .map(|(name, color)| Series {
                    name: name.to_string(),
                    color: *color,
                    points: VecDeque::new(),
                })
                .collect::<Vec<_>>(),
        ));
        let area = DrawingArea::new();
        area.set_content_height(150);
        area.set_hexpand(true);
        {
            let series = Rc::clone(&series);
            area.set_draw_func(move |area, context, width, height| {
                let series = series.borrow();
                draw_chart(area, context, width as f64, height as f64, &series, fixed_range, &format);
            });
        }
        (
            Self {
                series,
                area: area.clone(),
            },
            area,
        )
    }

    pub fn push(&self, index: usize, value: f64) {
        if let Some(series) = self.series.borrow_mut().get_mut(index) {
            series.points.push_back(value);
            while series.points.len() > HISTORY {
                series.points.pop_front();
            }
        }
        self.area.queue_draw();
    }

    /// A legend row: one coloured key and name per series.
    pub fn legend(&self) -> WrapBox {
        let legend = WrapBox::new(14, 4);
        for series in self.series.borrow().iter() {
            let item = GtkBox::new(Orientation::Horizontal, 6);
            let key = DrawingArea::new();
            key.set_content_width(10);
            key.set_content_height(10);
            key.set_valign(gtk::Align::Center);
            let color = series.color;
            key.set_draw_func(move |_, context, width, height| {
                rgb(context, color, 1.0);
                context.rectangle(0.0, 0.0, width as f64, height as f64);
                let _ = context.fill();
            });
            item.append(&key);
            item.append(&label(&series.name, "legend-label"));
            legend.append(&item);
        }
        legend
    }
}

fn nice_step(range: f64) -> f64 {
    let raw = (range / 4.0).max(1e-9);
    let magnitude = 10f64.powf(raw.log10().floor());
    let normalized = raw / magnitude;
    let nice = if normalized <= 1.0 {
        1.0
    } else if normalized <= 2.0 {
        2.0
    } else if normalized <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * magnitude
}

fn draw_chart(
    area: &DrawingArea,
    context: &gtk::cairo::Context,
    width: f64,
    height: f64,
    series: &[Series],
    fixed_range: Option<(f64, f64)>,
    format: &dyn Fn(f64) -> String,
) {
    let (low, high) = match fixed_range {
        Some(range) => range,
        None => {
            let values = series.iter().flat_map(|s| s.points.iter().copied());
            let (min, max) = values.fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
            if min > max {
                (0.0, 1.0)
            } else {
                let step = nice_step((max - min).max(1.0));
                let low = if min >= 0.0 && min < step * 2.0 { 0.0 } else { (min / step).floor() * step };
                (low, ((max / step).ceil() * step).max(low + step))
            }
        }
    };
    let step = nice_step(high - low);
    text_options(context);
    context.set_font_size(10.5);
    let mut label_width: f64 = 0.0;
    let mut value = low;
    while value <= high + step * 0.01 {
        let text = format(value);
        label_width = label_width.max(context.text_extents(&text).map(|e| e.width()).unwrap_or(20.0));
        value += step;
    }
    let left = label_width + 10.0;
    let top = 6.0;
    let bottom = 6.0;
    let plot_w = (width - left - 2.0).max(1.0);
    let plot_h = (height - top - bottom).max(1.0);
    let y_of = |v: f64| top + (1.0 - ((v - low) / (high - low).max(1e-9)).clamp(0.0, 1.0)) * plot_h;

    context.set_line_width(1.0);
    let mut value = low;
    while value <= high + step * 0.01 {
        let y = y_of(value).round() + 0.5;
        ink(area, context, 0.09);
        context.move_to(left, y);
        context.line_to(left + plot_w, y);
        let _ = context.stroke();
        ink(area, context, 0.5);
        let text = format(value);
        let text_w = context.text_extents(&text).map(|e| e.width()).unwrap_or(20.0);
        context.move_to(left - 8.0 - text_w, y + 3.5);
        let _ = context.show_text(&text);
        value += step;
    }

    let slot = plot_w / (HISTORY - 1) as f64;
    for s in series {
        if s.points.len() < 2 {
            continue;
        }
        let start = left + plot_w - slot * (s.points.len() - 1) as f64;
        let fill = gtk::cairo::LinearGradient::new(0.0, top, 0.0, top + plot_h);
        let (r, g, b) = (s.color.r as f64 / 255.0, s.color.g as f64 / 255.0, s.color.b as f64 / 255.0);
        fill.add_color_stop_rgba(0.0, r, g, b, 0.18);
        fill.add_color_stop_rgba(1.0, r, g, b, 0.0);
        context.move_to(start, top + plot_h);
        for (index, value) in s.points.iter().enumerate() {
            context.line_to(start + slot * index as f64, y_of(*value));
        }
        context.line_to(left + plot_w, top + plot_h);
        context.close_path();
        let _ = context.set_source(&fill);
        let _ = context.fill();

        rgb(context, s.color, 1.0);
        context.set_line_width(1.8);
        context.set_line_join(gtk::cairo::LineJoin::Round);
        for (index, value) in s.points.iter().enumerate() {
            let point = (start + slot * index as f64, y_of(*value));
            if index == 0 {
                context.move_to(point.0, point.1);
            } else {
                context.line_to(point.0, point.1);
            }
        }
        let _ = context.stroke();
    }
}

// ---------------------------------------------------------------------------
// Small dialogs
// ---------------------------------------------------------------------------

pub fn prompt_text(title: &str, initial: &str, on_ok: impl Fn(String) + 'static) {
    let window = gtk::Window::builder()
        .title(title)
        .modal(true)
        .resizable(false)
        .default_width(400)
        .build();
    if let Some(parent) = active_window() {
        window.set_transient_for(Some(&parent));
    }
    window.add_css_class("mylianpc");
    window.add_css_class("dialog-window");
    let root = GtkBox::new(Orientation::Vertical, 14);
    root.set_margin_top(20);
    root.set_margin_bottom(20);
    root.set_margin_start(20);
    root.set_margin_end(20);
    root.append(&label(title, "card-title"));
    let entry = Entry::new();
    entry.set_text(initial);
    entry.set_activates_default(true);
    root.append(&field("Name", &entry));
    let buttons = GtkBox::new(Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    let cancel = secondary_button("Cancel");
    let ok = primary_button("Save");
    buttons.append(&cancel);
    buttons.append(&ok);
    root.append(&buttons);
    window.set_child(Some(&root));
    window.set_default_widget(Some(&ok));

    let window_for_cancel = window.clone();
    cancel.connect_clicked(move |_| window_for_cancel.close());
    let window_for_ok = window.clone();
    let entry_for_ok = entry.clone();
    let on_ok = Rc::new(on_ok);
    let submit = {
        let on_ok = Rc::clone(&on_ok);
        move || {
            let text = entry_for_ok.text().to_string();
            if text.trim().is_empty() {
                entry_for_ok.add_css_class("invalid");
                return;
            }
            window_for_ok.close();
            on_ok(text);
        }
    };
    let submit = Rc::new(submit);
    {
        let submit = Rc::clone(&submit);
        ok.connect_clicked(move |_| submit());
    }
    {
        let submit = Rc::clone(&submit);
        entry.connect_activate(move |_| submit());
    }
    let key = gtk::EventControllerKey::new();
    {
        let window = window.clone();
        key.connect_key_pressed(move |_, keyval, _, _| {
            if keyval == gtk::gdk::Key::Escape {
                window.close();
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }
    window.add_controller(key);
    entry.grab_focus();
    entry.select_region(0, -1);
    window.present();
}

pub fn confirm(
    title: &str,
    detail: &str,
    action: &str,
    _destructive: bool,
    on_confirm: impl Fn() + 'static,
) {
    let dialog = gtk::AlertDialog::builder()
        .message(title)
        .detail(detail)
        .buttons(["Cancel", action])
        .cancel_button(0)
        .default_button(0)
        .build();
    let on_confirm = Rc::new(on_confirm);
    dialog.choose(
        active_window().as_ref(),
        None::<&gtk::gio::Cancellable>,
        move |result| {
            if let Ok(1) = result {
                on_confirm();
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nice_steps_are_round_numbers() {
        assert_eq!(nice_step(100.0), 50.0);
        assert_eq!(nice_step(40.0), 10.0);
        assert_eq!(nice_step(7.0), 2.0);
        assert_eq!(nice_step(3000.0), 1000.0);
    }

    #[test]
    fn curve_duty_matches_the_controller_shape() {
        let points = vec![
            CurvePoint { temperature_c: 30.0, duty_percent: 30 },
            CurvePoint { temperature_c: 50.0, duty_percent: 50 },
            CurvePoint { temperature_c: 85.0, duty_percent: 100 },
        ];
        assert_eq!(duty_at(&points, 20, 10.0), 30.0);
        assert_eq!(duty_at(&points, 40, 10.0), 40.0);
        assert_eq!(duty_at(&points, 20, 40.0), 40.0);
        assert_eq!(duty_at(&points, 20, 95.0), 100.0);
    }
}
