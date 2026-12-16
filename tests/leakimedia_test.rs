#[allow(dead_code)]
#[path = "../src/leakimedia.rs"]
mod leakimedia;

use leakimedia::{
    add_guest_copies, attachment_filename, attachment_request, attachment_url, cookie_header,
    embed_poster, expand_link, file_kind, file_name, last_page, logged_in, media_origin_url,
    next_page_key, parse_page_key, parse_thread_page, parse_url, post_groups, thread_from_socials,
    thread_url, Media,
};
use rs_plugin_common_interfaces::{
    request::RsGroupDownload, RsFileType, RsLink, RsLinkType, RsRequest, RsRequestStatus,
};

// region: links

#[test]
fn a_thread_gives_the_same_link_from_any_of_its_urls() {
    for url in [
        "https://leakimedia.com/threads/sample_name.12345/page-29#post-1663109",
        "https://www.leakimedia.com/threads/sample_name.12345/",
        "https://leakimedia.com/threads/sample_name.12345/?order=reaction_score",
        "https://leakimedia.com/threads/sample_name.12345",
        "https://leakimedia.com/threads/sample_name.12345/post-678",
        "https://leakimedia.com/threads/sample_name.12345/latest",
    ] {
        let link = parse_url(url).expect(url);
        assert_eq!(link.platform, "leakimedia", "{url}");
        assert_eq!(link.kind, Some(RsLinkType::Profile), "{url}");
        assert_eq!(link.id, "sample_name.12345", "{url}");
        assert_eq!(link.user, None, "{url}");
        assert_eq!(link.plugin.as_deref(), Some("lamruil"), "{url}");
    }
}

#[test]
fn a_post_is_a_post_link() {
    for url in [
        "https://leakimedia.com/posts/678/",
        "https://www.leakimedia.com/posts/678",
    ] {
        let link = parse_url(url).expect(url);
        assert_eq!(link.kind, Some(RsLinkType::Post), "{url}");
        assert_eq!(link.id, "678", "{url}");
        assert_eq!(
            expand_link(&link).as_deref(),
            Some("https://leakimedia.com/posts/678/")
        );
    }
}

#[test]
fn a_thread_link_expands_to_its_first_page() {
    let link = parse_url("https://leakimedia.com/threads/sample_name.12345/page-29").unwrap();
    assert_eq!(
        expand_link(&link).as_deref(),
        Some("https://leakimedia.com/threads/sample_name.12345/")
    );
}

#[test]
fn a_link_saved_by_another_plugin_expands() {
    let link = RsLink {
        platform: "leakimedia".into(),
        kind: Some(RsLinkType::Profile),
        id: "sample_name.12345".into(),
        ..Default::default()
    };
    assert_eq!(
        expand_link(&link).as_deref(),
        Some("https://leakimedia.com/threads/sample_name.12345/")
    );
}

#[test]
fn other_urls_are_not_parsed() {
    for url in [
        "https://leakimedia.com/",
        "https://leakimedia.com/forums/instagram.16/",
        "https://leakimedia.com/threads/",
        "https://leakimedia.com/posts/abc/",
        "https://leakimedia.com/attachments/clip-mp4.1477924/",
        "https://cdn01.leakimedia.com/data/attachments/1477/1477007-abc.jpg",
        "https://simpcity.cr/threads/sample_name.12345/",
        "not a url",
    ] {
        assert_eq!(parse_url(url), None, "{url}");
    }
}

#[test]
fn other_links_are_not_expanded() {
    for link in [
        RsLink {
            platform: "leakimedia".into(),
            kind: Some(RsLinkType::Video),
            id: "1".into(),
            ..Default::default()
        },
        RsLink {
            platform: "simpcity".into(),
            kind: Some(RsLinkType::Profile),
            id: "sample_name.12345".into(),
            ..Default::default()
        },
    ] {
        assert_eq!(expand_link(&link), None);
    }
}

#[test]
fn the_thread_is_the_first_leakimedia_thread_link() {
    let socials = vec![
        RsLink {
            platform: "instagram".into(),
            kind: Some(RsLinkType::Profile),
            id: "someone".into(),
            ..Default::default()
        },
        parse_url("https://leakimedia.com/posts/678/").unwrap(),
        parse_url("https://leakimedia.com/threads/sample_name.12345/").unwrap(),
    ];
    assert_eq!(
        thread_from_socials(Some(&socials)).as_deref(),
        Some("sample_name.12345")
    );
    assert_eq!(thread_from_socials(Some(&socials[..2])), None);
    assert_eq!(thread_from_socials(None), None);
}

