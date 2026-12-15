use super::{TrayRow, TrayValues, ANTIGRAVITY_ICON, CODEX_ICON, CODEX_TRAY};
use block2::RcBlock;
use objc2::{rc::Retained, runtime::Bool, AnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSAccessibility, NSBezierPath, NSCellImagePosition, NSFont, NSFontAttributeName,
    NSFontDescriptorSymbolicTraits, NSFontWeightMedium, NSFontWeightRegular, NSImage,
    NSImageScaling, NSStringDrawing, NSStringDrawingOptions, NSStringNSExtendedStringDrawing,
};
use objc2_foundation::{
    ns_string, NSAttributedString, NSData, NSDictionary, NSPoint, NSRect, NSSize, NSString,
};

const DOUBLE_FONT_SIZE: f64 = 9.0;

thread_local! {
    static ICONS: [Retained<NSImage>; 2] = [CODEX_ICON, ANTIGRAVITY_ICON].map(|bytes| {
        let icon = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(bytes))
            .expect("Bundled menu bar icon");
        icon.setSize(NSSize::new(16.0, 16.0));
        icon.setTemplate(true);
        icon
    });
}

// macOS 27 默认隐藏部分菜单图像，额度进度条需明确标记为可见。
pub(super) fn show_progress_icons(menu: &impl tauri::menu::ContextMenu) {
    // 主线程持有 Tauri 菜单，原生 NSMenu 在本次遍历期间有效。
    let native = unsafe { &*menu.inner_context().ns_menu().cast::<objc2_app_kit::NSMenu>() };
    for item in native.itemArray().iter() {
        if item.image().is_some() {
            // NSMenuItemImageVisibilityVisible
            unsafe { let _: () = objc2::msg_send![&*item, setPreferredImageVisibility: 1_isize]; }
        }
    }
}

pub(super) fn render(tray: &tauri::tray::TrayIcon, rows: Vec<TrayRow>, description: String) {
    let _ = tray.with_inner_tray_icon(move |tray| {
        let mtm = MainThreadMarker::new().expect("Tray updates run on the main thread");
        let Some(button) = tray.ns_status_item().and_then(|item| item.button(mtm)) else {
            return;
        };
        button.setImageScaling(NSImageScaling::ScaleNone);
        if let [row] = rows.as_slice() {
            let index = usize::from(row.service != CODEX_TRAY);
            ICONS.with(|icons| button.setImage(Some(&icons[index])));
            button.setImagePosition(NSCellImagePosition::ImageLeft);
            button.setImageHugsTitle(true);
            button.setAttributedTitle(&single_title(row));
        } else {
            button.setTitle(ns_string!(""));
            button.setImagePosition(NSCellImagePosition::ImageOnly);
            button.setImage(Some(&double_image(rows)));
        }
        button.setAccessibilityLabel(Some(ns_string!("Codex Quota")));
        button.setAccessibilityValueDescription(Some(&NSString::from_str(&description)));
        // 清空提示时，tray-icon 仍会按按钮的新尺寸同步鼠标事件区域。
        let _ = tray.set_tooltip(None::<&str>);
    });
}

fn single_title(row: &TrayRow) -> Retained<NSAttributedString> {
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(
        NSFont::menuBarFontOfSize(0.0).pointSize(),
        unsafe { NSFontWeightRegular },
    );
    let attrs = NSDictionary::<NSString>::from_slices(&[unsafe { NSFontAttributeName }], &[&font]);
    let mut text = match &row.values {
        TrayValues::Columns([left, right]) => format!("{left} {right}"),
        TrayValues::Single(value) => value.clone(),
    };
    if row.stale {
        text.push_str(" !");
    }
    unsafe {
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &NSString::from_str(&text),
            Some(&attrs),
        )
    }
}

fn double_image(rows: Vec<TrayRow>) -> Retained<NSImage> {
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(DOUBLE_FONT_SIZE, unsafe {
        NSFontWeightMedium
    });
    let condensed = font
        .fontDescriptor()
        .fontDescriptorWithSymbolicTraits(NSFontDescriptorSymbolicTraits::TraitCondensed);
    let font = NSFont::fontWithDescriptor_size(&condensed, DOUBLE_FONT_SIZE).unwrap_or(font);
    let attrs = NSDictionary::<NSString>::from_slices(&[unsafe { NSFontAttributeName }], &[&font]);
    let column = unsafe { ns_string!("100%").sizeWithAttributes(Some(&attrs)) }
        .width
        .ceil();
    let two_digit_width = unsafe { ns_string!("00%").sizeWithAttributes(Some(&attrs)) }.width;
    let dash_size = unsafe {
        ns_string!("—").boundingRectWithSize_options_attributes_context(
            NSSize::ZERO,
            NSStringDrawingOptions::UsesDeviceMetrics,
            Some(&attrs),
            None,
        )
    }
    .size;
    let first = 11.0 + column;
    let second = first + 2.0 + column;
    let size = NSSize::new(second + 4.0, 20.0);
    let icons = ICONS.with(Clone::clone);
    // NSImage 使用未翻转坐标。以大写字高对齐数字与图标，排除字体下行留白。
    let offset = font.descender() - font.capHeight() / 2.0;
    let draw = RcBlock::new(move |_: NSRect| {
        for (i, row) in rows.iter().enumerate() {
            let center = if i == 0 { 15.0 } else { 5.0 };
            icons[i].drawInRect(NSRect::new(
                NSPoint::new(0.0, center - 4.5),
                NSSize::new(9.0, 9.0),
            ));
            let draw_text = |value: &str, edge: f64, centered: bool| {
                let text = NSString::from_str(value);
                let width = unsafe { text.sizeWithAttributes(Some(&attrs)) }.width;
                let x = edge - if centered { width / 2.0 } else { width };
                let point = NSPoint::new(x, (center + offset).round());
                unsafe { text.drawAtPoint_withAttributes(point, Some(&attrs)) };
            };
            match &row.values {
                TrayValues::Columns([left, right]) => {
                    for (value, edge) in [(left, first), (right, second)] {
                        if value == "—" {
                            // 横线居中于两位数百分比的位置，避免字体基线把它压低。
                            let x = edge - (two_digit_width + dash_size.width) / 2.0;
                            let y = center - dash_size.height / 2.0;
                            NSBezierPath::fillRect(NSRect::new(NSPoint::new(x, y), dash_size));
                        } else {
                            draw_text(value, edge, false);
                        }
                    }
                }
                TrayValues::Single(value) => draw_text(value, (11.0 + second) / 2.0, true),
            }
            if row.stale {
                draw_text("!", size.width, false);
            }
        }
        Bool::YES
    });
    // 直接交给 AppKit 按屏幕倍率绘制，以免普通托盘图被缩到 18 pt。
    let image = NSImage::imageWithSize_flipped_drawingHandler(size, false, &draw);
    image.setTemplate(true);
    image
}
