//! The damage calculator, `/wiki/calculator` on the 0.26g site (a section of
//! the wiki, [`crate::wiki`]): one page and the files it loads, built by
//! `srp-026g/scripts/damage-calc/build_page.py --site` into `../damage/` from
//! the game data of the latest content patch (the script's README says how).
//! Every file is part of the binary. The page names each with `?v=<its hash>`,
//! so they are sent to be kept for good. The files keep their `/damage/`
//! addresses.

use std::io::Write;
use std::net::{Shutdown, TcpStream};

use crate::encoding::Sent;
use crate::built::{Built, Script};
use crate::{ContentType, Lang, Response};

/// The page's address.
pub(crate) const PATH: &str = "/wiki/calculator";

/// The page's Content-Security-Policy: the site's, with its own script,
/// images (its files and the icons inside the script) and fonts.
pub(crate) const POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; \
    script-src 'self'; img-src 'self' data:; font-src 'self'; form-action 'self'";

/// The page's `@font-face` rules (the fonts' addresses with their hashes),
/// for the site's other pages.
pub(crate) fn font_faces() -> &'static str {
    static FACES: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    FACES.get_or_init(|| {
        include_str!("../damage/damage.html")
            .lines()
            .filter(|line| line.starts_with("@font-face"))
            .collect()
    })
}

/// The page, with `{{LANG}}` and `<!--SITE-HEADER-->` to fill, its texts in every language's
/// places (`crate::built`), and its script, whose words it gives.
static SCRIPT: Script = Script::new(include_bytes!("../damage/calc.js"));
static PAGE: Built = Built::new(
    include_str!("../damage/damage.html"),
    include_str!("../damage/damage.texts.json"),
    &SCRIPT,
);

/// The wall surfaces the calculator's wall picker offers (its script's `DATA.walls`, made from the
/// game's `game_materials` at the build): each surface's English name (the site's words translate
/// it) and its armour, softest first. Empty if the build has none.
pub(crate) fn walls() -> &'static [(String, f32)] {
    static WALLS: std::sync::OnceLock<Vec<(String, f32)>> = std::sync::OnceLock::new();
    WALLS.get_or_init(|| {
        const KEY: &str = "\"walls\":";
        let Some(source) = std::str::from_utf8(SCRIPT.source()).ok() else { return Vec::new() };
        let Some(at) = source.find(KEY) else { return Vec::new() };
        let Some(Ok(walls)) = serde_json::Deserializer::from_str(&source[at + KEY.len()..])
            .into_iter::<serde_json::Value>()
            .next()
        else {
            return Vec::new();
        };
        let mut out: Vec<(String, f32)> = walls
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|wall| Some((wall["name"].as_str()?.to_owned(), wall["armor"].as_f64()? as f32)))
            .collect();
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        out
    })
}

/// The page's figure, the game's HUD doll (its script's `DATA.hud_doll`: the
/// body parts' bitmaps and where each sits), as an SVG for a picture of the
/// calculator on another page (the wiki's index): each part a hit's tint of
/// the accent, the head deepest, inside the doll's outline; classes `doll`
/// (and `outline`) for the page's style to colour. `None` if the build has no
/// doll.
pub(crate) fn doll() -> Option<&'static str> {
    static DOLL: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    DOLL.get_or_init(|| {
        let doll = hud_doll()?;
        let mut defs = String::new();
        for (name, uri) in doll["art"].as_object()? {
            let part = doll["parts"]
                .as_array()?
                .iter()
                .find(|part| part["art"] == name.as_str())?;
            defs += &format!(
                "<image id=doll-art-{name} width={} height={} href=\"{}\"/>",
                part["w"],
                part["h"],
                crate::escape(uri.as_str()?)
            );
        }
        let mut parts = String::new();
        for part in doll["parts"].as_array()? {
            let (name, art) = (part["name"].as_str()?, part["art"].as_str()?);
            let matrix: Vec<String> = part["matrix"]
                .as_array()?
                .iter()
                .map(|value| value.as_f64().map(|value| value.to_string()))
                .collect::<Option<_>>()?;
            defs += &format!(
                "<mask id=doll-{name} style=\"mask-type:alpha\" maskUnits=userSpaceOnUse \
                 x=0 y=-30 width=140 height=130><use href=\"#doll-art-{art}\" \
                 transform=\"matrix({})\"/></mask>",
                matrix.join(" ")
            );
            let tint = match art {
                "outline" => " class=\"outline\"".to_owned(),
                "head" => String::new(),
                "body" => " fill-opacity=\".7\"".to_owned(),
                "arm" => " fill-opacity=\".45\"".to_owned(),
                _ => " fill-opacity=\".3\"".to_owned(),
            };
            parts += &format!(
                "<rect mask=\"url(#doll-{name})\" x=\"0\" y=\"-30\" width=\"140\" height=\"130\"{tint}/>"
            );
        }
        Some(format!(
            "<svg class=doll viewBox=\"58 -28 73 114\" aria-hidden=true><defs>{defs}</defs>{parts}</svg>"
        ))
    })
    .as_deref()
}

/// The page's script's `DATA.hud_doll`, if the build has it.
fn hud_doll() -> Option<&'static serde_json::Value> {
    static DOLL: std::sync::OnceLock<Option<serde_json::Value>> = std::sync::OnceLock::new();
    DOLL.get_or_init(|| {
        const KEY: &str = "\"hud_doll\":";
        let source = std::str::from_utf8(SCRIPT.source()).ok()?;
        let at = source.find(KEY)? + KEY.len();
        serde_json::Deserializer::from_str(&source[at..])
            .into_iter()
            .next()?
            .ok()
    })
    .as_ref()
}

