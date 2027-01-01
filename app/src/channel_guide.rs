//! What a television channel shows, for the player: the programme that is on, its schedule, and how
//! far behind the broadcast the picture is.

use crate::{Live, LiveProgramme, MainWindow, i18n::tr};
use chrono::{DateTime, Datelike, Local, NaiveDate, Utc};
use playback_mpv::PlaybackState;
use serde_json::Value;
use slint::{ComponentHandle, ModelRc, VecModel, Weak};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
    time::Duration,
};
use stremio_core::{
    models::player::Selected,
    types::addon::{Descriptor, ResourcePath, ResourceRequest},
};
use tokio::{sync::Notify, task::JoinHandle, time::Instant};

const REFRESH: Duration = Duration::from_secs(10 * 60);
const RETRY: Duration = Duration::from_secs(60);
/// How often the programme that is on and its progress are seen again.
const TICK: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq)]
struct Programme {
    title: String,
    description: String,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
}

impl Programme {
    fn is_on(&self, now: DateTime<Utc>) -> bool {
        self.start <= now && now < self.end
    }

    fn progress(&self, now: DateTime<Utc>) -> f32 {
        let length = (self.end - self.start).num_seconds().max(1) as f32;
        ((now - self.start).num_seconds() as f32 / length).clamp(0.0, 1.0)
    }

    fn hours(&self) -> String {
        format!("{} - {}", time_of_day(self.start), time_of_day(self.end))
    }
}

#[derive(Default)]
struct Watched {
    address: Option<String>,
    programmes: Vec<Programme>,
    loading: bool,
    /// The start of the programme chosen in the guide.
    chosen: Option<i64>,
    task: Option<JoinHandle<()>>,
}

static WATCHED: LazyLock<Mutex<Watched>> = LazyLock::new(Default::default);

fn watched() -> MutexGuard<'static, Watched> {
    WATCHED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn is_channel(selected: Option<&Selected>) -> bool {
    selected
        .and_then(|selected| selected.stream_request.as_ref().or(selected.meta_request.as_ref()))
        .is_some_and(|request| request.path.r#type == "tv")
}

pub fn install(ui: &MainWindow) {
    let weak = ui.as_weak();
    ui.global::<Live>().on_choose(move |key| {
        watched().chosen = key.parse().ok();
        if let Some(ui) = weak.upgrade() {
            show(&ui);
        }
    });
}

/// Follows the schedule of the channel in the player, or stops when there is none.
pub fn watch(ui: &Weak<MainWindow>, selected: Option<&Selected>) {
    let address = selected
        .filter(|selected| is_channel(Some(selected)))
        .and_then(|selected| selected.meta_request.as_ref().or(selected.stream_request.as_ref()))
        .map(schedule_address);
    let mut watched = watched();
    if watched.address == address {
        return;
    }
    if let Some(task) = watched.task.take() {
        task.abort();
    }
    let task = address.clone().map(|address| tokio::spawn(follow(ui.clone(), address)));
    *watched = Watched {
        loading: address.is_some(),
        address,
        task,
        ..Watched::default()
    };
    drop(watched);
    let _ = ui.upgrade_in_event_loop(|ui| {
        ui.global::<Live>().set_guide_open(false);
        show(&ui);
    });
}

async fn follow(ui: Weak<MainWindow>, address: String) {
    let mut load_at = Instant::now();
    loop {
        if Instant::now() >= load_at {
            let loaded = load(&address).await;
            load_at = Instant::now() + if loaded.is_ok() { REFRESH } else { RETRY };
            let mut watched = watched();
            if watched.address.as_deref() != Some(address.as_str()) {
                return;
            }
            watched.loading = false;
            match loaded {
                Ok(programmes) => watched.programmes = programmes,
                Err(error) => tracing::warn!(%error, "could not load the schedule of the channel"),
            }
        }
        let _ = ui.upgrade_in_event_loop(|ui| show(&ui));
        tokio::time::sleep(TICK).await;
    }
}

/// What a channel of the Board shows now.
#[derive(Clone, Debug, PartialEq)]
pub struct OnNow {
    pub title: String,
    /// In steps, so that the cards do not change all the time.
    pub progress: f32,
}

/// The schedules of the channels that were started, by address, and when to ask for them again.
#[derive(Default)]
struct Started {
    addresses: Vec<String>,
    schedules: HashMap<String, (Instant, Vec<Programme>)>,
    /// The Board was on the screen since the last look.
    seen: bool,
}

static STARTED: LazyLock<Mutex<Started>> = LazyLock::new(Default::default);
static STARTED_CHANGED: Notify = Notify::const_new();
const STARTED_MAX: usize = 20;
const STARTED_TICK: Duration = Duration::from_secs(30);

fn started() -> MutexGuard<'static, Started> {
    STARTED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What is on now in each of these channels, as far as their schedules are known. The ones that
/// are missing are asked for.
pub fn on_now<'a>(ids: impl Iterator<Item = &'a str>, addons: &[Descriptor]) -> HashMap<String, OnNow> {
    let now = Utc::now();
    let channels = ids
        .take(STARTED_MAX)
        .filter_map(|id| {
            let path = ResourcePath::without_extra("meta", "tv", id);
            let addon = addons.iter().find(|addon| addon.manifest.is_resource_supported(&path))?;
            Some((id, schedule_address(&ResourceRequest::new(addon.transport_url.clone(), path))))
        })
        .collect::<Vec<_>>();
    let mut started = started();
    started.seen = true;
    started.addresses = channels.iter().map(|(_, address)| address.clone()).collect();
    if started.addresses.iter().any(|address| !started.schedules.contains_key(address)) {
        STARTED_CHANGED.notify_one();
    }
    channels
        .into_iter()
        .filter_map(|(id, address)| {
            let (_, programmes) = started.schedules.get(&address)?;
            let programme = programmes.iter().find(|programme| programme.is_on(now))?;
            let progress = (programme.progress(now) * 50.0).round() / 50.0;
            (!programme.title.is_empty())
                .then(|| (id.to_owned(), OnNow { title: programme.title.clone(), progress }))
        })
        .collect()
}

