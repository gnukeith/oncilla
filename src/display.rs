//! Minimal RFB 3.8 for QEMU's private Unix socket. No network listener, clipboard or file transfer.
use super::*;
use anyhow::{Context as _, Result, bail, ensure};
use async_channel::{Receiver, Sender};
use std::{
    io::{ErrorKind, Read, Write},
    os::unix::{
        fs::{FileTypeExt, MetadataExt},
        net::UnixStream,
    },
    path::PathBuf,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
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
// A per-read timeout alone restarts on every partial message.
struct Message<'a> {
    socket: &'a UnixStream,
    deadline: Instant,
}
impl Read for Message<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(ErrorKind::TimedOut.into());
        }
        if left < Duration::from_secs(1) {
            self.socket.set_read_timeout(Some(left))?;
        }
        self.socket.read(buf)
    }
}
fn connect(
    path: PathBuf,
    events: Receiver<Packet>,
    frames: &Sender<Result<Frame>>,
    socket: &OnceLock<UnixStream>,
) -> Result<()> {
    let meta = path.symlink_metadata()?;
    ensure!(
        path.is_absolute()
            && meta.file_type().is_socket()
            && meta.uid() == rustix::process::geteuid().as_raw()
            && meta.mode() & 0o077 == 0,
        "Use a private, owner-only VNC socket."
    );
    let mut io = UnixStream::connect(path)?;
    // Verify the connected endpoint too, in case the path changed after stat.
    ensure!(
        rustix::net::sockopt::socket_peercred(&io)?.uid == rustix::process::geteuid(),
        "Unexpected display owner"
    );
    let _ = socket.set(io.try_clone()?);
    if events.is_closed() {
        return Ok(());
    }
    io.set_write_timeout(Some(Duration::from_secs(4)))?;
    io.set_read_timeout(Some(Duration::from_secs(1)))?;
    let mut handshake = Message {
        socket: &io,
        deadline: Instant::now() + Duration::from_secs(4),
    };
    let version = read::<12>(&mut handshake)?;
    ensure!(&version == b"RFB 003.008\n", "Expected QEMU VNC 3.8");
    (&io).write_all(&version)?;
    ensure!(
        read::<2>(&mut handshake)? == [1, 1],
        "Use a dedicated private Unix display socket"
    );
    (&io).write_all(&[1])?;
    ensure!(read::<4>(&mut handshake)? == [0; 4], "Display unavailable");
    (&io).write_all(&[1])?;
    let header = read::<20>(&mut handshake)?;
    skip(&mut handshake)?;
    let (width, height) = (word(&header), word(&header[2..]));
    let screen = frame::Size::new(width, height).context("Unsupported desktop size")?;
    io.write_all(&[
        0, 0, 0, 0, 32, 24, 0, 1, 0, 255, 0, 255, 0, 255, 16, 8, 0, 0, 0, 0,
    ])?;
    io.write_all(&[2, 0, 0, 1, 0, 0, 0, 0])?;
    let mut pixels = vec![0; screen.bytes()];
    let mut request = [3, 0, 0, 0, 0, 0, header[0], header[1], header[2], header[3]];
    io.write_all(&request)?;
    request[1] = 1;
    let mut notices = 0;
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
        io.set_read_timeout(Some(Duration::from_secs(1)))?;
        let mut message = Message {
            socket: &io,
            deadline: Instant::now() + Duration::from_secs(4),
        };
        if tag[0] == 0 {
            notices = 0;
        } else {
            notices += 1;
            ensure!(notices <= 32, "Too many display notifications");
        }
        match tag[0] {
            0 => {
                let count = word(&read::<3>(&mut message)?[1..]);
                ensure!(count <= 8192, "Too many display regions");
                let mut budget = width * height * 2; // Permit two frames of overdraw.
                for _ in 0..count {
                    let r = read::<12>(&mut message)?;
                    ensure!(r[8..] == [0; 4], "Unexpected display encoding");
                    let rect = [word(&r), word(&r[2..]), word(&r[4..]), word(&r[6..])];
                    let region = screen
                        .region(rect, &mut budget)
                        .context("Invalid display region")?;
                    for row in pixels
                        .chunks_exact_mut(screen.stride)
                        .skip(region.first)
                        .take(region.rows)
                    {
                        let line = &mut row[region.bytes.clone()];
                        message.read_exact(line)?;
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
                read::<3>(&mut message)?;
                skip(&mut message)?;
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
    socket: Arc<OnceLock<UnixStream>>,
    focus: FocusHandle,
    pub expanded: bool,
    pub manual: bool,
}
impl Screen {
    pub fn close(self, w: &mut Window) {
        self.events.close();
        if let Some(stream) = self.socket.get() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
        if let Some(frame) = self.frame {
            let _ = w.drop_image(frame);
        }
    }
    pub fn start(cx: &mut Context<Oncilla>) -> Option<Self> {
        let path = std::env::var_os("ONCILLA_VM_DISPLAY")?;
        let (events, rx) = async_channel::bounded(128);
        let (tx, frames) = async_channel::bounded(1);
        let socket = Arc::new(OnceLock::new());
        let worker_socket = socket.clone();
        std::thread::spawn(move || {
            if let Err(err) = connect(path.into(), rx, &tx, &worker_socket) {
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
            socket,
            focus,
            expanded: false,
            manual: false,
        })
    }
    pub fn preview(&self, cx: &mut Context<Oncilla>) -> Div {
        if let Some(e) = &self.error {
            return div().text_color(rgb(palette().soft)).child(e.clone());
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
                .border_color(rgb(palette().line))
                .rounded_lg()
                .hover(|d| d.border_color(rgb(palette().accent)))
                .child(
                    img(img_data.clone())
                        .w_full()
                        .h(px(169.))
                        .bg(rgb(0))
                        .object_fit(ObjectFit::Contain),
                )
                .child(
                    row()
                        .bg(rgb(palette().tile))
                        .px_3()
                        .py_2()
                        .gap_2()
                        .text_size(px(13.))
                        .child(div().size(px(7.)).rounded_full().bg(rgb(palette().accent)))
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
            .text_color(rgb(palette().text))
            .text_size(px(14.))
            .child(
                row()
                    .h(px(64.))
                    .flex_shrink_0()
                    .px_5()
                    .gap_3()
                    .bg(rgb(palette().side))
                    .child(icon(I::Monitor, 19.).text_color(rgb(palette().accent)))
                    .child("Computer")
                    .child(section(if self.manual {
                        "You have control · bot paused"
                    } else {
                        "Live · view only"
                    }))
                    .child(fill())
                    .child(
                        button("control")
                            .bg(rgb(palette().accent))
                            .text_color(rgb(palette().side))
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

#[cfg(test)]
mod tests {
    use super::{connect, read};
    use std::{
        io::Write,
        os::unix::{fs::PermissionsExt, net::UnixListener},
    };

    #[test]
    fn expired_display_message_does_not_restart_on_partial_data() {
        let (socket, mut peer) = std::os::unix::net::UnixStream::pair().unwrap();
        peer.write_all(&[1]).unwrap();
        let mut expired = super::Message {
            socket: &socket,
            deadline: std::time::Instant::now(),
        };
        assert!(read::<1>(&mut expired).is_err());
    }
    #[test]
    fn private_display_accepts_a_frame_then_rejects_an_invalid_region() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("screen.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let (_events, rx) = async_channel::bounded(1);
        let (tx, frames) = async_channel::bounded(1);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o666)).unwrap();
        assert!(connect(path.clone(), rx.clone(), &tx, &Default::default()).is_err());
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let server = std::thread::spawn(move || {
            let (mut peer, _) = listener.accept().unwrap();
            peer.write_all(b"RFB 003.008\n").unwrap();
            assert_eq!(&read::<12>(&mut peer).unwrap(), b"RFB 003.008\n");
            peer.write_all(&[1, 1]).unwrap();
            assert_eq!(read::<1>(&mut peer).unwrap(), [1]);
            peer.write_all(&[0; 4]).unwrap();
            assert_eq!(read::<1>(&mut peer).unwrap(), [1]);
            let mut init = [0; 24];
            init[..4].copy_from_slice(&[0, 2, 0, 2]);
            peer.write_all(&init).unwrap();
            read::<38>(&mut peer).unwrap();
            // Last pixel of a 2x2 display, then a rectangle beyond the right edge.
            let mut update = [0, 0, 0, 1, 0, 1, 0, 1, 0, 1, 0, 1, 0, 0, 0, 0];
            peer.write_all(&update).unwrap();
            peer.write_all(&[12, 34, 56, 0]).unwrap();
            read::<10>(&mut peer).unwrap();
            update[9] = 2;
            peer.write_all(&update).unwrap();
        });
        let error = connect(path, rx, &tx, &Default::default()).unwrap_err();
        server.join().unwrap();
        assert_eq!(error.to_string(), "Invalid display region");
        assert!(frames.try_recv().unwrap().is_ok());
    }
}
