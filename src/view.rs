use super::*;
use crossterm::terminal;
use std::fmt::Write as _;
use std::io::IsTerminal;

struct View {
    axis: usize,
    slice: usize,
    frame: usize,
    color: bool,
}

impl View {
    fn new(args: &Args, a: &Array) -> Result<Self> {
        let d = &a.shape;
        ensure!(d.len() <= 4, "preview supports up to four dimensions");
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
        let color = args.color
            || (!args.plain
                && io::stdout().is_terminal()
                && std::env::var_os("NO_COLOR").is_none());
        Ok(Self {
            axis,
            slice,
            frame,
            color,
        })
    }

    fn plane(&self, a: &Array) -> (usize, usize, Vec<f64>) {
        let shape = &a.shape;
        if shape.len() < 3 {
            return (
                *shape.last().unwrap_or(&1),
                if shape.len() == 2 { shape[0] } else { 1 },
                a.values.clone(),
            );
        }
        let (y, x) = match self.axis {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        let (x, y) = if a.volume { (y, x) } else { (x, y) };
        let mut pos = [0, 0, 0, self.frame];
        pos[self.axis] = self.slice;
        let mut pixels = Vec::with_capacity(shape[y] * shape[x]);
        for row in 0..shape[y] {
            pos[y] = if a.volume { shape[y] - 1 - row } else { row };
            for col in 0..shape[x] {
                pos[x] = col;
                // NIfTI stores x fastest. NumPy inputs are normalized to C order.
                let i = if a.volume {
                    shape
                        .iter()
                        .zip(pos)
                        .rev()
                        .fold(0, |offset, (&size, p)| offset * size + p)
                } else {
                    shape
                        .iter()
                        .zip(pos)
                        .fold(0, |offset, (&size, p)| offset * size + p)
                };
                pixels.push(a.values[i]);
            }
        }
        (shape[x], shape[y], pixels)
    }

    fn render(&self, a: &Array, args: &Args) -> String {
        let (cols, rows) = terminal::size().unwrap_or((82, 30));
        let width = args.width.unwrap_or(cols.saturating_sub(4).clamp(8, 100)) as usize;
        let height = args.height.unwrap_or(rows.saturating_sub(9).clamp(2, 32)) as usize;
        let (nx, ny, values) = self.plane(a);
        let (lo, hi) = values
            .iter()
            .filter(|x| x.is_finite())
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &x| {
                (l.min(x), h.max(x))
            });
        let scale = |v: f64| -> f64 {
            if !v.is_finite() {
                f64::NAN
            } else if lo == hi {
                0.5
            } else if (hi - lo).is_finite() {
                (v - lo) / (hi - lo)
            } else {
                (v * 0.5 - lo * 0.5) / (hi * 0.5 - lo * 0.5)
            }
        };
        let mut out = String::new();
        let (bold, reset) = if self.color {
            ("\x1b[1;38;2;255;177;108m", "\x1b[0m")
        } else {
            ("", "")
        };
        writeln!(
            out,
            "  {bold}{}{reset}    {}    {}",
            clean(&a.name),
            a.dtype,
            dimensions(&a.shape)
        )
        .unwrap();
        if a.shape.len() >= 3 {
            write!(
                out,
                "  axis {}   slice {} / {}",
                self.axis,
                self.slice,
                a.shape[self.axis] - 1
            )
            .unwrap();
            if a.shape.len() == 4 {
                write!(out, "   frame {} / {}", self.frame, a.shape[3] - 1).unwrap();
            }
            out.push('\n');
        }
        writeln!(out, "  {}\n", stats(&values)).unwrap();
        if ny == 1 {
            let trace = values
                .chunks(nx.div_ceil(width))
                .map(|chunk| {
                    let v = chunk
                        .iter()
                        .map(|&x| scale(x))
                        .filter(|v| v.is_finite())
                        .reduce(f64::max);
                    v.map_or('·', |x| {
                        ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][(x * 7.).round() as usize]
                    })
                })
                .collect::<String>();
            writeln!(out, "  {bold}{trace}{reset}").unwrap();
        } else {
            let ratio = (width as f64 / nx as f64).min((height * 2) as f64 / ny as f64);
            let w = ((nx as f64 * ratio).round() as usize).max(1);
            let h = ((ny as f64 * ratio / 2.).round() as usize).max(1);
            for j in 0..h {
                out.push_str(&" ".repeat(2 + width.saturating_sub(w) / 2));
                for i in 0..w {
                    let sample = |y: usize| {
                        scale(
                            values[((2 * y + 1) * ny / (4 * h)) * nx + (2 * i + 1) * nx / (2 * w)],
                        )
                    };
                    let t = sample(2 * j);
                    if self.color {
                        let paint = |t: f64| {
                            if args.gray && t.is_finite() {
                                [(t.clamp(0., 1.) * 255.).round() as u8; 3]
                            } else {
                                rgb(t)
                            }
                        };
                        let [r, g, b] = paint(t);
                        let [u, v, z] = paint(sample(2 * j + 1));
                        write!(out, "\x1b[38;2;{r};{g};{b};48;2;{u};{v};{z}m▀").unwrap();
                    } else {
                        out.push(if t.is_finite() {
                            b" .:-=+*#%@"[(9. * t).round() as usize] as char
                        } else {
                            '?'
                        });
                    }
                }
                writeln!(out, "{reset}").unwrap();
            }
        }
        if lo.is_finite() {
            let mut bins = [0usize; 24];
            for t in values.iter().map(|&v| scale(v)).filter(|x| x.is_finite()) {
                bins[((t * 24.) as usize).min(23)] += 1;
            }
            let peak = *bins.iter().max().unwrap() as f64;
            let bars = bins
                .map(|v| {
                    [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█']
                        [(8. * v as f64 / peak).ceil() as usize]
                })
                .iter()
                .collect::<String>();
            writeln!(
                out,
                "\n  {}  {bold}{bars}{reset}  {}",
                number(lo),
                number(hi)
            )
            .unwrap();
        }
        out
    }
}

