mod i18n;
mod install;

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use i18n::{tr, Lang, K};
use install::{Config, Disk, Fs, GpuDriver, Msg, KEYMAPS};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Gauge, List, ListItem, ListState, Paragraph, Wrap},
    DefaultTerminal, Frame,
};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

const LOGO: &str = include_str!("../../branding/logo.txt");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Lang,
    Keymap,
    Tz,
    Disk,
    Fs,
    Gpu,
    Home,
    Host,
    User,
    Pass,
    Pass2,
    Confirm,
    Installing,
    Done,
    Failed,
}

const ORDER: [Screen; 12] = [
    Screen::Lang,
    Screen::Keymap,
    Screen::Tz,
    Screen::Disk,
    Screen::Fs,
    Screen::Gpu,
    Screen::Home,
    Screen::Host,
    Screen::User,
    Screen::Pass,
    Screen::Pass2,
    Screen::Confirm,
];

struct App {
    screen: Screen,
    lang: Lang,
    lang_sel: usize,
    key_sel: usize,
    tz_all: Vec<String>,
    tz_filter: String,
    tz_sel: usize,
    disks: Vec<Disk>,
    disk_sel: usize,
    fs_sel: usize,
    gpu_sel: usize,
    home_sel: usize,
    has_home: bool,
    host: String,
    user: String,
    pass: String,
    pass2: String,
    confirm: String,
    err: Option<String>,
    pct: u8,
    step_text: String,
    logs: Vec<String>,
    rx: Option<Receiver<Msg>>,
    fail_reason: String,
    quit: bool,
    reboot: bool,
}

impl App {
    fn new() -> Self {
        App {
            screen: Screen::Lang,
            lang: Lang::En,
            lang_sel: 0,
            key_sel: 0,
            tz_all: install::list_timezones(),
            tz_filter: String::new(),
            tz_sel: 0,
            disks: install::list_disks(),
            disk_sel: 0,
            fs_sel: 0,
            gpu_sel: install::detect_gpu_default(),
            home_sel: 0,
            has_home: false,
            host: "magziro".into(),
            user: String::new(),
            pass: String::new(),
            pass2: String::new(),
            confirm: String::new(),
            err: None,
            pct: 0,
            step_text: String::new(),
            logs: Vec::new(),
            rx: None,
            fail_reason: String::new(),
            quit: false,
            reboot: false,
        }
    }

    fn tz_filtered(&self) -> Vec<&String> {
        let f = self.tz_filter.to_lowercase();
        self.tz_all.iter().filter(|t| t.to_lowercase().contains(&f)).collect()
    }

    fn selected_tz(&self) -> String {
        self.tz_filtered().get(self.tz_sel).map(|s| s.to_string()).unwrap_or_else(|| "UTC".into())
    }

    fn selected_disk(&self) -> Option<&Disk> {
        self.disks.get(self.disk_sel)
    }

    fn skip(&self, s: Screen) -> bool {
        // Выбор /home показываем только если на диске есть прежняя установка Magziro.
        s == Screen::Home && !self.has_home
            || (s == Screen::Fs && self.has_home && self.home_sel == 1)
    }

    fn go(&mut self, dir: i32) {
        self.err = None;
        let mut i = ORDER.iter().position(|s| *s == self.screen).unwrap_or(0) as i32;
        loop {
            i += dir;
            if i < 0 {
                i = 0;
                break;
            }
            if i as usize >= ORDER.len() {
                i = ORDER.len() as i32 - 1;
                break;
            }
            if !self.skip(ORDER[i as usize]) {
                break;
            }
        }
        self.screen = ORDER[i as usize];
    }

    fn config(&self) -> Config {
        let keep = self.has_home && self.home_sel == 1;
        Config {
            lang: self.lang,
            keymap: self.key_sel,
            tz: self.selected_tz(),
            disk: self.selected_disk().map(|d| d.path.clone()).unwrap_or_default(),
            fs: if self.fs_sel == 0 { Fs::Btrfs } else { Fs::Ext4 },
            gpu_driver: match self.gpu_sel {
                0 => GpuDriver::Nvidia,
                1 => GpuDriver::Radeon,
                2 => GpuDriver::None,
                _ => GpuDriver::VirtualBox,
            },
            keep_home: keep,
            user: self.user.clone(),
            password: self.pass.clone(),
            hostname: self.host.clone(),
        }
    }

