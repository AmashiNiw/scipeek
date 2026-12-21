use super::*;
use crate::{
    palette::Palette,
    plane::{Key, Plane, Rect},
};
use crossterm::{event::KeyCode, terminal};
use std::{collections::VecDeque, fmt::Write as _, io::IsTerminal, rc::Rc};

#[derive(Default)]
struct Cache(VecDeque<(Key, Rc<Plane>)>);
impl Cache {
    fn get(&mut self, a: &Array, key: Key, exact: bool) -> Result<Rc<Plane>> {
        // One session has a fixed array and accuracy setting. Recolour and
        // resize can reuse the same data, as can returning to a previous slice.
        let data = if let Some(i) = self.0.iter().position(|(k, _)| *k == key) {
            self.0.remove(i).unwrap().1
        } else {
            Rc::new(a.plane(key, exact)?)
        };
        self.0.push_front((key, data.clone()));
        self.0.truncate(4);
        Ok(data)
    }
}

struct View {
    key: Key,
    palette: Palette,
    color: ColorMode,
    cursor: Option<(usize, usize)>,
    cache: Cache,
}

impl View {
    fn new(args: &Args, a: &Array) -> Result<Self> {
        let d = &a.shape;
        ensure!(
            d.len() >= 3 || (args.axis.is_none() && args.slice.is_none()),
            "slicing needs at least three axes"
        );
        ensure!(
            d.len() == 4 || args.frame.is_none(),
            "--frame needs four axes"
        );
        let axis = args.axis.unwrap_or(if a.volume { 2 } else { 0 });
        ensure!(axis < 3, "axis must be 0, 1 or 2");
        let count = if d.len() >= 3 { d[axis] } else { 1 };
        let slice = args.slice.unwrap_or(count / 2);
        ensure!(slice < count, "slice out of range (length {count})");
        let frame = args.frame.unwrap_or(0);
        ensure!(frame < *d.get(3).unwrap_or(&1), "frame out of range");
        let color = args.color_mode();
        let key = Key {
            axis,
            slice,
            frame,
            rect: a.bounds(axis),
        };
        Ok(Self {
            key,
            color,
            palette: if args.gray {
                Palette::Gray
            } else {
                args.palette
            },
            cursor: None,
            cache: Cache::default(),
        })
    }

    fn handle(&mut self, a: &Array, code: KeyCode) {
        use KeyCode::*;
        let key = &mut self.key;
        let bounds = a.bounds(key.axis);
        let r = &mut key.rect;
        let center = (r.x + r.w / 2, r.y + r.h / 2);
        match code {
            Char('p') => self.palette = self.palette.next(),
            Char('i') => {
                self.cursor = if self.cursor.is_some() {
                    None
                } else {
                    Some(center)
                }
            }
            Char('0') => {
                *r = bounds;
                self.cursor = None;
            }
            Char('+' | '=' | '-') => {
                let (cx, cy) = self.cursor.unwrap_or(center);
                let resize = |v: usize, max: usize| {
                    if code == Char('-') {
                        v.saturating_mul(2).min(max)
                    } else {
                        v.div_ceil(2)
                    }
                };
                r.w = resize(r.w, bounds.w);
                r.h = resize(r.h, bounds.h);
                r.x = cx.saturating_sub(r.w / 2).min(bounds.w - r.w);
                r.y = cy.saturating_sub(r.h / 2).min(bounds.h - r.h);
            }
            Char(c @ ('h' | 'j' | 'k' | 'l')) => {
                let dx = match c {
                    'h' => -1,
                    'l' => 1,
                    _ => 0,
                };
                let dy = match c {
                    'k' => -1,
                    'j' => 1,
                    _ => 0,
                };
                if let Some((x, y)) = &mut self.cursor {
                    *x = x.saturating_add_signed(dx).min(bounds.w - 1);
                    *y = y.saturating_add_signed(dy).min(bounds.h - 1);
                    r.x = r.x.clamp((*x + 1).saturating_sub(r.w), *x);
                    r.y = r.y.clamp((*y + 1).saturating_sub(r.h), *y);
                } else {
                    r.x =
                        r.x.saturating_add_signed(dx * r.w.div_ceil(4) as isize)
                            .min(bounds.w - r.w);
                    r.y =
                        r.y.saturating_add_signed(dy * r.h.div_ceil(4) as isize)
                            .min(bounds.h - r.h);
                }
            }
            Left if a.shape.len() >= 3 => key.slice = key.slice.saturating_sub(1),
            Right if a.shape.len() >= 3 => key.slice = (key.slice + 1).min(a.shape[key.axis] - 1),
            Char('a') if a.shape.len() >= 3 => {
                key.axis = (key.axis + 1) % 3;
                key.slice = a.shape[key.axis] / 2;
                *r = a.bounds(key.axis);
                self.cursor = None;
            }
            Char('[') => key.frame = key.frame.saturating_sub(1),
            Char(']') => key.frame = (key.frame + 1).min(a.shape.get(3).copied().unwrap_or(1) - 1),
            _ => {}
        }
    }