fn rgb(t: f64) -> [u8; 3] {
    if !t.is_finite() {
        return [50, 220, 210];
    }
    let stops = [
        [20., 17., 31.],
        [65., 45., 114.],
        [150., 61., 129.],
        [241., 105., 83.],
        [255., 232., 159.],
    ];
    let u = t.clamp(0., 1.) * 4.;
    let i = (u as usize).min(3);
    std::array::from_fn(|k| (stops[i][k] + (u - i as f64) * (stops[i + 1][k] - stops[i][k])) as u8)
}

pub fn show(args: &Args, a: &Array) -> Result<()> {
    let view = View::new(args, a)?;
    if args.interactive {
        return browse(view, args, a);
    }
    write!(io::stdout(), "{}", view.render(a, args))?;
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
        event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    };
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "interactive mode requires a terminal"
    );
    ensure!(a.shape.len() >= 3, "interactive mode needs 3D or 4D data");
    terminal::enable_raw_mode()?;
    let _session = Session;
    let mut out = io::stdout();
    crossterm::execute!(out, terminal::EnterAlternateScreen, cursor::Hide)?;
    loop {
        crossterm::queue!(
            out,
            cursor::MoveTo(0, 0),
            terminal::Clear(terminal::ClearType::All)
        )?;
        write!(
            out,
            "{}\r\n  ← → slice    a axis    [ ] frame    q quit",
            view.render(a, args).replace('\n', "\r\n")
        )?;
        out.flush()?;
        match event::read()? {
            Event::Key(k) if k.kind != KeyEventKind::Release => match k.code {
                KeyCode::Esc | KeyCode::Char('q') => break,
                KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => break,
                KeyCode::Left => view.slice = view.slice.saturating_sub(1),
                KeyCode::Right => view.slice = (view.slice + 1).min(a.shape[view.axis] - 1),
                KeyCode::Char('a') => {
                    view.axis = (view.axis + 1) % 3;
                    view.slice = a.shape[view.axis] / 2;
                }
                KeyCode::Char('[') => view.frame = view.frame.saturating_sub(1),
                KeyCode::Char(']') => {
                    view.frame = (view.frame + 1).min(a.shape.get(3).copied().unwrap_or(1) - 1)
                }
                _ => {}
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
    #[test]
    fn frames_and_axes() {
        let a = Array {
            volume: false,
            name: "a".into(),
            dtype: "u1".into(),
            shape: vec![2, 3, 2, 2],
            values: (0..24).map(f64::from).collect(),
        };
        let mut view = View {
            axis: 0,
            slice: 1,
            frame: 1,
            color: false,
        };
        assert_eq!(view.plane(&a).2, [13., 15., 17., 19., 21., 23.]);
        view.axis = 1;
        assert_eq!(view.plane(&a).2, [5., 7., 17., 19.]);
        view.axis = 2;
        assert_eq!(view.plane(&a).2, [3., 7., 11., 15., 19., 23.]);
    }
    #[test]
    fn palette() {
        assert_eq!(rgb(1.), [255, 232, 159]);
        assert_ne!(rgb(0.), rgb(f64::NAN));
    }
}
