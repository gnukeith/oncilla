use super::*;
use anyhow::{Result, ensure};
use image::{ImageDecoder, ImageReader, Limits, imageops::FilterType};
use std::{
    io::{Cursor, Read},
    path::Path,
    sync::Arc,
};
pub type Photo = Arc<Image>;

pub fn decode(input: &[u8], budget: u64) -> Result<image::DynamicImage> {
    ensure!(
        input.len() <= 8 << 20,
        "Choose an image smaller than 8 MiB."
    );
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
    limits.max_alloc = Some(budget);
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder()?;
    // Match ImageReader::decode while retaining orientation metadata.
    limits.reserve(decoder.total_bytes())?;
    decoder.set_limits(limits)?;
    let orientation = decoder.orientation()?;
    let (w, h) = decoder.dimensions();
    ensure!(
        w > 0 && h > 0 && u64::from(w) * u64::from(h) <= 24_000_000,
        "Choose an image of up to 24 megapixels."
    );
    let mut source = image::DynamicImage::from_decoder(decoder)?;
    source.apply_orientation(orientation);
    Ok(source)
}
pub(crate) fn thumbnail(input: &[u8]) -> Result<Photo> {
    let source = decode(input, 96 << 20)?;
    let side = source.width().min(source.height());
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

fn read(path: &Path) -> Result<Vec<u8>> {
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
    Ok(data)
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
                    cx.background_spawn(
                        async move { read(&paths[0]).and_then(|data| thumbnail(&data)) },
                    )
                    .await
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
                            .bg(rgb(palette().tile))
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
                        |d| d.border_1().border_color(rgb(palette().text)),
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
        assert!(super::decode(png.get_ref(), 200 * 100 * 4 - 1).is_err());
        let image = thumbnail(png.get_ref())?;
        assert_eq!(image::load_from_memory(&image.bytes)?.width(), 160);
        Ok(())
    }
}

#[derive(Clone)]
pub struct Attachment {
    pub preview: Photo,
    pub bytes: Arc<Vec<u8>>,
    size: String,
}
impl Attachment {
    fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let image = decode(bytes, 96 << 20)?;
        let scaled = if image.width().max(image.height()) > 1600 {
            image.resize(1600, 1600, FilterType::Triangle)
        } else {
            image
        };
        let mut bytes = Cursor::new(Vec::new());
        scaled.write_to(&mut bytes, image::ImageFormat::Png)?;
        let mut thumb = Cursor::new(Vec::new());
        scaled
            .thumbnail(320, 240)
            .write_to(&mut thumb, image::ImageFormat::Png)?;
        Ok(Self {
            preview: Arc::new(Image::from_bytes(ImageFormat::Png, thumb.into_inner())),
            bytes: Arc::new(bytes.into_inner()),
            size: format!("{} × {}", scaled.width(), scaled.height()),
        })
    }
}
impl Oncilla {
    pub fn attach(&mut self, item: Option<ClipboardEntry>, cx: &mut Context<Self>) {
        if self.decoding {
            return;
        }
        let picker = item.is_none().then(|| {
            cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: Some("Choose image".into()),
            })
        });
        let version = self.attachment_id;
        self.decoding = true;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = async {
                let input = match picker {
                    Some(p) => match p.await? {
                        Ok(Some(paths)) => {
                            ClipboardEntry::ExternalPaths(ExternalPaths(paths.into()))
                        }
                        Ok(None) => return Ok(None),
                        Err(e) => return Err(e),
                    },
                    None => item.unwrap(),
                };
                cx.background_spawn(async move {
                    match input {
                        ClipboardEntry::Image(im) => Attachment::from_bytes(&im.bytes),
                        ClipboardEntry::ExternalPaths(paths) if paths.paths().len() == 1 => {
                            Attachment::from_bytes(&read(&paths.paths()[0])?)
                        }
                        _ => anyhow::bail!("Choose one PNG, JPEG or WebP image."),
                    }
                })
                .await
                .map(Some)
            }
            .await;
            let _ = view.update(cx, |s, cx| {
                if version != s.attachment_id {
                    return;
                }
                s.decoding = false;
                match result {
                    Ok(Some(data)) => {
                        s.attachment = Some(data);
                        s.alert = None
                    }
                    Ok(None) => (),
                    Err(e) => s.alert = Some(e.to_string()),
                }
                cx.notify()
            });
        })
        .detach()
    }
    pub fn remove_attachment(&mut self) {
        self.attachment = None;
        self.decoding = false;
        self.attachment_id += 1;
    }
    pub fn preview(&self, image: &Attachment, cx: &mut Context<Self>) -> Div {
        row()
            .gap_3()
            .p_1()
            .child(
                img(image.preview.clone())
                    .w(px(90.))
                    .h(px(68.))
                    .object_fit(ObjectFit::Contain)
                    .bg(rgb(palette().side))
                    .rounded_lg(),
            )
            .child(
                col()
                    .gap_1()
                    .child(format!("Image · {}", image.size))
                    .child(section(if self.bot().hosted {
                        "Shared with hosted model on send"
                    } else {
                        "Local model only"
                    })),
            )
            .child(fill())
            .child(
                button("detach")
                    .px_2()
                    .child(icon(I::X, 16.))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.remove_attachment();
                        cx.notify()
                    })),
            )
    }
}