    fn start_install(&mut self) {
        let cfg = self.config();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.screen = Screen::Installing;
        self.pct = 0;
        std::thread::spawn(move || {
            let res = install::install(&cfg, &tx);
            let _ = match res {
                Ok(()) => tx.send(Msg::Done),
                Err(e) => tx.send(Msg::Fail(e)),
            };
        });
    }

    fn poll_install(&mut self) {
        let mut msgs = Vec::new();
        if let Some(rx) = &self.rx {
            while let Ok(m) = rx.try_recv() {
                msgs.push(m);
            }
        }
        for m in msgs {
            match m {
                Msg::Step(p, t) => {
                    self.pct = p;
                    self.step_text = t;
                }
                Msg::Log(l) => {
                    self.logs.push(l);
                    if self.logs.len() > 200 {
                        self.logs.remove(0);
                    }
                }
                Msg::Done => self.screen = Screen::Done,
                Msg::Fail(e) => {
                    self.fail_reason = e;
                    self.screen = Screen::Failed;
                }
            }
        }
    }

    fn on_key(&mut self, code: KeyCode, mods: KeyModifiers) {
        if mods.contains(KeyModifiers::CONTROL) && code == KeyCode::Char('c') && self.screen != Screen::Installing {
            self.quit = true;
            return;
        }
        match self.screen {
            Screen::Lang => {
                if list_nav(&mut self.lang_sel, Lang::ALL.len(), code) {
                    self.lang = Lang::ALL[self.lang_sel];
                }
                if code == KeyCode::Enter {
                    self.lang = Lang::ALL[self.lang_sel];
                    self.key_sel = match self.lang {
                        Lang::Ru => 1,
                        Lang::Kk => 2,
                        Lang::En => 0,
                    };
                    self.go(1);
                }
            }
            Screen::Keymap => {
                list_nav(&mut self.key_sel, KEYMAPS.len(), code);
                match code {
                    KeyCode::Enter => self.go(1),
                    KeyCode::Esc => self.go(-1),
                    _ => {}
                }
            }
            Screen::Tz => {
                let n = self.tz_filtered().len().max(1);
                list_nav(&mut self.tz_sel, n, code);
                match code {
                    KeyCode::Char(c) => {
                        self.tz_filter.push(c);
                        self.tz_sel = 0;
                    }
                    KeyCode::Backspace => {
                        self.tz_filter.pop();
                        self.tz_sel = 0;
                    }
                    KeyCode::Enter => self.go(1),
                    KeyCode::Esc => self.go(-1),
                    _ => {}
                }
            }
            Screen::Disk => {
                let n = self.disks.len().max(1);
                list_nav(&mut self.disk_sel, n, code);
                match code {
                    KeyCode::Enter => {
                        if let Some(d) = self.selected_disk() {
                            let p = d.path.clone();
                            self.has_home = install::has_existing_home(&p);
                            self.home_sel = 0;
                            self.go(1);
                        } else {
                            self.err = Some(tr(self.lang, K::NoDisks).into());
                        }
                    }
                    KeyCode::Esc => self.go(-1),
                    _ => {}
                }
            }
            Screen::Fs => {
                list_nav(&mut self.fs_sel, 2, code);
                match code {
                    KeyCode::Enter => self.go(1),
                    KeyCode::Esc => self.go(-1),
                    _ => {}
                }
            }
            Screen::Gpu => {
                list_nav(&mut self.gpu_sel, 4, code);
                match code {
                    KeyCode::Enter => self.go(1),
                    KeyCode::Esc => self.go(-1),
                    _ => {}
                }
            }
            Screen::Home => {
                list_nav(&mut self.home_sel, 2, code);
                match code {
                    KeyCode::Enter => self.go(1),
                    KeyCode::Esc => self.go(-1),
                    _ => {}
                }
            }
            Screen::Host | Screen::User | Screen::Pass | Screen::Pass2 | Screen::Confirm => self.on_text_key(code),
            Screen::Installing => {}
            Screen::Done => {
                if code == KeyCode::Enter {
                    self.reboot = true;
                    self.quit = true;
                }
            }
            Screen::Failed => {
                if code == KeyCode::Enter || code == KeyCode::Esc {
                    self.quit = true;
                }
            }
        }
    }

