# Leakimedia plugin

Redseat plugin for Leakimedia threads: URL parser, person lookup, and the request
plugin of its own attached files.

## Links (`parse`, `expand`)

- A thread URL (`https://leakimedia.com/threads/name.12345/page-2`) becomes the link
  `{ platform: "leakimedia", type: "profile", id: "name.12345" }`; a post URL
  (`https://leakimedia.com/posts/678/`) the link `{ platform: "leakimedia", type: "post", id: "678" }`.
- Links keep no domain: a thread saved from an old domain stays the same link, and
  expands to the current domain.

This is the convention of the other forum plugins (SimpCity, and NSURL for
SocialMediaGirls), so links, follows and seen posts match.

The domains are listed in `DOMAINS` (`src/leakimedia.rs`), the current one first. URLs
from every listed domain are parsed; links expand to the first, and the lookup reads from
it. When Leakimedia moves, put the new domain first, keep the old ones, and bump the
version.

## Lookup

For a person whose links hold a Leakimedia thread, the media of the latest posts of that
thread, newest post first. On a forum a post is not one item: each photo, video or link
it holds is, so each is a group of its own (a result, a card, a media of the library),
its picture the group's thumbnail. Each one's `originUrl` is its post's link with a
fragment of its own (`/posts/<id>/#media-<hash of its link>`): a person followed
remembers each media as seen, the same for a guest and a member, and the library records
the post (a link's fragment is dropped when parsed). The first page of results is the
thread's last page; the next ones go back a page at a time.

Before 0.6.0 a post was one group, remembered by its bare link: a person followed before
sees the media of the posts on the first page again once.

Threads are public: the lookup works without a credential.

- **Attached files** (`/attachments/name-ext.123/`, shown in the post or listed under it):
  - without the login cookie, an image is the forum's public copy (at most 1000 pixels
    wide, re-encoded in JPEG), downloaded directly through the server (`finalPrivate`,
    with the forum as referer) and its own `thumbnail`; any other file (a video…) is left
    out, as only members can read it;
  - with the login cookie, every attached file is its original: the attachment's link
    (`unprocessed`, permanent), with the forum's copy as `thumbnail` when it has one.
    The plugin's `process` reads it, adding the cookie (`finalPrivate`, not permanent):
    the cookie is never stored in a request. Without the cookie, `process` answers that
    only a member's own browser can get it (`requireUser`, `browser`, with the
    attachment's link). A member's page shows attached images by
    their link, with no forum copy: the lookup also reads the page as a guest (one more
    request) and takes the copies there as thumbnails.
  - an attached video a member's page plays (a `video` element) is its public file on
    the forum's CDN (`/data/video/…`), read directly without cookie or referer
    (`finalPublic`, permanent). Its attachment link isn't used: the forum redirects it
    to a broken address.
- Images of other hosts download directly, through the server (`finalPrivate`).
- Links and embeds (video and file hosts) are `unprocessed`: the request plugin of their
  host resolves them; without one, the server's fallback reads them (a page goes to
  yt-dlp).
  An embed (an `iframe`) is marked a video (`kind`); a YouTube embed's poster is its
  `thumbnail`. A link is named by its text (unless it is the address itself). Its
  `thumbnail` is the forum's preview of it, or else the image posted right under it:
  posters put a video link's preview there. That image is the thumbnail of every link
  before it without one (a video and its mirrors), not an item of its own; only the first
  image after them, the next ones are the post's. A link's thumbnail is read like an image
  of another host (`finalPrivate`, with the forum as referer).
- Quotes of other posts, the person's profile fields and signatures are left out.

## Credential (optional)

A Token: the Leakimedia login cookie, the value of the `xf_user` cookie (`name=value`, or
a browser's whole Cookie header, works too). It gives the original attached files. A
login and password can't be used: Extism's HTTP host keeps one value per response header
(XenForo sets several cookies) and drops the Cookie header when it follows a redirect. For
the same reason the plugin never asks a URL that redirects (the thread's `latest` link):
it reads the last page number from the first page. A cookie the site no longer accepts
fails the lookup (401), rather than quietly reading as a guest.

## Build and test

```bash
cargo build --release --target wasm32-unknown-unknown
cargo test     # lookup_test needs the release build first
LEAKIMEDIA_THREAD=<name.12345> cargo test --test lookup_test -- --ignored --nocapture   # live, as a guest
LEAKIMEDIA_COOKIE=<cookie> LEAKIMEDIA_THREAD=<name.12345> cargo test --test lookup_test -- --ignored --nocapture   # live, as a member
```

The lib's own test binary can't link (Extism's host functions only exist in the wasm
runtime), so it has none (`test = false`) and the tests live in `tests/`. Extism's host
crate may need a newer toolchain than the default stable (`cargo +<version> test`).

A version bump on `main` builds and releases `plugin_leakimedia.wasm`.
