//! Leakimedia links and thread pages. No Extism calls, so it is testable natively.

use rs_plugin_common_interfaces::{
    request::RsGroupDownload, RsFileType, RsLink, RsLinkType, RsRequest, RsRequestStatus,
};
use scraper::{ElementRef, Html, Selector};
use url::Url;

/// The Leakimedia domains a URL is parsed from, with or without `www.`. The first one is
/// the current domain: links expand to it and the plugin reads pages from it. When the
/// site moves, put the new domain first and keep the old ones, so their URLs still parse.
pub const DOMAINS: &[&str] = &["leakimedia.com"];

/// A link's platform. Links keep no domain: a thread or a post is saved by its id alone.
pub const PLATFORM: &str = "leakimedia";

/// The name of Leakimedia's login cookie (XenForo's, with the site's `xf_` prefix).
const USER_COOKIE: &str = "xf_user";

pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub fn current_domain() -> &'static str {
    DOMAINS[0]
}

/// The site's address, sent as the referer.
pub fn site_url() -> String {
    format!("https://{}/", current_domain())
}

fn link(kind: RsLinkType, id: &str) -> RsLink {
    RsLink {
        platform: PLATFORM.into(),
        kind: Some(kind),
        id: id.to_string(),
        file: None,
        user: None,
        plugin: Some("lamruil".into()),
    }
}

/// A URL on one of the `DOMAINS`, its path segments.
fn site_segments(url: &Url) -> Option<Vec<&str>> {
    let host = url.host_str()?;
    let host = host.strip_prefix("www.").unwrap_or(host);
    if !DOMAINS.contains(&host) {
        return None;
    }
    Some(url.path_segments()?.collect())
}

/// A URL on any of the `DOMAINS`: a thread (`/threads/name.12345/…`) is a Profile link
/// whose id is the thread's path segment (pages, anchors and the query are dropped), a
/// post (`/posts/678/`) a Post link. Anything else is `None`.
pub fn parse_url(url: &str) -> Option<RsLink> {
    let parsed = Url::parse(url).ok()?;
    match site_segments(&parsed)?.as_slice() {
        ["threads", thread, ..] if !thread.is_empty() => Some(link(RsLinkType::Profile, thread)),
        ["posts", post, ..] if !post.is_empty() && post.bytes().all(|b| b.is_ascii_digit()) => {
            Some(link(RsLinkType::Post, post))
        }
        _ => None,
    }
}

/// A `leakimedia` link's URL on the current domain.
pub fn expand_link(link: &RsLink) -> Option<String> {
    if link.platform != PLATFORM {
        return None;
    }
    match link.kind {
        Some(RsLinkType::Profile) => Some(thread_url(&link.id, 1)),
        Some(RsLinkType::Post) => Some(post_url(&link.id)),
        _ => None,
    }
}

/// A thread's page (1 is the first).
pub fn thread_url(thread: &str, page: u32) -> String {
    if page <= 1 {
        format!("https://{}/threads/{}/", current_domain(), thread)
    } else {
        format!(
            "https://{}/threads/{}/page-{}",
            current_domain(),
            thread,
            page
        )
    }
}

/// A post's permanent link: it stays the same when the thread is renamed.
pub fn post_url(post: &str) -> String {
    format!("https://{}/posts/{}/", current_domain(), post)
}

/// The thread of the first Leakimedia thread link in a person's links.
pub fn thread_from_socials(socials: Option<&[RsLink]>) -> Option<String> {
    socials?
        .iter()
        .find(|link| link.platform == PLATFORM && link.kind == Some(RsLinkType::Profile))
        .map(|link| link.id.clone())
}

/// The Cookie header for the credential: the login cookie's value, or cookies as
/// `name=value` (a browser's whole Cookie header works too).
pub fn cookie_header(credential: &str) -> Option<String> {
    let credential = credential.trim();
    if credential.is_empty() {
        None
    } else if credential.contains('=') {
        Some(credential.to_string())
    } else {
        Some(format!("{}={}", USER_COOKIE, credential))
    }
}