/// Keeps the schedules of the started channels, and says when it is time to look at them again.
pub fn follow_started_channels(look: impl Fn() + Send + 'static) {
    tokio::spawn(async move {
        loop {
            let now = Instant::now();
            let wanted = {
                let mut started = started();
                let Started { addresses, schedules, seen } = &mut *started;
                schedules.retain(|address, _| addresses.contains(address));
                if std::mem::take(seen) {
                    addresses
                        .iter()
                        .filter(|address| schedules.get(*address).is_none_or(|(again, _)| *again <= now))
                        .cloned()
                        .collect::<Vec<_>>()
                } else {
                    Vec::new()
                }
            };
            let loaded = futures::future::join_all(wanted.into_iter().map(|address| async move {
                let loaded = load(&address).await;
                (address, loaded)
            }))
            .await;
            for (address, loaded) in loaded {
                let mut started = started();
                let schedule = match loaded {
                    Ok(programmes) => (Instant::now() + REFRESH, programmes),
                    Err(error) => {
                        tracing::warn!(%error, "could not load the schedule of a started channel");
                        let known = started.schedules.remove(&address).map(|(_, programmes)| programmes);
                        (Instant::now() + RETRY, known.unwrap_or_default())
                    }
                };
                started.schedules.insert(address, schedule);
            }
            look();
            let _ = tokio::time::timeout(STARTED_TICK, STARTED_CHANGED.notified()).await;
        }
    });
}

