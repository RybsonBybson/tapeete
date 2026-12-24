//! Discover tab backend: searches free video wallpaper and stock-video sites,
//! downloads a chosen MP4 straight into the managed library, then starts it
//! live through the normal import/apply flow.

use crate::models::WallpaperItem;
use crate::{actions, state::AppState};
use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{LazyLock, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const MAX_DOWNLOAD_BYTES: u64 = 512 * 1024 * 1024;
const DOWNLOAD_TIMEOUT_SECS: u64 = 900;
const SEARCH_TIMEOUT_SECS: u64 = 20;
const PAGE_SIZE: usize = 24;
const MAX_PAGE: u32 = 16;

/// Quality chosen in the Discover toolbar. "All" keeps each source's default
/// or highest-quality direct variant; a specific filter only keeps sources
/// that actually offer that resolution (the backend never re-encodes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QualityFilter {
    All,
    Hd720,
    FullHd1080,
    Qhd2k,
    Uhd4k,
    Uhd8k,
}

impl QualityFilter {
    fn parse(raw: Option<&str>) -> Self {
        match raw
            .map(str::trim)
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "720p" | "hd" => Self::Hd720,
            "1080p" | "fullhd" | "fhd" => Self::FullHd1080,
            "2k" | "1440p" | "qhd" => Self::Qhd2k,
            "4k" | "2160p" | "uhd" => Self::Uhd4k,
            "8k" | "4320p" => Self::Uhd8k,
            _ => Self::All,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoverItem {
    pub id: String,
    pub title: String,
    pub description: String,
    /// Human-readable source name (e.g. "Mixkit", "MoeWalls", "NASA").
    pub source: String,
    pub thumbnail_url: String,
    /// Short low-res MP4 used for hover previews in the UI.
    pub preview_url: String,
    /// MP4 that gets downloaded into the library.
    pub download_url: String,
    /// Original page on the source site (for attribution / license checks).
    pub page_url: String,
    pub quality: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DownloadProgress<'a> {
    id: &'a str,
    phase: &'a str,
    received: u64,
    total: Option<u64>,
}

/* ------------------------------------------------------------------ */
/*  HTTP client                                                        */
/* ------------------------------------------------------------------ */

static CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();
static NO_REDIRECT_CLIENT: OnceLock<Result<reqwest::Client, String>> = OnceLock::new();

fn install_rustls_provider() {
    // reqwest is compiled with rustls-no-provider (same TLS stack as
    // tauri-plugin-updater); make sure a crypto provider is installed before
    // the first HTTPS connection.
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
}

fn http_client() -> Result<&'static reqwest::Client, String> {
    CLIENT
        .get_or_init(|| {
            install_rustls_provider();
            reqwest::Client::builder()
                .user_agent(USER_AGENT)
                .connect_timeout(Duration::from_secs(15))
                .read_timeout(Duration::from_secs(30))
                .build()
                .map_err(|e| format!("Could not initialize the network client: {e}"))
        })
        .as_ref()
        .map_err(|e| e.clone())
}

/// MotionBGs redirects single-tag searches to `/tag:<tag>/` and drops the
/// `page` query parameter on the way. This client lets us see the redirect
/// target and append the requested page before following it.
fn http_client_no_redirect() -> Result<&'static reqwest::Client, String> {
    NO_REDIRECT_CLIENT
        .get_or_init(|| {
            install_rustls_provider();
            reqwest::Client::builder()
                .user_agent(USER_AGENT)
                .connect_timeout(Duration::from_secs(15))
                .read_timeout(Duration::from_secs(30))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|e| format!("Could not initialize the network client: {e}"))
        })
        .as_ref()
        .map_err(|e| e.clone())
}

fn site_root(host: &str) -> &'static str {
    match host {
        "coverr.co" | "www.coverr.co" | "cdn.coverr.co" => "https://coverr.co/",
        "desktophut.com" | "www.desktophut.com" | "media.desktophut.com" => {
            "https://www.desktophut.com/"
        }
        "livewallpapers4free.com" | "www.livewallpapers4free.com" => {
            "https://livewallpapers4free.com/"
        }
        "moewalls.com" | "www.moewalls.com" | "go.moewalls.com" => "https://moewalls.com/",
        "wallpaperwaifu.com" | "www.wallpaperwaifu.com" | "go.wallpaperwaifu.com" => {
            "https://wallpaperwaifu.com/"
        }
        "motionbgs.com" | "www.motionbgs.com" => "https://motionbgs.com/",
        "vidsplay.com" | "www.vidsplay.com" => "https://www.vidsplay.com/",
        "cutestockfootage.com" | "www.cutestockfootage.com" => "https://cutestockfootage.com/",
        "isorepublic.com" | "www.isorepublic.com" => "https://isorepublic.com/",
        "images-api.nasa.gov" | "images-assets.nasa.gov" | "images.nasa.gov" => {
            "https://images.nasa.gov/"
        }
        "player.vimeo.com" | "vod-progressive-ak.vimeocdn.com" => "https://player.vimeo.com/",
        _ => "https://mixkit.co/",
    }
}

async fn fetch_text(
    client: &reqwest::Client,
    url: reqwest::Url,
    accept: &str,
) -> Result<(u16, String), String> {
    let mut attempt = 0u32;
    loop {
        let referer = site_root(url.host_str().unwrap_or_default());
        let response = client
            .get(url.clone())
            .timeout(Duration::from_secs(SEARCH_TIMEOUT_SECS))
            .header(reqwest::header::ACCEPT, accept)
            .header(reqwest::header::ACCEPT_LANGUAGE, "en-US,en;q=0.9")
            .header(reqwest::header::REFERER, referer)
            .send()
            .await
            .map_err(|e| format!("request failed: {e}"))?;
        let status = response.status();
        let code = status.as_u16();
        if status.is_success() {
            let body = response
                .text()
                .await
                .map_err(|e| format!("could not read the response: {e}"))?;
            return Ok((code, body));
        }

        // Mixkit occasionally answers the first request in a session with 403
        // and some sources rate-limit bursts with 429; a short backoff fixes both.
        let retryable = matches!(code, 403 | 408 | 425 | 429 | 500 | 502 | 503 | 504);
        if retryable && attempt < 3 {
            attempt += 1;
            tokio::time::sleep(Duration::from_millis(450 * u64::from(attempt))).await;
            continue;
        }
        let body = response.text().await.unwrap_or_default();
        return Ok((code, body));
    }
}

async fn fetch_html(client: &reqwest::Client, url: reqwest::Url) -> Result<String, String> {
    let (code, body) = fetch_text(
        client,
        url,
        "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
    )
    .await?;
    if (200..300).contains(&code) {
        Ok(body)
    } else {
        Err(format!("the site answered HTTP {code}"))
    }
}

/// Same as `fetch_html`, but a 404 (common for pages past the last result
/// page) is treated as an empty page instead of an error.
async fn fetch_html_opt(
    client: &reqwest::Client,
    url: reqwest::Url,
) -> Result<Option<String>, String> {
    let (code, body) = fetch_text(
        client,
        url,
        "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
    )
    .await?;
    if (200..300).contains(&code) {
        Ok(Some(body))
    } else if code == 404 {
        Ok(None)
    } else {
        Err(format!("the site answered HTTP {code}"))
    }
}

/* ------------------------------------------------------------------ */
/*  Sources                                                            */
/* ------------------------------------------------------------------ */

static MIXKIT_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)class="[^"]*item-grid-video-player__overlay-link[^"]*"[^>]*>\s*(.*?)\s*</a>"#)
        .expect("mixkit title regex")
});
static MIXKIT_OLD_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)item-grid-video-player__overlay-video-title"[^>]*>\s*(.*?)\s*</span>"#)
        .expect("mixkit old title regex")
});
static MIXKIT_ALT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)item-grid-video-player__thumb-wrapper.*?<img[^>]*alt="([^"]+)""#)
        .expect("mixkit alt regex")
});
static MIXKIT_DESCRIPTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<p[^>]*class="[^"]*item-grid-card__description[^"]*"[^>]*>\s*(.*?)\s*</p>"#)
        .expect("mixkit description regex")
});
static MIXKIT_OLD_DESCRIPTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)item-grid-video-player__overlay-video-description"[^>]*>\s*(.*?)\s*</span>"#)
        .expect("mixkit old description regex")
});
static MIXKIT_THUMB: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)item-grid-video-player__thumb-wrapper.*?<img[^>]*src="([^"]+)""#)
        .expect("mixkit thumb regex")
});
static MIXKIT_VIDEO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<video[^>]*src="([^"]+\.mp4[^"]*)""#).expect("mixkit video regex")
});
static MIXKIT_PAGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?s)<a[^>]*href="([^"]*)"[^>]*class="[^"]*item-grid-video-player__overlay-link[^"]*""#,
    )
    .expect("mixkit page regex")
});

static COVERR_CARD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<coverr-video\b[^>]*>.*?</coverr-video>"#).expect("coverr card regex")
});
static COVERR_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<a class="video-link" title="([^"]*)""#).expect("coverr title regex")
});
static COVERR_HREF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<a class="video-link"[^>]*href="([^"]*)""#).expect("coverr href regex")
});
static COVERR_VIDEO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?s)<video[^>]*src="([^"]+)""#).expect("coverr video regex"));
static COVERR_ALT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?s)<img[^>]*alt="([^"]*)""#).expect("coverr alt regex"));

static DESKTOPHUT_CARD_START: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"<a href="([^"]+)" class="wallpaper-card""#).expect("desktophut card regex")
});
static DESKTOPHUT_CARD_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<h3[^>]*class="[^"]*card-title[^"]*"[^>]*>\s*(.*?)\s*</h3>"#)
        .expect("desktophut title regex")
});
static DESKTOPHUT_CARD_ATTR_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"wallpaper-card"[^>]*title="([^"]*)""#).expect("desktophut attr title regex")
});
static DESKTOPHUT_IMG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?s)<img[^>]*\bsrc="([^"]+)""#).expect("desktophut img regex"));
static DESKTOPHUT_PREVIEW: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<video[^>]*\bdata-src="([^"]+)""#).expect("desktophut preview regex")
});
static DESKTOPHUT_RES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<span[^>]*class="[^"]*badge-res[^"]*"[^>]*>\s*(.*?)\s*</span>"#)
        .expect("desktophut res regex")
});
static DESKTOPHUT_PLAYER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<source\b[^>]*\bsrc="(https://media\.desktophut\.com/previews/[^"]+\.mp4)""#)
        .expect("desktophut player regex")
});

static LW_DOWNLOAD_LINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?is)<a\b[^>]*\bhref="(https://livewallpapers4free\.com/download/\d+/?)[^"]*"[^>]*>(.*?)</a>"#,
    )
    .expect("livewallpapers4free download regex")
});

static MOE_CARD_START: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<article\b[^>]*class="[^"]*entry-tpl-grid[^"]*"[^>]*>"#)
        .expect("moewalls card regex")
});
static MOE_LINK_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)entry-title[^>]*>\s*<a[^>]*\bhref="([^"]+)"[^>]*>(.*?)</a>"#)
        .expect("moewalls link regex")
});
static MOE_IMG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<img\b[^>]*\bsrc="([^"]+)""#).expect("moewalls image regex")
});
static CARD_RESOLUTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)resolutions-(\d+)x(\d+)"#).expect("resolution class regex"));

static WAIFU_CARD_START: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<article\b[^>]*class="[^"]*wall-grid-item[^"]*"[^>]*>"#)
        .expect("wallpaperwaifu card regex")
});
static WAIFU_LINK_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?is)<a\b[^>]*\bhref="(https://wallpaperwaifu\.com/[^"]+)"[^>]*\btitle="([^"]+)"[^>]*>"#,
    )
    .expect("wallpaperwaifu link regex")
});
static WAIFU_CAPTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<div\b[^>]*class="[^"]*wall-caption[^"]*"[^>]*>(.*?)</div>"#)
        .expect("wallpaperwaifu caption regex")
});
static WAIFU_IMG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<img\b[^>]*\b(?:data-src|src)="([^"]+)""#)
        .expect("wallpaperwaifu image regex")
});

static MOTIONBGS_CARD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?is)<a\b[^>]*\btitle="([^"]+)"[^>]*\bhref=["']?(/[a-z0-9-]+)["']?[^>]*>(.*?)</a>"#,
    )
    .expect("motionbgs card regex")
});
static MOTIONBGS_IMG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<img\b[^>]*\bsrc=["']?(/i/c/[^"'\s>]+)"#).expect("motionbgs image regex")
});
static MOTIONBGS_MEDIA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)/media/(\d+)/([a-z0-9-]+)\.(?:jpg|jpeg|png)"#)
        .expect("motionbgs media id regex")
});
static MOTIONBGS_FRM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<span\b[^>]*class=["']?frm["']?[^>]*>\s*([^<]*?)\s*</span>"#)
        .expect("motionbgs quality regex")
});

static VIMEO_META_URL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<meta\b[^>]*\bitemprop=["']contentURL["'][^>]*\bcontent=["']([^"']+)["']"#)
        .expect("vimeo content url regex")
});