// endregion

#[test]
fn the_cookie_is_the_value_or_cookies() {
    assert_eq!(
        cookie_header(" 123,abc ").as_deref(),
        Some("xf_user=123,abc")
    );
    assert_eq!(cookie_header("a=1; b=2").as_deref(), Some("a=1; b=2"));
    assert_eq!(cookie_header("  "), None);
}

#[test]
fn pages_go_from_the_newest_back() {
    assert_eq!(thread_url("t.1", 1), "https://leakimedia.com/threads/t.1/");
    assert_eq!(
        thread_url("t.1", 7),
        "https://leakimedia.com/threads/t.1/page-7"
    );
    assert_eq!(next_page_key(7).as_deref(), Some("6"));
    assert_eq!(next_page_key(1), None);
    assert_eq!(parse_page_key("6"), Some(6));
    assert_eq!(parse_page_key("0"), None);
    assert_eq!(parse_page_key("x"), None);
}

// region: attachments

#[test]
fn an_attachment_is_its_link_on_the_current_domain() {
    for href in [
        "/attachments/clip-mp4.1477924/",
        "https://leakimedia.com/attachments/clip-mp4.1477924/",
        "https://www.leakimedia.com/attachments/clip-mp4.1477924",
    ] {
        assert_eq!(
            attachment_url(href).as_deref(),
            Some("https://leakimedia.com/attachments/clip-mp4.1477924/"),
            "{href}"
        );
    }
    assert_eq!(
        attachment_url("https://leakimedia.com/attachments/1475989/").as_deref(),
        Some("https://leakimedia.com/attachments/1475989/")
    );
    for href in [
        "/attachments/",
        "/attachments/clip-mp4/",
        "https://other.example/attachments/clip-mp4.1/",
        "https://cdn01.leakimedia.com/data/attachments/1477/1477007-abc.jpg",
        "/threads/sample_name.12345/",
    ] {
        assert_eq!(attachment_url(href), None, "{href}");
    }
}

#[test]
fn an_attachment_is_named_from_its_slug() {
    assert_eq!(
        attachment_filename("https://leakimedia.com/attachments/my_clip_2026-mp4.1477924/")
            .as_deref(),
        Some("my_clip_2026.mp4")
    );
    assert_eq!(
        attachment_filename("https://leakimedia.com/attachments/1475989/"),
        None
    );
    assert_eq!(file_kind("a.MP4"), Some(RsFileType::Video));
    assert_eq!(file_kind("a.jpeg"), Some(RsFileType::Photo));
    assert_eq!(file_kind("a.zip"), None);
    assert_eq!(file_kind("noextension"), None);
}

#[test]
fn an_attachment_is_read_with_the_cookie_and_not_kept() {
    let request = RsRequest {
        url: "https://leakimedia.com/attachments/clip-mp4.1477924/".into(),
        permanent: true,
        kind: Some(RsFileType::Video),
        filename: Some("clip.mp4".into()),
        origin_url: Some("https://leakimedia.com/posts/678/".into()),
        ..Default::default()
    };
    let read = attachment_request(&request, "xf_user=1,abc").unwrap();
    assert_eq!(read.url, request.url);
    assert_eq!(read.status, RsRequestStatus::FinalPrivate);
    assert!(!read.permanent);
    assert_eq!(read.referer.as_deref(), Some("https://leakimedia.com/"));
    assert_eq!(
        read.headers,
        Some(vec![("Cookie".to_string(), "xf_user=1,abc".to_string())])
    );
    assert_eq!(read.kind, Some(RsFileType::Video));
    assert_eq!(read.filename.as_deref(), Some("clip.mp4"));
    assert_eq!(read.origin_url, request.origin_url);

    let other = RsRequest::from_url("https://other.example/v/2");
    assert_eq!(attachment_request(&other, "xf_user=1,abc"), None);
}

// endregion

#[test]
fn a_youtube_embed_has_its_poster() {
    assert_eq!(
        embed_poster("https://www.youtube.com/embed/abc_D-9?wmode=opaque").as_deref(),
        Some("https://i.ytimg.com/vi/abc_D-9/hqdefault.jpg")
    );
    assert_eq!(embed_poster("https://videohost.example/embed/vid1"), None);
    assert_eq!(embed_poster("https://www.youtube.com/watch?v=abc"), None);
}

// region: thread pages

