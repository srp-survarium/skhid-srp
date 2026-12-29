//! The game calls this once a second. Only the displayed labels and
//! drawing commands go to the display list. History remains in Rust.
use super::*;
use ui_model::performance::{Chart, Limit, Reading, SECONDS};

pub const PERF_READOUT: Panel = Panel {
    name: Controller::PERFORMANCE,
    base: "Sprite",
    interfaces: &[],
    shared: &[Field("SECONDS", Kind::Int)],
    instance: &[
        Field("_field", Kind::Reference),
        Field("_graph", Kind::Reference),
        Method("update", update),
        Read("text", text),
    ],
    start: Some(init_shared),
    create: Some(build),
};

const PADDING: f64 = 6.;
const BAR: f64 = 4.;
const WIDTH: f64 = BAR * SECONDS as f64;
const SCALE: f64 = 50.;
const LINES: [(f64, &str); 2] = [(1000. / 60., "16.7"), (1000. / 30., "33.3")];
const WHITE: u32 = 0xffffff;

fn init_shared(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    u.set(this, "SECONDS", Number(SECONDS as f64))?;
    Ok(Undefined)
}

fn build(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    u.base_init(this, "Sprite", &[])?;
    for prop in ["mouseEnabled", "mouseChildren", "visible"] {
        u.set(this, prop, Flag(false))?;
    }
    let source = u.get(u.construct(u.class("DefaultLabel3")?, &[])?, "textField")?;
    let field = |size| -> Reply {
        let format = if u.int(u.get(source, "length")?) > 0 {
            u.send(source, "getTextFormat", &[])?
        } else {
            u.get(source, "defaultTextFormat")?
        };
        u.set(format, "size", Number(size))?;
        u.set(format, "color", Number(WHITE.into()))?;
        u.set(format, "align", u.text("left"))?;
        u.set(format, "leading", Number(1.))?;
        let label = u.construct(u.class("TextField")?, &[])?;
        u.set(label, "embedFonts", u.get(source, "embedFonts")?)?;
        u.set(label, "defaultTextFormat", format)?;
        for prop in ["selectable", "mouseEnabled", "wordWrap"] {
            u.set(label, prop, Flag(false))?;
        }
        u.set(label, "autoSize", u.text("left"))?;
        Ok(label)
    };
    let body = field(15.)?;
    u.set(body, "multiline", Flag(true))?;
    u.set(body, "x", Number(PADDING))?;
    u.set(body, "y", Number(PADDING))?;
    u.set(this, "_field", body)?;
    u.send(this, "addChild", &[body])?;
    let graph = u.construct(u.class("Sprite")?, &[])?;
    u.set(this, "_graph", graph)?;
    u.set(graph, "x", Number(PADDING))?;
    u.send(this, "addChild", &[graph])?;
    for _ in LINES {
        let axis = field(12.)?;
        u.set(axis, "alpha", Number(0.7))?;
        u.set(axis, "x", Number(WIDTH + 3.))?;
        u.send(graph, "addChild", &[axis])?;
    }
    Ok(Undefined)
}

fn text(u: &dyn Ui, this: Value, _: &[Value]) -> Reply {
    // The widget exposes newline-delimited lines. A TextField uses
    // carriage returns internally for its paragraph boundaries.
    let content = u.label(u.path(this, &["_field", "text"])?);
    Ok(u.text(&content.replace('\r', "\n")))
}

fn update(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    receive(u, this, &u.elements(Value::arg(args, 0))?)
}

pub(crate) fn receive(u: &dyn Ui, this: Value, args: &[Value]) -> Reply {
    let mut words = [0; 10];
    let input = &mut words[..args.len().min(10)];
    for (out, &v) in input.iter_mut().zip(args) {
        *out = u.int(v) as u32;
    }
    let Some(chart) = u.controller(this)?.performance(Reading::parse(input))? else {
        u.set(this, "visible", Flag(false))?;
        return Ok(Undefined);
    };
    let field = u.get(this, "_field")?;
    let graph = u.get(this, "_graph")?;
    let data = u.class("survarium.data.LocalizationData")?;
    write(u, data, field, &chart)?;
    let y = PADDING + u.number(u.get(field, "height")?) + 2.;
    u.set(graph, "y", Number(y))?;
    draw(u, data, graph, &chart)?;
    let width = u
        .number(u.get(field, "width")?)
        .max(u.number(u.get(graph, "width")?));
    let g = u.get(this, "graphics")?;
    u.send(g, "clear", &[])?;
    fill(
        u,
        g,
        0,
        0.5,
        [0., 0., width + PADDING * 2., y + SCALE + PADDING],
    )?;
    u.set(this, "visible", Flag(true))?;
    Ok(Undefined)
}

fn limit_key(limit: Limit) -> Name {
    match limit {
        Limit::FrameCap => "st_srp_hud_perf_limit_cap",
        Limit::VideoMemory => "st_srp_hud_perf_limit_memory",
        Limit::Gpu => "st_srp_hud_perf_limit_gpu",
        Limit::GpuOrVsync => "st_srp_hud_perf_limit_gpu_vsync",
        Limit::GameThread => "st_srp_hud_perf_limit_game",
        Limit::RenderThread => "st_srp_hud_perf_limit_render",
        Limit::Unknown => "st_srp_hud_perf_limit_none",
        Limit::Vsync => "st_srp_hud_perf_limit_vsync",
        Limit::Outside => "st_srp_hud_perf_limit_outside",
    }
}