static CUTESTOCK_CARD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<article\b[^>]*class="[^"]*post-\d+[^"]*entry[^"]*"[^>]*>.*?</article>"#)
        .expect("cutestock card regex")
});
static CUTESTOCK_LINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?is)<a\b[^>]*\bhref="(https://cutestockfootage\.com/stock-footage/[^"]+)"[^>]*>"#,
    )
    .expect("cutestock link regex")
});
static CUTESTOCK_TAG_TITLE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?is)\btitle="([^"]+)""#).expect("cutestock title regex"));
static CUTESTOCK_IMG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?is)<img\b[^>]*\bsrc="(https://cutestockfootage\.com/wp-content/uploads/[^"]+)""#,
    )
    .expect("cutestock image regex")
});
static META_WIDTH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<meta\b[^>]*\bitemprop=["']width["'][^>]*\bcontent=["'](\d+)["']"#)
        .expect("video width regex")
});
static META_HEIGHT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<meta\b[^>]*\bitemprop=["']height["'][^>]*\bcontent=["'](\d+)["']"#)
        .expect("video height regex")
});

static ISO_SOURCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?is)<source\b[^>]*\bsrc="(https://isorepublic\.com/wp-content/uploads/[^"]+\.mp4)"[^>]*>"#,
    )
    .expect("isorepublic source regex")
});
static ISO_META_URL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?is)<meta\b[^>]*\bitemprop=["']contentUrl["'][^>]*\bcontent=["'](https://isorepublic\.com/[^"']+\.mp4)["']"#,
    )
    .expect("isorepublic meta url regex")
});

async fn fetch_moewalls(
    client: &reqwest::Client,
    query: &str,
    page: u32,
    filter: QualityFilter,
) -> Result<Vec<DiscoverItem>, String> {
    let base = if page <= 1 {
        "https://moewalls.com/".to_string()
    } else {
        format!("https://moewalls.com/page/{page}/")
    };
    let mut url = reqwest::Url::parse(&base).map_err(|e| format!("bad source URL: {e}"))?;
    url.query_pairs_mut().append_pair("s", query);
    let Some(html) = fetch_html_opt(client, url).await? else {
        return Ok(Vec::new());
    };
    Ok(parse_moewalls(&html, filter))
}

async fn fetch_wallpaperwaifu(
    client: &reqwest::Client,
    query: &str,
    page: u32,
    filter: QualityFilter,
) -> Result<Vec<DiscoverItem>, String> {
    let base = if page <= 1 {
        "https://wallpaperwaifu.com/".to_string()
    } else {
        format!("https://wallpaperwaifu.com/page/{page}/")
    };
    let mut url = reqwest::Url::parse(&base).map_err(|e| format!("bad source URL: {e}"))?;
    url.query_pairs_mut().append_pair("s", query);
    let Some(html) = fetch_html_opt(client, url).await? else {
        return Ok(Vec::new());
    };
    Ok(parse_wallpaperwaifu(&html, filter))
}

async fn fetch_motionbgs(
    client: &reqwest::Client,
    query: &str,
    page: u32,
    filter: QualityFilter,
) -> Result<Vec<DiscoverItem>, String> {
    if matches!(
        filter,
        QualityFilter::Hd720 | QualityFilter::Qhd2k | QualityFilter::Uhd8k
    ) {
        return Ok(Vec::new());
    }
    let raw_client = http_client_no_redirect()?;
    let mut url = reqwest::Url::parse("https://motionbgs.com/search")
        .map_err(|e| format!("bad source URL: {e}"))?;
    url.query_pairs_mut()
        .append_pair("q", query)
        .append_pair("page", &page.to_string());
    let response = raw_client
        .get(url.clone())
        .timeout(Duration::from_secs(SEARCH_TIMEOUT_SECS))
        .header(reqwest::header::ACCEPT, "text/html,application/xhtml+xml")
        .header(reqwest::header::REFERER, site_root("motionbgs.com"))
        .send()
        .await
        .map_err(|e| format!("request failed: {e}"))?;
    let code = response.status().as_u16();
    let target = if (300..400).contains(&code) {
        let location = response
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default();
        if location.is_empty() {
            return Err(format!(
                "the site answered HTTP {code} without a redirect target"
            ));
        }
        let joined = url
            .join(location)
            .map_err(|_| "the site returned an invalid redirect".to_string())?;
        if joined.scheme() != "https" || joined.host_str() != Some("motionbgs.com") {
            return Err("the site redirected to an unsupported host".to_string());
        }
        if joined.path().starts_with("/tag:") {
            let base = joined.path().trim_end_matches('/');
            let path = if page > 1 {
                format!("{base}/{page}/")
            } else {
                format!("{base}/")
            };
            reqwest::Url::parse(&format!("https://motionbgs.com{path}"))
                .map_err(|e| format!("invalid redirect target: {e}"))?
        } else {
            joined
        }
    } else if (200..300).contains(&code) {
        let body = response
            .text()
            .await
            .map_err(|e| format!("could not read the response: {e}"))?;
        return Ok(parse_motionbgs(&body, filter));
    } else if code == 404 {
        return Ok(Vec::new());
    } else {
        return Err(format!("the site answered HTTP {code}"));
    };
    let Some(html) = fetch_html_opt(client, target).await? else {
        return Ok(Vec::new());
    };
    Ok(parse_motionbgs(&html, filter))
}

async fn fetch_vidsplay(
    client: &reqwest::Client,
    query: &str,
    page: u32,
    filter: QualityFilter,
) -> Result<Vec<DiscoverItem>, String> {
    if !matches!(filter, QualityFilter::All | QualityFilter::FullHd1080) {
        return Ok(Vec::new());
    }
    let mut url = reqwest::Url::parse("https://www.vidsplay.com/wp-json/wp/v2/posts")
        .map_err(|e| format!("bad source URL: {e}"))?;
    url.query_pairs_mut()
        .append_pair("search", query)
        .append_pair("page", &page.to_string())
        .append_pair("per_page", "24")
        .append_pair("_embed", "wp:featuredmedia")
        .append_pair(
            "_fields",
            "id,slug,link,title,featured_media,_links,_embedded",
        );
    let (code, body) =
        fetch_text(client, url, "application/json, text/plain;q=0.9, */*;q=0.8").await?;
    if (200..300).contains(&code) {
        return parse_vidsplay(&body, filter);
    }
    if code == 400 && body.contains("rest_post_invalid_page_number") {
        return Ok(Vec::new());
    }
    Err(format!("the site answered HTTP {code}"))
}

async fn fetch_cutestock(
    client: &reqwest::Client,
    query: &str,
    page: u32,
    filter: QualityFilter,
) -> Result<Vec<DiscoverItem>, String> {
    let mut slug = slugify(query);
    if slug.is_empty() {
        slug = "abstract".to_string();
    }
    let base = if page <= 1 {
        format!("https://cutestockfootage.com/search/{slug}/")
    } else {
        format!("https://cutestockfootage.com/search/{slug}/page/{page}/")
    };
    let url = reqwest::Url::parse(&base).map_err(|e| format!("bad source URL: {e}"))?;
    let Some(html) = fetch_html_opt(client, url).await? else {
        return Ok(Vec::new());
    };
    Ok(parse_cutestock(&html, filter))
}

async fn fetch_isorepublic(
    client: &reqwest::Client,
    query: &str,
    page: u32,
    filter: QualityFilter,
) -> Result<Vec<DiscoverItem>, String> {
    if filter != QualityFilter::All {
        return Ok(Vec::new());
    }
    let mut url = reqwest::Url::parse("https://isorepublic.com/wp-json/wp/v2/video_post")
        .map_err(|e| format!("bad source URL: {e}"))?;
    url.query_pairs_mut()
        .append_pair("search", query)
        .append_pair("page", &page.to_string())
        .append_pair("per_page", "24")
        .append_pair("_embed", "wp:featuredmedia")
        .append_pair(
            "_fields",
            "id,slug,link,title,featured_media,_links,_embedded",
        );
    let (code, body) =
        fetch_text(client, url, "application/json, text/plain;q=0.9, */*;q=0.8").await?;
    if (200..300).contains(&code) {
        return parse_isorepublic(&body);
    }
    if code == 400 && body.contains("rest_post_invalid_page_number") {
        return Ok(Vec::new());
    }
    Err(format!("the site answered HTTP {code}"))
}

async fn fetch_nasa(
    client: &reqwest::Client,
    query: &str,
    page: u32,
    filter: QualityFilter,
) -> Result<Vec<DiscoverItem>, String> {
    let variant = match filter {
        QualityFilter::All | QualityFilter::FullHd1080 => "large",
        QualityFilter::Hd720 => "medium",
        _ => return Ok(Vec::new()),
    };
    let mut url = reqwest::Url::parse("https://images-api.nasa.gov/search")
        .map_err(|e| format!("bad source URL: {e}"))?;
    url.query_pairs_mut()
        .append_pair("media_type", "video")
        .append_pair("q", query)
        .append_pair("page", &page.to_string())
        .append_pair("page_size", "24");
    let (code, body) =
        fetch_text(client, url, "application/json, text/plain;q=0.9, */*;q=0.8").await?;
    if (200..300).contains(&code) {
        return parse_nasa(&body, variant);
    }
    if code == 400 || code == 404 {
        return Ok(Vec::new());
    }
    Err(format!("the site answered HTTP {code}"))
}

async fn fetch_mixkit(
    client: &reqwest::Client,
    query: &str,
    page: u32,
    filter: QualityFilter,
) -> Result<Vec<DiscoverItem>, String> {
    if !matches!(
        filter,
        QualityFilter::All | QualityFilter::Hd720 | QualityFilter::FullHd1080
    ) {
        return Ok(Vec::new());
    }
    let slug = slugify(query);
    let slug = if slug.is_empty() {
        "abstract".to_string()
    } else {
        slug
    };
    let mut url = reqwest::Url::parse("https://mixkit.co/free-stock-video/discover")
        .map_err(|e| format!("bad source URL: {e}"))?;
    url.path_segments_mut()
        .map_err(|_| "bad source URL path".to_string())?
        .push(&slug);
    url.query_pairs_mut().append_pair("page", &page.to_string());

    let html = fetch_html(client, url).await?;
    Ok(parse_mixkit(&html, filter))
}

async fn fetch_coverr(
    client: &reqwest::Client,
    query: &str,
    filter: QualityFilter,
) -> Result<Vec<DiscoverItem>, String> {
    if !matches!(
        filter,
        QualityFilter::All | QualityFilter::Hd720 | QualityFilter::FullHd1080
    ) {
        return Ok(Vec::new());
    }
    let mut url =
        reqwest::Url::parse("https://coverr.co/s").map_err(|e| format!("bad source URL: {e}"))?;
    url.query_pairs_mut().append_pair("q", query);
    let html = fetch_html(client, url).await?;
    Ok(parse_coverr(&html, filter))
}

async fn fetch_desktophut(
    client: &reqwest::Client,
    query: &str,
    page: u32,
    filter: QualityFilter,
) -> Result<Vec<DiscoverItem>, String> {
    if !matches!(filter, QualityFilter::All | QualityFilter::Hd720) {
        return Ok(Vec::new());
    }
    let mut slug = slugify(query);
    if slug.is_empty() {
        slug = "abstract".to_string();
    }
    let mut url = reqwest::Url::parse("https://www.desktophut.com/search")
        .map_err(|e| format!("bad source URL: {e}"))?;
    url.path_segments_mut()
        .map_err(|_| "bad source URL path".to_string())?
        .push(&slug);
    url.query_pairs_mut().append_pair("page", &page.to_string());
    let html = fetch_html(client, url).await?;
    Ok(parse_desktophut(&html, filter))
}

async fn fetch_livewallpapers(
    client: &reqwest::Client,
    query: &str,
    page: u32,
    filter: QualityFilter,
) -> Result<Vec<DiscoverItem>, String> {
    if filter == QualityFilter::Hd720 {
        return Ok(Vec::new());
    }
    let search = if query.trim().is_empty() {
        "abstract"
    } else {
        query.trim()
    };
    let mut url = reqwest::Url::parse("https://livewallpapers4free.com/wp-json/wp/v2/posts")
        .map_err(|e| format!("bad source URL: {e}"))?;
    // Filtered requests ask for more posts because only some entries have
    // 2K/8K downloads or an HD (H.264) file.
    let per_page = if filter == QualityFilter::All {
        "24"
    } else {
        "36"
    };
    url.query_pairs_mut()
        .append_pair("search", search)
        .append_pair("page", &page.to_string())
        .append_pair("per_page", per_page)
        .append_pair("orderby", "relevance")
        .append_pair("_embed", "wp:featuredmedia")
        .append_pair(
            "_fields",
            "id,slug,link,title,content,featured_media,_links,_embedded",
        );
    let (code, body) =
        fetch_text(client, url, "application/json, text/plain;q=0.9, */*;q=0.8").await?;
    if (200..300).contains(&code) {
        return parse_livewallpapers(&body, filter);
    }
    if code == 400 && body.contains("rest_post_invalid_page_number") {
        return Ok(Vec::new());
    }
    Err(format!("the site answered HTTP {code}"))
}