/// The post of a media's `origin_url`: the link before its media's fragment.
fn post_of(request: &RsRequest) -> Option<&str> {
    let origin = request.origin_url.as_deref()?;
    let (post, fragment) = origin.split_once('#')?;
    assert!(fragment.starts_with("media-"), "{origin}");
    Some(post)
}

/// The groups, one per media, gathered back by post in order: each group holds one
/// media, its own thumbnail as the group's.
fn by_post(groups: Vec<RsGroupDownload>) -> Vec<RsGroupDownload> {
    let mut posts: Vec<RsGroupDownload> = vec![];
    for group in groups {
        assert!(!group.group);
        let [request] = group.requests.as_slice() else {
            panic!("one media per group: {:?}", group.requests);
        };
        assert_eq!(group.group_thumbnail.as_ref(), request.thumbnail.as_deref());
        let post = post_of(request).map(str::to_string);
        match posts.last_mut() {
            Some(last) if post_of(&last.requests[0]).map(str::to_string) == post => {
                last.group_thumbnail = last.group_thumbnail.take().or(group.group_thumbnail);
                last.requests.push(request.clone());
            }
            _ => posts.push(group),
        }
    }
    posts
}

/// A post as Leakimedia renders it (XenForo 2.3), around `body` and the attachment list.
fn post(id: u64, time: i64, body: &str, attachments: &str) -> String {
    format!(
        r#"<article class="message message--post js-post js-inlineModContainer   "
		data-author="someone"
		data-content="post-{id}"
		id="js-post-{id}">
  <span class="u-anchorTarget" id="post-{id}"></span>
  <div class="message-inner"><div class="message-cell message-cell--main"><div class="message-main js-quickEditTarget">
    <header class="message-attribution message-attribution--split"><ul class="message-attribution-main listInline ">
      <li class="u-concealed"><a href="/threads/sample_name.12345/post-{id}" rel="nofollow"><time  class="u-dt" dir="auto" datetime="2026-12-14T10:00:00+0100" data-time="{time}" data-date-string="14/12/26" data-time-string="10:00" title="14/12/26" itemprop="datePublished">14/12/26</time></a></li>
    </ul></header>
    <div class="message-content js-messageContent">
      <div class="message-userContent lbContainer js-lbContainer " data-lb-id="post-{id}">
        <div class="message-fields message-fields--before">
          <dl class="pairs pairs--columns pairs--fixedSmall pairs--customField" data-field="cf8"><dt>Instagram URL</dt>
          <dd><a href="https://www.instagram.com/someone/" class="link link--external" rel="nofollow" target="_blank">https://www.instagram.com/someone/</a></dd></dl>
        </div>
        <article class="message-body js-selectToQuote"><div >
          <div class="bbWrapper">{body}</div>
        </div><div class="js-selectToQuoteEnd">&nbsp;</div></article>
        {attachments}
      </div>
    </div>
    <footer class="message-footer"><a class="reactionsBar-link" href="/posts/{id}/reactions">reactions</a></footer>
  </div></div></div>
  <aside class="message-signature"><div class="bbWrapper"><a href="https://signature.example/" class="link link--external">signature</a></div></aside>
</article>"#
    )
}

