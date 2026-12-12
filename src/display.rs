//! Minimal RFB 3.8 for QEMU's private Unix socket. No network listener, clipboard or file transfer.
use super::*;
use anyhow::{Result, bail, ensure};
use async_channel::{Receiver, Sender};
use std::{
    io::{ErrorKind, Read, Write},
    os::unix::{
        fs::{FileTypeExt, MetadataExt},
        net::UnixStream,
    },
    path::PathBuf,
    sync::Arc,
    time::Duration,
};
type Frame = Arc<RenderImage>;
type Packet = Vec<u8>;

fn read<const N: usize>(io: &mut impl Read) -> Result<[u8; N]> {
    let mut data = [0; N];
    io.read_exact(&mut data)?;
    Ok(data)
}
fn word(data: &[u8]) -> usize {
    u16::from_be_bytes([data[0], data[1]]) as usize
}
fn skip(io: &mut impl Read) -> Result<()> {
    let n = u32::from_be_bytes(read(io)?) as u64;
    ensure!(
        n <= 65536 && std::io::copy(&mut io.take(n), &mut std::io::sink())? == n,
        "Invalid display metadata"
    );
    Ok(())
}
fn connect(path: PathBuf, events: Receiver<Packet>, frames: &Sender<Result<Frame>>) -> Result<()> {
    let meta = path.symlink_metadata()?;
    ensure!(
        path.is_absolute()
            && meta.file_type().is_socket()
            && meta.uid() == rustix::process::geteuid().as_raw()
            && meta.mode() & 0o077 == 0,
        "Use a private, owner-only VNC socket."
    );
    let mut io = UnixStream::connect(path)?;
    let timeout = Some(Duration::from_secs(4));
    io.set_read_timeout(timeout)?;
    io.set_write_timeout(timeout)?;
    let version = read::<12>(&mut io)?;
    ensure!(&version == b"RFB 003.008\n", "Expected QEMU VNC 3.8");
    io.write_all(&version)?;
    ensure!(
        read::<2>(&mut io)? == [1, 1],
        "Use a dedicated private Unix display socket"
    );
    io.write_all(&[1])?;
    ensure!(read::<4>(&mut io)? == [0; 4], "Display unavailable");
    io.write_all(&[1])?;
    let header = read::<20>(&mut io)?;
    skip(&mut io)?;
    let (width, height) = (word(&header), word(&header[2..]));
    ensure!(
        width > 0 && height > 0 && width <= 4096 && height <= 2160,
        "Unsupported desktop size"
    );
    io.write_all(&[
        0, 0, 0, 0, 32, 24, 0, 1, 0, 255, 0, 255, 0, 255, 16, 8, 0, 0, 0, 0,
    ])?;
    io.write_all(&[2, 0, 0, 1, 0, 0, 0, 0])?;
    let mut pixels = vec![0; width * height * 4];
    let mut request = [3, 0, 0, 0, 0, 0, header[0], header[1], header[2], header[3]];
    io.write_all(&request)?;
    request[1] = 1;
    while !events.is_closed() {
        while let Ok(bytes) = events.try_recv() {
            io.write_all(&bytes)?;
        }
        io.set_read_timeout(Some(Duration::from_millis(18)))?;
        let mut tag = [0];
        if let Err(e) = io.read_exact(&mut tag) {
            if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) {
                continue;
            }
            return Err(e.into());
        }
        io.set_read_timeout(timeout)?;
        match tag[0] {
            0 => {
                let count = word(&read::<3>(&mut io)?[1..]);
                ensure!(count <= 8192, "Too many display regions");
                let mut budget = width * height * 2;
                for _ in 0..count {
                    let r = read::<12>(&mut io)?;
                    let (x, y, w, h) = (word(&r), word(&r[2..]), word(&r[4..]), word(&r[6..]));
                    ensure!(
                        r[8..] == [0; 4] && x + w <= width && y + h <= height && w * h <= budget,
                        "Invalid display region"
                    );
                    budget -= w * h;
                    for row in y..y + h {
                        let pos = (row * width + x) * 4;
                        let line = &mut pixels[pos..pos + w * 4];
                        io.read_exact(line)?;
                        for pixel in line.as_chunks_mut::<4>().0 {
                            pixel[3] = 255
                        }
                    }
                }
                if count > 0 {
                    let buf =
                        image::RgbaImage::from_raw(width as u32, height as u32, pixels.clone())
                            .unwrap();
                    if frames
                        .send_blocking(Ok(Arc::new(RenderImage::new([image::Frame::new(buf)]))))
                        .is_err()
                    {
                        return Ok(());
                    }
                }
                std::thread::sleep(Duration::from_millis(35));
                io.write_all(&request)?;
            }
            2 => (),
            3 => {
                read::<3>(&mut io)?;
                skip(&mut io)?;
            }
            _ => bail!("Unexpected display message"),
        }
    }
    Ok(())
}
fn key(k: &Keystroke) -> Packet {
    let sym = match k.key.as_str() {
        "enter" => 0xff0d,
        "backspace" => 0xff08,
        "delete" => 0xffff,
        "tab" => 0xff09,
        "space" => 32,
        "escape" => 0xff1b,
        "left" => 0xff51,
        "up" => 0xff52,
        "right" => 0xff53,
        "down" => 0xff54,
        "home" => 0xff50,
        "end" => 0xff57,
        "pageup" => 0xff55,
        "pagedown" => 0xff56,
        s if s.len() == 1 => s.as_bytes()[0] as u32,
        _ => return vec![],
    };
    let m = k.modifiers;
    let mods = [
        (m.control, 0xffe3),
        (m.shift, 0xffe1),
        (m.alt, 0xffe9),
        (m.platform, 0xffeb),
    ];
    let mut bytes = Vec::new();
    let mut push = |sym: u32, down: bool| {
        bytes.extend([4, down as u8, 0, 0]);
        bytes.extend(sym.to_be_bytes())
    };
    for (on, s) in mods {
        if on {
            push(s, true)
        }
    }
    push(sym, true);
    push(sym, false);
    for (on, s) in mods.into_iter().rev() {
        if on {
            push(s, false)
        }
    }
    bytes
}