fn parse_mixkit(html: &str, filter: QualityFilter) -> Vec<DiscoverItem> {
    let variant = match filter {
        QualityFilter::All | QualityFilter::Hd720 => "720",
        QualityFilter::FullHd1080 => "1080",
        _ => return Vec::new(),
    };
    let quality_label = format!("{variant}p");
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for part in html
        .split("data-algolia-analytics-object-id=\"video-")
        .skip(1)
    {
        let raw_id = part.split('"').next().unwrap_or("").trim();
        if raw_id.is_empty() || !raw_id.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let id = format!("mixkit:{raw_id}");
        if !seen.insert(id.clone()) {
            continue;
        }

        let title = first_capture(&MIXKIT_TITLE, part)
            .or_else(|| first_capture(&MIXKIT_OLD_TITLE, part))
            .or_else(|| first_capture(&MIXKIT_ALT, part))
            .map(|s| clean_text(&s))
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }

        let description = first_capture(&MIXKIT_DESCRIPTION, part)
            .or_else(|| first_capture(&MIXKIT_OLD_DESCRIPTION, part))
            .map(|s| clean_text(&s))
            .unwrap_or_default();

        let thumbnail_url = first_capture(&MIXKIT_THUMB, part)
            .map(|s| decode_entities(s.trim()))
            .filter(|s| s.starts_with("https://"))
            .unwrap_or_else(|| {
                format!("https://assets.mixkit.co/videos/{raw_id}/{raw_id}-thumb-360-0.jpg")
            });

        let preview_url = first_capture(&MIXKIT_VIDEO, part)
            .map(|s| decode_entities(s.trim()))
            .filter(|s| s.starts_with("https://"))
            .unwrap_or_else(|| {
                format!("https://assets.mixkit.co/videos/{raw_id}/{raw_id}-360.mp4")
            });

        let page_url = match first_capture(&MIXKIT_PAGE, part) {
            Some(path) if path.starts_with("http") => path,
            Some(path) if path.starts_with('/') => format!("https://mixkit.co{path}"),
            Some(path) => format!("https://mixkit.co/{path}"),
            None => "https://mixkit.co/free-stock-video/".to_string(),
        };

        let download_url =
            format!("https://assets.mixkit.co/videos/{raw_id}/{raw_id}-{variant}.mp4");

        items.push(DiscoverItem {
            id,
            title,
            description,
            source: "Mixkit".to_string(),
            thumbnail_url,
            preview_url,
            download_url,
            page_url,
            quality: quality_label.clone(),
        });
    }
    items
}

fn parse_coverr(html: &str, filter: QualityFilter) -> Vec<DiscoverItem> {
    let download_variant = match filter {
        QualityFilter::All | QualityFilter::FullHd1080 => "1080p",
        QualityFilter::Hd720 => "720p",
        _ => return Vec::new(),
    };
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for card in COVERR_CARD.find_iter(html).map(|m| m.as_str()) {
        let Some(video_src) = first_capture(&COVERR_VIDEO, card) else {
            continue;
        };
        let video_src = decode_entities(video_src.trim());
        if !video_src.starts_with("https://cdn.coverr.co/videos/") {
            continue;
        }

        let Some(base) = ["/360p.mp4", "/720p.mp4", "/1080p.mp4"]
            .iter()
            .find_map(|suffix| video_src.strip_suffix(suffix))
        else {
            continue;
        };
        let base = base.trim_end_matches('/');
        let Some(slug) = base.strip_prefix("https://cdn.coverr.co/videos/") else {
            continue;
        };
        let slug = slug.trim_matches('/');
        let slug_lower = slug.to_ascii_lowercase();
        if slug.is_empty() || slug_lower.contains("premium") || slug_lower.contains("watermark") {
            continue;
        }

        let id = format!("coverr:{slug}");
        if !seen.insert(id.clone()) {
            continue;
        }

        let title = first_capture(&COVERR_TITLE, card)
            .or_else(|| first_capture(&COVERR_ALT, card))
            .map(|s| clean_text(&s))
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }

        let page_url = match first_capture(&COVERR_HREF, card) {
            Some(href) if href.starts_with("http") => href,
            Some(href) if href.starts_with('/') => format!("https://coverr.co{href}"),
            Some(href) => format!("https://coverr.co/{href}"),
            None => "https://coverr.co/".to_string(),
        };

        items.push(DiscoverItem {
            id,
            title,
            description: String::new(),
            source: "Coverr".to_string(),
            thumbnail_url: format!("{base}/thumbnail?width=520"),
            preview_url: format!("{base}/360p.mp4"),
            download_url: format!("{base}/{download_variant}.mp4"),
            page_url,
            quality: download_variant.to_string(),
        });
    }
    items
}

fn parse_desktophut(html: &str, filter: QualityFilter) -> Vec<DiscoverItem> {
    if !matches!(filter, QualityFilter::All | QualityFilter::Hd720) {
        return Vec::new();
    }
    let starts: Vec<(usize, String)> = DESKTOPHUT_CARD_START
        .captures_iter(html)
        .filter_map(|caps| {
            let start = caps.get(0)?.start();
            Some((start, caps.get(1)?.as_str().to_string()))
        })
        .collect();

    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for (index, (start, href)) in starts.iter().enumerate() {
        let end = starts
            .get(index + 1)
            .map(|(next_start, _)| *next_start)
            .unwrap_or(html.len());
        let card = &html[*start..end];
        let href = href.trim();
        let candidate = if href.starts_with("https://") {
            href.to_string()
        } else if href.starts_with("http://") {
            href.replacen("http://", "https://", 1)
        } else if href.starts_with('/') {
            format!("https://www.desktophut.com{href}")
        } else {
            format!("https://www.desktophut.com/{href}")
        };
        let Ok(page_url) = reqwest::Url::parse(&candidate) else {
            continue;
        };
        if page_url.scheme() != "https"
            || !matches!(
                page_url.host_str(),
                Some("www.desktophut.com" | "desktophut.com")
            )
        {
            continue;
        }
        let slug = page_url.path().trim_matches('/').to_string();
        if slug.is_empty() {
            continue;
        }
        let id = format!("desktophut:{slug}");
        if !seen.insert(id.clone()) {
            continue;
        }

        let title = first_capture(&DESKTOPHUT_CARD_TITLE, card)
            .or_else(|| first_capture(&DESKTOPHUT_CARD_ATTR_TITLE, card))
            .map(|s| clean_text(&s))
            .map(|s| {
                s.trim_end_matches(" — animated wallpaper")
                    .trim_end_matches(" - animated wallpaper")
                    .trim()
                    .to_string()
            })
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let Some(thumbnail_url) = first_capture(&DESKTOPHUT_IMG, card)
            .map(|s| decode_entities(s.trim()))
            .filter(|s| s.starts_with("https://"))
        else {
            continue;
        };
        let preview_url = first_capture(&DESKTOPHUT_PREVIEW, card)
            .map(|s| decode_entities(s.trim()))
            .filter(|s| s.starts_with("https://") && s.to_ascii_lowercase().ends_with(".mp4"))
            .unwrap_or_default();
        let res_label = first_capture(&DESKTOPHUT_RES, card)
            .map(|s| clean_text(&s))
            .unwrap_or_default();
        let description = if res_label.is_empty() {
            "Wallpaper Engine scene · MP4 is the 720p web preview".to_string()
        } else {
            format!("Wallpaper Engine scene ({res_label}) · MP4 is the 720p web preview")
        };

        let page_url = page_url.to_string();
        items.push(DiscoverItem {
            id,
            title,
            description,
            source: "DesktopHut".to_string(),
            thumbnail_url,
            preview_url,
            download_url: page_url.clone(),
            page_url,
            quality: "720p".to_string(),
        });
    }
    items
}

fn parse_livewallpapers(json: &str, filter: QualityFilter) -> Result<Vec<DiscoverItem>, String> {
    let value: Value = serde_json::from_str(json)
        .map_err(|_| "the site returned an unexpected response".to_string())?;
    let Some(posts) = value.as_array() else {
        return Err("the site returned an unexpected response".to_string());
    };

    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for post in posts {
        let Some(slug) = post.get("slug").and_then(Value::as_str) else {
            continue;
        };
        if slug.is_empty() {
            continue;
        }
        let id = format!("lw4free:{slug}");
        if !seen.insert(id.clone()) {
            continue;
        }
        let Some(link) = post.get("link").and_then(Value::as_str) else {
            continue;
        };
        let Ok(page_url) = reqwest::Url::parse(link) else {
            continue;
        };
        if page_url.scheme() != "https"
            || !matches!(
                page_url.host_str(),
                Some("livewallpapers4free.com" | "www.livewallpapers4free.com")
            )
        {
            continue;
        }
        let title = post
            .pointer("/title/rendered")
            .and_then(Value::as_str)
            .map(clean_text)
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }

        let content = post
            .pointer("/content/rendered")
            .and_then(Value::as_str)
            .unwrap_or("");
        // Slots: HD (1080p, H.264), 2K, 4K, 8K (all HEVC on that site).
        let mut variants: [Option<String>; 4] = [None, None, None, None];
        for caps in LW_DOWNLOAD_LINK.captures_iter(content) {
            let href = decode_entities(caps[1].trim());
            let text = caps[2].to_ascii_lowercase();
            let slot = if text.contains("hd-live") {
                0
            } else if text.contains("2k-live") {
                1
            } else if text.contains("4k-live") {
                2
            } else if text.contains("8k-live") {
                3
            } else {
                continue;
            };
            if variants[slot].is_none() {
                variants[slot] = Some(href);
            }
        }
        let chosen = match filter {
            QualityFilter::All => [0usize, 1, 2, 3]
                .into_iter()
                .find(|&slot| variants[slot].is_some()),
            QualityFilter::Hd720 => None,
            QualityFilter::FullHd1080 => variants[0].as_ref().map(|_| 0),
            QualityFilter::Qhd2k => variants[1].as_ref().map(|_| 1),
            QualityFilter::Uhd4k => variants[2].as_ref().map(|_| 2),
            QualityFilter::Uhd8k => variants[3].as_ref().map(|_| 3),
        };
        let Some(slot) = chosen else {
            continue;
        };
        let Some(download_url) = variants[slot].clone() else {
            continue;
        };
        let quality = ["1080p", "2K", "4K", "8K"][slot];
        let description = if slot == 0 {
            String::new()
        } else {
            "HEVC (H.265) · needs the HEVC codec in Windows".to_string()
        };
        let Some(thumbnail_url) = lw_thumbnail(post) else {
            continue;
        };

        items.push(DiscoverItem {
            id,
            title,
            description,
            source: "LiveWallpapers4Free".to_string(),
            thumbnail_url,
            // The inline clip on that site is often HEVC, which WebView2 may not
            // decode; show the still thumbnail instead of a broken preview.
            preview_url: String::new(),
            download_url,
            page_url: page_url.to_string(),
            quality: quality.to_string(),
        });
    }
    Ok(items)
}

fn wp_embedded_thumbnail(post: &Value, preferred_sizes: &[&str]) -> Option<String> {
    let media = post.get("_embedded")?.get("wp:featuredmedia")?.get(0)?;
    if let Some(sizes) = media.pointer("/media_details/sizes") {
        for key in preferred_sizes {
            if let Some(url) = sizes
                .get(*key)
                .and_then(|size| size.get("source_url"))
                .and_then(Value::as_str)
            {
                let url = decode_entities(url.trim());
                if url.starts_with("https://") {
                    return Some(url);
                }
            }
        }
    }
    media
        .get("source_url")
        .and_then(Value::as_str)
        .map(|url| decode_entities(url.trim()))
        .filter(|url| url.starts_with("https://"))
}

fn lw_thumbnail(post: &Value) -> Option<String> {
    wp_embedded_thumbnail(post, &["medium_large", "enjoyvideo_post_thumb", "large"])
}

fn card_slices<'a>(html: &'a str, start: &Regex) -> Vec<&'a str> {
    let starts: Vec<usize> = start.find_iter(html).map(|m| m.start()).collect();
    starts
        .iter()
        .enumerate()
        .map(|(index, &begin)| {
            let end = starts.get(index + 1).copied().unwrap_or(html.len());
            &html[begin..end]
        })
        .collect()
}

fn quality_from_dimensions(width: u32, height: u32) -> Option<&'static str> {
    if width == 0 || height == 0 {
        return None;
    }
    if width >= 7680 || height >= 4320 {
        Some("8K")
    } else if width >= 3840 || height >= 2160 {
        Some("4K")
    } else if width >= 2560 || height >= 1440 {
        Some("2K")
    } else if width >= 1920 || height >= 1080 {
        Some("1080p")
    } else if width >= 1280 || height >= 720 {
        Some("720p")
    } else {
        Some("SD")
    }
}

fn quality_matches(quality: &str, filter: QualityFilter) -> bool {
    match filter {
        QualityFilter::All => true,
        QualityFilter::Hd720 => quality == "720p",
        QualityFilter::FullHd1080 => quality == "1080p",
        QualityFilter::Qhd2k => quality == "2K",
        QualityFilter::Uhd4k => quality == "4K",
        QualityFilter::Uhd8k => quality == "8K",
    }
}