    fn render(&mut self, a: &Array, args: &Args) -> Result<String> {
        let (cols, rows) = terminal::size().unwrap_or((82, 30));
        let width = args.width.unwrap_or(cols.saturating_sub(4).clamp(8, 100)) as usize;
        let height = args.height.unwrap_or(rows.saturating_sub(11).clamp(2, 32)) as usize;
        let plane = self.cache.get(a, self.key, args.exact)?;
        let s = &plane.stats;
        let (bold, reset) = self.color.heading();
        let mut out = String::new();
        writeln!(
            out,
            "  {bold}{}{reset}    {}    {}",
            clean(&a.name),
            a.dtype,
            dimensions(&a.shape)
        )
        .unwrap();
        let key = self.key;
        let r = key.rect;
        let mut details = vec![];
        if a.shape.len() >= 3 {
            details.push(format!(
                "axis {}   slice {} / {}",
                key.axis,
                key.slice,
                a.shape[key.axis] - 1
            ));
            if a.shape.len() == 4 {
                details.push(format!("frame {} / {}", key.frame, a.shape[3] - 1));
            }
        }
        if r != a.bounds(key.axis) {
            details.push(format!("window {} × {} at {},{}", r.w, r.h, r.x, r.y));
        }
        let reduced = r.w * r.h != plane.values.len();
        if reduced {
            if matches!(a.data, Data::Sparse(_)) {
                details.push(format!("{} × {} block means", plane.rows, plane.cols));
            } else {
                details.push(format!(
                    "sampled {} of {} values",
                    plane.values.len(),
                    r.w * r.h
                ));
            }
        }
        if args.exact {
            details.push("exact statistics".into())
        }
        if !details.is_empty() {
            writeln!(out, "  {}", details.join("   ")).unwrap()
        }
        if args.exact {
            writeln!(out, "  {s:#}").unwrap();
        } else {
            writeln!(out, "  {s}").unwrap();
        }
        if let Some((x, y)) = self.cursor {
            let value = if reduced {
                a.plane(
                    Key {
                        rect: Rect { x, y, w: 1, h: 1 },
                        ..key
                    },
                    false,
                )?
                .values[0]
            } else {
                plane.values[(y - r.y) * plane.cols + (x - r.x)]
            };
            let label = if a.volume {
                format!(
                    "voxel axes in plane [{x}, {}]",
                    a.bounds(key.axis).h - 1 - y
                )
            } else if a.shape.len() < 2 {
                format!("index {x}")
            } else {
                format!("row {y}   column {x}")
            };
            writeln!(out, "  {bold}{label}   value {value}{reset}").unwrap();
        } else {
            out.push('\n')
        }
        if plane.rows == 1 || plane.cols == 1 {
            let trace = plane
                .values
                .chunks(plane.values.len().div_ceil(width))
                .map(|chunk| {
                    let v = chunk
                        .iter()
                        .map(|&x| s.scale(x))
                        .filter(|v| v.is_finite())
                        .reduce(f64::max);
                    v.map_or('·', |x| {
                        ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][(x * 7.).round() as usize]
                    })
                })
                .collect::<String>();
            writeln!(out, "  {bold}{trace}{reset}").unwrap();
        } else {
            self.heatmap(&plane, width, height, &mut out);
        }
        if s.lo.is_finite() {
            let [lo, _, hi] = s.labels(args.exact);
            let peak = *s.bins.iter().max().unwrap() as f64;
            let bars = s
                .bins
                .map(|v| {
                    [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█']
                        [(8. * v as f64 / peak).ceil() as usize]
                })
                .iter()
                .collect::<String>();
            writeln!(out, "\n  {}  {bold}{bars}{reset}  {}", lo, hi).unwrap();
        }
        Ok(out)
    }