pub(super) struct Screen {
    frame: Option<Frame>,
    error: Option<String>,
    events: Sender<Packet>,
    focus: FocusHandle,
    pub expanded: bool,
    pub manual: bool,
}
impl Screen {
    pub fn close(self, w: &mut Window) {
        if let Some(frame) = self.frame {
            let _ = w.drop_image(frame);
        }
    }
    pub fn start(cx: &mut Context<Oncilla>) -> Option<Self> {
        let path = std::env::var_os("ONCILLA_VM_DISPLAY")?;
        let (events, rx) = async_channel::bounded(128);
        let (tx, frames) = async_channel::bounded(1);
        std::thread::spawn(move || {
            if let Err(err) = connect(path.into(), rx, &tx) {
                let _ = tx.send_blocking(Err(err));
            }
        });
        let focus = cx.focus_handle();
        let token = focus.clone();
        cx.spawn(async move |view, cx| {
            while let Ok(item) = frames.recv().await {
                if !view
                    .update(cx, |s, cx| {
                        let Some(screen) = s.screen.as_mut().filter(|v| v.focus == token) else {
                            return false;
                        };
                        match item {
                            Ok(frame) => {
                                if let Some(old) = screen.frame.replace(frame) {
                                    cx.drop_image(old, None);
                                }
                            }
                            Err(e) => {
                                screen.error = Some(e.to_string());
                                screen.expanded = false;
                                screen.manual = false;
                            }
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false)
                {
                    break;
                }
            }
        })
        .detach();
        Some(Self {
            frame: None,
            error: None,
            events,
            focus,
            expanded: false,
            manual: false,
        })
    }
    pub fn preview(&self, cx: &mut Context<Oncilla>) -> Div {
        if let Some(e) = &self.error {
            return div().text_color(rgb(SOFT)).child(e.clone());
        }
        let Some(img_data) = &self.frame else {
            return div().child("Connecting…");
        };
        col().child(
            col()
                .id("vm-preview")
                .cursor_pointer()
                .overflow_hidden()
                .border_1()
                .border_color(rgb(LINE))
                .rounded_lg()
                .hover(|d| d.border_color(rgb(MINT)))
                .child(
                    img(img_data.clone())
                        .w_full()
                        .h(px(169.))
                        .bg(rgb(0))
                        .object_fit(ObjectFit::Contain),
                )
                .child(
                    row()
                        .bg(rgb(TILE))
                        .px_3()
                        .py_2()
                        .gap_2()
                        .text_size(px(13.))
                        .child(div().size(px(7.)).rounded_full().bg(rgb(MINT)))
                        .child("Live display")
                        .child(fill())
                        .child("Expand")
                        .child(icon(I::Expand, 14.)),
                )
                .on_click(cx.listener(|s, _, _, cx| {
                    if let Some(v) = &mut s.screen {
                        v.expanded = true;
                    }
                    cx.notify()
                })),
        )
    }
    pub fn desktop(&self, w: &Window, cx: &mut Context<Oncilla>) -> Div {
        let frame = self.frame.as_ref().unwrap();
        let size = frame.size(0);
        let (width, height) = (i32::from(size.width) as f32, i32::from(size.height) as f32);
        let viewport = w.viewport_size();
        let scale =
            (f32::from(viewport.width) / width).min((f32::from(viewport.height) - 64.) / height);
        let origin = point(
            (viewport.width - px(width * scale)) / 2.,
            (viewport.height + px(64.) - px(height * scale)) / 2.,
        );
        let tx = self.events.clone();
        let mouse = move |p: Point<Pixels>, mask: u8| {
            let mut packet = vec![5, mask];
            for (val, max) in [(p.x - origin.x, width), (p.y - origin.y, height)] {
                packet.extend(((f32::from(val) / scale).clamp(0., max - 1.) as u16).to_be_bytes())
            }
            let _ = tx.try_send(packet);
        };
        let mut surface = div()
            .id("desktop")
            .w(px(width * scale))
            .h(px(height * scale))
            .track_focus(&self.focus)
            .child(img(frame.clone()).size_full());
        if self.manual {
            let tx = self.events.clone();
            surface = surface.on_key_down(move |e, _, cx| {
                let _ = tx.try_send(key(&e.keystroke));
                cx.stop_propagation()
            });
            for (button, mask) in [
                (MouseButton::Left, 1),
                (MouseButton::Right, 4),
                (MouseButton::Middle, 2),
            ] {
                let (down, up, out) = (mouse.clone(), mouse.clone(), mouse.clone());
                surface = surface
                    .on_mouse_down(button, move |e, _, _| down(e.position, mask))
                    .on_mouse_up(button, move |e, _, _| up(e.position, 0))
                    .on_mouse_up_out(button, move |e, _, _| out(e.position, 0));
            }
            let wheel = mouse.clone();
            surface = surface
                .on_mouse_move(move |e, _, _| {
                    mouse(
                        e.position,
                        match e.pressed_button {
                            Some(MouseButton::Left) => 1,
                            Some(MouseButton::Right) => 4,
                            Some(MouseButton::Middle) => 2,
                            _ => 0,
                        },
                    )
                })
                .on_scroll(move |e, _, _| {
                    wheel(
                        e.position,
                        if e.delta.pixel_delta(px(16.)).y > px(0.) {
                            8
                        } else {
                            16
                        },
                    );
                    wheel(e.position, 0)
                });
        }
        col()
            .size_full()
            .bg(rgb(0x08090a))
            .text_color(rgb(TEXT))
            .text_size(px(14.))
            .child(
                row()
                    .h(px(64.))
                    .flex_shrink_0()
                    .px_5()
                    .gap_3()
                    .bg(rgb(SIDE))
                    .child(icon(I::Monitor, 19.).text_color(rgb(MINT)))
                    .child("Computer")
                    .child(section(if self.manual {
                        "You have control · bot paused"
                    } else {
                        "Live · view only"
                    }))
                    .child(fill())
                    .child(
                        button("control")
                            .bg(rgb(MINT))
                            .text_color(rgb(SIDE))
                            .child(if self.manual {
                                "Release control"
                            } else {
                                "Take control"
                            })
                            .on_click(cx.listener(|s, _, w, cx| {
                                if let Some(d) = s.screen.as_mut() {
                                    d.manual = !d.manual;
                                    d.focus.focus(w, cx);
                                    if d.manual {
                                        s.tools.take_control()
                                    }
                                }
                                cx.notify()
                            })),
                    )
                    .child(
                        button("collapse")
                            .child(icon(I::X, 18.))
                            .on_click(cx.listener(|s, _, _, cx| {
                                if let Some(d) = s.screen.as_mut() {
                                    d.expanded = false;
                                    d.manual = false;
                                }
                                cx.notify()
                            })),
                    ),
            )
            .child(row().flex_1().justify_center().child(surface))
    }
}
