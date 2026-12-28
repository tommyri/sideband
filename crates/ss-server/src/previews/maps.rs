//! Google Maps places, routes and searches.
//!
//! The page a server gets is titled "Google Maps" for every link, so labels
//! come from the address after redirects. Its picture is a signed static map.
//! Without a viewport in the address, Google draws the area around the server
//! that asked, which has nothing to do with the place. Only a map of the view
//! the link opens is kept. Nothing here geocodes or requests a tile.

use std::f64::consts::PI;

use percent_encoding::percent_decode_str;
use reqwest::Url;

use super::parse::Card;

const LABEL_CHARS: usize = 140;

/// Fills in the labels of a Maps link and drops a picture of somewhere else.
pub(super) fn apply(card: &mut Card, url: &Url) {
    if !is_maps(url) {
        return;
    }
    let link = Link::read(url);
    if link.directions() {
        card.details.kind = Some("directions".into());
    }
    let generic = card
        .title
        .as_deref()
        .is_none_or(|title| title.eq_ignore_ascii_case("Google Maps"));
    let relevant = |image: &String| match Url::parse(image) {
        Ok(image) if is_static_map(&image) => {
            StaticMap::read(&image).is_some_and(|map| link.opens(&map))
        }
        // A page without its own title only offers a logo.
        _ => !generic,
    };
    card.image = card.image.take().filter(relevant);
    card.alternates.retain(relevant);
    if generic && let Some(title) = link.title() {
        card.title = Some(title);
        card.description = link.travel_mode().map(str::to_owned);
    }
}

/// A short link can end on a country's own Google address.
fn is_maps(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default();
    let host = host.strip_prefix("www.").unwrap_or(host);
    let google = host.strip_prefix("google.").is_some_and(|end| {
        let country = end
            .strip_prefix("co.")
            .or_else(|| end.strip_prefix("com."))
            .unwrap_or(end);
        end == "com" || (country.len() == 2 && country.bytes().all(|b| b.is_ascii_lowercase()))
    });
    host == "maps.google.com"
        || (google && (url.path() == "/maps" || url.path().starts_with("/maps/")))
}

/// What the address itself says.
struct Link<'a> {
    url: &'a Url,
    /// `place`, `dir` or `search`.
    kind: &'a str,
    /// Named stops in order. The start of a route can be empty.
    stops: Vec<String>,
    /// Latitude and longitude at the middle of the map.
    center: Option<(f64, f64)>,
    /// The place, or the stops of a route.
    points: Vec<(f64, f64)>,
}

impl<'a> Link<'a> {
    fn read(url: &'a Url) -> Self {
        let mut parts = url.path_segments().into_iter().flatten().skip(1).peekable();
        // `/maps/@60.39,5.32,17z` has no kind.
        let kind = parts.next_if(|part| !part.starts_with('@')).unwrap_or("");
        let mut stops = Vec::new();
        while let Some(part) =
            parts.next_if(|part| !part.starts_with('@') && !part.starts_with("data="))
        {
            stops.push(label(
                &percent_decode_str(&part.replace('+', " ")).decode_utf8_lossy(),
            ));
        }
        let mut center = None;
        let mut points = Vec::new();
        for part in parts {
            if let Some(view) = part.strip_prefix('@') {
                let mut numbers = view.split(',').map(str::parse);
                if let (Some(Ok(lat)), Some(Ok(lng))) = (numbers.next(), numbers.next()) {
                    center = Some((lat, lng));
                }
            } else if let Some(data) = part.strip_prefix("data=") {
                points = coordinates(data, kind == "dir");
            }
        }
        Self {
            url,
            kind,
            stops,
            center,
            points,
        }
    }

    fn param(&self, names: &[&str]) -> Option<String> {
        names.iter().find_map(|name| {
            self.url
                .query_pairs()
                .find(|(key, value)| key == name && !value.trim().is_empty())
                .map(|(_, value)| label(&value))
        })
    }

