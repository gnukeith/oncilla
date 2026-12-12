//! Search decoration comes exclusively from provider metadata, never model Markdown.
use super::*;
use anyhow::{Context as _, Result, ensure};
use serde_json::Value;
use std::{io::Cursor, sync::Arc, time::Duration};

#[derive(Clone, Debug)]
pub struct Card {
    pub title: String,
    pub url: String,
    pub image: Option<photo::Photo>,
}
impl Card {
    // Image and place cards always have a title. An empty title reserves a
    // source link in the existing ordered card storage, outside model Markdown.
    pub fn source(url: String) -> Self {
        Self {
            title: String::new(),
            url,
            image: None,
        }
    }
    pub fn is_source(&self) -> bool {
        self.title.is_empty() && self.image.is_none()
    }
}
pub fn sources(id: i64, cards: &[Card]) -> impl IntoElement {
    row()
        .id(("citations", id as usize))
        .flex_wrap()
        .gap_1()
        .mt_1()
        .child(section("Search sources"))
        .children(
            cards
                .iter()
                .filter(|c| c.is_source())
                .enumerate()
                .filter_map(|(i, c)| {
                    let url = rich::safe_url(&c.url)?;
                    let link = url.to_string();
                    let domain = url.host_str()?.trim_start_matches("www.");
                    Some(
                        button(("source", i))
                            .h(px(25.))
                            .px_2()
                            .rounded_full()
                            .text_size(px(12.))
                            .text_color(rgb(palette().accent))
                            .bg(rgb(palette().tile))
                            .child(
                                div()
                                    .max_w(px(192.))
                                    .truncate()
                                    .child(format!("{} · {domain}", i + 1)),
                            )
                            .tooltip(move |w, cx| {
                                component::tooltip::Tooltip::new(link.clone()).build(w, cx)
                            })
                            .on_click(move |_, _, cx| cx.open_url(url.as_str())),
                    )
                }),
        )
}
#[derive(Clone, Copy)]
pub struct Position(f64, f64);
impl Position {
    fn new(lat: f64, lon: f64) -> Option<Self> {
        ((-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon)).then_some(Self(lat, lon))
    }
    pub fn headers(self) -> (String, String) {
        (format!("{:.2}", self.0), format!("{:.2}", self.1))
    }
    fn link(self) -> String {
        let Self(a, b) = self;
        format!("https://www.openstreetmap.org/?mlat={a}&mlon={b}#map=16/{a}/{b}")
    }
}
// Non-cloneable consent. Consume it when constructing the next interactive turn.
pub(super) struct LocationGrant {
    point: Position,
    bot: i64,
    chat: Option<i64>,
}
impl LocationGrant {
    pub fn consume(self, scheduled: bool, bot: &Bot, chat: Option<i64>) -> Option<Position> {
        oncilla_gate::may_share_position(
            scheduled,
            bot.web() == Some(Provider::Brave),
            bot.id == self.bot,
            chat == self.chat,
        )
        .then_some(self.point)
    }
}