    fn heatmap(&self, p: &Plane, width: usize, height: usize, out: &mut String) {
        let r = self.key.rect;
        let ratio = (width as f64 / r.w as f64).min((height * 2) as f64 / r.h as f64);
        // Keep narrow matrices legible. Preserve square pixels for normal aspect ratios.
        let w = ((r.w as f64 * ratio).round() as usize).clamp(width.min(12), width);
        let h = ((r.h as f64 * ratio / 2.).round() as usize).clamp(height.min(4), height);
        let lines = if self.color != ColorMode::Plain {
            2 * h
        } else {
            h
        };
        let marker = self.cursor.map(|(x, y)| {
            (
                ((x - r.x) as u128 * w as u128 / r.w as u128) as usize,
                ((y - r.y) as u128 * h as u128 / r.h as u128) as usize,
            )
        });
        for j in 0..h {
            out.push_str(&" ".repeat(2 + (width - w) / 2));
            for i in 0..w {
                let sample = |line: usize| p.stats.scale(block(p, i, line, w, lines));
                if marker == Some((i, j)) {
                    out.push_str(if self.color != ColorMode::Plain {
                        "\x1b[30;107m+\x1b[0m"
                    } else {
                        "+"
                    });
                } else if self.color != ColorMode::Plain {
                    let top = self.palette.rgb(sample(2 * j));
                    let bottom = self.palette.rgb(sample(2 * j + 1));
                    if self.color == ColorMode::Indexed {
                        write!(
                            out,
                            "\x1b[38;5;{};48;5;{}m▀",
                            palette::indexed(top),
                            palette::indexed(bottom)
                        )
                        .unwrap();
                    } else {
                        let [r, g, b] = top;
                        let [u, v, z] = bottom;
                        write!(out, "\x1b[38;2;{r};{g};{b};48;2;{u};{v};{z}m▀").unwrap();
                    }
                } else {
                    let t = sample(j);
                    out.push(if t.is_finite() {
                        b" .:-=+*#%@"[(9. * t).round() as usize] as char
                    } else {
                        '?'
                    });
                }
            }
            if self.color != ColorMode::Plain {
                out.push_str("\x1b[0m")
            }
            out.push('\n');
        }
    }
}

// Average a footprint instead of repeatedly picking the same phase of a pattern.
fn block(p: &Plane, i: usize, j: usize, w: usize, h: usize) -> f64 {
    let x = i * p.cols / w;
    let y = j * p.rows / h;
    let mut stats = Stats::default();
    for row in y..((j + 1) * p.rows / h).max(y + 1) {
        for col in x..((i + 1) * p.cols / w).max(x + 1) {
            let v = p.values[row * p.cols + col];
            if !v.is_finite() {
                return f64::NAN;
            }
            stats.record(v, 1);
        }
    }
    stats.mean()
}

pub fn show(args: &Args, a: &Array) -> Result<()> {
    let mut view = View::new(args, a)?;
    if args.interactive {
        return browse(view, args, a);
    }
    write!(io::stdout(), "{}", view.render(a, args)?)?;
    Ok(())
}
struct Session;
impl Drop for Session {
    fn drop(&mut self) {
        let _ = crossterm::execute!(
            io::stdout(),
            crossterm::style::ResetColor,
            crossterm::cursor::Show,
            terminal::LeaveAlternateScreen
        );
        let _ = terminal::disable_raw_mode();
    }
}