    fn on_text_key(&mut self, code: KeyCode) {
        let l = self.lang;
        let field: &mut String = match self.screen {
            Screen::Host => &mut self.host,
            Screen::User => &mut self.user,
            Screen::Pass => &mut self.pass,
            Screen::Pass2 => &mut self.pass2,
            _ => &mut self.confirm,
        };
        match code {
            KeyCode::Char(c) => field.push(c),
            KeyCode::Backspace => {
                field.pop();
            }
            KeyCode::Esc => self.go(-1),
            KeyCode::Enter => match self.screen {
                Screen::Host if !install::valid_hostname(&self.host) => {
                    self.err = Some("a-z, 0-9, -, _".into());
                }
                Screen::User if !install::valid_username(&self.user) => {
                    self.err = Some("a-z, 0-9, -, _ (no leading digit)".into());
                }
                Screen::Pass if self.pass.is_empty() => self.err = Some(tr(l, K::EmptyField).into()),
                Screen::Pass2 if self.pass != self.pass2 => {
                    self.err = Some(tr(l, K::PassMismatch).into());
                    self.pass2.clear();
                }
                Screen::Confirm => {
                    let keep = self.has_home && self.home_sel == 1;
                    let want = self.selected_disk().map(|d| d.path.clone()).unwrap_or_default();
                    if keep || self.confirm.trim() == want || self.confirm.trim() == want.trim_start_matches("/dev/") {
                        self.start_install();
                    } else {
                        self.err = Some(tr(l, K::ConfirmWrong).into());
                        self.confirm.clear();
                    }
                }
                _ => self.go(1),
            },
            _ => {}
        }
    }
}

/// Навигация ↑/↓ по списку; true если выбор изменился.
fn list_nav(sel: &mut usize, len: usize, code: KeyCode) -> bool {
    let old = *sel;
    match code {
        KeyCode::Up => *sel = sel.saturating_sub(1),
        KeyCode::Down => {
            if *sel + 1 < len {
                *sel += 1
            }
        }
        KeyCode::PageUp => *sel = sel.saturating_sub(10),
        KeyCode::PageDown => *sel = (*sel + 10).min(len.saturating_sub(1)),
        _ => {}
    }
    *sel != old
}

fn white() -> Style {
    Style::default().fg(Color::Rgb(226, 226, 226)).bg(Color::Rgb(19, 19, 19))
}
fn dim() -> Style {
    Style::default().fg(Color::Rgb(145, 145, 145)).bg(Color::Rgb(19, 19, 19))
}
fn bold() -> Style {
    white().add_modifier(Modifier::BOLD)
}

fn draw_list(f: &mut Frame, area: Rect, title: &str, items: Vec<String>, sel: usize) {
    let width = area.width.min(78);
    let height = (items.len() as u16 + 2).min(area.height).max(3);
    let area = Rect {
        x: area.x + area.width.saturating_sub(width) / 2,
        y: area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    };
    let list = List::new(items.into_iter().map(ListItem::new).collect::<Vec<_>>())
        .block(Block::default().borders(Borders::ALL).border_type(BorderType::Rounded)
            .border_style(Style::default().fg(Color::Rgb(74, 74, 74)))
            .title(format!("  {title}  ")).style(white()))
        .style(white())
        .highlight_style(Style::default().fg(Color::Rgb(19, 19, 19)).bg(Color::Rgb(198, 198, 198)).add_modifier(Modifier::BOLD))
        .highlight_symbol("  ◉ ");
    let mut st = ListState::default();
    st.select(Some(sel));
    f.render_stateful_widget(list, area, &mut st);
}

fn draw_input(f: &mut Frame, area: Rect, title: &str, value: &str, secret: bool) {
    let shown = if secret { "•".repeat(value.chars().count()) } else { value.to_string() };
    let p = Paragraph::new(Line::from(vec![Span::styled(shown, bold()), Span::styled("█", bold())]))
        .block(Block::default().borders(Borders::ALL).border_type(BorderType::Rounded)
            .border_style(Style::default().fg(Color::Rgb(74, 74, 74)))
            .title(format!("  {title}  ")).style(white()))
        .style(white());
    f.render_widget(p, Rect { height: 3, ..area });
}