fn parse_moewalls(html: &str, filter: QualityFilter) -> Vec<DiscoverItem> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for card in card_slices(html, &MOE_CARD_START) {
        let Some(caps) = MOE_LINK_TITLE.captures(card) else {
            continue;
        };
        let href = decode_entities(caps[1].trim());
        let Ok(page_url) = reqwest::Url::parse(&href) else {
            continue;
        };
        if page_url.scheme() != "https"
            || !matches!(
                page_url.host_str(),
                Some("moewalls.com" | "www.moewalls.com")
            )
        {
            continue;
        }
        let slug = page_url.path().trim_matches('/').to_string();
        if slug.is_empty() {
            continue;
        }
        let title = clean_text(&caps[2]);
        if title.is_empty() {
            continue;
        }
        let Some(res) = CARD_RESOLUTION.captures(card) else {
            continue;
        };
        let Some(width) = res.get(1).and_then(|m| m.as_str().parse::<u32>().ok()) else {
            continue;
        };
        let Some(height) = res.get(2).and_then(|m| m.as_str().parse::<u32>().ok()) else {
            continue;
        };
        let Some(quality) = quality_from_dimensions(width, height) else {
            continue;
        };
        if !quality_matches(quality, filter) {
            continue;
        }
        let Some(thumbnail_url) = first_capture(&MOE_IMG, card)
            .map(|s| decode_entities(s.trim()))
            .filter(|s| s.starts_with("https://"))
        else {
            continue;
        };
        let id = format!("moe:{slug}");
        if !seen.insert(id.clone()) {
            continue;
        }
        let page_url = page_url.to_string();
        items.push(DiscoverItem {
            id,
            title,
            description: String::new(),
            source: "MoeWalls".to_string(),
            thumbnail_url,
            preview_url: String::new(),
            download_url: page_url.clone(),
            page_url,
            quality: quality.to_string(),
        });
    }
    items
}

fn parse_wallpaperwaifu(html: &str, filter: QualityFilter) -> Vec<DiscoverItem> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for card in card_slices(html, &WAIFU_CARD_START) {
        let Some(caps) = WAIFU_LINK_TITLE.captures(card) else {
            continue;
        };
        let href = decode_entities(caps[1].trim());
        let Ok(page_url) = reqwest::Url::parse(&href) else {
            continue;
        };
        if page_url.scheme() != "https"
            || !matches!(
                page_url.host_str(),
                Some("wallpaperwaifu.com" | "www.wallpaperwaifu.com")
            )
        {
            continue;
        }
        let slug = page_url.path().trim_matches('/').to_string();
        if slug.is_empty() {
            continue;
        }
        let mut title = clean_text(&caps[2]);
        if title.is_empty() {
            title = first_capture(&WAIFU_CAPTION, card)
                .map(|s| clean_text(&s))
                .unwrap_or_default();
        }
        if title.is_empty() {
            continue;
        }
        let Some(res) = CARD_RESOLUTION.captures(card) else {
            continue;
        };
        let Some(width) = res.get(1).and_then(|m| m.as_str().parse::<u32>().ok()) else {
            continue;
        };
        let Some(height) = res.get(2).and_then(|m| m.as_str().parse::<u32>().ok()) else {
            continue;
        };
        let Some(quality) = quality_from_dimensions(width, height) else {
            continue;
        };
        if !quality_matches(quality, filter) {
            continue;
        }
        let Some(thumbnail_url) = first_capture(&WAIFU_IMG, card)
            .map(|s| decode_entities(s.trim()))
            .filter(|s| s.starts_with("https://"))
        else {
            continue;
        };
        let id = format!("waifu:{slug}");
        if !seen.insert(id.clone()) {
            continue;
        }
        let page_url = page_url.to_string();
        items.push(DiscoverItem {
            id,
            title,
            description: String::new(),
            source: "WallpaperWaifu".to_string(),
            thumbnail_url,
            preview_url: String::new(),
            download_url: page_url.clone(),
            page_url,
            quality: quality.to_string(),
        });
    }
    items
}

fn parse_motionbgs(html: &str, filter: QualityFilter) -> Vec<DiscoverItem> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for caps in MOTIONBGS_CARD.captures_iter(html) {
        let title = clean_text(&caps[1]);
        if title.is_empty() {
            continue;
        }
        let slug = caps[2].trim();
        let body = caps.get(3).map(|m| m.as_str()).unwrap_or_default();
        let Some(img) = first_capture(&MOTIONBGS_IMG, body) else {
            continue;
        };
        let Some(media) = MOTIONBGS_MEDIA.captures(&img) else {
            continue;
        };
        let Some(media_id) = media.get(1).map(|m| m.as_str()) else {
            continue;
        };
        let Some(stem) = media.get(2).map(|m| m.as_str()) else {
            continue;
        };
        let quality_tag = first_capture(&MOTIONBGS_FRM, body).unwrap_or_default();
        let has_4k = quality_tag.to_ascii_lowercase().contains("4k");
        let chosen = match filter {
            QualityFilter::All => {
                if has_4k {
                    Some(("4k", "4K"))
                } else {
                    Some(("hd", "1080p"))
                }
            }
            QualityFilter::FullHd1080 => Some(("hd", "1080p")),
            QualityFilter::Uhd4k => {
                if has_4k {
                    Some(("4k", "4K"))
                } else {
                    None
                }
            }
            QualityFilter::Hd720 | QualityFilter::Qhd2k | QualityFilter::Uhd8k => None,
        };
        let Some((variant, quality)) = chosen else {
            continue;
        };
        let id = format!("motionbgs:{media_id}");
        if !seen.insert(id.clone()) {
            continue;
        }
        let thumbnail_url = format!("https://motionbgs.com{img}");
        let preview_url = format!("https://motionbgs.com/media/{media_id}/{stem}.960x540.mp4");
        let page_url = format!("https://motionbgs.com{slug}");
        let download_url = format!("https://motionbgs.com/dl/{variant}/{media_id}/");
        items.push(DiscoverItem {
            id,
            title,
            description: String::new(),
            source: "MotionBGs".to_string(),
            thumbnail_url,
            preview_url,
            download_url,
            page_url,
            quality: quality.to_string(),
        });
    }
    items
}

fn parse_vidsplay(json: &str, filter: QualityFilter) -> Result<Vec<DiscoverItem>, String> {
    if !matches!(filter, QualityFilter::All | QualityFilter::FullHd1080) {
        return Ok(Vec::new());
    }
    let value: Value = serde_json::from_str(json)
        .map_err(|_| "the site returned an unexpected response".to_string())?;
    let Some(posts) = value.as_array() else {
        return Err("the site returned an unexpected response".to_string());
    };
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for post in posts {
        let Some(slug) = post.get("slug").and_then(Value::as_str) else {
            continue;
        };
        if slug.is_empty() {
            continue;
        }
        let Some(link) = post.get("link").and_then(Value::as_str) else {
            continue;
        };
        let Ok(page_url) = reqwest::Url::parse(link) else {
            continue;
        };
        if page_url.scheme() != "https"
            || !matches!(
                page_url.host_str(),
                Some("vidsplay.com" | "www.vidsplay.com")
            )
        {
            continue;
        }
        let title = post
            .pointer("/title/rendered")
            .and_then(Value::as_str)
            .map(clean_text)
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let Some(thumbnail_url) =
            wp_embedded_thumbnail(post, &["medium_large", "large", "post-thumbnail"])
        else {
            continue;
        };
        let id = format!("vidsplay:{slug}");
        if !seen.insert(id.clone()) {
            continue;
        }
        let page_url = page_url.to_string();
        items.push(DiscoverItem {
            id,
            title,
            description: String::new(),
            source: "Vidsplay".to_string(),
            thumbnail_url,
            preview_url: String::new(),
            download_url: page_url.clone(),
            page_url,
            quality: "1080p".to_string(),
        });
    }
    Ok(items)
}

fn parse_cutestock(html: &str, filter: QualityFilter) -> Vec<DiscoverItem> {
    if !matches!(filter, QualityFilter::All | QualityFilter::FullHd1080) {
        return Vec::new();
    }
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for card in CUTESTOCK_CARD.find_iter(html).map(|m| m.as_str()) {
        let Some(link_caps) = CUTESTOCK_LINK.captures(card) else {
            continue;
        };
        let href = decode_entities(link_caps[1].trim());
        let Ok(page_url) = reqwest::Url::parse(&href) else {
            continue;
        };
        if page_url.scheme() != "https"
            || !matches!(
                page_url.host_str(),
                Some("cutestockfootage.com" | "www.cutestockfootage.com")
            )
        {
            continue;
        }
        let tag = link_caps.get(0).map(|m| m.as_str()).unwrap_or_default();
        let title = first_capture(&CUTESTOCK_TAG_TITLE, tag)
            .map(|s| clean_text(&s))
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let width = first_capture(&META_WIDTH, card).and_then(|s| s.parse::<u32>().ok());
        let height = first_capture(&META_HEIGHT, card).and_then(|s| s.parse::<u32>().ok());
        let Some(quality) = width
            .zip(height)
            .and_then(|(w, h)| quality_from_dimensions(w, h))
        else {
            continue;
        };
        if !quality_matches(quality, filter) {
            continue;
        }
        let Some(thumbnail_url) =
            first_capture(&CUTESTOCK_IMG, card).map(|s| decode_entities(s.trim()))
        else {
            continue;
        };
        let slug = page_url.path().trim_matches('/').to_string();
        if slug.is_empty() {
            continue;
        }
        let id = format!("cutestock:{slug}");
        if !seen.insert(id.clone()) {
            continue;
        }
        let page_url = page_url.to_string();
        items.push(DiscoverItem {
            id,
            title,
            description: String::new(),
            source: "Cutestock Footage".to_string(),
            thumbnail_url,
            preview_url: String::new(),
            download_url: page_url.clone(),
            page_url,
            quality: quality.to_string(),
        });
    }
    items
}

fn parse_isorepublic(json: &str) -> Result<Vec<DiscoverItem>, String> {
    let value: Value = serde_json::from_str(json)
        .map_err(|_| "the site returned an unexpected response".to_string())?;
    let Some(posts) = value.as_array() else {
        return Err("the site returned an unexpected response".to_string());
    };
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for post in posts {
        let Some(slug) = post.get("slug").and_then(Value::as_str) else {
            continue;
        };
        if slug.is_empty() {
            continue;
        }
        let Some(link) = post.get("link").and_then(Value::as_str) else {
            continue;
        };
        let Ok(page_url) = reqwest::Url::parse(link) else {
            continue;
        };
        if page_url.scheme() != "https"
            || !matches!(
                page_url.host_str(),
                Some("isorepublic.com" | "www.isorepublic.com")
            )
        {
            continue;
        }
        let title = post
            .pointer("/title/rendered")
            .and_then(Value::as_str)
            .map(clean_text)
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let Some(thumbnail_url) = wp_embedded_thumbnail(post, &["medium_large", "large"]) else {
            continue;
        };
        let id = format!("isorepublic:{slug}");
        if !seen.insert(id.clone()) {
            continue;
        }
        let page_url = page_url.to_string();
        items.push(DiscoverItem {
            id,
            title,
            description: String::new(),
            source: "ISO Republic".to_string(),
            thumbnail_url,
            preview_url: String::new(),
            download_url: page_url.clone(),
            page_url,
            // The WP listing does not expose clip dimensions; details are
            // resolved on the page when downloading. Keep this source in All.
            quality: "HD".to_string(),
        });
    }
    Ok(items)
}

fn nasa_asset_url(nasa_id: &str, variant: &str) -> Result<String, String> {
    let mut url = reqwest::Url::parse("https://images-assets.nasa.gov/")
        .map_err(|e| format!("bad source URL: {e}"))?;
    {
        let mut segments = url
            .path_segments_mut()
            .map_err(|_| "bad source URL path".to_string())?;
        segments
            .pop_if_empty()
            .push("video")
            .push(nasa_id)
            .push(&format!("{nasa_id}~{variant}.mp4"));
    }
    Ok(url.to_string())
}

fn nasa_page_url(nasa_id: &str) -> Result<String, String> {
    let mut url = reqwest::Url::parse("https://images.nasa.gov/")
        .map_err(|e| format!("bad source URL: {e}"))?;
    {
        let mut segments = url
            .path_segments_mut()
            .map_err(|_| "bad source URL path".to_string())?;
        segments.pop_if_empty().push("details").push(nasa_id);
    }
    Ok(url.to_string())
}

