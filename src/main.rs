mod common;
mod shared;
mod tui;

use crate::{
    common::networking::get_physical_network_adapters, shared::{
    core_config::{read_config_file, update_config}, 
    named_pipe::{recv_message, send_message, Action, ActionResult, Message}, 
    shared_memory::{open_shared_memory, SharedMemoryReader}, 
    stats_data::print_analysis
    }, tui::{data::build_settings_view, logger::UiLogs}
};

use crate::tui::{
    data::{ActiveWindow, SettingKind},
    widget::{info_widget, logs_widget, menu_widget, stats_widget, title_widget, widget_settings, ASCII_TITLE}
};

use std::{
    io, process::Command, sync::{ atomic::{AtomicBool, Ordering}, Arc, RwLock }, time::{Duration, Instant}
};

use ipconfig::Adapter;
use ratatui::widgets::{ListState};
use tokio::{
    io::AsyncWriteExt,
    net::windows::named_pipe::ClientOptions,
    sync::{mpsc},
    time
};

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    execute,
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Layout, Constraint, Direction},
    widgets::{Paragraph},
    Terminal,
    style::{Color, Style},
    text::{Line, Span},
    layout::Alignment
};
use tui_input::backend::crossterm::EventHandler;
use tui_input::Input;

const PIPE_NAME: &str = r"\\.\pipe\latencylogic.main.pipe";

