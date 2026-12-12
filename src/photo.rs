use super::*;
use anyhow::{Result, ensure};
use image::{ImageDecoder, ImageReader, Limits, imageops::FilterType};
use std::{
    io::{Cursor, Read},
    path::Path,
    sync::Arc,
};
pub type Photo = Arc<Image>;

pub(crate) fn thumbnail(input: &[u8]) -> Result<Photo> {
    let mut reader = ImageReader::new(Cursor::new(input)).with_guessed_format()?;
    ensure!(
        matches!(
            reader.format(),
            Some(image::ImageFormat::Jpeg | image::ImageFormat::Png | image::ImageFormat::WebP)
        ),
        "Choose a PNG, JPEG or WebP image."
    );
    let mut limits = Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 << 20);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let orientation = decoder.orientation()?;
    let (w, h) = decoder.dimensions();
    ensure!(
        w > 0 && h > 0 && u64::from(w) * u64::from(h) <= 24_000_000,
        "Choose an image of up to 24 megapixels."
    );
    let mut source = image::DynamicImage::from_decoder(decoder)?;
    source.apply_orientation(orientation);
    let side = w.min(h);
    let square = source.crop_imm(
        (source.width() - side) / 2,
        (source.height() - side) / 2,
        side,
        side,
    );
    let mut output = Cursor::new(Vec::new());
    square
        .resize_exact(160, 160, FilterType::Triangle)
        .to_rgba8()
        .write_to(&mut output, image::ImageFormat::Png)?;
    Ok(Arc::new(Image::from_bytes(
        ImageFormat::Png,
        output.into_inner(),
    )))
}

fn load(path: &Path) -> Result<Photo> {
    use rustix::fs::{Mode, OFlags, open};
    let file = std::fs::File::from(open(
        path,
        OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC | OFlags::NOFOLLOW,
        Mode::empty(),
    )?);
    ensure!(file.metadata()?.is_file(), "Choose a regular image file.");
    let mut data = Vec::new();
    file.take((8 << 20) + 1).read_to_end(&mut data)?;
    ensure!(data.len() <= 8 << 20, "Choose an image smaller than 8 MiB.");
    thumbnail(&data)
}

impl Oncilla {
    pub(super) fn choose_photo(&mut self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose bot picture".into()),
        });
        let editor = self.prompt.clone();
        cx.spawn(async move |view, cx| {
            let result = match picker.await {
                Ok(Ok(Some(paths))) if paths.len() == 1 => {
                    cx.background_spawn(async move { load(&paths[0]) }).await
                }
                Ok(Err(e)) => Err(e),
                _ => return,
            };
            let _ = view.update(cx, |s, cx| {
                if s.prompt != editor || !matches!(s.panel, Some(Panel::Profile | Panel::Create)) {
                    return;
                }
                match result {
                    Ok(photo) => {
                        s.edit.photo = Some(photo);
                        s.alert = None
                    }
                    Err(e) => s.alert = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn picture_controls(&self, cx: &mut Context<Self>) -> Div {
        col()
            .gap_2()
            .child(
                row()
                    .gap_2()
                    .child(self.edit.avatar(40.))
                    .child(
                        button("upload")
                            .bg(rgb(TILE))
                            .child(icon(I::Upload, 15.))
                            .child(if self.edit.photo.is_some() {
                                "Change picture"
                            } else {
                                "Upload picture"
                            })
                            .on_click(cx.listener(|s, _, _, cx| s.choose_photo(cx))),
                    )
                    .when(self.edit.photo.is_some(), |d| {
                        d.child(button("remove-photo").child("Remove").on_click(cx.listener(
                            |s, _, _, cx| {
                                s.edit.photo = None;
                                cx.notify()
                            },
                        )))
                    }),
            )
            .child(row().gap_2().children((0..5u32).map(|avatar| {
                button(("avatar", avatar as usize))
                    .size(px(36.))
                    .px_0()
                    .rounded_full()
                    .when(
                        self.edit.photo.is_none() && self.edit.avatar == avatar,
                        |d| d.border_1().border_color(rgb(TEXT)),
                    )
                    .child(Bot::preset(avatar, 26.))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.edit.avatar = avatar;
                        s.edit.photo = None;
                        cx.notify()
                    }))
            })))
    }
}
#[cfg(test)]
mod tests {
    use super::{Cursor, Result, thumbnail};
    #[test]
    fn raster_only_and_metadata_free() -> Result<()> {
        assert!(thumbnail(b"<svg/>").is_err());
        let mut png = Cursor::new(Vec::new());
        image::RgbaImage::new(200, 100).write_to(&mut png, image::ImageFormat::Png)?;
        let image = thumbnail(png.get_ref())?;
        assert_eq!(image::load_from_memory(&image.bytes)?.width(), 160);
        Ok(())
    }
}