fn page(logged_in: bool, pages: &[u32], posts: &[String]) -> String {
    let nav: String = pages
        .iter()
        .map(|p| {
            format!(r#"<li class="pageNav-page "><a href="/threads/sample_name.12345/page-{p}">{p}</a></li>"#)
        })
        .collect();
    format!(
        r#"<!DOCTYPE html>
<html id="XF" lang="fr-FR" dir="LTR"
	data-app="public"
	data-template="thread_view"
	data-logged-in="{logged_in}"
	data-cookie-prefix="xf_"
	class="has-no-js template-thread_view">
<head>
<meta property="og:title" content="Instagram - Sample_name" />
<link rel="canonical" href="https://leakimedia.com/threads/sample_name.12345/" />
</head><body>
<div class="pageNav"><ul class="pageNav-main">{nav}</ul></div>
<div class="block-body js-replyNewMessageContainer">{}</div>
</body></html>"#,
        posts.join("\n")
    )
}

/// Attachments shown in the post: two images and a video, an external image.
const ATTACHED_POST: &str = r#"<a href="https://leakimedia.com/attachments/first-photo-jpg.1477925/" target="_blank"><img src="https://cdn01.leakimedia.com/data/attachments/1479/1479010-aaa.jpg" class="bbImage " style="width: 320px" alt="first photo.jpg" title="first photo.jpg" width="1000" height="1334" loading="lazy" /></a><a href="https://leakimedia.com/attachments/second-png.1477926/" target="_blank"><img src="https://leakimedia.com/data/attachments/1479/1479011-bbb.jpg" class="bbImage " style="" alt="second.png" width="1000" height="1334" loading="lazy" /></a>
<br />
<a href="https://leakimedia.com/attachments/my_clip-mp4.1477924/" target="_blank">Voir la pièce jointe my_clip.mp4</a>
<img src="https://images.example/full/one.jpg" class="bbImage " alt="one.jpg" loading="lazy" />
<img src="data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP" class="smilie smilie--sprite smilie--sprite1" alt=":)" />"#;

/// Links: a file host with a preview, a bare link, an embed, a link inside the forum.
const LINK_POST: &str = r#"<div class="bbCodeBlock bbCodeBlock--unfurl js-unfurl fauxBlockLink" data-unfurl="true" data-url="https://filehost.example/d/file1" data-host="filehost.example">
  <div class="contentRow"><div class="contentRow-figure"><img src="https://filehost.example/t/thumb1" loading="lazy" alt="filehost.example" class="bbCodeBlockUnfurl-image" /></div>
  <div class="contentRow-main"><h3 class="contentRow-header js-unfurl-title"><a href="https://filehost.example/d/file1" class="link link--external fauxBlockLink-blockLink" target="_blank" rel="nofollow ugc noopener"> sample video.mp4 </a></h3></div></div>
</div>
<a href="https://other.example/folder/2#key" target="_blank" class="link link--external" rel="nofollow ugc noopener">https://other.example/folder/2#key</a>
<span data-s9e-mediaembed="youtube"><iframe allowfullscreen="" loading="lazy" scrolling="no" src="https://www.youtube.com/embed/abc_D-9?wmode=opaque"></iframe></span>
<a href="/threads/other.2/" class="link link--internal">another thread</a>"#;

/// A reply quoting a post with an attachment.
const QUOTE_POST: &str = r#"<blockquote data-attributes="member: 1" data-quote="other" data-source="post: 100" class="bbCodeBlock bbCodeBlock--expandable bbCodeBlock--quote js-expandWatch">
  <div class="bbCodeBlock-content"><div class="bbCodeBlock-expandContent js-expandContent ">
    <a href="https://leakimedia.com/attachments/1475989/" target="_blank">Voir la pièce jointe 1475989</a>
    <a href="https://other.example/folder/2#key" class="link link--external">quoted</a>
  </div></div>
</blockquote>Thanks!"#;

/// The list under a post: the files not shown in it.
const LISTED: &str = r#"<section class="message-attachments">
  <h4 class="block-textHeader">Pièces jointes</h4>
  <ul class="attachmentList">
    <li class="file file--linked"><a class="u-anchorTarget" id="attachment-1454880"></a>
      <a class="file-preview " href="/attachments/screenshot-jpg.1454880/" data-type="" target="_blank">
        <img src="https://cdn01.leakimedia.com/data/attachments/1455/1455965-ccc.jpg" alt="Screenshot.jpg" width="1000" height="1302" loading="lazy" />
      </a>
      <div class="file-content"><div class="file-info"><span class="file-name" title="Screenshot.jpg">Screenshot.jpg</span></div></div>
    </li>
    <li class="file file--linked"><a class="u-anchorTarget" id="attachment-1454881"></a>
      <a class="file-preview" href="/attachments/vid_20260202-mp4.1454881/" target="_blank"><span class="file-typeIcon"><i class="fa--xf far fa-file-video" aria-hidden="true"></i></span></a>
      <div class="file-content"><div class="file-info"><span class="file-name" title="VID_20260202.mp4">VID_20260202.mp4</span></div></div>
    </li>
  </ul>
</section>"#;

fn sample_page(logged_in: bool) -> String {
    page(
        logged_in,
        &[1, 2, 3, 29],
        &[
            post(100, 1_797_000_000, ATTACHED_POST, ""),
            post(101, 1_797_000_100, QUOTE_POST, ""),
            post(102, 1_797_000_200, LINK_POST, ""),
            post(103, 1_797_001_138, "Something new", LISTED),
        ],
    )
}

#[test]
fn the_last_page_is_the_highest_page_link() {
    assert_eq!(last_page(&sample_page(false)), 29);
    assert_eq!(last_page(&page(false, &[], &[])), 1);
}

#[test]
fn the_page_says_whether_a_member_read_it() {
    assert!(logged_in(&sample_page(true)));
    assert!(!logged_in(&sample_page(false)));
}

#[test]
fn posts_are_read_newest_first_without_quotes() {
    let thread = parse_thread_page(&sample_page(false));
    assert_eq!(thread.title.as_deref(), Some("Instagram - Sample_name"));
    let ids: Vec<&str> = thread.posts.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["103", "102", "101", "100"]);
    assert_eq!(thread.posts[0].created, Some(1_797_001_138_000));

    assert_eq!(
        thread.posts[0].media,
        [
            Media::Attachment {
                url: "https://leakimedia.com/attachments/screenshot-jpg.1454880/".into(),
                filename: Some("Screenshot.jpg".into()),
                display: Some(
                    "https://cdn01.leakimedia.com/data/attachments/1455/1455965-ccc.jpg".into()
                ),
            },
            Media::Attachment {
                url: "https://leakimedia.com/attachments/vid_20260202-mp4.1454881/".into(),
                filename: Some("VID_20260202.mp4".into()),
                display: None,
            },
        ]
    );
    // Not the custom fields (the person's profiles), not the signature.
    assert_eq!(
        thread.posts[1].media,
        [
            Media::Link {
                url: "https://filehost.example/d/file1".into(),
                title: Some("sample video.mp4".into()),
                thumbnail: Some("https://filehost.example/t/thumb1".into()),
            },
            Media::Link {
                url: "https://other.example/folder/2#key".into(),
                title: None,
                thumbnail: None,
            },
            Media::Video {
                url: "https://www.youtube.com/embed/abc_D-9?wmode=opaque".into(),
            },
        ]
    );
    assert_eq!(thread.posts[2].media, []);
    assert_eq!(
        thread.posts[3].media,
        [
            Media::Attachment {
                url: "https://leakimedia.com/attachments/first-photo-jpg.1477925/".into(),
                filename: Some("first photo.jpg".into()),
                display: Some(
                    "https://cdn01.leakimedia.com/data/attachments/1479/1479010-aaa.jpg".into()
                ),
            },
            Media::Attachment {
                url: "https://leakimedia.com/attachments/second-png.1477926/".into(),
                filename: Some("second.png".into()),
                display: Some(
                    "https://leakimedia.com/data/attachments/1479/1479011-bbb.jpg".into()
                ),
            },
            Media::Attachment {
                url: "https://leakimedia.com/attachments/my_clip-mp4.1477924/".into(),
                filename: Some("my_clip.mp4".into()),
                display: None,
            },
            Media::Image {
                url: "https://images.example/full/one.jpg".into(),
            },
        ]
    );
}