/// The key of the page to read after `page`, the one before it: pages go from the
/// newest posts to the oldest.
pub fn next_page_key(page: u32) -> Option<String> {
    (page > 1).then(|| (page - 1).to_string())
}

pub fn parse_page_key(key: &str) -> Option<u32> {
    key.parse::<u32>().ok().filter(|page| *page >= 1)
}

// region: attachments

/// A file attached to a post (`/attachments/name-ext.123/`, relative or on one of the
/// `DOMAINS`), as its link on the current domain. Only members can read it.
pub fn attachment_url(href: &str) -> Option<String> {
    let parsed = Url::parse(&site_url()).ok()?.join(href).ok()?;
    match site_segments(&parsed)?.as_slice() {
        ["attachments", slug, ..] if is_attachment_slug(slug) => Some(format!(
            "https://{}/attachments/{}/",
            current_domain(),
            slug
        )),
        _ => None,
    }
}

/// `name-ext.123` or `123`: the attachment's id last.
fn is_attachment_slug(slug: &str) -> bool {
    let id = slug.rsplit('.').next().unwrap_or_default();
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())
}

/// An attachment's file name from its link, when the page doesn't say it: XenForo makes
/// the slug from the name, its extension after the last `-` (`clip-mp4.123` is
/// `clip.mp4`). `None` for a link without a name (`/attachments/123/`).
pub fn attachment_filename(url: &str) -> Option<String> {
    let slug = url.trim_end_matches('/').rsplit('/').next()?;
    let (name, id) = slug.rsplit_once('.')?;
    if name.is_empty() || !is_attachment_slug(id) {
        return None;
    }
    Some(match name.rsplit_once('-') {
        Some((stem, extension)) if !stem.is_empty() && !extension.is_empty() => {
            format!("{stem}.{extension}")
        }
        _ => name.to_string(),
    })
}

/// The last segment of a file's link, its query left out.
pub fn file_name(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    parsed
        .path_segments()?
        .next_back()
        .filter(|name| !name.is_empty())
        .map(str::to_string)
}

/// The kind of a file, from its name's extension.
pub fn file_kind(filename: &str) -> Option<RsFileType> {
    let (_, extension) = filename.rsplit_once('.')?;
    match extension.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "heif" | "avif" | "bmp" => {
            Some(RsFileType::Photo)
        }
        "mp4" | "m4v" | "mov" | "webm" | "mkv" | "avi" | "wmv" | "flv" | "3gp" | "ts" => {
            Some(RsFileType::Video)
        }
        _ => None,
    }
}

/// The request reading an attachment's original with the login cookie: the same request
/// (its title, post, thumbnail…), private as it carries the cookie, and not to be kept.
/// `None` for any other link.
pub fn attachment_request(request: &RsRequest, cookie: &str) -> Option<RsRequest> {
    let url = attachment_url(&request.url)?;
    Some(RsRequest {
        url,
        status: RsRequestStatus::FinalPrivate,
        permanent: false,
        referer: Some(site_url()),
        headers: Some(vec![("Cookie".into(), cookie.to_string())]),
        ..request.clone()
    })
}

// endregion

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("valid selector")
}

/// The number of a thread's last page, from the page links (1 without any).
pub fn last_page(html: &str) -> u32 {
    let doc = Html::parse_document(html);
    doc.select(&selector(".pageNav-page a"))
        .filter_map(|a| a.text().collect::<String>().trim().parse::<u32>().ok())
        .max()
        .unwrap_or(1)
}

/// Whether the page was read by a member (the login cookie worked).
pub fn logged_in(html: &str) -> bool {
    let doc = Html::parse_document(html);
    doc.root_element().value().attr("data-logged-in") == Some("true")
}