    fn destination(&self) -> Option<String> {
        self.param(&["destination", "daddr"]).or_else(|| {
            let (_, later) = self.stops.split_first().filter(|_| self.kind == "dir")?;
            later.iter().rfind(|stop| !stop.is_empty()).cloned()
        })
    }

    fn directions(&self) -> bool {
        self.kind == "dir" || self.destination().is_some()
    }

    fn title(&self) -> Option<String> {
        let first = self.stops.first().filter(|stop| !stop.is_empty()).cloned();
        if let Some(end) = self.destination() {
            let start = self.param(&["origin", "saddr"]).or(first);
            return Some(start.map_or_else(
                || format!("Directions to {end}"),
                |start| format!("{start} to {end}"),
            ));
        }
        self.param(&["query", "q"])
            .or_else(|| first.filter(|_| matches!(self.kind, "place" | "search")))
    }

    fn travel_mode(&self) -> Option<&'static str> {
        match self.param(&["travelmode"])?.as_str() {
            "walking" => Some("Walking directions"),
            "driving" => Some("Driving directions"),
            "bicycling" => Some("Cycling directions"),
            "transit" => Some("Transit directions"),
            _ => None,
        }
    }

    /// Whether `map` is the view this link opens, with its places inside.
    fn opens(&self, map: &StaticMap) -> bool {
        self.center.is_some_and(|(lat, lng)| {
            (lat - map.center.0).abs() < 1e-5 && (lng - map.center.1).abs() < 1e-5
        }) && self.points.iter().all(|point| map.contains(*point))
    }
}

fn label(text: &str) -> String {
    text.trim().chars().take(LABEL_CHARS).collect()
}

/// A place is `!3d<latitude>!4d<longitude>`, a stop `!1d<longitude>!2d<latitude>`.
fn coordinates(data: &str, route: bool) -> Vec<(f64, f64)> {
    let fields: Vec<_> = data.split('!').collect();
    let (first, second) = if route { ("1d", "2d") } else { ("3d", "4d") };
    fields
        .windows(2)
        .filter_map(|pair| {
            let [a, b] = pair else { return None };
            let a = a.strip_prefix(first)?.parse().ok()?;
            let b = b.strip_prefix(second)?.parse().ok()?;
            Some(if route { (b, a) } else { (a, b) })
        })
        .collect()
}

fn is_static_map(image: &Url) -> bool {
    matches!(
        image.host_str(),
        Some("maps.google.com" | "maps.googleapis.com")
    ) && image.path() == "/maps/api/staticmap"
}

/// The picture on a Maps page.
struct StaticMap {
    center: (f64, f64),
    zoom: f64,
    size: (f64, f64),
}

impl StaticMap {
    fn read(image: &Url) -> Option<Self> {
        let text = |name: &str| {
            let (_, value) = image.query_pairs().find(|(key, _)| key == name)?;
            Some(value.into_owned())
        };
        let pair = |name: &str, separator: char| {
            let value = text(name)?;
            let (a, b) = value.split_once(separator)?;
            Some((a.parse().ok()?, b.parse().ok()?))
        };
        Some(Self {
            center: pair("center", ',')?,
            zoom: text("zoom")?.parse().ok()?,
            size: pair("size", 'x')?,
        })
    }

    /// Web Mercator, where the world is 256 pixels wide at zoom 0.
    fn contains(&self, point: (f64, f64)) -> bool {
        let scale = 256.0 * self.zoom.exp2();
        let pixels = |(lat, lng): (f64, f64)| {
            let north = (PI / 4.0 + lat.to_radians() / 2.0).tan().ln();
            (lng / 360.0 * scale, north / (2.0 * PI) * scale)
        };
        let (x, y) = pixels(point);
        let (middle_x, middle_y) = pixels(self.center);
        (x - middle_x).abs() <= self.size.0 / 2.0 && (y - middle_y).abs() <= self.size.1 / 2.0
    }
}