#[test]
fn a_guest_gets_the_forum_copies_of_images_and_no_other_attachment() {
    let groups = by_post(post_groups(&parse_thread_page(&sample_page(false)), false));
    assert_eq!(groups.len(), 3);

    // The listed screenshot only: the video needs a member.
    let listed = &groups[0];
    assert_eq!(listed.requests.len(), 1);
    let copy = &listed.requests[0];
    assert_eq!(
        copy.url,
        "https://cdn01.leakimedia.com/data/attachments/1455/1455965-ccc.jpg"
    );
    assert_eq!(copy.status, RsRequestStatus::FinalPrivate);
    assert!(copy.permanent);
    assert_eq!(copy.referer.as_deref(), Some("https://leakimedia.com/"));
    assert_eq!(copy.kind, Some(RsFileType::Photo));
    assert_eq!(copy.title.as_deref(), Some("Instagram - Sample_name"));
    assert_eq!(post_of(copy), Some("https://leakimedia.com/posts/103/"));
    assert_eq!(copy.created, Some(1_797_001_138_000));
    let thumbnail = copy.thumbnail.as_deref().unwrap();
    assert_eq!(thumbnail.url, copy.url);
    assert_eq!(thumbnail.status, RsRequestStatus::FinalPrivate);
    assert_eq!(
        thumbnail.referer.as_deref(),
        Some("https://leakimedia.com/")
    );
    assert_eq!(listed.group_thumbnail.as_ref(), Some(thumbnail));

    let links = &groups[1];
    assert!(!links.group);
    assert_eq!(
        links.group_thumbnail,
        Some(forum_image("https://filehost.example/t/thumb1"))
    );
    let file = &links.requests[0];
    assert_eq!(file.status, RsRequestStatus::Unprocessed);
    assert_eq!(file.title.as_deref(), Some("sample video.mp4"));
    assert_eq!(post_of(file), Some("https://leakimedia.com/posts/102/"));
    // A link without a preview is named after the thread.
    assert_eq!(
        links.requests[1].title.as_deref(),
        Some("Instagram - Sample_name")
    );
    let embed = &links.requests[2];
    assert_eq!(embed.status, RsRequestStatus::Unprocessed);
    assert_eq!(embed.kind, Some(RsFileType::Video));
    assert_eq!(
        embed.thumbnail,
        Some(Box::new(RsRequest::from_url(
            "https://i.ytimg.com/vi/abc_D-9/hqdefault.jpg"
        )))
    );

    let attached = &groups[2];
    let urls: Vec<&str> = attached.requests.iter().map(|r| r.url.as_str()).collect();
    assert_eq!(
        urls,
        [
            "https://cdn01.leakimedia.com/data/attachments/1479/1479010-aaa.jpg",
            "https://leakimedia.com/data/attachments/1479/1479011-bbb.jpg",
            "https://images.example/full/one.jpg",
        ]
    );
    assert!(attached
        .requests
        .iter()
        .all(|r| r.status == RsRequestStatus::FinalPrivate && r.permanent));
}

