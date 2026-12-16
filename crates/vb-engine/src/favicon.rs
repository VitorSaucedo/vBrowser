//! Site icons (favicons), made small enough to keep one per tab.
//!
//! Servo hands over the decoded icon in one of several pixel formats, with
//! premultiplied alpha, and at whatever size the site serves (vector icons
//! come at 250×250). The icon is converted to RGBA and shrunk to at most
//! [`Favicon::MAX_SIDE`] pixels a side, a few KiB per tab.

use servo::{Image, PixelFormat};

/// A site's icon: premultiplied RGBA pixels, row by row.
#[derive(Clone, PartialEq, Eq)]
pub struct Favicon {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl std::fmt::Debug for Favicon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Favicon({}×{})", self.width, self.height)
    }
}

impl Favicon {
    /// Longest side kept: enough for a 16-point icon on a 2× screen.
    pub const MAX_SIDE: u32 = 32;

    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The pixels: four bytes each (red, green, blue, alpha), alpha
    /// premultiplied.
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// Converts and shrinks Servo's image; `None` when its size and data do
    /// not agree.
    pub(crate) fn from_servo(image: &Image) -> Option<Self> {
        let rgba = to_rgba(image.format, image.data(), image.width, image.height)?;
        Some(shrink(rgba, image.width, image.height, Self::MAX_SIDE))
    }
}

/// `data` as RGBA, or `None` when it is not `width` × `height` pixels.
fn to_rgba(format: PixelFormat, data: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let pixels = usize::try_from(width).ok()? * usize::try_from(height).ok()?;
    if pixels == 0 {
        return None;
    }
    let size = match format {
        PixelFormat::K8 => 1,
        PixelFormat::KA8 => 2,
        PixelFormat::RGB8 => 3,
        PixelFormat::RGBA8 | PixelFormat::BGRA8 => 4,
    };
    let data = data.get(..pixels.checked_mul(size)?)?;
    let rgba = data
        .chunks_exact(size)
        .flat_map(|pixel| match format {
            PixelFormat::K8 => [pixel[0], pixel[0], pixel[0], u8::MAX],
            PixelFormat::KA8 => [pixel[0], pixel[0], pixel[0], pixel[1]],
            PixelFormat::RGB8 => [pixel[0], pixel[1], pixel[2], u8::MAX],
            PixelFormat::RGBA8 => [pixel[0], pixel[1], pixel[2], pixel[3]],
            PixelFormat::BGRA8 => [pixel[2], pixel[1], pixel[0], pixel[3]],
        })
        .collect();
    Some(rgba)
}

/// Shrinks `rgba` so neither side passes `max`, keeping the aspect ratio.
/// Each new pixel averages the block of old ones it covers, which is right
/// for premultiplied alpha. Smaller icons are kept as they are.
fn shrink(rgba: Vec<u8>, width: u32, height: u32, max: u32) -> Favicon {
    let longest = width.max(height);
    if longest <= max {
        return Favicon {
            width,
            height,
            rgba,
        };
    }
    let scaled = |side: u32| (u64::from(side) * u64::from(max) / u64::from(longest)).max(1);
    // Both are at most `max`, so they fit in a u32.
    let (new_width, new_height) = (scaled(width) as u32, scaled(height) as u32);
    let source = |x: u32, y: u32| (y as usize * width as usize + x as usize) * 4;
    let mut out = Vec::with_capacity(new_width as usize * new_height as usize * 4);
    for row in 0..new_height {
        let (top, bottom) = span(row, new_height, height);
        for column in 0..new_width {
            let (left, right) = span(column, new_width, width);
            let mut sums = [0u32; 4];
            for y in top..bottom {
                for x in left..right {
                    let start = source(x, y);
                    for (sum, value) in sums.iter_mut().zip(&rgba[start..start + 4]) {
                        *sum += u32::from(*value);
                    }
                }
            }
            let count = (bottom - top) * (right - left);
            // An average of bytes is a byte.
            out.extend(sums.map(|sum| ((sum + count / 2) / count) as u8));
        }
    }
    Favicon {
        width: new_width,
        height: new_height,
        rgba: out,
    }
}

/// The source pixels `index` (out of `new` pixels) covers, out of `old`:
/// never empty.
fn span(index: u32, new: u32, old: u32) -> (u32, u32) {
    let start = (u64::from(index) * u64::from(old) / u64::from(new)) as u32;
    let end = (u64::from(index + 1) * u64::from(old) / u64::from(new)) as u32;
    (start, end.max(start + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_become_rgba() {
        assert_eq!(
            to_rgba(PixelFormat::BGRA8, &[1, 2, 3, 4], 1, 1),
            Some(vec![3, 2, 1, 4])
        );
        assert_eq!(
            to_rgba(PixelFormat::RGB8, &[1, 2, 3], 1, 1),
            Some(vec![1, 2, 3, 255])
        );
        assert_eq!(
            to_rgba(PixelFormat::KA8, &[9, 7], 1, 1),
            Some(vec![9, 9, 9, 7])
        );
        assert_eq!(
            to_rgba(PixelFormat::K8, &[5], 1, 1),
            Some(vec![5, 5, 5, 255])
        );
    }

    #[test]
    fn data_that_does_not_match_the_size_is_refused() {
        assert_eq!(to_rgba(PixelFormat::RGBA8, &[0; 7], 1, 2), None);
        assert_eq!(to_rgba(PixelFormat::RGBA8, &[], 0, 0), None);
    }

    #[test]
    fn small_icons_are_kept() {
        let icon = shrink(vec![7; 16 * 16 * 4], 16, 16, 32);
        assert_eq!((icon.width(), icon.height()), (16, 16));
        assert_eq!(icon.rgba().len(), 16 * 16 * 4);
    }

    #[test]
    fn large_icons_shrink_keeping_their_shape() {
        let icon = shrink(vec![0; 250 * 125 * 4], 250, 125, 32);
        assert_eq!((icon.width(), icon.height()), (32, 16));
        assert_eq!(icon.rgba().len(), 32 * 16 * 4);
    }

    #[test]
    fn shrinking_averages_each_block() {
        // A 2×2 icon: two white opaque pixels and two transparent ones.
        let rgba = vec![
            255, 255, 255, 255, 0, 0, 0, 0, //
            255, 255, 255, 255, 0, 0, 0, 0,
        ];
        let icon = shrink(rgba, 2, 2, 1);
        assert_eq!(icon.rgba(), &[128, 128, 128, 128]);
    }
}