#[tokio::main]
async fn main() -> Result<(), std::io::Error> {

    let mut status_message = String::from("Ready");
    let core_exe_path = std::env::current_exe()?
    .parent()
    .unwrap()
    .join("latencylogic-core.exe");

    // Check if the file exists and is a file
    if !core_exe_path.exists() || !core_exe_path.is_file() {
        eprintln!("❌ worker.exe not found at: {}", core_exe_path.display());
        std::process::exit(1);
    }

    println!("worker.exe found at: {}", core_exe_path.display());

    let mut ui_logs: UiLogs = UiLogs::new(100); // keep last 200 lines

    let mut child: std::process::Child = Command::new("cmd")
        .args([ "/C", "start", &format!("{}", core_exe_path.to_str().unwrap()), ])
        .spawn()
        .expect("Failed to spawn daemon.exe");

    let adapters: Vec<Adapter> = get_physical_network_adapters().unwrap();
    
    let cfg = Arc::new(RwLock::new(read_config_file(&mut ui_logs)));
    let cfg_for_thread = Arc::clone(&cfg);
    
    let mut settings_view = build_settings_view(cfg.read().unwrap().clone(), &adapters);
    
    time::sleep(Duration::from_millis(200)).await;

    // Channel to send UI events to async handler
    let (tx_action, mut rx_action) = mpsc::unbounded_channel::<Action>();
    let (tx_status, mut rx_status) = mpsc::unbounded_channel::<String>();

    let mut client = loop {
        match ClientOptions::new().open(PIPE_NAME) {
            Ok(client) => {
                let _ = tx_status.send(format!("Pipe Succesfuly connected"));
                break client},
            Err(e) => {
                let _ = tx_status.send(format!("Failed to connect to pipe: {:?}", e));
                return Err(e);
            }
        }
    };

    let running = Arc::new(AtomicBool::new(true));
    let r = Arc::clone(&running);

    ctrlc::set_handler(move || {
        r.store(false, Ordering::SeqCst);
    }).expect("Error setting Ctrl-C handler");
    
    let shm: SharedMemoryReader = open_shared_memory("Global\\WorkingLoopData", &mut ui_logs)?;

    // Spawn async task to handle sending messages
    tokio::spawn(async move {
        let cfg_clone = cfg_for_thread.read().unwrap().clone();
        let _ = send_message(&mut client, &Message::Config(cfg_clone)).await;
        loop {
            tokio::select! {
                Some(action) = rx_action.recv() => {
                    let msg = Message::Action(action);
                    let _ = tx_status.send(format!("sending msg: {:?}", msg));
                    if let Err(e) = send_message(&mut client, &msg).await {
                        let _ = tx_status.send(format!("❌ Send failed: {e}"));
                    }

                    time::sleep(Duration::from_millis(200)).await;
                    if let Err(e) = client.flush().await {
                        let _ = tx_status.send(format!("❌ Flush failed: {e}"));
                        break;
                    }
                }

                incoming = recv_message(&mut client) => {
                    match incoming {
                        Ok(Message::ActionResult(result)) => {
                            let text = match result {
                                ActionResult::Success(s)=> format!("✅ {}",s),
                                ActionResult::Error(e)=> format!("❌ {}",e),
                                ActionResult::NetworkError => format!("❌ NetworkError"),
                                ActionResult::InvalidConfig => format!("❌ InvalidConfig"),
                                                        };
                            let _ = tx_status.send(text);
                        }
                        Ok(other) => {}
                        Err(e) => {
                            let _ = tx_status.send(format!("❌ Read failed: {e}"));
                            break;
                        }
                    }
                }
            }
        }
    });

    // Terminal setup
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let tick_rate = Duration::from_secs(1); // refresh hot window every 500ms
    let mut last_tick = Instant::now();
    let mut display_settings = false;
    
    // Before loop
    let outer_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(ASCII_TITLE.len() as u16 + 2),
            Constraint::Min(5),
            Constraint::Length(3),
            Constraint::Length(1),
        ]);

    let main_split = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)]);

    let right_split = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(7), Constraint::Min(3)]);

    // Data Section
    let menu_items: Vec<&'static str> = vec![
        "Start",
        "Stop",
        "Stats",
        "Settings",
        "Quit app",
    ];

    // Stateful selection
    let mut menu_state = ListState::default();
    menu_state.select(Some(0)); // start with first item selected

    let mut last_rx_packets_count: u64 = 0;
    let mut last_tx_packets_count: u64 = 0;

    let mut active_window = ActiveWindow::Menu;
    let mut settings_open = false;
    let mut edit_mode = false;

    while running.load(Ordering::Acquire) {
        let mut needs_redraw = false;

        let timeout = tick_rate
            .checked_sub(last_tick.elapsed())
            .unwrap_or_else(|| Duration::from_secs(1));

        while let Ok(msg) = rx_status.try_recv() {
            status_message = msg;
        }

        if event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    let selected_row = settings_view.list_state.selected().unwrap_or(0);
                    match key.code {    
                        KeyCode::Up => {
                            match active_window {
                                ActiveWindow::Menu => {
                                    let i = match menu_state.selected() {
                                        Some(i) if i > 0 => i - 1,
                                        _ => menu_items.len() - 1,
                                    };
                                    menu_state.select(Some(i));
                                },
                                ActiveWindow::Settings => {
                                    let i = match settings_view.list_state.selected() {
                                        Some(i) if i > 0 => i - 1,
                                        _ => settings_view.settings.len() - 1,
                                    };
                                    settings_view.list_state.select(Some(i));
                                },
                            }
                            needs_redraw = true;
                        }
                        KeyCode::Down => {
                            match active_window {
                                ActiveWindow::Menu => {
                                    let i = match menu_state.selected() {
                                        Some(i) if i < menu_items.len() - 1 => i + 1,
                                        _ => 0,
                                    };
                                    menu_state.select(Some(i));
                                },
                                ActiveWindow::Settings => {
                                    let i = match settings_view.list_state.selected() {
                                        Some(i) if i < settings_view.settings.len() - 1 => i + 1,
                                        _ => 0,
                                    };
                                    settings_view.list_state.select(Some(i));
                                },
                            }
                            needs_redraw = true;
                        }
                        KeyCode::Left => {
                            if active_window == ActiveWindow::Settings {
                                let ui_state = &mut settings_view.ui_states[selected_row];
                                match &settings_view.settings[selected_row].kind {
                                    SettingKind::Modifiable(val) => {
                                    }
                                    SettingKind::Array(bytes) => {
                                    }
                                    SettingKind::List(options, _) => {
                                        if ui_state.active > 0 {
                                            ui_state.active -= 1;
                                        }
                                    }
                                }
                                needs_redraw = true;
                            }
                        }
                        KeyCode::Right => {
                            if active_window == ActiveWindow::Settings {
                                let ui_state = &mut settings_view.ui_states[selected_row];
                                match &settings_view.settings[selected_row].kind {
                                    SettingKind::Modifiable(val) => {
                                    }
                                    SettingKind::Array(bytes) => {
                                    }
                                    SettingKind::List(options, _) => {
                                        if ui_state.active + 1 < options.len() {
                                            ui_state.active += 1;
                                        }
                                    }
                                }
                                needs_redraw = true;
                            }
                        }
                        KeyCode::Enter => {
                            match active_window {
                                ActiveWindow::Settings => {
                                    if let Some(i) = settings_view.list_state.selected() {
                                        match &mut settings_view.settings[i].kind {
                                            SettingKind::Modifiable(val) => { 
                                                edit_mode = !edit_mode;
                                                if !edit_mode {
                                                    status_message = format!("updated {}", settings_view.settings[i].label);
                                                    //update_config(&mut cfg.write().unwrap(), &settings_view);
                                                }
                                            }
                                            SettingKind::List(adapters, index) => {
                                               *index = settings_view.ui_states[i].active;

                                                let name = adapters.get(*index).unwrap().friendly_name().to_string().clone();
                                                ui_logs.push(format!("new selected adapter name: {}",  name));
                                                cfg.write().unwrap().network_adapter_name = name;
                                            }
                                            SettingKind::Array(bytes) => { 
                                                ui_logs.push(format!("Selected settings: {}",  &settings_view.settings[i].label));
                                            },
                                        }
                                        
                                        update_config(&mut cfg.write().unwrap(), &settings_view);
                                    }
                                }
                                ActiveWindow::Menu => {
                                    if let Some(i) = menu_state.selected() {
                                        match menu_items[i].trim() {
                                            "Start" => { let _ = tx_action.send(Action::Start(cfg.read().unwrap().clone())); }
                                            "Stop" => { let _ = tx_action.send(Action::Stop);}
                                            "Stats" => { print_analysis(unsafe { &*shm.as_ptr() }, &mut ui_logs); }
                                            "Settings" => { display_settings = true; active_window = ActiveWindow::Settings}
                                            "Quit app" => { 
                                                let _ = tx_action.send(Action::Quit);
                                                let _ = &child.kill();
                                                break; 
                                            }
                                            _ => {
                                            }
                                        }
                                    }
                                }
                            }                            
                            needs_redraw = true;
                        }
                        KeyCode::Tab => {         
                            active_window = match active_window {
                                ActiveWindow::Menu => ActiveWindow::Settings,
                                ActiveWindow::Settings => ActiveWindow::Menu,
                            };
                            needs_redraw = true;
                        }
                        KeyCode::Esc => {
                            match active_window {
                                ActiveWindow::Settings => {
                                    if settings_open {
                                        settings_open = false; // close without selecting
                                    } else {
                                        display_settings = false; 
                                        active_window = ActiveWindow::Menu; 
                                    }
                                },
                                ActiveWindow::Menu => break,
                            }
                            needs_redraw = true;
                        }
                        _ => {
                            if edit_mode {
                                if let Some(idx) = settings_view.list_state.selected() {
                                    if let SettingKind::Modifiable(val) = &mut settings_view.settings[idx].kind {
                                        // Wrap the actual string in an Input temporarily
                                        // so we can use tui-input's editing logic directly on it
                                        let mut input = tui_input::Input::from(val.clone());
                                        input.handle_event(&Event::Key(key));
                                        *val = input.value().to_string();
                                    }
                                }
                                needs_redraw = true;
                            }
                        }
                    }
                }
            }
        }

        // Tick for hot widgets
        if last_tick.elapsed() >= tick_rate {
            needs_redraw = true; // hot path changed
            last_tick = Instant::now();
        }

        if needs_redraw {
            terminal.draw(|f| {
                let size = f.size();

                let chunks = outer_layout.split(size);
                let main_chunks = main_split.split(chunks[1]);
                let right_chunks = right_split.split(main_chunks[1]);
                
                f.render_widget(title_widget(), chunks[0]);
                f.render_widget(stats_widget(unsafe { &*shm.as_ptr() }, &mut last_rx_packets_count, &mut last_tx_packets_count, &mut ui_logs), right_chunks[0]);
                f.render_stateful_widget(menu_widget(menu_items.clone(), &active_window), main_chunks[0], &mut menu_state);            

                if display_settings {
                    
                    f.render_stateful_widget(widget_settings(&settings_view, &active_window), right_chunks[1], &mut settings_view.list_state);
                }
                else {
                    f.render_widget(logs_widget(&ui_logs.as_slice()), right_chunks[1]);
                }

                // Info box
                f.render_widget(info_widget(&status_message), chunks[2]);

                // Help text (centered, no border)
                let help = Paragraph::new(Line::from(Span::styled(
                    "↑/↓ to navigate • Enter to select • Esc to quit menu",
                    Style::default().fg(Color::Gray),
                )))
                .alignment(Alignment::Center);
                f.render_widget(help, chunks[3]);
            })?;
            last_tick = Instant::now();
        }
    }

    let _ = &tx_action.send(Action::Quit);
    let _ = &child.kill();

    // Restore terminal
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    Ok(())

}

fn spawn_core_process() -> std::process::Child {
    let daemon_path = r".\latencylogic-boringtun.exe";

    let child: std::process::Child = Command::new(daemon_path)
        .spawn()
        .expect("Failed to spawn daemon.exe");
    
    child
}