#[test]
fn a_member_gets_the_original_attachments() {
    let groups = by_post(post_groups(&parse_thread_page(&sample_page(true)), true));
    assert_eq!(groups.len(), 3);

    let listed = &groups[0];
    assert_eq!(listed.requests.len(), 2);
    let screenshot = &listed.requests[0];
    assert_eq!(
        screenshot.url,
        "https://leakimedia.com/attachments/screenshot-jpg.1454880/"
    );
    // Left to `process`, which adds the cookie: the request itself never carries it.
    assert_eq!(screenshot.status, RsRequestStatus::Unprocessed);
    assert!(screenshot.permanent);
    assert_eq!(screenshot.headers, None);
    assert_eq!(screenshot.cookies, None);
    assert_eq!(screenshot.kind, Some(RsFileType::Photo));
    assert_eq!(screenshot.filename.as_deref(), Some("Screenshot.jpg"));
    let thumbnail = screenshot.thumbnail.as_deref().unwrap();
    assert_eq!(
        thumbnail.url,
        "https://cdn01.leakimedia.com/data/attachments/1455/1455965-ccc.jpg"
    );
    assert_eq!(
        thumbnail.referer.as_deref(),
        Some("https://leakimedia.com/")
    );
    assert_eq!(listed.group_thumbnail.as_ref(), Some(thumbnail));

    let video = &listed.requests[1];
    assert_eq!(
        video.url,
        "https://leakimedia.com/attachments/vid_20260202-mp4.1454881/"
    );
    assert_eq!(video.status, RsRequestStatus::Unprocessed);
    assert_eq!(video.kind, Some(RsFileType::Video));
    assert_eq!(video.filename.as_deref(), Some("VID_20260202.mp4"));
    assert_eq!(video.thumbnail, None);
    assert_eq!(post_of(video), Some("https://leakimedia.com/posts/103/"));

    let attached = &groups[2];
    let urls: Vec<&str> = attached.requests.iter().map(|r| r.url.as_str()).collect();
    assert_eq!(
        urls,
        [
            "https://leakimedia.com/attachments/first-photo-jpg.1477925/",
            "https://leakimedia.com/attachments/second-png.1477926/",
            "https://leakimedia.com/attachments/my_clip-mp4.1477924/",
            "https://images.example/full/one.jpg",
        ]
    );
    assert_eq!(attached.requests[2].kind, Some(RsFileType::Video));
    assert_eq!(attached.requests[3].status, RsRequestStatus::FinalPrivate);
}

// endregion

// region: a member's page

/// How a member's page shows attachments: an image by its link in the lightbox (no link
/// around it), a video in a player with its public file.
const MEMBER_POST: &str = r#"<div class="lbContainer lbContainer--inline" data-lb-id="post-200" data-src="https://leakimedia.com/attachments/640d5283-jpg.1460851/" data-type="image" data-single-image="1">
  <img src="https://leakimedia.com/attachments/640d5283-jpg.1460851/" data-url="" class="bbImage" data-zoom-target="1" style="" alt="640d5283.jpg" title="640d5283.jpg" width="1079" height="1920" loading="lazy" />
</div><br />
<div class="bbMediaWrapper bbMediaWrapper--inline "><div class="bbMediaWrapper-inner">
  <video controls data-xf-init="video-init" style="">
    <source src="https://cdn01.leakimedia.com/data/video/1461/1461937-334af80.mp4" />
    <div class="bbMediaWrapper-fallback">Your browser is not able to display this video.</div>
  </video>
</div></div>"#;

