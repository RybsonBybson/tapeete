//! Discover tab backend: searches free MP4 stock-video sites (Mixkit, Coverr)
//! and downloads a chosen clip straight into the managed library, then starts
//! it live through the normal import/apply flow.

use crate::models::WallpaperItem;
use crate::{actions, state::AppState};
use regex::Regex;
use serde::Serialize;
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoverItem {
    pub id: String,
    pub title: String,
    pub description: String,
    /// Human-readable source name ("Mixkit" / "Coverr").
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

fn http_client() -> Result<&'static reqwest::Client, String> {
    CLIENT
        .get_or_init(|| {
            // reqwest is compiled with rustls-no-provider (same TLS stack as
            // tauri-plugin-updater); make sure a crypto provider is installed
            // before the first HTTPS connection.
            if rustls::crypto::CryptoProvider::get_default().is_none() {
                #[allow(deprecated)]
                let _ = rustls::crypto::ring::default_provider().install_default();
            }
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

async fn fetch_html(client: &reqwest::Client, url: reqwest::Url) -> Result<String, String> {
    let mut attempt = 0u32;
    loop {
        let url_host = url.host_str().unwrap_or_default().to_string();
        let response = client
            .get(url.clone())
            .timeout(Duration::from_secs(SEARCH_TIMEOUT_SECS))
            .header(
                reqwest::header::ACCEPT,
                "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            )
            .header(reqwest::header::ACCEPT_LANGUAGE, "en-US,en;q=0.9")
            .header(
                reqwest::header::REFERER,
                if url_host.ends_with("coverr.co") {
                    "https://coverr.co/"
                } else {
                    "https://mixkit.co/"
                },
            )
            .send()
            .await
            .map_err(|e| format!("request failed: {e}"))?;
        let status = response.status();
        if status.is_success() {
            return response
                .text()
                .await
                .map_err(|e| format!("could not read the response: {e}"));
        }

        // Mixkit occasionally answers the first request in a session with 403
        // and rate-limits bursts with 429; a short backoff fixes both.
        let retryable = matches!(
            status.as_u16(),
            403 | 408 | 425 | 429 | 500 | 502 | 503 | 504
        );
        if retryable && attempt < 3 {
            attempt += 1;
            tokio::time::sleep(Duration::from_millis(450 * u64::from(attempt))).await;
            continue;
        }
        return Err(format!("the site answered HTTP {}", status.as_u16()));
    }
}

/* ------------------------------------------------------------------ */
/*  Sources                                                            */
/* ------------------------------------------------------------------ */

static MIXKIT_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?s)class="[^"]*item-grid-video-player__overlay-link[^"]*"[^>]*>\s*(.*?)\s*</a>"#,
    )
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
    Regex::new(
        r#"(?s)<p[^>]*class="[^"]*item-grid-card__description[^"]*"[^>]*>\s*(.*?)\s*</p>"#,
    )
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
    Regex::new(r#"(?s)<a[^>]*href="([^"]*)"[^>]*class="[^"]*item-grid-video-player__overlay-link[^"]*""#)
        .expect("mixkit page regex")
});

static COVERR_CARD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?s)<coverr-video\b[^>]*>.*?</coverr-video>"#).expect("coverr card regex"));
static COVERR_TITLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<a class="video-link" title="([^"]*)""#).expect("coverr title regex")
});
static COVERR_HREF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<a class="video-link"[^>]*href="([^"]*)""#).expect("coverr href regex")
});
static COVERR_VIDEO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<video[^>]*src="([^"]+)""#).expect("coverr video regex")
});
static COVERR_ALT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?s)<img[^>]*alt="([^"]*)""#).expect("coverr alt regex")
});

async fn fetch_mixkit(
    client: &reqwest::Client,
    query: &str,
    page: u32,
) -> Result<Vec<DiscoverItem>, String> {
    let slug = slugify(query);
    let slug = if slug.is_empty() { "abstract".to_string() } else { slug };
    let mut url = reqwest::Url::parse("https://mixkit.co/free-stock-video/discover")
        .map_err(|e| format!("bad source URL: {e}"))?;
    url.path_segments_mut()
        .map_err(|_| "bad source URL path".to_string())?
        .push(&slug);
    url.query_pairs_mut().append_pair("page", &page.to_string());

    let html = fetch_html(client, url).await?;
    Ok(parse_mixkit(&html))
}

async fn fetch_coverr(client: &reqwest::Client, query: &str) -> Result<Vec<DiscoverItem>, String> {
    let mut url = reqwest::Url::parse("https://coverr.co/s").map_err(|e| format!("bad source URL: {e}"))?;
    url.query_pairs_mut().append_pair("q", query);
    let html = fetch_html(client, url).await?;
    Ok(parse_coverr(&html))
}

fn parse_mixkit(html: &str) -> Vec<DiscoverItem> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for part in html.split("data-algolia-analytics-object-id=\"video-").skip(1) {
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
            .unwrap_or_else(|| format!("https://assets.mixkit.co/videos/{raw_id}/{raw_id}-360.mp4"));

        let page_url = match first_capture(&MIXKIT_PAGE, part) {
            Some(path) if path.starts_with("http") => path,
            Some(path) if path.starts_with('/') => format!("https://mixkit.co{path}"),
            Some(path) => format!("https://mixkit.co/{path}"),
            None => "https://mixkit.co/free-stock-video/".to_string(),
        };

        let download_url = format!("https://assets.mixkit.co/videos/{raw_id}/{raw_id}-720.mp4");

        items.push(DiscoverItem {
            id,
            title,
            description,
            source: "Mixkit".to_string(),
            thumbnail_url,
            preview_url,
            download_url,
            page_url,
            quality: "720p".to_string(),
        });
    }
    items
}