fn browse(mut view: View, args: &Args, a: &Array) -> Result<()> {
    use crossterm::{
        cursor,
        event::{self, Event, KeyEventKind, KeyModifiers},
    };
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "interactive mode requires a terminal"
    );
    terminal::enable_raw_mode()?;
    let _session = Session;
    let mut out = io::stdout();
    crossterm::execute!(out, terminal::EnterAlternateScreen, cursor::Hide)?;
    loop {
        let text = view.render(a, args)?;
        crossterm::queue!(
            out,
            cursor::MoveTo(0, 0),
            terminal::Clear(terminal::ClearType::All)
        )?;
        let actions = if view.cursor.is_some() {
            "hjkl move"
        } else {
            "hjkl pan"
        };
        let nav = if a.shape.len() >= 3 {
            "← → slice   a axis   "
        } else {
            ""
        };
        let frames = if a.shape.len() == 4 {
            "[ ] frame   "
        } else {
            ""
        };
        write!(
            out,
            "{}\r\n  {nav}{frames}± zoom   {actions}   i inspect   p map   q quit",
            text.replace('\n', "\r\n")
        )?;
        out.flush()?;
        match event::read()? {
            Event::Key(k) if k.kind != KeyEventKind::Release => match k.code {
                KeyCode::Esc | KeyCode::Char('q') => break,
                KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => break,
                code => view.handle(a, code),
            },
            Event::Resize(..) => {}
            _ => continue,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use KeyCode::*;

    fn array() -> Array {
        Array {
            name: "example".into(),
            dtype: "i32".into(),
            volume: false,
            shape: vec![2, 3, 2, 2],
            data: Data::Memory((0..24).map(f64::from).collect()),
        }
    }

    #[test]
    fn frames_and_axes() {
        let a = array();
        for (axis, expected) in [
            vec![13., 15., 17., 19., 21., 23.],
            vec![5., 7., 17., 19.],
            vec![3., 7., 11., 15., 19., 23.],
        ]
        .into_iter()
        .enumerate()
        {
            let key = Key {
                axis,
                slice: 1,
                frame: 1,
                rect: a.bounds(axis),
            };
            assert_eq!(a.plane(key, false).unwrap().values, expected);
        }
    }

    #[test]
    fn palette() {
        assert_eq!(Palette::Ember.rgb(1.), [255, 232, 159]);
        assert_eq!(Palette::Viridis.rgb(0.), [68, 1, 84]);
        assert_eq!(Palette::Inferno.rgb(1.), [252, 255, 164]);
        assert_ne!(Palette::Gray.rgb(0.), Palette::Gray.rgb(f64::NAN));
    }

    #[test]
    fn pan_zoom_and_inspection_use_source_coordinates() {
        let a = array();
        let args = Args::parse_from(["scipeek", "demo.npy", "-i"]);
        let mut v = View::new(&args, &a).unwrap();
        for c in "+jli".chars() {
            v.handle(&a, Char(c));
        }
        assert!(
            v.render(&a, &args)
                .unwrap()
                .contains("row 2   column 1   value 22")
        );
        v.handle(&a, Char('h'));
        assert!(
            v.render(&a, &args)
                .unwrap()
                .contains("row 2   column 0   value 20")
        );
        v.handle(&a, Char('0'));
        assert_eq!(v.key.rect, a.bounds(0));
        assert!(v.cursor.is_none());
    }

    #[test]
    fn lru_keeps_four_windows_and_reuses_the_latest() {
        let a = demo();
        let mut cache = Cache::default();
        let mut key = Key {
            axis: 0,
            slice: 1,
            frame: 0,
            rect: a.bounds(0),
        };
        let first = cache.get(&a, key, false).unwrap();
        for slice in 2..5 {
            cache.get(&a, Key { slice, ..key }, false).unwrap();
        }
        assert!(Rc::ptr_eq(&first, &cache.get(&a, key, false).unwrap()));
        key.slice = 5;
        cache.get(&a, key, false).unwrap();
        assert_eq!(cache.0.len(), 4);
        assert!(cache.0.iter().all(|(k, _)| k.slice != 2));
    }

    #[test]
    fn row_and_column_vectors_use_the_same_trace() {
        let args = Args::parse_from(["scipeek", "v.npy", "--plain"]);
        let trace = |shape: Vec<usize>| {
            let a = Array {
                shape,
                data: Data::Memory((0..1000).map(f64::from).collect()),
                ..array()
            };
            let mut v = View::new(&args, &a).unwrap();
            v.render(&a, &args)
                .unwrap()
                .lines()
                .nth(3)
                .unwrap()
                .to_owned()
        };
        let line = trace(vec![1000]);
        assert!(line.contains('█'));
        assert_eq!(trace(vec![1, 1000]), line);
        assert_eq!(trace(vec![1000, 1]), line);
    }
}