#[test]
fn a_member_gets_the_videos_public_files_and_the_shown_images_originals() {
    let html = page(true, &[1], &[post(200, 1_797_000_000, MEMBER_POST, "")]);
    let thread = parse_thread_page(&html);
    assert_eq!(
        thread.posts[0].media,
        [
            Media::Attachment {
                url: "https://leakimedia.com/attachments/640d5283-jpg.1460851/".into(),
                filename: Some("640d5283.jpg".into()),
                display: None,
            },
            Media::File {
                url: "https://cdn01.leakimedia.com/data/video/1461/1461937-334af80.mp4".into(),
            },
        ]
    );

    let groups = by_post(post_groups(&thread, true));
    let [image, video] = groups[0].requests.as_slice() else {
        panic!("two requests: {:?}", groups[0].requests);
    };
    assert_eq!(image.status, RsRequestStatus::Unprocessed);
    assert_eq!(image.kind, Some(RsFileType::Photo));
    assert_eq!(image.thumbnail, None);

    assert_eq!(
        video.url,
        "https://cdn01.leakimedia.com/data/video/1461/1461937-334af80.mp4"
    );
    assert_eq!(video.status, RsRequestStatus::FinalPublic);
    assert!(video.permanent);
    assert_eq!(video.kind, Some(RsFileType::Video));
    assert_eq!(video.filename.as_deref(), Some("1461937-334af80.mp4"));
    assert_eq!(video.referer, None);
    assert_eq!(post_of(video), Some("https://leakimedia.com/posts/200/"));
}

#[test]
fn a_member_s_images_get_the_guest_page_s_copies_as_thumbnails() {
    let mut member = parse_thread_page(&page(
        true,
        &[1],
        &[post(200, 1_797_000_000, MEMBER_POST, "")],
    ));
    // The same post as a guest sees it: the image's copy, the video as a link.
    let guest_post = r#"<a href="https://leakimedia.com/attachments/640d5283-jpg.1460851/" target="_blank"><img src="https://cdn01.leakimedia.com/data/attachments/1461/1461936-abc.jpg" class="bbImage " alt="640d5283.jpg" title="640d5283.jpg" loading="lazy" /></a>
<a href="https://leakimedia.com/attachments/clip-mp4.1460852/" target="_blank">Voir la pièce jointe clip.mp4</a>"#;
    let guest = parse_thread_page(&page(
        false,
        &[1],
        &[post(200, 1_797_000_000, guest_post, "")],
    ));
    add_guest_copies(&mut member, &guest);

    let groups = by_post(post_groups(&member, true));
    let image = &groups[0].requests[0];
    assert_eq!(image.status, RsRequestStatus::Unprocessed);
    let thumbnail = image.thumbnail.as_deref().expect("the guest's copy");
    assert_eq!(
        thumbnail.url,
        "https://cdn01.leakimedia.com/data/attachments/1461/1461936-abc.jpg"
    );
    assert_eq!(groups[0].group_thumbnail.as_ref(), Some(thumbnail));
    assert_eq!(groups[0].requests[1].thumbnail, None);
}

/// An image read through the server with the forum as referer, as the page shows it.
fn forum_image(url: &str) -> RsRequest {
    RsRequest {
        url: url.into(),
        status: RsRequestStatus::FinalPrivate,
        referer: Some("https://leakimedia.com/".into()),
        ..Default::default()
    }
}

/// Links each followed by their preview, an image of another host: one video with its
/// mirror, then another video, then a photo of the post.
const PREVIEWED_LINKS_POST: &str = r#"<a href="https://videohost.example/v/first" target="_blank" class="link link--external" rel="nofollow ugc noopener"><b><span style="font-size: 18px">First video</span></b></a><br />
<a href="https://mirror.example/d/first" target="_blank" class="link link--external" rel="nofollow ugc noopener">First video</a><br />
<span style="font-size: 18px"><b><div class="bbImageWrapper  js-lbImage" title="first_xt.jpg" data-src="https://img.example/first_xt.jpg" data-type="image" data-single-image="1">
		<img src="https://img.example/first_xt.jpg" data-url="https://img.example/first_xt.jpg" class="bbImage" data-zoom-target="1" style="" alt="first_xt.jpg" title="first_xt.jpg" width="" height="" loading="lazy" />
	</div><br /><br />