fn parse_nasa(json: &str, variant: &str) -> Result<Vec<DiscoverItem>, String> {
    let value: Value = serde_json::from_str(json)
        .map_err(|_| "the site returned an unexpected response".to_string())?;
    let Some(entries) = value.pointer("/collection/items").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let quality = if variant == "large" { "1080p" } else { "720p" };
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for entry in entries {
        let Some(data) = entry.pointer("/data/0") else {
            continue;
        };
        let Some(nasa_id) = data.get("nasa_id").and_then(Value::as_str).map(str::trim) else {
            continue;
        };
        if nasa_id.is_empty() {
            continue;
        }
        let title = data
            .get("title")
            .and_then(Value::as_str)
            .map(clean_text)
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        let Some(thumbnail_url) = entry
            .pointer("/links/0/href")
            .and_then(Value::as_str)
            .map(|s| decode_entities(s.trim()))
            .and_then(|url| reqwest::Url::parse(&url).ok())
            .filter(|parsed| {
                parsed.scheme() == "https" && parsed.host_str() == Some("images-assets.nasa.gov")
            })
            .map(|parsed| parsed.to_string())
        else {
            continue;
        };
        let id = format!("nasa:{nasa_id}");
        if !seen.insert(id.clone()) {
            continue;
        }
        let Ok(download_url) = nasa_asset_url(nasa_id, variant) else {
            continue;
        };
        let Ok(page_url) = nasa_page_url(nasa_id) else {
            continue;
        };
        let raw_description = data
            .get("description")
            .and_then(Value::as_str)
            .map(clean_text)
            .unwrap_or_default();
        let mut description: String = raw_description.chars().take(220).collect();
        if raw_description.chars().count() > 220 {
            description.push('…');
        }
        items.push(DiscoverItem {
            id,
            title,
            description,
            source: "NASA".to_string(),
            thumbnail_url,
            preview_url: String::new(),
            download_url,
            page_url,
            quality: quality.to_string(),
        });
    }
    Ok(items)
}

fn interleave(lists: Vec<Vec<DiscoverItem>>) -> Vec<DiscoverItem> {
    let total: usize = lists.iter().map(Vec::len).sum();
    let mut out = Vec::with_capacity(total);
    let mut iters: Vec<std::vec::IntoIter<DiscoverItem>> =
        lists.into_iter().map(Vec::into_iter).collect();
    loop {
        let mut pushed = false;
        for iter in &mut iters {
            if let Some(item) = iter.next() {
                out.push(item);
                pushed = true;
            }
        }
        if !pushed {
            break;
        }
    }
    out
}

/* ------------------------------------------------------------------ */
/*  Public API                                                         */
/* ------------------------------------------------------------------ */

fn push_source(
    result: Result<Vec<DiscoverItem>, String>,
    name: &str,
    errors: &mut Vec<String>,
    lists: &mut Vec<Vec<DiscoverItem>>,
) {
    match result {
        Ok(mut items) => {
            items.truncate(PAGE_SIZE);
            lists.push(items);
        }
        Err(err) => errors.push(format!("{name}: {err}")),
    }
}

pub async fn search(
    query: &str,
    page: u32,
    quality: Option<&str>,
) -> Result<Vec<DiscoverItem>, String> {
    let page = page.clamp(1, MAX_PAGE);
    let filter = QualityFilter::parse(quality);
    let trimmed = query.trim();
    let query = if trimmed.is_empty() {
        "abstract"
    } else {
        trimmed
    };
    let client = http_client()?;

    let mut errors = Vec::new();
    let mut lists = Vec::new();

    if page == 1 {
        let (
            mixkit,
            coverr,
            desktophut,
            livewallpapers,
            moewalls,
            wallpaperwaifu,
            motionbgs,
            vidsplay,
            cutestock,
            isorepublic,
            nasa,
        ) = tokio::join!(
            fetch_mixkit(client, query, page, filter),
            fetch_coverr(client, query, filter),
            fetch_desktophut(client, query, page, filter),
            fetch_livewallpapers(client, query, page, filter),
            fetch_moewalls(client, query, page, filter),
            fetch_wallpaperwaifu(client, query, page, filter),
            fetch_motionbgs(client, query, page, filter),
            fetch_vidsplay(client, query, page, filter),
            fetch_cutestock(client, query, page, filter),
            fetch_isorepublic(client, query, page, filter),
            fetch_nasa(client, query, page, filter)
        );
        push_source(mixkit, "Mixkit", &mut errors, &mut lists);
        push_source(coverr, "Coverr", &mut errors, &mut lists);
        push_source(desktophut, "DesktopHut", &mut errors, &mut lists);
        push_source(
            livewallpapers,
            "LiveWallpapers4Free",
            &mut errors,
            &mut lists,
        );
        push_source(moewalls, "MoeWalls", &mut errors, &mut lists);
        push_source(wallpaperwaifu, "WallpaperWaifu", &mut errors, &mut lists);
        push_source(motionbgs, "MotionBGs", &mut errors, &mut lists);
        push_source(vidsplay, "Vidsplay", &mut errors, &mut lists);
        push_source(cutestock, "Cutestock Footage", &mut errors, &mut lists);
        push_source(isorepublic, "ISO Republic", &mut errors, &mut lists);
        push_source(nasa, "NASA", &mut errors, &mut lists);
    } else {
        let (
            mixkit,
            desktophut,
            livewallpapers,
            moewalls,
            wallpaperwaifu,
            motionbgs,
            vidsplay,
            cutestock,
            isorepublic,
            nasa,
        ) = tokio::join!(
            fetch_mixkit(client, query, page, filter),
            fetch_desktophut(client, query, page, filter),
            fetch_livewallpapers(client, query, page, filter),
            fetch_moewalls(client, query, page, filter),
            fetch_wallpaperwaifu(client, query, page, filter),
            fetch_motionbgs(client, query, page, filter),
            fetch_vidsplay(client, query, page, filter),
            fetch_cutestock(client, query, page, filter),
            fetch_isorepublic(client, query, page, filter),
            fetch_nasa(client, query, page, filter)
        );
        push_source(mixkit, "Mixkit", &mut errors, &mut lists);
        push_source(desktophut, "DesktopHut", &mut errors, &mut lists);
        push_source(
            livewallpapers,
            "LiveWallpapers4Free",
            &mut errors,
            &mut lists,
        );
        push_source(moewalls, "MoeWalls", &mut errors, &mut lists);
        push_source(wallpaperwaifu, "WallpaperWaifu", &mut errors, &mut lists);
        push_source(motionbgs, "MotionBGs", &mut errors, &mut lists);
        push_source(vidsplay, "Vidsplay", &mut errors, &mut lists);
        push_source(cutestock, "Cutestock Footage", &mut errors, &mut lists);
        push_source(isorepublic, "ISO Republic", &mut errors, &mut lists);
        push_source(nasa, "NASA", &mut errors, &mut lists);
    }

    let mut items = interleave(lists);
    if items.is_empty() && !errors.is_empty() {
        return Err(errors.join(" · "));
    }

    let mut seen = HashSet::new();
    items.retain(|item| seen.insert(item.id.clone()));
    Ok(items)
}

