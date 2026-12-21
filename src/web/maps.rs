//! The link beside where an event is: a search for the place in the maps the guest's
//! device has. An Android phone opens its own maps app, whichever that is; an iPhone has
//! no link for that, so it opens Apple Maps; anything else opens OpenStreetMap, which is
//! no phone maker's and works in any browser.

use axum::http::{HeaderMap, header};

use crate::i18n::Messages;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Maps {
    /// The maps app an Android phone's owner has chosen, by a `geo:` link.
    App,
    Apple,
    OpenStreetMap,
}

impl Maps {
    /// The maps for the device a request comes from, as its browser names it. That's read
    /// for this alone, and neither kept nor logged.
    pub fn of(headers: &HeaderMap) -> Self {
        let agent = headers
            .get(header::USER_AGENT)
            .and_then(|agent| agent.to_str().ok())
            .unwrap_or_default();
        // A page opened inside another app, such as a chat, is in a web view ("; wv"),
        // which shows an error for a `geo:` link unless the app has seen to it.
        if agent.contains("Android") && !agent.contains("; wv") {
            Self::App
        } else if ["iPhone", "iPad", "iPod"]
            .iter()
            .any(|device| agent.contains(device))
        {
            Self::Apple
        } else {
            // An iPad too, mostly: its browser says it's a Mac.
            Self::OpenStreetMap
        }
    }

    /// A link that searches for a place, and carries nothing else.
    pub fn search(self, place: &str) -> String {
        let (start, key) = match self {
            // No coordinates, which Innby hasn't got: the search says where.
            Self::App => ("geo:0,0", "q"),
            Self::Apple => ("https://maps.apple.com/", "q"),
            Self::OpenStreetMap => ("https://www.openstreetmap.org/search", "query"),
        };
        // A space as a form has it, `+`, isn't one in a `geo:` link. A plus that was
        // typed is `%2B` by now.
        let place = url::form_urlencoded::byte_serialize(place.as_bytes())
            .collect::<String>()
            .replace('+', "%20");
        format!("{start}?{key}={place}")
    }

    /// What following the link does, for its tooltip.
    pub fn hint(self, t: &'static Messages) -> &'static str {
        match self {
            Self::App => &t.map_hint_app,
            Self::Apple => &t.map_hint_apple,
            Self::OpenStreetMap => &t.map_hint,
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::{
        body::Body,
        http::{HeaderValue, Request},
    };
    use sqlx::PgPool;

    use super::*;
    use crate::web::testing::{Site, body, en, escape};

    const ANDROID: &str = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 \
        (KHTML, like Gecko) Chrome/143.0.0.0 Mobile Safari/537.36";
    const IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) \
        AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1";

    #[test]
    fn picks_the_maps_of_the_device() {
        let of = |agent| {
            let agent = HeaderValue::from_static(agent);
            Maps::of(&HeaderMap::from_iter([(header::USER_AGENT, agent)]))
        };
        assert_eq!(of(ANDROID), Maps::App);
        assert_eq!(
            of("Mozilla/5.0 (Android 16; Mobile; rv:146.0) Gecko/146.0 Firefox/146.0"),
            Maps::App
        );
        assert_eq!(of(IPHONE), Maps::Apple);
        // Inside another app on Android, and on computers.
        for agent in [
            "Mozilla/5.0 (Linux; Android 16; Pixel 9; wv) AppleWebKit/537.36 \
             (KHTML, like Gecko) Version/4.0 Chrome/143.0.0.0 Mobile Safari/537.36",
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 \
             (KHTML, like Gecko) Version/26.0 Safari/605.1.15",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:146.0) Gecko/20100101 Firefox/146.0",
            "",
        ] {
            assert_eq!(of(agent), Maps::OpenStreetMap, "{agent}");
        }
        assert_eq!(Maps::of(&HeaderMap::new()), Maps::OpenStreetMap);
    }

    #[test]
    fn searches_for_the_place_and_nothing_else() {
        let place = "Bør & Bål+, Gate 1 #2";
        let encoded = "B%C3%B8r%20%26%20B%C3%A5l%2B%2C%20Gate%201%20%232";
        for (maps, start) in [
            (Maps::App, "geo:0,0?q="),
            (Maps::Apple, "https://maps.apple.com/?q="),
            (
                Maps::OpenStreetMap,
                "https://www.openstreetmap.org/search?query=",
            ),
        ] {
            assert_eq!(maps.search(place), format!("{start}{encoded}"));
        }
    }

    /// On a guest's page and a group's alike.
    #[sqlx::test]
    async fn a_phone_gets_a_link_to_its_own_maps(db: PgPool) {
        let site = Site::new(db);
        let (_, guest) = site.invite("Kari", 1).await;
        let group = crate::db::group::create(&site.db, site.event().await.id, "Friends", 1)
            .await
            .unwrap()
            .link(&site.config.link_key);
        let t = en();
        for page in [
            format!("/r/{guest}?lang=en"),
            format!("/join/{group}?lang=en"),
        ] {
            for (agent, start, hint) in [
                (ANDROID, "geo:0,0?q=", &t.map_hint_app),
                (IPHONE, "https://maps.apple.com/?q=", &t.map_hint_apple),
                (
                    "curl",
                    "https://www.openstreetmap.org/search?query=",
                    &t.map_hint,
                ),
            ] {
                let request = Request::get(&page)
                    .header(header::USER_AGENT, agent)
                    .body(Body::empty())
                    .unwrap();
                let html = body(site.send(request).await).await;
                assert!(html.contains(&format!(r#"href="{start}"#)), "{html}");
                assert!(html.contains(&escape(hint)), "{html}");
            }
        }
    }
}