/// The HUD doll's figure (`hud_doll` `art` and `parts`: each part's bitmap and where it sits in
/// the doll's frame), for the formulas' doll card. `None` if the build has no doll.
pub(crate) fn doll_figure() -> Option<serde_json::Value> {
    let doll = hud_doll()?;
    Some(serde_json::json!({ "art": doll["art"], "parts": doll["parts"] }))
}

/// The hit boxes as the calculator's doll traces them from the front (`hud_doll.zones.front`):
/// each `{part, transform, d}`, an SVG path in the doll's frame (`viewBox="58 -28 73 114"`, the
/// paths under `translate(63 -24.65)`). Empty if the build has no doll.
pub(crate) fn doll_zones() -> &'static [serde_json::Value] {
    hud_doll()
        .and_then(|doll| doll["zones"]["front"].as_array())
        .map_or(&[], Vec::as_slice)
}

/// The files the page loads: address, content type, bytes. Every file of
/// `../damage/` but the page and its record (`../build.rs` lists them). The
/// renders are the Maps tab's too ([`crate::maps`]), which has every map's.
const FILES: &[(&str, &str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/damage_files.rs"));

/// The page's file at `path` (the target before any `?`): its content type
/// and bytes.
pub(crate) fn file(path: &str) -> Option<(&'static str, &'static [u8])> {
    FILES
        .iter()
        .find(|(address, _, _)| *address == path)
        .map(|&(_, content_type, bytes)| (content_type, bytes))
}

/// Sends one of the page's files, to be kept: its address changes with it.
pub(crate) fn send(stream: &mut TcpStream, head_only: bool, content_type: &str, sent: Sent<'_>) {
    let head = format!(
        "HTTP/1.0 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n{}\
         Cache-Control: public, max-age=31536000, immutable\r\n\
         X-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        sent.body.len(),
        sent.head,
    );
    let _ = stream.write_all(head.as_bytes());
    if !head_only {
        let _ = stream.write_all(&sent.body);
    }
    let _ = stream.flush();
    let _ = stream.shutdown(Shutdown::Write);
}

/// The page in `lang`, under `header` (the site's).
pub(crate) fn page(lang: Lang, header: &str) -> Response {
    Response {
        status: "200 OK",
        content_type: ContentType::Html,
        body: PAGE
            .page(lang)
            .replacen("{{LANG}}", lang.code(), 1)
            .replacen("<!--SITE-HEADER-->", header, 1),
    }
}

/// The site's header as the calculator and the maps show it: the site
/// stylesheet's rules for it (`crate::STYLE`), under `.site`, so neither
/// page's rules reach the other's, in the page's own tokens (both pages
/// name them so).
pub(crate) const HEADER_STYLE: &str = ".site{font:15px/1.55 var(--font-body);color:var(--ink);\
margin:-20px calc(-1*max(16px,env(safe-area-inset-right,0px))) 22px calc(-1*max(16px,env(safe-area-inset-left,0px)))}\
.site header{display:flex;flex-wrap:wrap;align-items:center;gap:.5rem 1.4rem;padding:.75rem max(16px,env(safe-area-inset-left,0px));background:var(--bg);border-bottom:2px solid var(--ink)}\
.site .brand{font:700 1.5rem var(--font-display);letter-spacing:.24em;color:var(--accent);text-decoration:none}\
.site nav{display:flex;flex-wrap:wrap;align-items:center;row-gap:.3rem}@media(min-width:700px){.site nav{flex:1;justify-content:flex-end}}\
.site nav a{font:700 .85rem var(--font-display);text-transform:uppercase;letter-spacing:.1em;color:var(--ink-2);text-decoration:none;padding:0 .8rem;line-height:1.1}\
.site nav a+a{border-left:2px solid var(--ink-3)}.site nav a:first-child{padding-left:0}\
.site nav a:hover{color:var(--ink)}.site nav a[aria-current]{color:var(--accent)}\
.site .lang{position:relative;font:.8rem var(--font-body)}\
.site .lang summary{list-style:none;cursor:pointer;color:var(--ink-2);border:1px solid var(--rule);background:var(--bg);padding:.15rem .7rem;border-radius:999px}\
.site .lang summary::-webkit-details-marker{display:none}.site .lang summary::after{content:'';display:inline-block;width:.36em;height:.36em;margin:0 0 .2em .55em;border:solid currentColor;border-width:0 1.5px 1.5px 0;transform:rotate(45deg)}.site .lang[open] summary::after{margin-bottom:0;transform:rotate(-135deg)}.site .lang summary:hover,.site .lang[open] summary{border-color:var(--ink-3);color:var(--ink)}\
.site .lang div{position:absolute;right:0;top:calc(100% + 4px);z-index:20;display:grid;min-width:9.5rem;background:var(--bg);border:1px solid var(--ink-3);padding:.25rem 0}\
.site .lang div a{color:var(--ink-2);text-decoration:none;padding:.3rem .8rem}.site .lang div a:hover{color:var(--ink);background:var(--rule)}\
.site .badge{background:#d64531;color:#fff;font:700 .75rem system-ui,sans-serif;letter-spacing:.14em;padding:.2rem .55rem;border-radius:2px}\
.site .note.test{max-width:1240px;margin:1rem auto 0;font-size:1rem;color:var(--ink-2);background:var(--bg);border-left:3px solid #d64531;padding:.7rem .9rem;border-radius:2px}\
.site a{color:var(--accent)}\
.site .breadcrumb{box-sizing:content-box;max-width:1240px;margin:14px auto 0;padding:0 max(16px,env(safe-area-inset-right,0px)) 0 max(16px,env(safe-area-inset-left,0px));font-size:.8rem;color:var(--ink-3)}\
.site .breadcrumb a{color:var(--ink-2);text-decoration:none}";
