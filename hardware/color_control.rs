//! Shared picker geometry for the host and isolated lighting modules.
//! Design units are scaled once when positioning the native button.
pub const COLOR_WIDTH: i32 = 140;
pub const COLOR_HEIGHT: i32 = 46;

pub const fn color_rect(x: i32, y: i32) -> [i32; 4] {
    [x, y, COLOR_WIDTH, COLOR_HEIGHT]
}

pub fn chip_layout(width: i32, height: i32, line: i32) -> ([i32; 4], i32) {
    let margin = (height / 12).clamp(3, 8);
    let caption_y = height - line - margin;
    let chip = [margin, margin, width - 2 * margin, (caption_y - margin - 2).max(1)];
    (chip, caption_y)
}