pub async fn download_and_apply(
    app: &AppHandle,
    id: &str,
    raw_url: &str,
    raw_title: &str,
) -> Result<WallpaperItem, String> {
    let parsed = parse_https_url(raw_url)?;
    let title = clean_title(raw_title);
    let client = http_client()?;
    let resolved = if is_desktophut_page(&parsed) {
        resolve_desktophut(client, &parsed).await?
    } else if is_moewalls_page(&parsed) {
        resolve_go_token_page(
            client,
            &parsed,
            "moe-download",
            "go.moewalls.com",
            "MoeWalls",
        )
        .await?
    } else if is_wallpaperwaifu_page(&parsed) {
        resolve_go_token_page(
            client,
            &parsed,
            "wf-download",
            "go.wallpaperwaifu.com",
            "WallpaperWaifu",
        )
        .await?
    } else if is_vimeo_backed_page(&parsed, "vidsplay.com") {
        resolve_vimeo_page(client, &parsed, "Vidsplay").await?
    } else if is_vimeo_backed_page(&parsed, "cutestockfootage.com") {
        resolve_vimeo_page(client, &parsed, "Cutestock Footage").await?
    } else if is_isorepublic_page(&parsed) {
        resolve_isorepublic(client, &parsed).await?
    } else {
        parsed
    };
    validate_delivery_url(&resolved)?;
    let url = resolved;

    let tmp_root = app
        .state::<AppState>()
        .data_dir
        .join("tmp")
        .join(format!("dl-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&tmp_root)
        .map_err(|e| format!("Could not prepare the download folder: {e}"))?;
    let tmp_file = tmp_root.join("video.mp4");

    if let Err(err) = download_to_file(app, client, &url, &tmp_file, id).await {
        let _ = fs::remove_dir_all(&tmp_root);
        return Err(err);
    }

    let _ = app.emit(
        "discover://download",
        DownloadProgress {
            id,
            phase: "importing",
            received: 0,
            total: None,
        },
    );

    let import_app = app.clone();
    let import_path = tmp_file.clone();
    let import_title = title;
    let imported = tauri::async_runtime::spawn_blocking(move || {
        actions::import_file_named(&import_app, &import_path, true, Some(&import_title))
    })
    .await
    .map_err(|e| format!("Import task failed: {e}"));

    let _ = fs::remove_dir_all(&tmp_root);
    imported?
}

pub fn open_source(raw_url: &str) -> Result<(), String> {
    let url = reqwest::Url::parse(raw_url).map_err(|_| "Invalid source link".to_string())?;
    if url.scheme() != "https" {
        return Err("Only HTTPS links can be opened".to_string());
    }
    let host = url.host_str().unwrap_or_default();
    if !matches!(
        host,
        "mixkit.co"
            | "www.mixkit.co"
            | "coverr.co"
            | "www.coverr.co"
            | "desktophut.com"
            | "www.desktophut.com"
            | "livewallpapers4free.com"
            | "www.livewallpapers4free.com"
            | "moewalls.com"
            | "www.moewalls.com"
            | "wallpaperwaifu.com"
            | "www.wallpaperwaifu.com"
            | "motionbgs.com"
            | "www.motionbgs.com"
            | "vidsplay.com"
            | "www.vidsplay.com"
            | "cutestockfootage.com"
            | "www.cutestockfootage.com"
            | "isorepublic.com"
            | "www.isorepublic.com"
            | "images.nasa.gov"
    ) {
        return Err("That source link is not allowed".to_string());
    }

    #[cfg(windows)]
    {
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url.as_str()])
            .spawn()
            .map_err(|e| format!("Could not open the source page: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = url;
        Err("Opening source pages is only supported on Windows".to_string())
    }
}

/* ------------------------------------------------------------------ */
/*  Download helpers                                                   */
/* ------------------------------------------------------------------ */

fn parse_https_url(raw: &str) -> Result<reqwest::Url, String> {
    let url = reqwest::Url::parse(raw).map_err(|_| "Invalid download link".to_string())?;
    if url.scheme() != "https" {
        return Err("Only HTTPS downloads are allowed".to_string());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Invalid download link".to_string());
    }
    if url.port().is_some_and(|port| port != 443) {
        return Err("Invalid download link".to_string());
    }
    Ok(url)
}

fn is_desktophut_page(url: &reqwest::Url) -> bool {
    matches!(
        url.host_str(),
        Some("www.desktophut.com" | "desktophut.com")
    ) && !url.path().to_ascii_lowercase().ends_with(".mp4")
}

async fn resolve_desktophut(
    client: &reqwest::Client,
    page: &reqwest::Url,
) -> Result<reqwest::Url, String> {
    let html = fetch_html(client, page.clone())
        .await
        .map_err(|e| format!("Could not read the DesktopHut page: {e}"))?;
    let Some(player) = first_capture(&DESKTOPHUT_PLAYER, &html) else {
        return Err("That DesktopHut page has no downloadable MP4 preview".to_string());
    };
    let url = parse_https_url(&decode_entities(player.trim()))?;
    if url.host_str() != Some("media.desktophut.com")
        || !url.path().to_ascii_lowercase().ends_with(".mp4")
    {
        return Err("That DesktopHut page points to an unsupported video link".to_string());
    }
    Ok(url)
}

fn is_moewalls_page(url: &reqwest::Url) -> bool {
    matches!(url.host_str(), Some("moewalls.com" | "www.moewalls.com"))
        && !url.path().to_ascii_lowercase().ends_with(".mp4")
}

fn is_wallpaperwaifu_page(url: &reqwest::Url) -> bool {
    matches!(
        url.host_str(),
        Some("wallpaperwaifu.com" | "www.wallpaperwaifu.com")
    ) && !url.path().to_ascii_lowercase().ends_with(".mp4")
}

fn is_vimeo_backed_page(url: &reqwest::Url, site_host: &str) -> bool {
    let host = url.host_str().unwrap_or_default();
    let host = host.strip_prefix("www.").unwrap_or(host);
    host == site_host && !url.path().to_ascii_lowercase().ends_with(".mp4")
}

fn is_isorepublic_page(url: &reqwest::Url) -> bool {
    matches!(
        url.host_str(),
        Some("isorepublic.com" | "www.isorepublic.com")
    ) && !url.path().to_ascii_lowercase().ends_with(".mp4")
}

fn extract_download_token(html: &str, anchor_id: &str) -> Option<String> {
    let anchor = Regex::new(&format!(
        r#"(?is)<a\b[^>]*\bid=["']{}["'][^>]*>"#,
        regex::escape(anchor_id)
    ))
    .ok()?;
    let tag = anchor.find(html)?.as_str();
    let attr = Regex::new(r#"(?is)\bdata-url=["']([^"']+)["']"#).ok()?;
    let token = attr.captures(tag)?.get(1)?.as_str().trim();
    if token.is_empty() {
        None
    } else {
        Some(decode_entities(token))
    }
}

async fn resolve_go_token_page(
    client: &reqwest::Client,
    page: &reqwest::Url,
    anchor_id: &str,
    download_host: &str,
    label: &str,
) -> Result<reqwest::Url, String> {
    let html = fetch_html(client, page.clone())
        .await
        .map_err(|e| format!("Could not read the {label} page: {e}"))?;
    let Some(token) = extract_download_token(&html, anchor_id) else {
        return Err(format!("That {label} page has no downloadable MP4"));
    };
    let raw = format!("https://{download_host}/download.php?video={token}");
    let url = parse_https_url(&raw)?;
    if url.host_str() != Some(download_host) {
        return Err(format!(
            "That {label} page points to an unsupported video link"
        ));
    }
    Ok(url)
}

async fn resolve_vimeo_page(
    client: &reqwest::Client,
    page: &reqwest::Url,
    label: &str,
) -> Result<reqwest::Url, String> {
    let html = fetch_html(client, page.clone())
        .await
        .map_err(|e| format!("Could not read the {label} page: {e}"))?;
    let Some(raw) = first_capture(&VIMEO_META_URL, &html) else {
        return Err(format!("That {label} page has no downloadable MP4"));
    };
    let url = parse_https_url(&decode_entities(raw.trim()))?;
    let path = url.path().to_ascii_lowercase();
    if url.host_str() != Some("player.vimeo.com")
        || !path.starts_with("/progressive_redirect/download/")
        || !path.ends_with(".mp4")
    {
        return Err(format!(
            "That {label} page points to an unsupported video link"
        ));
    }
    Ok(url)
}

async fn resolve_isorepublic(
    client: &reqwest::Client,
    page: &reqwest::Url,
) -> Result<reqwest::Url, String> {
    let html = fetch_html(client, page.clone())
        .await
        .map_err(|e| format!("Could not read the ISO Republic page: {e}"))?;
    let Some(raw) =
        first_capture(&ISO_SOURCE, &html).or_else(|| first_capture(&ISO_META_URL, &html))
    else {
        return Err("That ISO Republic page has no downloadable MP4".to_string());
    };
    let url = parse_https_url(&decode_entities(raw.trim()))?;
    if !matches!(
        url.host_str(),
        Some("isorepublic.com" | "www.isorepublic.com")
    ) || !url.path().to_ascii_lowercase().ends_with(".mp4")
    {
        return Err("That ISO Republic page points to an unsupported video link".to_string());
    }
    Ok(url)
}

fn is_allowed_download_host(host: &str) -> bool {
    matches!(
        host,
        "assets.mixkit.co"
            | "cdn.coverr.co"
            | "media.desktophut.com"
            | "livewallpapers4free.com"
            | "www.livewallpapers4free.com"
            | "moewalls.com"
            | "www.moewalls.com"
            | "go.moewalls.com"
            | "wallpaperwaifu.com"
            | "www.wallpaperwaifu.com"
            | "go.wallpaperwaifu.com"
            | "motionbgs.com"
            | "www.motionbgs.com"
            | "vidsplay.com"
            | "www.vidsplay.com"
            | "cutestockfootage.com"
            | "www.cutestockfootage.com"
            | "isorepublic.com"
            | "www.isorepublic.com"
            | "images-assets.nasa.gov"
            | "player.vimeo.com"
            | "vod-progressive-ak.vimeocdn.com"
    )
}

fn is_motionbgs_download_path(path: &str) -> bool {
    let mut segments = path.trim_matches('/').split('/');
    matches!(segments.next(), Some("dl"))
        && matches!(segments.next(), Some("4k" | "hd"))
        && segments
            .next()
            .is_some_and(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()))
        && segments.next().is_none()
}

fn is_go_download_url(url: &reqwest::Url) -> bool {
    url.path() == "/download.php"
        && url
            .query()
            .is_some_and(|query| query.starts_with("video=") && query.len() > "video=".len())
}

fn is_lw_download_path(path: &str) -> bool {
    let trimmed = path.trim_end_matches('/');
    let Some(rest) = trimmed.strip_prefix("/download/") else {
        return false;
    };
    !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
}

fn validate_delivery_url(url: &reqwest::Url) -> Result<(), String> {
    if url.scheme() != "https" {
        return Err("Only HTTPS downloads are allowed".to_string());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Invalid download link".to_string());
    }
    if url.port().is_some_and(|port| port != 443) {
        return Err("Invalid download link".to_string());
    }
    let host = url
        .host_str()
        .ok_or_else(|| "Invalid download link".to_string())?;
    if !is_allowed_download_host(host) {
        return Err("That download source is not supported".to_string());
    }
    let path = url.path().to_ascii_lowercase();
    let is_lw_host = matches!(
        host,
        "livewallpapers4free.com" | "www.livewallpapers4free.com"
    );
    let is_motionbgs_host = matches!(host, "motionbgs.com" | "www.motionbgs.com");
    let is_go_host = matches!(host, "go.moewalls.com" | "go.wallpaperwaifu.com");
    let special_allowed = (is_lw_host && is_lw_download_path(&path))
        || (is_motionbgs_host && is_motionbgs_download_path(&path))
        || (is_go_host && is_go_download_url(url));
    if !path.ends_with(".mp4") && !special_allowed {
        return Err("Only MP4 videos can be downloaded".to_string());
    }
    Ok(())
}

async fn download_to_file(
    app: &AppHandle,
    client: &reqwest::Client,
    url: &reqwest::Url,
    dest: &Path,
    id: &str,
) -> Result<(), String> {
    let referer = site_root(url.host_str().unwrap_or_default());

    let mut response = client
        .get(url.clone())
        .timeout(Duration::from_secs(DOWNLOAD_TIMEOUT_SECS))
        .header(reqwest::header::REFERER, referer)
        .header(
            reqwest::header::ACCEPT,
            "video/mp4,video/*;q=0.9,application/octet-stream;q=0.8,*/*;q=0.5",
        )
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?;

    let status = response.status();
    if !status.is_success() {
        return Err(format!("Download failed (HTTP {})", status.as_u16()));
    }
    if response.url().scheme() != "https" {
        return Err("The download was redirected to an insecure connection".to_string());
    }
    let final_host = response.url().host_str().unwrap_or_default();
    if !is_allowed_download_host(final_host) {
        return Err("The download was redirected to an unsupported host".to_string());
    }

    let total = response.content_length();
    if let Some(length) = total {
        if length > MAX_DOWNLOAD_BYTES {
            return Err("That video is larger than 512 MB".to_string());
        }
    }

    let mut file =
        File::create(dest).map_err(|e| format!("Could not create the download file: {e}"))?;
    let mut received: u64 = 0;
    let mut last_emit = Instant::now()
        .checked_sub(Duration::from_secs(1))
        .unwrap_or_else(Instant::now);
    let _ = app.emit(
        "discover://download",
        DownloadProgress {
            id,
            phase: "downloading",
            received: 0,
            total,
        },
    );

    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("Download was interrupted: {e}"))?
    {
        received += chunk.len() as u64;
        if received > MAX_DOWNLOAD_BYTES {
            return Err("That video is larger than 512 MB".to_string());
        }
        file.write_all(&chunk)
            .map_err(|e| format!("Could not write the download: {e}"))?;
        if last_emit.elapsed() >= Duration::from_millis(150) {
            let _ = app.emit(
                "discover://download",
                DownloadProgress {
                    id,
                    phase: "downloading",
                    received,
                    total,
                },
            );
            last_emit = Instant::now();
        }
    }
    file.flush()
        .map_err(|e| format!("Could not finish writing the download: {e}"))?;
    drop(file);

    if received == 0 {
        return Err("The source returned an empty file".to_string());
    }

    let mut header = [0u8; 12];
    let mut probe = File::open(dest).map_err(|e| format!("Could not verify the download: {e}"))?;
    let read = probe
        .read(&mut header)
        .map_err(|e| format!("Could not verify the download: {e}"))?;
    if read < 12 || &header[4..8] != b"ftyp" {
        return Err("The downloaded file is not a valid MP4 video".to_string());
    }

    let _ = app.emit(
        "discover://download",
        DownloadProgress {
            id,
            phase: "downloading",
            received,
            total,
        },
    );
    Ok(())
}

/* ------------------------------------------------------------------ */
/*  Text helpers                                                       */
/* ------------------------------------------------------------------ */

fn first_capture(regex: &Regex, text: &str) -> Option<String> {
    regex
        .captures(text)
        .and_then(|caps| caps.get(1))
        .map(|m| m.as_str().to_string())
}

fn slugify(input: &str) -> String {
    let mut out = String::new();
    for ch in input.to_lowercase().chars() {
        if ch.is_alphanumeric() {
            out.push(ch);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

static ENTITY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"&(#x?[0-9A-Fa-f]+|[a-zA-Z]+);").expect("entity regex"));

fn decode_entities(input: &str) -> String {
    ENTITY
        .replace_all(input, |caps: &regex::Captures| {
            let entity = &caps[1];
            match entity {
                "amp" => "&".to_string(),
                "lt" => "<".to_string(),
                "gt" => ">".to_string(),
                "quot" => "\"".to_string(),
                "apos" => "'".to_string(),
                "nbsp" => " ".to_string(),
                "ndash" => "–".to_string(),
                "mdash" => "—".to_string(),
                "hellip" => "…".to_string(),
                "rsquo" => "’".to_string(),
                "lsquo" => "‘".to_string(),
                "ldquo" => "“".to_string(),
                "rdquo" => "”".to_string(),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| caps[0].to_string())
                }
                _ if entity.starts_with('#') => entity[1..]
                    .parse::<u32>()
                    .ok()
                    .and_then(char::from_u32)
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| caps[0].to_string()),
                _ => caps[0].to_string(),
            }
        })
        .into_owned()
}