async fn location() -> Result<Position> {
    use ashpd::desktop::location::{Accuracy, CreateSessionOptions, LocationProxy};
    use futures_lite::{StreamExt, future};
    let proxy = LocationProxy::new().await?;
    let session = proxy
        .create_session(CreateSessionOptions::default().set_accuracy(Accuracy::Neighborhood))
        .await?;
    let result = future::or(
        async {
            let mut updates = proxy.receive_location_updated().await?;
            proxy
                .start(&session, None, Default::default())
                .await?
                .response()?;
            let handle = serde_json::to_value(&session)?;
            while let Some(loc) = updates.next().await {
                if loc.session_handle().as_str() == handle.as_str().unwrap_or_default() {
                    return Position::new(loc.latitude(), loc.longitude())
                        .context("Invalid location");
                }
            }
            anyhow::bail!("No location received")
        },
        async {
            async_io::Timer::after(Duration::from_secs(45)).await;
            anyhow::bail!("Location request timed out")
        },
    )
    .await;
    let _ = session.close().await;
    result
}
impl Oncilla {
    pub fn locate(&mut self, cx: &mut Context<Self>) {
        if self.locating || self.bot().web() != Some(Provider::Brave) {
            return;
        }
        self.locating = true;
        self.menu = false;
        let epoch = self.location_epoch;
        let (bot, chat) = (self.bot().id, self.chat_id);
        let task = cx.background_spawn(location());
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |s, cx| {
                if epoch != s.location_epoch {
                    return;
                }
                s.locating = false;
                match result {
                    Ok(point) => {
                        s.position = Some(LocationGrant { point, bot, chat });
                        s.alert = None
                    }
                    Err(_) => {
                        s.alert = Some(
                            "Location unavailable or denied. You can type a city instead.".into(),
                        )
                    }
                }
                cx.notify()
            });
        })
        .detach();
        cx.notify()
    }
    pub fn reset_position(&mut self) {
        self.position = None;
        self.locating = false;
        self.location_epoch += 1;
    }
}
fn proxy_url(raw: &str) -> Option<url::Url> {
    let url = rich::safe_url(raw)?;
    (url.host_str() == Some("imgs.search.brave.com") && url.port().is_none()).then_some(url)
}
fn thumbnail(agent: &ureq::Agent, url: &url::Url) -> Result<photo::Photo> {
    let mut response = agent
        .get(url.as_str())
        .config()
        .timeout_global(Some(Duration::from_secs(3)))
        .build()
        .call()?;
    ensure!(response.status().is_success(), "No thumbnail");
    let bytes = response
        .body_mut()
        .with_config()
        .limit(768 * 1024)
        .read_to_vec()?;
    let img = photo::decode(&bytes, 12 << 20)?;
    let mut out = Cursor::new(Vec::new());
    img.thumbnail(400, 300)
        .write_to(&mut out, image::ImageFormat::Jpeg)?;
    Ok(Arc::new(Image::from_bytes(
        ImageFormat::Jpeg,
        out.into_inner(),
    )))
}
fn title(item: &Value) -> String {
    item["title"]
        .as_str()
        .unwrap_or_default()
        .replace("<strong>", "")
        .replace("</strong>", "")
        .replace("&amp;", "&")
        .chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(100)
        .collect()
}
fn places(data: &Value) -> Vec<Card> {
    data.pointer("/locations/results")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let loc = &item["coordinates"];
            let point = Position::new(loc[0].as_f64()?, loc[1].as_f64()?)?;
            let title = title(item);
            if title.is_empty() {
                return None;
            }
            Some(Card {
                title,
                url: point.link(),
                image: None,
            })
        })
        .take(3)
        .collect()
}
pub fn collect(agent: &ureq::Agent, data: &Value) -> Vec<Card> {
    let mut cards = places(data);
    let mut jobs = vec![];
    for item in ["/images/results", "/web/results"]
        .into_iter()
        .filter_map(|path| data.pointer(path)?.as_array())
        .flatten()
    {
        let Some(proxy) = item
            .pointer("/thumbnail/src")
            .or_else(|| item.pointer("/thumbnail/source"))
            .and_then(Value::as_str)
            .and_then(proxy_url)
        else {
            continue;
        };
        let Some(url) = item["url"].as_str().and_then(rich::safe_url) else {
            continue;
        };
        let name = title(item);
        if name.is_empty() || jobs.iter().any(|(p, _, _)| p == &proxy) {
            continue;
        }
        jobs.push((proxy, url.to_string(), name));
        if jobs.len() == 3 {
            break;
        }
    }
    std::thread::scope(|scope| {
        let requests = jobs
            .into_iter()
            .map(|(proxy, url, title)| {
                scope.spawn(move || {
                    let image = thumbnail(agent, &proxy).ok()?;
                    Some(Card {
                        title,
                        url,
                        image: Some(image),
                    })
                })
            })
            .collect::<Vec<_>>();
        cards.extend(requests.into_iter().filter_map(|t| t.join().ok().flatten()));
    });
    cards
}
pub fn gallery(id: i64, cards: &[Card]) -> Div {
    col()
        .gap_2()
        .mb_2()
        .children([true, false].into_iter().filter_map(|pictures| {
            let group = cards
                .iter()
                .filter(|c| !c.is_source() && c.image.is_some() == pictures)
                .collect::<Vec<_>>();
            if group.is_empty() {
                return None;
            }
            Some(
                row()
                    .gap_2()
                    .w_full()
                    .children(group.into_iter().enumerate().filter_map(|(i, c)| {
                        let url = rich::safe_url(&c.url)?;
                        let host = url.host_str()?.trim_start_matches("www.").to_owned();
                        let link = url.to_string();
                        Some(
                            col()
                                .id((
                                    if pictures { "photo" } else { "place" },
                                    id as usize * 4 + i,
                                ))
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .rounded_lg()
                                .border_1()
                                .border_color(rgb(palette().line))
                                .bg(rgb(palette().tile))
                                .cursor_pointer()
                                .hover(|d| d.border_color(rgb(palette().accent)))
                                .when_some(c.image.clone(), |d, im| {
                                    d.child(
                                        img(im).w_full().h(px(112.)).object_fit(ObjectFit::Cover),
                                    )
                                })
                                .child(
                                    col()
                                        .p_2()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .truncate()
                                                .child(c.title.clone()),
                                        )
                                        .child(
                                            row()
                                                .gap_1()
                                                .text_size(px(11.))
                                                .text_color(rgb(palette().soft))
                                                .child(icon(
                                                    if pictures {
                                                        I::ArrowUpRight
                                                    } else {
                                                        I::MapPin
                                                    },
                                                    13.,
                                                ))
                                                .child(div().truncate().child(if pictures {
                                                    host
                                                } else {
                                                    "OpenStreetMap".into()
                                                })),
                                        ),
                                )
                                .tooltip(move |w, cx| {
                                    component::tooltip::Tooltip::new(link.clone()).build(w, cx)
                                })
                                .on_click(move |_, _, cx| cx.open_url(url.as_str())),
                        )
                    })),
            )
        }))
}
#[cfg(test)]
mod tests {
    use super::{Position, places, proxy_url};
    #[test]
    fn location_is_bound_to_the_interactive_bot_and_chat() {
        let db = crate::Store::init(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
        let mut bot = db.bots().unwrap().remove(0);
        let grant = || super::LocationGrant {
            point: Position(51., 0.),
            bot: 1,
            chat: Some(3),
        };
        assert!(grant().consume(false, &bot, Some(3)).is_none());
        bot.search = true;
        assert!(grant().consume(false, &bot, Some(3)).is_some());
        assert!(grant().consume(true, &bot, Some(3)).is_none());
        assert!(grant().consume(false, &bot, None).is_none());
        bot.id = 2;
        assert!(grant().consume(false, &bot, Some(3)).is_none());
    }
    #[test]
    fn proxy_and_position() {
        for url in [
            "https://localhost/test",
            "https://imgs.search.brave.com.attacker.test/",
            "http://imgs.search.brave.com/",
            "https://imgs.search.brave.com:444/image",
        ] {
            assert!(proxy_url(url).is_none())
        }
        assert!(proxy_url("https://imgs.search.brave.com/proxy/image").is_some());
        assert!(Position::new(f64::NAN, 1.).is_none());
        assert_eq!(
            Position::new(50.12345, -1.356).unwrap().headers(),
            ("50.12".into(), "-1.36".into())
        );
        let data = serde_json::json!({"locations":{"results":[{"title":"Cafe","coordinates":[51.1,-1.2]},{"title":"invalid","coordinates":[91,0]}]}});
        let results = places(&data);
        assert_eq!(results.len(), 1);
        assert!(results[0].url.contains("mlat=51.1&mlon=-1.2"));
    }
}