fn bar_color(limit: Limit) -> u32 {
    match limit {
        Limit::VideoMemory | Limit::Gpu | Limit::GpuOrVsync => 0x5aa9ff,
        Limit::GameThread | Limit::RenderThread => 0xff7a45,
        Limit::FrameCap | Limit::Unknown | Limit::Vsync | Limit::Outside => 0x9a9a9a,
    }
}

fn tenths(n: u64) -> String {
    format!("{}.{}", n / 10, n % 10)
}

fn gigabytes(mib: u32) -> String {
    // Round half up as displayed in the original readout, including 1.25 GiB.
    tenths((u64::from(mib) * 10 + 512) / 1024)
}

fn write(u: &dyn Ui, data: Value, field: Value, chart: &Chart) -> Reply<()> {
    let live = chart.live;
    let worst = chart.worst;
    let n = |x: u32| Number(x.into());
    let line = |args: &[Value]| u.send(data, "format", args).map(|v| u.label(v));
    let limit = |cause| {
        u.send(data, "getName", &[u.text(limit_key(cause))])
            .map(|v| u.label(v))
    };
    let mut lines = String::new();
    for row in [
        line(&[
            u.text("st_srp_hud_perf_frame"),
            n(live.sample.fps),
            u.text(&tenths(live.frame_tenths.into())),
            n(live.sample.worst_ms),
        ])?,
        line(&[u.text("st_srp_hud_perf_cpu"), n(live.render), n(live.game)])?,
        line(&[
            u.text("st_srp_hud_perf_gpu"),
            n(live.gpu_wait),
            n(live.present),
        ])?,
    ] {
        lines.push_str(&row);
        lines.push('\n');
    }
    if let Some(video) = live.memory {
        lines.push_str(&line(&[
            u.text("st_srp_hud_perf_memory"),
            u.text(&gigabytes(video.used_mib)),
            u.text(&gigabytes(video.budget_mib.get())),
        ])?);
        lines.push('\n');
    }
    let cause = limit(live.sample.limit)?;
    let start = lines.encode_utf16().count();
    let end = start + cause.encode_utf16().count();
    lines.push_str(&cause);
    lines.push('\n');
    lines.push_str(&line(&[
        u.text("st_srp_hud_perf_worst"),
        n(worst.fps),
        n(worst.worst_ms),
        Number(SECONDS as f64),
    ])?);
    lines.push('\n');
    lines.push_str(&limit(worst.limit)?);
    u.set(field, "text", u.text(&lines))?;
    for (from, to, color) in [
        (start, end, 0xffd24d),
        (end + 1, lines.encode_utf16().count(), 0xffb070),
    ] {
        let range = [Number(from as f64), Number(to as f64)];
        let format = u.send(field, "getTextFormat", &range)?;
        u.set(format, "color", Number(color.into()))?;
        u.send(field, "setTextFormat", &[format, range[0], range[1]])?;
    }
    Ok(())
}

fn fill(u: &dyn Ui, g: Value, color: u32, opacity: f64, rect: [f64; 4]) -> Reply<()> {
    u.send(g, "beginFill", &[Number(color.into()), Number(opacity)])?;
    u.send(g, "drawRect", &rect.map(Number))?;
    u.send(g, "endFill", &[])?;
    Ok(())
}

fn draw(u: &dyn Ui, data: Value, graph: Value, chart: &Chart) -> Reply<()> {
    let g = u.get(graph, "graphics")?;
    u.send(g, "clear", &[])?;
    fill(u, g, 0, 0.35, [0., 0., WIDTH, SCALE])?;
    for (age, second) in chart.bars.iter().rev().enumerate() {
        let x = WIDTH - (age + 1) as f64 * BAR;
        let ms = f64::from(second.worst_ms);
        let height = ms.min(SCALE);
        fill(
            u,
            g,
            bar_color(second.limit),
            1.,
            [x, SCALE - height, BAR - 1., height],
        )?;
        if ms > SCALE {
            fill(u, g, WHITE, 1., [x, 0., BAR - 1., 2.])?;
        }
    }
    for (i, (ms, label)) in LINES.into_iter().enumerate() {
        let y = SCALE - ms;
        fill(u, g, WHITE, 0.45, [0., y, WIDTH, 1.])?;
        let axis = u.send(graph, "getChildAt", &[Number(i as f64)])?;
        let line = u.send(
            data,
            "format",
            &[u.text("st_srp_hud_perf_ms"), u.text(label)],
        )?;
        u.set(axis, "text", line)?;
        u.set(axis, "y", Number(y - u.number(u.get(axis, "height")?) / 2.))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn memory_keeps_one_decimal_and_rounds_ties_up() {
        for (mib, expected) in [
            (0, "0.0"),
            (1280, "1.3"),
            (2970, "2.9"),
            (4096, "4.0"),
            (u32::MAX, "4194304.0"),
        ] {
            assert_eq!(gigabytes(mib), expected);
        }
    }
}