/// The add-on of the channel gives its schedule: the core does not keep the times of the programmes.
fn schedule_address(request: &ResourceRequest) -> String {
    let base = request.base.as_str();
    let base = base.split("/manifest.json").next().unwrap_or(base).trim_end_matches('/');
    let id = percent_encoding::utf8_percent_encode(&request.path.id, percent_encoding::NON_ALPHANUMERIC);
    format!("{base}/meta/{}/{id}.json", request.path.r#type)
}

async fn load(address: &str) -> anyhow::Result<Vec<Programme>> {
    let client = core_env::servers::client_builder().timeout(Duration::from_secs(20)).build()?;
    let answer = client.get(address).send().await?.error_for_status()?;
    Ok(parse(&answer.json().await?))
}

fn parse(answer: &Value) -> Vec<Programme> {
    let text = |video: &Value, names: [&str; 2]| {
        names
            .iter()
            .find_map(|name| video[*name].as_str().filter(|text| !text.is_empty()))
            .unwrap_or_default()
            .to_owned()
    };
    let time = |value: &Value| {
        DateTime::parse_from_rfc3339(value.as_str()?).ok().map(|time| time.with_timezone(&Utc))
    };
    let mut programmes = answer["meta"]["videos"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|video| {
            let (start, end) = (time(&video["startTime"])?, time(&video["endTime"])?);
            (end > start).then(|| Programme {
                title: text(video, ["title", "name"]),
                description: text(video, ["overview", "description"]),
                start,
                end,
            })
        })
        .collect::<Vec<_>>();
    programmes.sort_by_key(|programme| programme.start);
    programmes
}

fn time_of_day(time: DateTime<Utc>) -> String {
    time.with_timezone(&Local).format("%H:%M").to_string()
}

fn day_label(day: NaiveDate, today: NaiveDate) -> String {
    match (day - today).num_days() {
        0 => tr("Today"),
        1 => tr("Tomorrow"),
        -1 => tr("Yesterday"),
        _ => {
            let name = match day.weekday() {
                chrono::Weekday::Mon => "Monday",
                chrono::Weekday::Tue => "Tuesday",
                chrono::Weekday::Wed => "Wednesday",
                chrono::Weekday::Thu => "Thursday",
                chrono::Weekday::Fri => "Friday",
                chrono::Weekday::Sat => "Saturday",
                chrono::Weekday::Sun => "Sunday",
            };
            format!("{}, {}", tr(name), day.format("%d/%m"))
        }
    }
}

/// Puts what is known of the channel on the screen.
fn show(ui: &MainWindow) {
    let live = ui.global::<Live>();
    let watched = watched();
    let now = Utc::now();
    let today = Local::now().date_naive();

    live.set_is_channel(watched.address.is_some());
    live.set_loading(watched.loading);

    let seen = now - chrono::Duration::seconds(i64::from(live.get_delay()));
    let on_screen = watched.programmes.iter().find(|programme| programme.is_on(seen));
    live.set_title(on_screen.map(|programme| programme.title.as_str()).unwrap_or_default().into());
    live.set_hours(on_screen.map(Programme::hours).unwrap_or_default().into());

    let coming = watched.programmes.iter().filter(|programme| programme.end > now).collect::<Vec<_>>();
    let shown = coming
        .iter()
        .find(|programme| Some(programme.start.timestamp()) == watched.chosen)
        .or_else(|| coming.first())
        .copied();
    let mut last_day = None;
    let row = |programme: &Programme, day: String| LiveProgramme {
        key: programme.start.timestamp().to_string().into(),
        day: day.into(),
        time: time_of_day(programme.start).into(),
        hours: programme.hours().into(),
        title: programme.title.as_str().into(),
        description: programme.description.as_str().into(),
        on: programme.is_on(now),
        progress: programme.progress(now),
    };
    let rows = coming
        .iter()
        .map(|programme| {
            let day = programme.start.with_timezone(&Local).date_naive();
            let label = if last_day == Some(day) { String::new() } else { day_label(day, today) };
            last_day = Some(day);
            row(programme, label)
        })
        .collect::<Vec<_>>();
    live.set_shown(shown.map(|programme| row(programme, String::new())).unwrap_or_default());
    live.set_programmes(ModelRc::new(VecModel::from(rows)));
}

/// Says how far behind the broadcast the picture is.
pub fn show_position(ui: &MainWindow, state: &PlaybackState) {
    let live = ui.global::<Live>();
    let window = state.live_window.filter(|window| state.live && window.is_seekable());
    let delay = window.map_or(0, |window| window.delay(state.time).round() as i32);
    if live.get_can_seek() != window.is_some() {
        live.set_can_seek(window.is_some());
    }
    if live.get_delay() != delay {
        live.set_delay(delay);
        live.set_delay_label(delay_label(delay).into());
    }
}

fn delay_label(seconds: i32) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 { format!("-{hours}:{minutes:02}:{seconds:02}") } else { format!("-{minutes}:{seconds:02}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use stremio_core::types::addon::ResourcePath;

    #[test]
    fn the_programmes_are_read_in_order_and_what_has_no_times_is_left_out() {
        let programmes = parse(&json!({ "meta": { "videos": [
            { "title": "Second", "startTime": "2026-12-28T11:00:00+01:00", "endTime": "2026-12-28T12:00:00+01:00" },
            { "name": "First", "overview": "News", "startTime": "2026-12-28T09:00:00.250Z", "endTime": "2026-12-28T10:00:00Z" },
            { "title": "No times" },
            { "title": "Backwards", "startTime": "2026-12-28T10:00:00Z", "endTime": "2026-12-28T09:00:00Z" },
        ] } }));
        let titles = programmes.iter().map(|programme| programme.title.as_str()).collect::<Vec<_>>();
        assert_eq!(titles, ["First", "Second"]);
        assert_eq!(programmes[0].description, "News");
        let half = "2026-12-28T10:30:00Z".parse().unwrap();
        assert!(programmes[1].is_on(half) && !programmes[0].is_on(half));
        assert!((programmes[1].progress(half) - 0.5).abs() < 0.01);
        assert!(parse(&json!({ "meta": {} })).is_empty());
    }

    #[test]
    fn the_schedule_is_asked_to_the_addon_of_the_channel() {
        let request = ResourceRequest::new(
            "https://192.0.2.1:12470/iptv/abc/manifest.json".parse().unwrap(),
            ResourcePath::without_extra("meta", "tv", "iptv:a b/1"),
        );
        assert_eq!(schedule_address(&request), "https://192.0.2.1:12470/iptv/abc/meta/tv/iptv%3Aa%20b%2F1.json");
    }

    #[test]
    fn the_delay_and_the_days_are_said_in_words() {
        assert_eq!(delay_label(75), "-1:15");
        assert_eq!(delay_label(3675), "-1:01:15");
        let today = NaiveDate::from_ymd_opt(2026, 12, 28).unwrap();
        assert_eq!(day_label(today, today), tr("Today"));
        assert!(day_label(today + chrono::Days::new(2), today).ends_with(", 30/12"));
    }
}