fn ui(f: &mut Frame, app: &App) {
    let full = f.area();
    f.render_widget(Clear, full);
    f.render_widget(Block::default().style(white()), full);

    let w = full.width.min(96);
    let h = full.height.min(38);
    let frame_area = Rect { x: full.x + (full.width - w) / 2, y: full.y + (full.height - h) / 2, width: w, height: h };
    let frame = Block::default().borders(Borders::ALL).border_type(BorderType::Rounded)
        .border_style(Style::default().fg(Color::Rgb(58, 58, 58)))
        .style(white());
    f.render_widget(&frame, frame_area);
    let area = frame.inner(frame_area);
    let logo_h = LOGO.lines().count() as u16;
    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(logo_h + 3), Constraint::Min(5), Constraint::Length(2)])
        .split(area);

    let mut brand: Vec<Line> = LOGO.lines().map(|line| Line::from(line)).collect();
    brand.push(Line::from(Span::styled("LINUX MAGZIRO  ·  OFFICIAL INSTALLER", white().add_modifier(Modifier::BOLD))));
    f.render_widget(Paragraph::new(brand).style(Style::default().fg(Color::Rgb(198, 198, 198)).bg(Color::Rgb(19, 19, 19))).alignment(Alignment::Center),
        Rect { height: logo_h + 1, ..parts[0] });
    let step = ORDER.iter().position(|screen| *screen == app.screen).unwrap_or(0) + 1;
    let progress = Gauge::default()
        .gauge_style(Style::default().fg(Color::Rgb(198, 198, 198)).bg(Color::Rgb(46, 46, 46)))
        .percent(((step * 100) / ORDER.len()) as u16)
        .label(format!("STEP {step:02} / {:02}", ORDER.len()));
    f.render_widget(progress, Rect { y: parts[0].y + logo_h + 1, height: 1, ..parts[0] });

    let l = app.lang;
    let body = parts[1];
    match app.screen {
        Screen::Lang => draw_list(f, body, tr(l, K::ChooseLang), Lang::ALL.iter().map(|x| x.name().to_string()).collect(), app.lang_sel),
        Screen::Keymap => draw_list(f, body, tr(l, K::ChooseKeymap), KEYMAPS.iter().map(|k| k.label.to_string()).collect(), app.key_sel),
        Screen::Tz => {
            let items: Vec<String> = app.tz_filtered().iter().map(|s| s.to_string()).collect();
            let title = format!("{}  [{}]", tr(l, K::ChooseTz), app.tz_filter);
            draw_list(f, body, &title, items, app.tz_sel);
        }
        Screen::Disk => {
            let items: Vec<String> = if app.disks.is_empty() {
                vec![tr(l, K::NoDisks).to_string()]
            } else {
                app.disks.iter().map(|d| format!("{}   {}", d.path, d.desc)).collect()
            };
            draw_list(f, body, tr(l, K::ChooseDisk), items, app.disk_sel);
        }
        Screen::Fs => draw_list(f, body, tr(l, K::ChooseFs), vec![Fs::Btrfs.name().into(), Fs::Ext4.name().into()], app.fs_sel),
        Screen::Gpu => draw_list(f, body, tr(l, K::ChooseGpu), vec![tr(l, K::GpuNvidia).into(), tr(l, K::GpuRadeon).into(), tr(l, K::GpuNone).into(), tr(l, K::GpuVirtualBox).into()], app.gpu_sel),
        Screen::Home => draw_list(f, body, tr(l, K::HomeMode), vec![tr(l, K::HomeFresh).into(), tr(l, K::HomeKeep).into()], app.home_sel),
        Screen::Host => draw_input(f, body, tr(l, K::HostName), &app.host, false),
        Screen::User => draw_input(f, body, tr(l, K::UserName), &app.user, false),
        Screen::Pass => draw_input(f, body, tr(l, K::UserPass), &app.pass, true),
        Screen::Pass2 => draw_input(f, body, tr(l, K::UserPass2), &app.pass2, true),
        Screen::Confirm => {
            let cfg = app.config();
            let keep = cfg.keep_home;
            let gpu_name = match cfg.gpu_driver {
                GpuDriver::Nvidia => tr(l, K::GpuNvidia),
                GpuDriver::Radeon => tr(l, K::GpuRadeon),
                GpuDriver::None => tr(l, K::GpuNone),
                GpuDriver::VirtualBox => tr(l, K::GpuVirtualBox),
            };
            let mut lines = vec![
                Line::from(Span::styled(tr(l, K::ConfirmWarn), bold())),
                Line::from(""),
                Line::from(format!("{}: {}", tr(l, K::ChooseDisk).split(' ').next().unwrap_or(""), cfg.disk)),
                Line::from(format!("{}: {}", tr(l, K::ChooseFs), if keep { "(existing /home)".into() } else { cfg.fs.name().to_string() })),
                Line::from(format!("{}: {}   {}: {}", tr(l, K::ChooseTz), cfg.tz, tr(l, K::UserName), cfg.user)),
                Line::from(format!("{}: {}", tr(l, K::ChooseGpu), gpu_name)),
                Line::from(""),
            ];
            if !keep {
                lines.push(Line::from(Span::styled(format!("{} {}", tr(l, K::ConfirmType), cfg.disk), white())));
            }
            let inner = Block::default().borders(Borders::ALL).border_type(BorderType::Rounded).title(format!(" {} ", tr(l, K::ConfirmTitle))).style(white());
            f.render_widget(Paragraph::new(lines).block(inner).wrap(Wrap { trim: false }).style(white()), Rect { height: body.height.min(11), ..body });
            if !keep {
                let r = Rect { y: body.y + body.height.min(11), height: 3, ..body };
                draw_input(f, r, "", &app.confirm, false);
            }
        }
        Screen::Installing => {
            let g = Gauge::default()
                .block(Block::default().borders(Borders::ALL).border_type(BorderType::Rounded).title(format!(" {} ", tr(l, K::Installing))).style(white()))
                .gauge_style(Style::default().fg(Color::Rgb(198, 198, 198)).bg(Color::Rgb(54, 54, 54)))
                .percent(app.pct as u16)
                .label(format!("{}%  {}", app.pct, app.step_text));
            let rows = Layout::default().direction(Direction::Vertical).constraints([Constraint::Length(3), Constraint::Min(3)]).split(body);
            f.render_widget(g, rows[0]);
            let n = rows[1].height.saturating_sub(2) as usize;
            let start = app.logs.len().saturating_sub(n);
            let text: Vec<Line> = app.logs[start..].iter().map(|s| Line::from(Span::styled(s.clone(), dim()))).collect();
            f.render_widget(
                Paragraph::new(text).block(Block::default().borders(Borders::ALL).border_type(BorderType::Rounded).style(dim())).style(dim()),
                rows[1],
            );
        }
        Screen::Done => {
            let t = vec![Line::from(Span::styled(tr(l, K::Done), bold())), Line::from(""), Line::from(tr(l, K::DoneHint))];
            f.render_widget(
                Paragraph::new(t).wrap(Wrap { trim: true }).alignment(Alignment::Center).style(white()),
                body,
            );
        }
        Screen::Failed => {
            let t = vec![
                Line::from(Span::styled(tr(l, K::Failed), bold())),
                Line::from(""),
                Line::from(app.fail_reason.clone()),
                Line::from(""),
                Line::from(tr(l, K::FailedHint)),
            ];
            f.render_widget(Paragraph::new(t).wrap(Wrap { trim: true }).alignment(Alignment::Center).style(white()), body);
        }
    }

    let mut foot = Vec::new();
    if let Some(e) = &app.err {
        foot.push(Line::from(Span::styled(e.clone(), Style::default().fg(Color::Rgb(255, 170, 170)).bg(Color::Rgb(19, 19, 19)))));
    }
    if !matches!(app.screen, Screen::Installing | Screen::Done | Screen::Failed) {
        foot.push(Line::from(Span::styled(tr(l, K::HelpNav), dim())));
    }
    f.render_widget(Paragraph::new(foot).alignment(Alignment::Center).style(white()), parts[2]);
}

fn run(term: &mut DefaultTerminal, app: &mut App) -> std::io::Result<()> {
    while !app.quit {
        app.poll_install();
        term.draw(|f| ui(f, app))?;
        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(k) = event::read()? {
                if k.kind == KeyEventKind::Press {
                    app.on_key(k.code, k.modifiers);
                }
            }
        }
    }
    Ok(())
}

fn main() {
    let uid = std::process::Command::new("id").arg("-u").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    if uid.as_deref() != Some("0") {
        eprintln!("magziro-installer: run as root");
        std::process::exit(1);
    }
    let mut app = App::new();
    let mut term = ratatui::init();
    let res = run(&mut term, &mut app);
    ratatui::restore();
    if let Err(e) = res {
        eprintln!("magziro-installer: {e}");
        std::process::exit(1);
    }
    if app.reboot {
        let _ = std::process::Command::new("systemctl").arg("reboot").status();
    }
    if app.screen == Screen::Failed {
        std::process::exit(2);
    }
}