<a href="https://videohost.example/v/second" target="_blank" class="link link--external" rel="nofollow ugc noopener">Second video</a></b></span><br />
<b><span style="font-size: 18px"><div class="bbImageWrapper  js-lbImage" title="second_xt.jpg" data-src="https://img.example/second_xt.jpg" data-type="image" data-single-image="1">
		<img src="https://img.example/second_xt.jpg" data-url="https://img.example/second_xt.jpg" class="bbImage" data-zoom-target="1" style="" alt="second_xt.jpg" title="second_xt.jpg" width="" height="" loading="lazy" />
	</div></span></b>
<img src="https://images.example/photo.jpg" class="bbImage" alt="photo.jpg" loading="lazy" />"#;

#[test]
fn an_image_under_links_is_their_preview() {
    let thread = parse_thread_page(&page(
        false,
        &[],
        &[post(200, 1_797_000_000, PREVIEWED_LINKS_POST, "")],
    ));
    let link = |url: &str, title: &str, thumbnail: &str| Media::Link {
        url: url.into(),
        title: Some(title.into()),
        thumbnail: Some(thumbnail.into()),
    };
    assert_eq!(
        thread.posts[0].media,
        [
            link(
                "https://videohost.example/v/first",
                "First video",
                "https://img.example/first_xt.jpg"
            ),
            link(
                "https://mirror.example/d/first",
                "First video",
                "https://img.example/first_xt.jpg"
            ),
            link(
                "https://videohost.example/v/second",
                "Second video",
                "https://img.example/second_xt.jpg"
            ),
            Media::Image {
                url: "https://images.example/photo.jpg".into(),
            },
        ]
    );

    // The post's picture is its first link's preview, and each link is named by its text.
    let groups = by_post(post_groups(&thread, false));
    let first = &groups[0].requests[0];
    assert_eq!(first.title.as_deref(), Some("First video"));
    assert_eq!(
        first.thumbnail.as_deref(),
        Some(&forum_image("https://img.example/first_xt.jpg"))
    );
    assert_eq!(groups[0].requests.len(), 4);
}

#[test]
fn each_media_is_a_group_of_its_own_remembered_apart_as_its_post() {
    let thread = parse_thread_page(&page(
        false,
        &[],
        &[post(200, 1_797_000_000, PREVIEWED_LINKS_POST, "")],
    ));
    let groups = post_groups(&thread, false);
    let urls: Vec<&str> = groups.iter().map(|g| g.requests[0].url.as_str()).collect();
    assert_eq!(
        urls,
        [
            "https://videohost.example/v/first",
            "https://mirror.example/d/first",
            "https://videohost.example/v/second",
            "https://images.example/photo.jpg",
        ]
    );
    assert!(groups.iter().all(|g| g.requests.len() == 1 && !g.group));
    // Its own picture: the second video's, not the post's first.
    assert_eq!(
        groups[2].group_thumbnail,
        Some(forum_image("https://img.example/second_xt.jpg"))
    );

    // Each remembered apart, the same from one read to the next…
    let origins: Vec<&str> = (groups.iter())
        .map(|g| g.requests[0].origin_url.as_deref().unwrap())
        .collect();
    let mut distinct = origins.clone();
    distinct.dedup();
    assert_eq!(distinct.len(), 4);
    assert_eq!(
        origins[0],
        media_origin_url("200", "https://videohost.example/v/first")
    );
    assert_eq!(
        media_origin_url("200", "https://videohost.example/v/first"),
        "https://leakimedia.com/posts/200/#media-d1dd7472f0c80587"
    );
    // …and the library records the post.
    assert_eq!(
        parse_url(origins[3]),
        parse_url("https://leakimedia.com/posts/200/")
    );
}

#[test]
fn an_attachment_is_remembered_the_same_by_a_guest_and_a_member() {
    let guest = post_groups(&parse_thread_page(&sample_page(false)), false);
    let member = post_groups(&parse_thread_page(&sample_page(true)), true);
    let origin_of = |groups: &[RsGroupDownload], post: &str| -> Vec<String> {
        (groups.iter())
            .filter_map(|g| g.requests[0].origin_url.clone())
            .filter(|o| o.contains(&format!("/posts/{post}/")))
            .collect()
    };
    // The screenshot of post 103: its forum copy for a guest, its original for a member.
    assert_eq!(origin_of(&guest, "103")[0], origin_of(&member, "103")[0]);
}

#[test]
fn a_file_is_named_by_its_last_segment() {
    assert_eq!(
        file_name("https://cdn.example/data/video/1/2-abc.mp4?x=1").as_deref(),
        Some("2-abc.mp4")
    );
    assert_eq!(file_name("https://cdn.example/"), None);
}

// endregion