fn parse_coverr(html: &str) -> Vec<DiscoverItem> {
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
            download_url: format!("{base}/1080p.mp4"),
            page_url,
            quality: "1080p".to_string(),
        });
    }
    items
}

fn interleave(a: Vec<DiscoverItem>, b: Vec<DiscoverItem>) -> Vec<DiscoverItem> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    let mut ai = a.into_iter();
    let mut bi = b.into_iter();
    loop {
        let mut pushed = false;
        if let Some(item) = ai.next() {
            out.push(item);
            pushed = true;
        }
        if let Some(item) = bi.next() {
            out.push(item);
            pushed = true;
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

pub async fn search(query: &str, page: u32) -> Result<Vec<DiscoverItem>, String> {
    let page = page.clamp(1, MAX_PAGE);
    let trimmed = query.trim();
    let query = if trimmed.is_empty() { "abstract" } else { trimmed };
    let client = http_client()?;

    let mut errors = Vec::new();
    let mut items = Vec::new();

    if page == 1 {
        let (mixkit, coverr) = tokio::join!(
            fetch_mixkit(client, query, page),
            fetch_coverr(client, query)
        );
        let mut mixkit_items = match mixkit {
            Ok(items) => items,
            Err(err) => {
                errors.push(format!("Mixkit: {err}"));
                Vec::new()
            }
        };
        let mut coverr_items = match coverr {
            Ok(items) => items,
            Err(err) => {
                errors.push(format!("Coverr: {err}"));
                Vec::new()
            }
        };
        mixkit_items.truncate(PAGE_SIZE);
        coverr_items.truncate(PAGE_SIZE);
        items = interleave(mixkit_items, coverr_items);
    } else {
        match fetch_mixkit(client, query, page).await {
            Ok(mut mixkit_items) => {
                mixkit_items.truncate(PAGE_SIZE);
                items = mixkit_items;
            }
            Err(err) => errors.push(format!("Mixkit: {err}")),
        }
    }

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
    let url = validate_download_url(raw_url)?;
    let title = clean_title(raw_title);
    let client = http_client()?;

    let tmp_root = app
        .state::<AppState>()
        .data_dir
        .join("tmp")
        .join(format!("dl-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&tmp_root).map_err(|e| format!("Could not prepare the download folder: {e}"))?;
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
        "mixkit.co" | "www.mixkit.co" | "coverr.co" | "www.coverr.co"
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

fn validate_download_url(raw: &str) -> Result<reqwest::Url, String> {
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
    let host = url.host_str().ok_or_else(|| "Invalid download link".to_string())?;
    if !matches!(host, "assets.mixkit.co" | "cdn.coverr.co") {
        return Err("That download source is not supported".to_string());
    }
    if !url.path().to_ascii_lowercase().ends_with(".mp4") {
        return Err("Only MP4 videos can be downloaded".to_string());
    }
    Ok(url)
}

fn is_allowed_download_host(host: &str) -> bool {
    matches!(host, "assets.mixkit.co" | "cdn.coverr.co")
}

async fn download_to_file(
    app: &AppHandle,
    client: &reqwest::Client,
    url: &reqwest::Url,
    dest: &Path,
    id: &str,
) -> Result<(), String> {
    let referer = if url.host_str() == Some("cdn.coverr.co") {
        "https://coverr.co/"
    } else {
        "https://mixkit.co/"
    };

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

    let mut file = File::create(dest).map_err(|e| format!("Could not create the download file: {e}"))?;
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

static ENTITY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"&(#x?[0-9A-Fa-f]+|[a-zA-Z]+);").expect("entity regex")
});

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
        let items = parse_mixkit(html);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "mixkit:1234");
        assert_eq!(items[0].title, "Stars & sky");
        assert_eq!(items[0].description, "A calm night sky over the mountains.");
        assert_eq!(items[0].thumbnail_url, "https://assets.mixkit.co/videos/1234/1234-thumb-360-0.jpg");
        assert_eq!(items[0].preview_url, "https://assets.mixkit.co/videos/1234/1234-360.mp4");
        assert_eq!(items[0].download_url, "https://assets.mixkit.co/videos/1234/1234-720.mp4");
        assert_eq!(items[0].page_url, "https://mixkit.co/free-stock-video/stars-sky-1234/");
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
        let items = parse_coverr(&html);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "coverr:coverr-good-clip-1234");
        assert_eq!(items[0].source, "Coverr");
        assert_eq!(items[0].quality, "1080p");
        assert_eq!(items[0].download_url, "https://cdn.coverr.co/videos/coverr-good-clip-1234/1080p.mp4");
        assert_eq!(items[0].preview_url, "https://cdn.coverr.co/videos/coverr-good-clip-1234/360p.mp4");
        assert_eq!(items[0].thumbnail_url, "https://cdn.coverr.co/videos/coverr-good-clip-1234/thumbnail?width=520");
        assert_eq!(items[0].page_url, "https://coverr.co/videos/coverr-good-clip-1234");
    }

    #[test]
    fn validates_download_hosts() {
        assert!(validate_download_url("https://assets.mixkit.co/videos/1/1-720.mp4").is_ok());
        assert!(validate_download_url("https://cdn.coverr.co/videos/x/1080p.mp4").is_ok());
        assert!(validate_download_url("http://assets.mixkit.co/videos/1/1-720.mp4").is_err());
        assert!(validate_download_url("https://evil.example/x.mp4").is_err());
        assert!(validate_download_url("https://assets.mixkit.co/videos/1/1-720.txt").is_err());
    }
}