/// What a post holds, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Media {
    /// An image of another host shown in the post, downloaded directly.
    Image { url: String },
    /// A file attached to the post (`url` is its link). The original is for members
    /// only; an image also has a public copy the forum shows (`display`, at most 1000
    /// pixels wide, in JPEG), another file (a video…) none.
    Attachment {
        url: String,
        filename: Option<String>,
        display: Option<String>,
    },
    /// A video embedded in the post (an `iframe` of a video host), resolved by the
    /// request plugin of its host, if there is one.
    Video { url: String },
    /// A file the forum serves publicly, played in the post (an attached video, in a
    /// `video` element of a member's page): downloaded directly, no cookie needed. Its
    /// attachment link can't be used: the forum redirects it to a broken address.
    File { url: String },
    /// A link (a video host, a file host…), resolved by the request plugin of its host,
    /// if there is one. Its picture is the forum's preview of it, or the image posted
    /// right under it (`take_previews`).
    Link {
        url: String,
        title: Option<String>,
        thumbnail: Option<String>,
    },
}

impl Media {
    fn url(&self) -> &str {
        match self {
            Media::Image { url }
            | Media::Attachment { url, .. }
            | Media::Video { url }
            | Media::File { url }
            | Media::Link { url, .. } => url,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Post {
    pub id: String,
    /// Milliseconds since the epoch.
    pub created: Option<i64>,
    pub media: Vec<Media>,
}

/// A thread page: its title and its posts, newest first.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ThreadPage {
    pub title: Option<String>,
    pub posts: Vec<Post>,
}

fn is_http(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

fn has_class(element: &ElementRef, class: &str) -> bool {
    element.value().classes().any(|c| c == class)
}

/// Inside a quote of another post: its media belong to that post.
fn in_quote(element: &ElementRef) -> bool {
    element
        .ancestors()
        .filter_map(ElementRef::wrap)
        .any(|a| a.value().name() == "blockquote" || has_class(&a, "bbCodeBlock--quote"))
}

/// The attachment link around an element (an attached image shown in the post).
fn attachment_around(element: &ElementRef) -> Option<String> {
    element
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|a| a.value().name() == "a")
        .and_then(|a| a.value().attr("href"))
        .and_then(attachment_url)
}

fn non_empty(text: Option<&str>) -> Option<String> {
    text.map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
}

/// Where YouTube keeps its videos' posters, each named after its video's id.
pub fn embed_poster(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    if !matches!(
        host.strip_prefix("www.").unwrap_or(host),
        "youtube.com" | "youtube-nocookie.com"
    ) {
        return None;
    }
    match parsed.path_segments()?.collect::<Vec<_>>().as_slice() {
        ["embed", id]
            if !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') =>
        {
            Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
        }
        _ => None,
    }
}

/// An image of the forum as a thumbnail, through the server with the forum as referer.
fn site_image(url: &str) -> Box<RsRequest> {
    Box::new(RsRequest {
        url: url.to_string(),
        status: RsRequestStatus::FinalPrivate,
        referer: Some(site_url()),
        ..Default::default()
    })
}

fn body_media(body: ElementRef) -> Vec<Media> {
    let unfurl_title = selector(".js-unfurl-title");
    let unfurl_image = selector("img.bbCodeBlockUnfurl-image");
    let image = selector("img");
    let shown = selector("img.bbImage");
    let source = selector("source");
    body.descendants()
        .filter_map(ElementRef::wrap)
        .filter(|element| !in_quote(element))
        .filter_map(|element| {
            let value = element.value();
            match value.name() {
                // A file attached to the post, shown (an image) or as a link.
                "a" if value.attr("href").and_then(attachment_url).is_some() => {
                    let url = value.attr("href").and_then(attachment_url)?;
                    let img = element.select(&shown).next();
                    let filename = img
                        .and_then(|i| non_empty(i.value().attr("title")))
                        .or_else(|| img.and_then(|i| non_empty(i.value().attr("alt"))))
                        .or_else(|| attachment_filename(&url));
                    let display = img
                        .and_then(|i| i.value().attr("src"))
                        .filter(|src| is_http(src))
                        .map(str::to_string);
                    Some(Media::Attachment {
                        url,
                        filename,
                        display,
                    })
                }
                // An attached image a member's page shows by its attachment link (no
                // link around it, no public copy).
                "img"
                    if has_class(&element, "bbImage")
                        && attachment_around(&element).is_none()
                        && value.attr("src").and_then(attachment_url).is_some() =>
                {
                    let url = value.attr("src").and_then(attachment_url)?;
                    Some(Media::Attachment {
                        filename: non_empty(value.attr("title"))
                            .or_else(|| non_empty(value.attr("alt")))
                            .or_else(|| attachment_filename(&url)),
                        url,
                        display: None,
                    })
                }
                "img"
                    if has_class(&element, "bbImage") && attachment_around(&element).is_none() =>
                {
                    value
                        .attr("data-url")
                        .or_else(|| value.attr("src"))
                        .filter(|url| is_http(url))
                        .map(|url| Media::Image {
                            url: url.to_string(),
                        })
                }
                // An attached video a member's page plays: its public file.
                "video" => value
                    .attr("src")
                    .or_else(|| element.select(&source).find_map(|s| s.value().attr("src")))
                    .filter(|url| is_http(url))
                    .map(|url| Media::File {
                        url: url.to_string(),
                    }),
                "iframe" => value
                    .attr("src")
                    .filter(|url| is_http(url))
                    .map(|url| Media::Video {
                        url: url.to_string(),
                    }),
                // A link the forum previews: the file's name and a thumbnail.
                "div" if has_class(&element, "bbCodeBlock--unfurl") => value
                    .attr("data-url")
                    .filter(|url| is_http(url))
                    .map(|url| Media::Link {
                        url: url.to_string(),
                        title: element
                            .select(&unfurl_title)
                            .next()
                            .and_then(|t| non_empty(Some(&t.text().collect::<String>()))),
                        thumbnail: element
                            .select(&unfurl_image)
                            .next()
                            .and_then(|i| i.value().attr("src"))
                            .filter(|url| is_http(url))
                            .map(str::to_string),
                    }),
                // A link around an image is the image host's page: the image is taken.
                // Its text names it, unless it is the address itself.
                "a" if has_class(&element, "link--external")
                    && element.select(&image).next().is_none() =>
                {
                    value
                        .attr("href")
                        .filter(|url| is_http(url))
                        .map(|url| Media::Link {
                            url: url.to_string(),
                            title: non_empty(Some(&element.text().collect::<String>()))
                                .filter(|text| !is_http(text)),
                            thumbnail: None,
                        })
                }
                _ => None,
            }
        })
        .collect()
}

/// The files attached to a post and not shown in it, listed under it.
fn listed_attachments(article: ElementRef) -> Vec<Media> {
    let preview = selector("a.file-preview");
    let img = selector("img");
    let name = selector(".file-name");
    article
        .select(&selector("section.message-attachments li.file"))
        .filter_map(|file| {
            let url = file
                .select(&preview)
                .next()
                .and_then(|a| a.value().attr("href"))
                .and_then(attachment_url)?;
            let filename = file
                .select(&name)
                .next()
                .and_then(|n| {
                    non_empty(n.value().attr("title"))
                        .or_else(|| non_empty(Some(&n.text().collect::<String>())))
                })
                .or_else(|| attachment_filename(&url));
            let display = file
                .select(&img)
                .next()
                .and_then(|i| i.value().attr("src"))
                .filter(|src| is_http(src))
                .map(str::to_string);
            Some(Media::Attachment {
                url,
                filename,
                display,
            })
        })
        .collect()
}

fn post_media(article: ElementRef) -> Vec<Media> {
    let body = selector("div.bbWrapper");
    let mut media: Vec<Media> = vec![];
    let found = article
        .select(&body)
        .next()
        .map(body_media)
        .unwrap_or_default()
        .into_iter()
        .chain(listed_attachments(article));
    for found in found {
        if !media.iter().any(|m| m.url() == found.url()) {
            media.push(found);
        }
    }
    take_previews(media)
}

/// Posters put a link's preview right under it: an image of another host that follows
/// links without a picture is their thumbnail, not an item of its own. Only the first
/// image after them: the next ones are the post's.
fn take_previews(media: Vec<Media>) -> Vec<Media> {
    let mut kept: Vec<Media> = Vec::with_capacity(media.len());
    // The links without a picture since the last other item, by their place in `kept`.
    let mut waiting: Vec<usize> = vec![];
    for item in media {
        match item {
            Media::Link {
                thumbnail: None, ..
            } => {
                waiting.push(kept.len());
                kept.push(item);
            }
            Media::Image { url } if !waiting.is_empty() => {
                for index in waiting.drain(..) {
                    if let Media::Link { thumbnail, .. } = &mut kept[index] {
                        *thumbnail = Some(url.clone());
                    }
                }
            }
            item => {
                waiting.clear();
                kept.push(item);
            }
        }
    }
    kept
}

/// A thread page's posts, newest first, with what they hold (quotes left out).
pub fn parse_thread_page(html: &str) -> ThreadPage {
    let doc = Html::parse_document(html);
    let title = doc
        .select(&selector("meta[property=\"og:title\"]"))
        .next()
        .and_then(|m| non_empty(m.value().attr("content")));
    let time = selector("time.u-dt");
    let mut posts: Vec<Post> = doc
        .select(&selector("article.message--post"))
        .filter_map(|article| {
            let id = article
                .value()
                .attr("data-content")?
                .strip_prefix("post-")?
                .to_string();
            // XenForo 2.3 says `data-time`, older versions `data-timestamp`.
            let created = article
                .select(&time)
                .next()
                .and_then(|t| {
                    t.value()
                        .attr("data-time")
                        .or_else(|| t.value().attr("data-timestamp"))
                })
                .and_then(|t| t.parse::<i64>().ok())
                .map(|seconds| seconds * 1000);
            Some(Post {
                id,
                created,
                media: post_media(article),
            })
        })
        .collect();
    posts.reverse();
    ThreadPage { title, posts }
}

/// Gives the attachments of a member's page the forum's public copies a guest's page
/// shows of them (the same attachment link), as their thumbnails: a member's page shows
/// attached images by their link only.
pub fn add_guest_copies(member: &mut ThreadPage, guest: &ThreadPage) {
    let copies: std::collections::HashMap<&str, &str> = guest
        .posts
        .iter()
        .flat_map(|post| &post.media)
        .filter_map(|media| match media {
            Media::Attachment {
                url,
                display: Some(display),
                ..
            } => Some((url.as_str(), display.as_str())),
            _ => None,
        })
        .collect();
    for media in member.posts.iter_mut().flat_map(|post| &mut post.media) {
        if let Media::Attachment { url, display, .. } = media {
            if display.is_none() {
                *display = copies.get(url.as_str()).map(|copy| copy.to_string());
            }
        }
    }
}

/// One group per media, newest post first, a post's media in order: on a forum a
/// post is not one item, each photo or video it holds is (a result, a card, a media
/// of the library). Each one's `origin_url` is its post's link with the media's own
/// fragment (`media_origin_url`): a person followed remembers each media as seen, and
/// the library records the post (a link's fragment is dropped when parsed).
///
/// - An image of another host downloads directly, through the server, with the forum
///   as referer, and is its own `thumbnail`.
/// - An attachment, for a `member` (the page was read with the login cookie), is its
///   original: its link, which this plugin's `process` reads with the cookie, with the
///   forum's copy as thumbnail. Otherwise an image is the forum's public copy, like an
///   image of another host, and another file (a video…) is left out: only members can
///   read it. A member's page shows attached images by their link, with no forum
///   copy: the lookup takes the guest page's copies (`add_guest_copies`).
/// - An attached video a member's page plays is its public file (`File`), read
///   directly: `finalPublic`, permanent. A guest's page only links it.
/// - Embedded videos and links are left to the request plugin of their host
///   (`Unprocessed`), a video marked as one, with its poster when its host is known
///   (`embed_poster`). A link's picture (its preview) is read like an image of another
///   host.
pub fn post_groups(page: &ThreadPage, member: bool) -> Vec<RsGroupDownload> {
    page.posts
        .iter()
        .flat_map(|post| {
            let base = RsRequest {
                referer: Some(site_url()),
                title: page.title.clone(),
                created: post.created,
                ..Default::default()
            };
            let image = |url: &str| RsRequest {
                url: url.to_string(),
                status: RsRequestStatus::FinalPrivate,
                permanent: true,
                kind: Some(RsFileType::Photo),
                thumbnail: Some(site_image(url)),
                ..base.clone()
            };
            let requests: Vec<RsRequest> = post
                .media
                .iter()
                .filter_map(|media| {
                    let request = match media {
                        Media::Image { url } => Some(image(url)),
                        Media::Attachment {
                            url,
                            filename,
                            display,
                        } if member => Some(RsRequest {
                            url: url.clone(),
                            status: RsRequestStatus::Unprocessed,
                            permanent: true,
                            filename: filename.clone(),
                            kind: filename.as_deref().and_then(file_kind),
                            thumbnail: display.as_deref().map(site_image),
                            ..base.clone()
                        }),
                        Media::Attachment { display, .. } => display.as_deref().map(image),
                        Media::File { url } => {
                            let filename = file_name(url);
                            Some(RsRequest {
                                url: url.clone(),
                                status: RsRequestStatus::FinalPublic,
                                permanent: true,
                                kind: filename
                                    .as_deref()
                                    .and_then(file_kind)
                                    .or(Some(RsFileType::Video)),
                                filename,
                                referer: None,
                                ..base.clone()
                            })
                        }
                        Media::Video { url } => Some(RsRequest {
                            url: url.clone(),
                            status: RsRequestStatus::Unprocessed,
                            kind: Some(RsFileType::Video),
                            thumbnail: embed_poster(url)
                                .map(|url| Box::new(RsRequest::from_url(url))),
                            ..base.clone()
                        }),
                        Media::Link {
                            url,
                            title,
                            thumbnail,
                        } => Some(RsRequest {
                            url: url.clone(),
                            status: RsRequestStatus::Unprocessed,
                            title: title.clone().or_else(|| page.title.clone()),
                            thumbnail: thumbnail.as_deref().map(site_image),
                            ..base.clone()
                        }),
                    }?;
                    Some(RsRequest {
                        origin_url: Some(media_origin_url(&post.id, media.url())),
                        ..request
                    })
                })
                .collect();
            requests.into_iter().map(|request| RsGroupDownload {
                group: false,
                group_thumbnail: request.thumbnail.as_deref().cloned(),
                requests: vec![request],
                ..Default::default()
            })
        })
        .collect()
}

/// A media's `origin_url`: its post's link, with a fragment that stays the same for the
/// media (a hash of its link in the post, the same for a guest and a member).
pub fn media_origin_url(post: &str, media_url: &str) -> String {
    // FNV-1a, 64 bits: stable across builds and versions, unlike `DefaultHasher`.
    let hash = media_url.bytes().fold(0xcbf29ce484222325u64, |hash, byte| {
        (hash ^ byte as u64).wrapping_mul(0x100000001b3)
    });
    format!("{}#media-{hash:016x}", post_url(post))
}