fn clean_text(input: &str) -> String {
    decode_entities(input)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn clean_title(input: &str) -> String {
    let cleaned = clean_text(input);
    let truncated: String = cleaned.chars().take(120).collect();
    let trimmed = truncated.trim();
    if trimmed.is_empty() {
        "Online wallpaper".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_basic() {
        assert_eq!(slugify("  Neon City!  "), "neon-city");
        assert_eq!(slugify("---"), "");
    }

    #[test]
    fn parses_mixkit_card() {
        let html = r#"
        <div class="item-grid-card" data-algolia-analytics-object-id="video-1234">
          <div class="item-grid-video-player__thumb-wrapper">
            <picture>
              <source srcset="https://mixkit-resized.envatousercontent.com/mixkit/videos/1234/1234-thumb-360-0.jpg?format=webp" type="image/webp"/>
              <img src="https://assets.mixkit.co/videos/1234/1234-thumb-360-0.jpg" alt="Stars &amp; sky">
            </picture>
          </div>
          <div class="item-grid-video-player__video-wrapper">
            <video src="https://assets.mixkit.co/videos/1234/1234-360.mp4"></video>
          </div>
          <div class="item-grid-video-player__overlay-wrapper">
            <a href="/free-stock-video/stars-sky-1234/" class="item-grid-video-player__overlay-link">
              Stars &amp; sky
            </a>
          </div>
          <div class="item-grid-card__meta">
            <h2 class="item-grid-card__title"><a href="/free-stock-video/stars-sky-1234/">Stars &amp; sky</a></h2>
            <p class="item-grid-card__description">A calm night sky over the mountains.</p>
          </div>
        </div>
        "#;
        let items = parse_mixkit(html, QualityFilter::All);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "mixkit:1234");
        assert_eq!(items[0].title, "Stars & sky");
        assert_eq!(items[0].description, "A calm night sky over the mountains.");
        assert_eq!(
            items[0].thumbnail_url,
            "https://assets.mixkit.co/videos/1234/1234-thumb-360-0.jpg"
        );
        assert_eq!(
            items[0].preview_url,
            "https://assets.mixkit.co/videos/1234/1234-360.mp4"
        );
        assert_eq!(
            items[0].download_url,
            "https://assets.mixkit.co/videos/1234/1234-720.mp4"
        );
        assert_eq!(
            items[0].page_url,
            "https://mixkit.co/free-stock-video/stars-sky-1234/"
        );

        let full_hd = parse_mixkit(html, QualityFilter::FullHd1080);
        assert_eq!(full_hd.len(), 1);
        assert_eq!(full_hd[0].quality, "1080p");
        assert_eq!(
            full_hd[0].download_url,
            "https://assets.mixkit.co/videos/1234/1234-1080.mp4"
        );
        assert!(parse_mixkit(html, QualityFilter::Uhd4k).is_empty());
    }

    #[test]
    fn parses_quality_filter() {
        assert_eq!(QualityFilter::parse(None), QualityFilter::All);
        assert_eq!(QualityFilter::parse(Some("all")), QualityFilter::All);
        assert_eq!(QualityFilter::parse(Some("720p")), QualityFilter::Hd720);
        assert_eq!(
            QualityFilter::parse(Some("1080p")),
            QualityFilter::FullHd1080
        );
        assert_eq!(QualityFilter::parse(Some("2K")), QualityFilter::Qhd2k);
        assert_eq!(QualityFilter::parse(Some("4k")), QualityFilter::Uhd4k);
        assert_eq!(QualityFilter::parse(Some("8K")), QualityFilter::Uhd8k);
        assert_eq!(QualityFilter::parse(Some("garbage")), QualityFilter::All);
    }

    #[test]
    fn parses_coverr_card_and_skips_premium() {
        let card = |slug: &str, title: &str| {
            format!(
                r#"<coverr-video><a class="video-link" title="{title}" href="/videos/{slug}"></a><video src="https://cdn.coverr.co/videos/{slug}/360p.mp4"></video></coverr-video>"#
            )
        };
        let html = format!(
            "{}{}",
            card("coverr-good-clip-1234", "Good clip"),
            card("coverr-premium-paid-9999", "Paid clip")
        );
        let items = parse_coverr(&html, QualityFilter::All);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "coverr:coverr-good-clip-1234");
        assert_eq!(items[0].source, "Coverr");
        assert_eq!(items[0].quality, "1080p");
        assert_eq!(
            items[0].download_url,
            "https://cdn.coverr.co/videos/coverr-good-clip-1234/1080p.mp4"
        );
        assert_eq!(
            items[0].preview_url,
            "https://cdn.coverr.co/videos/coverr-good-clip-1234/360p.mp4"
        );
        assert_eq!(
            items[0].thumbnail_url,
            "https://cdn.coverr.co/videos/coverr-good-clip-1234/thumbnail?width=520"
        );
        assert_eq!(
            items[0].page_url,
            "https://coverr.co/videos/coverr-good-clip-1234"
        );

        let hd = parse_coverr(&html, QualityFilter::Hd720);
        assert_eq!(hd.len(), 1);
        assert_eq!(hd[0].quality, "720p");
        assert_eq!(
            hd[0].download_url,
            "https://cdn.coverr.co/videos/coverr-good-clip-1234/720p.mp4"
        );
        assert!(parse_coverr(&html, QualityFilter::Uhd4k).is_empty());
    }

    #[test]
    fn parses_desktophut_cards() {
        let html = r#"
          <a href="/cyberpunk-2077-game-background-anzh" class="wallpaper-card" title="Cyberpunk 2077 Game Background — animated wallpaper">
            <img src="https://www.desktophut.com/images/8YeurxgyBQ-cyberpunk-2077-game-background.webp" width="480" height="270" alt="preview">
            <video class="card-preview-video" muted loop playsinline preload="none" data-src="https://media.desktophut.com/previews/8YeurxgyBQ-cyberpunk-2077-game-background-preview.mp4"></video>
            <span class="badge-res">3840x2160</span>
            <h3 class="card-title">Cyberpunk 2077 Game Background</h3>
          </a>
          <a href="/Doom-Slayer-in-Flames-Live-Wallpaper-pw1j" class="wallpaper-card" title="Doom Slayer in Flames Live Wallpaper — animated wallpaper">
            <img src="https://www.desktophut.com/images/abc-doom.webp">
            <h3 class="card-title">Doom Slayer in Flames Live Wallpaper</h3>
          </a>
        "#;
        let items = parse_desktophut(html, QualityFilter::All);
        assert_eq!(items.len(), 2);
        assert_eq!(
            items[0].id,
            "desktophut:cyberpunk-2077-game-background-anzh"
        );
        assert_eq!(items[0].title, "Cyberpunk 2077 Game Background");
        assert_eq!(items[0].source, "DesktopHut");
        assert_eq!(items[0].quality, "720p");
        assert_eq!(
            items[0].thumbnail_url,
            "https://www.desktophut.com/images/8YeurxgyBQ-cyberpunk-2077-game-background.webp"
        );
        assert_eq!(
            items[0].preview_url,
            "https://media.desktophut.com/previews/8YeurxgyBQ-cyberpunk-2077-game-background-preview.mp4"
        );
        assert_eq!(
            items[0].download_url,
            "https://www.desktophut.com/cyberpunk-2077-game-background-anzh"
        );
        assert_eq!(items[0].page_url, items[0].download_url);
        assert!(items[0].description.contains("3840x2160"));
        assert_eq!(items[1].preview_url, "");
        assert_eq!(parse_desktophut(html, QualityFilter::Hd720).len(), 2);
        assert!(parse_desktophut(html, QualityFilter::Uhd4k).is_empty());

        let detail = r#"<video id="nativePlayer"><source src="https://media.desktophut.com/previews/doom-slayer-in-flames-live-wallpaper-pw1j-player.mp4" type="video/mp4"></video>"#;
        assert_eq!(
            first_capture(&DESKTOPHUT_PLAYER, detail).as_deref(),
            Some("https://media.desktophut.com/previews/doom-slayer-in-flames-live-wallpaper-pw1j-player.mp4")
        );
    }

    #[test]
    fn parses_livewallpapers_posts() {
        let body = serde_json::json!([
            {
                "id": 1,
                "slug": "crash-bandicoot-game",
                "link": "https://livewallpapers4free.com/crash-bandicoot-game/",
                "title": { "rendered": "Crash Bandicoot &#8211; Mascot" },
                "content": { "rendered": "<a class=\"dlm-download-link\" href=\"https://livewallpapers4free.com/download/10/\">crash-4k-live.mp4</a> <a class=\"dlm-download-link\" href=\"https://livewallpapers4free.com/download/11/\">crash-HD-live.mp4 ( 10 downloads )</a> <a class=\"dlm-download-link\" href=\"https://livewallpapers4free.com/download/12/\">crash-2k-live.mp4</a> <a class=\"dlm-download-link\" href=\"https://livewallpapers4free.com/download/13/\">crash-8k-live.mp4</a>" },
                "_embedded": {
                    "wp:featuredmedia": [{
                        "source_url": "https://livewallpapers4free.com/full.jpg",
                        "media_details": {
                            "sizes": {
                                "medium_large": { "source_url": "https://livewallpapers4free.com/thumb-768.jpg" }
                            }
                        }
                    }]
                }
            },
            {
                "id": 2,
                "slug": "no-link",
                "link": "https://livewallpapers4free.com/no-link/",
                "title": { "rendered": "No link" },
                "content": { "rendered": "" },
                "_embedded": {
                    "wp:featuredmedia": [{ "source_url": "https://livewallpapers4free.com/no.jpg" }]
                }
            },
            {
                "id": 3,
                "slug": "no-hd",
                "link": "https://livewallpapers4free.com/no-hd/",
                "title": { "rendered": "No HD" },
                "content": { "rendered": "<a class=\"dlm-download-link\" href=\"https://livewallpapers4free.com/download/21/\">no-hd-4k-live.mp4</a>" },
                "_embedded": {
                    "wp:featuredmedia": [{ "source_url": "https://livewallpapers4free.com/no-hd.jpg" }]
                }
            }
        ]);
        let raw = body.to_string();

        let items = parse_livewallpapers(&raw, QualityFilter::All).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, "lw4free:crash-bandicoot-game");
        assert_eq!(items[0].title, "Crash Bandicoot – Mascot");
        assert_eq!(items[0].source, "LiveWallpapers4Free");
        assert_eq!(items[0].quality, "1080p");
        assert_eq!(
            items[0].thumbnail_url,
            "https://livewallpapers4free.com/thumb-768.jpg"
        );
        assert_eq!(items[0].preview_url, "");
        assert_eq!(items[0].description, "");
        assert_eq!(
            items[0].download_url,
            "https://livewallpapers4free.com/download/11/"
        );
        assert_eq!(
            items[0].page_url,
            "https://livewallpapers4free.com/crash-bandicoot-game/"
        );
        assert_eq!(items[1].id, "lw4free:no-hd");
        assert_eq!(items[1].quality, "4K");
        assert!(items[1].description.contains("HEVC"));
        assert_eq!(
            items[1].download_url,
            "https://livewallpapers4free.com/download/21/"
        );

        let full_hd = parse_livewallpapers(&raw, QualityFilter::FullHd1080).unwrap();
        assert_eq!(full_hd.len(), 1);
        assert_eq!(
            full_hd[0].download_url,
            "https://livewallpapers4free.com/download/11/"
        );

        let qhd = parse_livewallpapers(&raw, QualityFilter::Qhd2k).unwrap();
        assert_eq!(qhd.len(), 1);
        assert_eq!(qhd[0].quality, "2K");
        assert_eq!(
            qhd[0].download_url,
            "https://livewallpapers4free.com/download/12/"
        );

        let uhd = parse_livewallpapers(&raw, QualityFilter::Uhd4k).unwrap();
        assert_eq!(uhd.len(), 2);
        assert_eq!(uhd[0].quality, "4K");
        assert_eq!(
            uhd[0].download_url,
            "https://livewallpapers4free.com/download/10/"
        );

        let uhd8 = parse_livewallpapers(&raw, QualityFilter::Uhd8k).unwrap();
        assert_eq!(uhd8.len(), 1);
        assert_eq!(uhd8[0].quality, "8K");
        assert_eq!(
            uhd8[0].download_url,
            "https://livewallpapers4free.com/download/13/"
        );

        assert!(parse_livewallpapers(&raw, QualityFilter::Hd720)
            .unwrap()
            .is_empty());
        assert!(parse_livewallpapers("[]", QualityFilter::All)
            .unwrap()
            .is_empty());
        assert!(parse_livewallpapers("not json", QualityFilter::All).is_err());
    }

    #[test]
    fn validates_download_hosts() {
        let acceptable = |raw: &str| {
            parse_https_url(raw)
                .and_then(|url| validate_delivery_url(&url).map(|_| url))
                .is_ok()
        };
        assert!(acceptable("https://assets.mixkit.co/videos/1/1-720.mp4"));
        assert!(acceptable("https://cdn.coverr.co/videos/x/1080p.mp4"));
        assert!(acceptable(
            "https://media.desktophut.com/previews/doom-slayer-player.mp4"
        ));
        assert!(acceptable(
            "https://livewallpapers4free.com/download/22155/"
        ));
        assert!(acceptable(
            "https://livewallpapers4free.com/wp-content/uploads/2024/11/x.mp4"
        ));
        assert!(!acceptable("http://assets.mixkit.co/videos/1/1-720.mp4"));
        assert!(!acceptable("https://evil.example/x.mp4"));
        assert!(!acceptable("https://assets.mixkit.co/videos/1/1-720.txt"));
        assert!(!acceptable("https://livewallpapers4free.com/download/abc/"));
        assert!(!acceptable("https://livewallpapers4free.com/download/.."));
        assert!(is_desktophut_page(
            &parse_https_url("https://www.desktophut.com/cyberpunk-2077-game-background-anzh")
                .unwrap()
        ));
        assert!(!is_desktophut_page(
            &parse_https_url("https://media.desktophut.com/previews/x-player.mp4").unwrap()
        ));
    }

    #[test]
    fn parses_live_wallpaper_card_sources() {
        let moe = r#"
        <article class="entry-tpl-grid entry-tpl-grid-m g1-card post-19473 resolutions-3840x2160">
          <div class="entry-featured-media"><a title="Purple Beam Live Wallpaper" class="g1-frame" href="https://moewalls.com/abstract/purple-beam-live-wallpaper/"><img width="364" height="205" src="https://moewalls.com/wp-content/uploads/2026/01/beam-thumb-364x205.jpg" class="wp-post-image" alt=""></a></div>
          <h3 class="entry-title"><a href="https://moewalls.com/abstract/purple-beam-live-wallpaper/" rel="bookmark">Purple Beam &amp; Light Live Wallpaper</a></h3>
        </article>
        <article class="entry-tpl-grid post-2 resolutions-1280x720">
          <h3 class="entry-title"><a href="https://moewalls.com/abstract/small-loop-live-wallpaper/">Small Loop</a></h3>
          <img src="https://moewalls.com/wp-content/uploads/small.jpg">
        </article>
        "#;
        let all = parse_moewalls(moe, QualityFilter::All);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].id, "moe:abstract/purple-beam-live-wallpaper");
        assert_eq!(all[0].title, "Purple Beam & Light Live Wallpaper");
        assert_eq!(all[0].source, "MoeWalls");
        assert_eq!(all[0].quality, "4K");
        assert_eq!(
            all[0].download_url,
            "https://moewalls.com/abstract/purple-beam-live-wallpaper/"
        );
        assert_eq!(all[0].page_url, all[0].download_url);
        assert_eq!(
            all[0].thumbnail_url,
            "https://moewalls.com/wp-content/uploads/2026/01/beam-thumb-364x205.jpg"
        );
        let uhd = parse_moewalls(moe, QualityFilter::Uhd4k);
        assert_eq!(uhd.len(), 1);
        assert_eq!(uhd[0].quality, "4K");
        assert_eq!(parse_moewalls(moe, QualityFilter::Hd720).len(), 1);
        assert!(parse_moewalls(moe, QualityFilter::Uhd8k).is_empty());

        let waifu = r#"
        <article data-id="post-9721" class="wall-grid-item post-9721 resolutions-2560x1440">
          <a href="https://wallpaperwaifu.com/abstract/color-vortex-live-wallpaper-2161/" title="Color Vortex Live Wallpaper" target="_blank"><img data-src="https://wallpaperwaifu.com/wp-content/uploads/2025/color-vortex-thumb-350x233.jpg" src="https://wallpaperwaifu.com/wp-content/uploads/2025/color-vortex-thumb-350x233.jpg" alt="thumb"></a>
          <div class="wall-res"><a href="https://wallpaperwaifu.com/resolution/3840x2160/">3840x2160</a></div>
          <div class="wall-caption">Color Vortex Live Wallpaper</div>
        </article>
        "#;
        let all = parse_wallpaperwaifu(waifu, QualityFilter::All);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, "waifu:abstract/color-vortex-live-wallpaper-2161");
        assert_eq!(all[0].title, "Color Vortex Live Wallpaper");
        assert_eq!(all[0].source, "WallpaperWaifu");
        assert_eq!(all[0].quality, "2K");
        assert_eq!(
            all[0].thumbnail_url,
            "https://wallpaperwaifu.com/wp-content/uploads/2025/color-vortex-thumb-350x233.jpg"
        );
        assert_eq!(parse_wallpaperwaifu(waifu, QualityFilter::Qhd2k).len(), 1);
        assert!(parse_wallpaperwaifu(waifu, QualityFilter::Uhd4k).is_empty());
    }

    #[test]
    fn parses_motionbgs_cards_and_filters() {
        let html = r#"
        <a title="Futuristic Paris Cityscape live wallpaper" href=/futuristic-paris-cityscape>
          <figure><picture><source srcset=/i/c/364x205/media/277/futuristic-paris-cityscape.jpg.webp type=image/webp><img alt="x" height=205 src=/i/c/364x205/media/277/futuristic-paris-cityscape.jpg width=364></picture></figure>
          <span class=ttl>Futuristic Paris Cityscape</span> <span class=frm> HD </span>
        </a>
        <a title="Quantum Plexus 4K live wallpaper" href=/quantum-plexus>
          <figure><picture><img src=/i/c/364x205/media/10271/quantum-plexus.jpg width=364 height=205></picture></figure>
          <span class=ttl>Quantum Plexus</span> <span class=frm> 4K </span>
        </a>
        "#;
        let all = parse_motionbgs(html, QualityFilter::All);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].id, "motionbgs:277");
        assert_eq!(all[0].quality, "1080p");
        assert_eq!(all[0].download_url, "https://motionbgs.com/dl/hd/277/");
        assert_eq!(all[1].id, "motionbgs:10271");
        assert_eq!(all[1].quality, "4K");
        assert_eq!(all[1].download_url, "https://motionbgs.com/dl/4k/10271/");
        assert_eq!(
            all[1].preview_url,
            "https://motionbgs.com/media/10271/quantum-plexus.960x540.mp4"
        );
        assert_eq!(
            all[1].thumbnail_url,
            "https://motionbgs.com/i/c/364x205/media/10271/quantum-plexus.jpg"
        );
        assert_eq!(all[1].page_url, "https://motionbgs.com/quantum-plexus");

        let fhd = parse_motionbgs(html, QualityFilter::FullHd1080);
        assert_eq!(fhd.len(), 2);
        assert!(fhd.iter().all(|item| item.quality == "1080p"));
        assert_eq!(fhd[1].download_url, "https://motionbgs.com/dl/hd/10271/");
        let uhd = parse_motionbgs(html, QualityFilter::Uhd4k);
        assert_eq!(uhd.len(), 1);
        assert_eq!(uhd[0].id, "motionbgs:10271");
        assert!(parse_motionbgs(html, QualityFilter::Hd720).is_empty());
        assert!(parse_motionbgs(html, QualityFilter::Uhd8k).is_empty());
    }

    #[test]
    fn parses_vimeo_backed_stock_sources() {
        let vidsplay = serde_json::json!([
            {
                "id": 2349,
                "slug": "blue-abstract-free-stock-video",
                "link": "https://www.vidsplay.com/blue-abstract-free-stock-video/",
                "title": { "rendered": "Blue &#8211; Abstract" },
                "featured_media": 2351,
                "_embedded": {
                    "wp:featuredmedia": [{
                        "source_url": "https://www.vidsplay.com/wp-content/uploads/2020/12/blue.jpg",
                        "media_details": { "sizes": {
                            "medium_large": { "source_url": "https://www.vidsplay.com/wp-content/uploads/2020/12/blue-768x432.jpg" }
                        } }
                    }]
                }
            }
        ])
        .to_string();
        let items = parse_vidsplay(&vidsplay, QualityFilter::All).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "vidsplay:blue-abstract-free-stock-video");
        assert_eq!(items[0].title, "Blue – Abstract");
        assert_eq!(items[0].quality, "1080p");
        assert_eq!(items[0].source, "Vidsplay");
        assert_eq!(
            items[0].thumbnail_url,
            "https://www.vidsplay.com/wp-content/uploads/2020/12/blue-768x432.jpg"
        );
        assert_eq!(
            items[0].download_url,
            "https://www.vidsplay.com/blue-abstract-free-stock-video/"
        );
        assert!(parse_vidsplay(&vidsplay, QualityFilter::Uhd4k)
            .unwrap()
            .is_empty());
        assert!(parse_vidsplay("not json", QualityFilter::All).is_err());

        let cutestock = r#"
        <article class="post-3324 entry" aria-label="Dust Particles" itemscope itemtype="http://schema.org/VideoObject">
          <a href="https://cutestockfootage.com/stock-footage/11940/dust-particles/" id="link-1" title="Dust Particles &amp; Light" class="grid-link"></a>
          <div class="widescreen"><img src="https://cutestockfootage.com/wp-content/uploads/2019/05/dust-590x332.jpg" alt="Dust"></div>
          <div class="video_info">
            <meta itemprop="thumbnailUrl" content="https://i.vimeocdn.com/video/x.jpg">
            <meta itemprop="contentURL" content="https://player.vimeo.com/progressive_redirect/download/501496140/container/x/y/clip.mp4?expires=1798231318&amp;signature=abc">
            <meta itemprop="width" content="1920">
            <meta itemprop="height" content="1080">
          </div>
        </article>
        "#;
        let items = parse_cutestock(cutestock, QualityFilter::All);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "cutestock:stock-footage/11940/dust-particles");
        assert_eq!(items[0].title, "Dust Particles & Light");
        assert_eq!(items[0].source, "Cutestock Footage");
        assert_eq!(items[0].quality, "1080p");
        assert_eq!(
            items[0].thumbnail_url,
            "https://cutestockfootage.com/wp-content/uploads/2019/05/dust-590x332.jpg"
        );
        assert_eq!(
            items[0].download_url,
            "https://cutestockfootage.com/stock-footage/11940/dust-particles/"
        );
        assert_eq!(
            parse_cutestock(cutestock, QualityFilter::FullHd1080).len(),
            1
        );
        assert!(parse_cutestock(cutestock, QualityFilter::Hd720).is_empty());

        let meta = r#"<meta itemprop="contentURL" content="https://player.vimeo.com/progressive_redirect/download/1/a/b/clip.mp4?expires=1&amp;signature=x">"#;
        let resolved = first_capture(&VIMEO_META_URL, meta).unwrap();
        assert_eq!(resolved.replace("&amp;", "&"), "https://player.vimeo.com/progressive_redirect/download/1/a/b/clip.mp4?expires=1&signature=x");
    }

    #[test]
    fn parses_isorepublic_and_nasa_sources() {
        let iso = serde_json::json!([
            {
                "id": 21692,
                "slug": "abstract-lava-lamp",
                "link": "https://isorepublic.com/video/abstract-lava-lamp/",
                "title": { "rendered": "Abstract Lava Lamp" },
                "_embedded": {
                    "wp:featuredmedia": [{
                        "source_url": "https://isorepublic.com/wp-content/uploads/2020/01/lava.jpg",
                        "media_details": { "sizes": {
                            "medium_large": { "source_url": "https://isorepublic.com/wp-content/uploads/2020/01/lava-768x432.jpg" }
                        } }
                    }]
                }
            }
        ])
        .to_string();
        let items = parse_isorepublic(&iso).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "isorepublic:abstract-lava-lamp");
        assert_eq!(items[0].source, "ISO Republic");
        assert_eq!(items[0].quality, "HD");
        assert_eq!(
            items[0].thumbnail_url,
            "https://isorepublic.com/wp-content/uploads/2020/01/lava-768x432.jpg"
        );
        assert_eq!(
            items[0].download_url,
            "https://isorepublic.com/video/abstract-lava-lamp/"
        );
        assert!(parse_isorepublic("[]").unwrap().is_empty());
        assert!(parse_isorepublic("nope").is_err());

        let nasa = serde_json::json!({
            "collection": {
                "items": [{
                    "href": "https://images-assets.nasa.gov/video/MSFC_10112024_Trades in Space/collection.json",
                    "data": [{
                        "nasa_id": "MSFC_10112024_Trades in Space",
                        "title": "Trades in Space",
                        "description": "A production about the trades that build rockets and spacecraft."
                    }],
                    "links": [{ "href": "https://images-assets.nasa.gov/video/MSFC_10112024_Trades in Space/MSFC_10112024_Trades in Space~large.jpg" }]
                }]
            }
        })
        .to_string();
        let hd = parse_nasa(&nasa, "large").unwrap();
        assert_eq!(hd.len(), 1);
        assert_eq!(hd[0].id, "nasa:MSFC_10112024_Trades in Space");
        assert_eq!(hd[0].source, "NASA");
        assert_eq!(hd[0].quality, "1080p");
        assert_eq!(hd[0].title, "Trades in Space");
        assert_eq!(hd[0].download_url, "https://images-assets.nasa.gov/video/MSFC_10112024_Trades%20in%20Space/MSFC_10112024_Trades%20in%20Space~large.mp4");
        assert_eq!(
            hd[0].page_url,
            "https://images.nasa.gov/details/MSFC_10112024_Trades%20in%20Space"
        );
        let sd = parse_nasa(&nasa, "medium").unwrap();
        assert_eq!(sd[0].quality, "720p");
        assert!(sd[0].download_url.ends_with("~medium.mp4"));
        assert!(parse_nasa("{\"collection\":{\"items\":[]}}", "large")
            .unwrap()
            .is_empty());
    }

    #[test]
    fn validates_new_download_hosts_and_resolvers() {
        let acceptable = |raw: &str| {
            parse_https_url(raw)
                .and_then(|url| validate_delivery_url(&url).map(|_| url))
                .is_ok()
        };
        assert!(acceptable(
            "https://go.moewalls.com/download.php?video=abc%2Fdef"
        ));
        assert!(acceptable(
            "https://go.wallpaperwaifu.com/download.php?video=abc%2Bdef"
        ));
        assert!(acceptable("https://motionbgs.com/dl/4k/10271/"));
        assert!(acceptable("https://motionbgs.com/dl/hd/85/"));
        assert!(acceptable(
            "https://images-assets.nasa.gov/video/Space-247365/Space-247365~large.mp4"
        ));
        assert!(acceptable(
            "https://isorepublic.com/wp-content/uploads/2019/09/clip.mp4"
        ));
        assert!(acceptable("https://player.vimeo.com/progressive_redirect/download/1/a/b/clip.mp4?expires=1&signature=x"));
        assert!(is_allowed_download_host("cutestockfootage.com"));
        assert!(!acceptable(
            "https://cutestockfootage.com/stock-footage/1/clip/"
        ));
        assert!(!acceptable("https://motionbgs.com/dl/8k/85/"));
        assert!(!acceptable("https://motionbgs.com/dl/hd/not-a-number/"));
        assert!(!acceptable(
            "https://go.moewalls.com/download.php?other=abc"
        ));
        assert!(!acceptable("https://go.moewalls.com/other.php?video=abc"));
        assert!(!acceptable("https://evil.example/video.mp4"));
        assert!(!acceptable("https://evil.vimeocdn.com/clip.mp4"));
        assert!(!acceptable(
            "https://www.vidsplay.com/blue-abstract-free-stock-video/"
        ));
        assert!(is_motionbgs_download_path("/dl/4k/10271/"));
        assert!(is_motionbgs_download_path("/dl/hd/85"));
        assert!(!is_motionbgs_download_path("/dl/4k/85/extra"));
        assert_eq!(quality_from_dimensions(3840, 2160), Some("4K"));
        assert_eq!(quality_from_dimensions(2560, 1440), Some("2K"));
        assert_eq!(quality_from_dimensions(1920, 1080), Some("1080p"));
        assert_eq!(quality_from_dimensions(1280, 720), Some("720p"));
        assert_eq!(quality_from_dimensions(0, 1080), None);

        let html = r##"<a id="moe-download" data-id="19473" data-url="71FX%2Fabc%3D%3D" rel="nofollow" href="#">Download</a>"##;
        assert_eq!(
            extract_download_token(html, "moe-download").as_deref(),
            Some("71FX%2Fabc%3D%3D")
        );
        assert!(extract_download_token(html, "wf-download").is_none());
        assert!(is_moewalls_page(
            &parse_https_url("https://moewalls.com/abstract/purple-beam-live-wallpaper/").unwrap()
        ));
        assert!(!is_moewalls_page(
            &parse_https_url("https://go.moewalls.com/download.php?video=x").unwrap()
        ));
        assert!(is_vimeo_backed_page(
            &parse_https_url("https://www.vidsplay.com/blue-abstract-free-stock-video/").unwrap(),
            "vidsplay.com"
        ));
        assert!(!is_vimeo_backed_page(
            &parse_https_url("https://www.vidsplay.com/x.mp4").unwrap(),
            "vidsplay.com"
        ));
        assert!(is_isorepublic_page(
            &parse_https_url("https://isorepublic.com/video/abstract-lava-lamp/").unwrap()
        ));
    }
}
