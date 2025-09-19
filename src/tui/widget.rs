use std::sync::atomic::Ordering;

use ratatui::{
    widgets::{Paragraph, Block, Borders, List, ListItem},
    text::{Line, Span},
    style::{Color, Modifier, Style},
    layout::Alignment,
};

use crate::{
    shared::{core_config::Config, stats_data::WorkingLoopData},
    tui::data::{ActiveWindow, Setting, SettingKind, SettingsView}
};

pub const ASCII_TITLE: &[&str] = &[
"    __          __                           __                _     ",
"   / /   ____ _/ /____  ____  _______  __   / /   ____  ____ _(_)____",
"  / /   / __ `/ __/ _ \\/ __ \\/ ___/ / / /  / /   / __ \\/ __ `/ / ___/",
" / /___/ /_/ / /_/  __/ / / / /__/ /_/ /  / /___/ /_/ / /_/ / / /__  ",
"/_____/\\__,_/\\__/\\___/_/ /_/\\___/\\__, /  /_____/\\____/\\__, /_/\\___/  ",
"                                /____/               /____/          ",
];

pub fn title_widget() -> Paragraph<'static> {
    let lines: Vec<Line> = ASCII_TITLE
        .iter()
        .map(|&l| {
            Line::from(Span::styled(
                l,
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            ))
        })
        .collect();

    Paragraph::new(lines)
        .alignment(Alignment::Center)
        .block(Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan)))
}

pub fn menu_widget(menu_items: Vec<&'static str>, active_window: &ActiveWindow) -> List<'static> {
    let items: Vec<ListItem> = menu_items
        .iter()
        .enumerate()
        .map(|(i, m)| {
            ListItem::new(Line::from(Span::styled(*m, Style::default().fg(Color::White))))
        })
        .collect();

    List::new(items)
        .highlight_symbol("-> ")
        .highlight_style(Style::default().bg(Color::Rgb(209, 28, 235)))
        .block(Block::default()
            .borders(Borders::ALL)
            .title("Actions")
            .border_style(if *active_window == ActiveWindow::Menu {
                Style::default().fg(Color::Rgb(209, 28, 235)) // unfocused
            } else {
                Style::default().fg(Color::Cyan) // focused
            })
            )
}

pub fn stats_widget(live_data: &WorkingLoopData, last_rx_packets_count: &mut u64, last_tx_packets_count: &mut u64) -> Paragraph<'static> {

    let rx = live_data.rx_packets.load(Ordering::Relaxed);
    let tx = live_data.tx_packets.load(Ordering::Relaxed);

    let running = live_data.running.load(Ordering::Relaxed);
    let state = if running {
       format!(" --- 🟢 Connected to wireguard server ---").to_string() 
    } else  {
       format!(" --- 🔴 Disconnected of wireguard server ---").to_string()
    };

    let tx_s :u64 = (tx - *last_tx_packets_count)/1000;
    let rx_s :u64 = (rx - *last_rx_packets_count)/1000;
    *last_rx_packets_count = rx;
    *last_tx_packets_count = tx;

    Paragraph::new(vec![
        Line::from(state),
        Line::from(format!("       RX kBytes/s: {} | TX kBytes/s: {}", rx_s, tx_s )),
        Line::from(format!("   Total RX kBytes: {} | Total TX kBytes: {}", rx/1000, tx/1000 )),
    ])

    .block(Block::default().borders(Borders::ALL).title(" Stats 📊 ").border_style(Style::default().fg(Color::Cyan)))
    .alignment(Alignment::Left)
}

pub fn info_widget(status: &str) -> Paragraph<'_> {
    Paragraph::new(Line::from(Span::styled(
        status,
        Style::default().fg(Color::Yellow),
    )))
    .alignment(Alignment::Center)
    .block(Block::default().borders(Borders::ALL).title("Info").border_style(Style::default().fg(Color::Cyan)))
}

pub fn logs_widget(logs: &[String]) -> Paragraph<'static> {

    let lines: Vec<Line> = logs.iter().map(|l| Line::from(l.clone())).collect();

    Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL).title(" Logs 📜 ").border_style(Style::default().fg(Color::Cyan)))
        .alignment(Alignment::Left)
}


pub fn widget_settings<'a>(
    settings_view: &SettingsView,
    active_window: &ActiveWindow,
) -> List<'a> {

    let selected_row =  settings_view.list_state.selected().unwrap_or(0);

    let items: Vec<ListItem> = settings_view
        .settings
        .iter()
        .enumerate()
        .map(|(i, setting)| {
            let ui_state = &settings_view.ui_states[i];
            let is_selected_row = i == selected_row;

            let mut spans = vec![Span::styled(
                format!("{:<25}", setting.label),
                Style::default().fg(Color::Yellow),
            )];

            match &setting.kind {
                SettingKind::Modifiable(val) => {
                    for (ci, ch) in val.chars().enumerate() {
                        if is_selected_row && ci == ui_state.cursor_position {
                            spans.push(Span::styled(
                                ch.to_string(),
                                Style::default()
                                    .bg(Color::Yellow)
                                    .fg(Color::Black)
                                    .add_modifier(Modifier::BOLD),
                            ));
                        } else {
                            spans.push(Span::raw(ch.to_string()));
                        }
                    }
                }
                SettingKind::Array(bytes) => {
                    for (bi, b) in bytes.iter().enumerate() {
                        let byte_str = format!("{:02X}", b);
                        if is_selected_row && bi == ui_state.cursor_position {
                            spans.push(Span::styled(
                                byte_str,
                                Style::default()
                                    .bg(Color::Yellow)
                                    .fg(Color::Black)
                                    .add_modifier(Modifier::BOLD),
                            ));
                        } else {
                            spans.push(Span::raw(byte_str));
                        }
                        if bi < bytes.len() - 1 {
                            spans.push(Span::raw(":"));
                        }
                    }
                }
                SettingKind::List(options, selected_idx) => {
                    for (oi, opt) in options.iter().enumerate() {
                        let checked = if oi == *selected_idx { "x" } else { " " };
                        let text = format!("{} [{}] ", opt, checked);

                        let style = if is_selected_row && oi == ui_state.active {
                            Style::default()
                                .bg(Color::Yellow)
                                .fg(Color::Black)
                                .add_modifier(Modifier::BOLD)
                        } else {
                            Style::default().fg(Color::White)
                        };

                        spans.push(Span::styled(text, style));
                    }
                }
            }

            let line = Line::from(spans);

            ListItem::new(line).style(
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            )
        })
        .collect();

    List::new(items)
        .block(
            Block::default()
                .title("Settings")
                .borders(Borders::ALL)
                .border_style(if *active_window == ActiveWindow::Settings {
                    Style::default().fg(Color::Rgb(209, 28, 235))
                } else {
                    Style::default().fg(Color::Cyan)
                }),
        )
        .highlight_symbol("-> ")
        .highlight_style(Style::default().fg(Color::Rgb(209, 28, 235)))
}

// pub fn widget_settings<'a>(
//     settings: &Vec<Setting>,
//     active_window: &ActiveWindow,
//     open: bool
// ) -> List<'a> {
//     let items: Vec<ListItem> = settings
//         .iter()
//         .enumerate()
//         .map(|(i, setting)| {
//             let mut spans = vec![Span::styled(
//                 format!("{:<25}", setting.label),
//                 Style::default().fg(Color::Yellow),
//             )];

//             match &setting.kind {
//                 SettingKind::Modifiable(val) => {
//                                 spans.push(Span::raw(val.clone()));
//                             }
//                 SettingKind::List(options, idx) => {
//                                 let current = options.get(*idx).unwrap_or(&"");
//                                 spans.push(Span::raw(format!("{} ▼", current)));
//                             }
//                 SettingKind::Array(bytes) => {
//                 // Format as MAC-like hex string: "00:1A:2B:3C:4D:5E"
//                 let mac_str = bytes
//                     .iter()
//                     .map(|b| format!("{:02X}", b))
//                     .collect::<Vec<_>>()
//                     .join(":");
//                     spans.push(Span::raw(mac_str));
//                 }
//             }

//             let line = Line::from(spans);

//                 ListItem::new(line).style(
//                     Style::default()
//                         .fg(Color::White)
//                         .add_modifier(Modifier::BOLD),
//                 )

//         })
//         .collect();

//     List::new(items)
//         .block(
//             Block::default()
//                 .title("Settings")
//                 .borders(Borders::ALL)
//                 .border_style(if *active_window == ActiveWindow::Settings {
//                     Style::default().fg(Color::Rgb(209, 28, 235))
//                 } else {
//                     Style::default().fg(Color::Cyan)
//                 }),
//         )
//         .highlight_symbol("-> ")
//         .highlight_style(Style::default().fg(Color::Rgb(209, 28, 235)))
// }


pub fn display_config<'a>(cfg: Config, active_window: &ActiveWindow) -> List<'a>{
    let nic_mac_str = cfg.nic_mac_address
                    .iter()
                    .map(|b| format!("{:02X}", b))
                    .collect::<Vec<_>>()
                    .join(":");

    let gateway_mac_str = cfg.gateway_mac_address
                    .iter()
                    .map(|b| format!("{:02X}", b))
                    .collect::<Vec<_>>()
                    .join(":");
    
    let items: Vec<ListItem> = vec![
        ListItem::new(Line::from(Span::styled(format!("wireguard server ip adress {}", cfg.wg_server_ipv4_addr.to_string()), Style::default().fg(Color::White)))),
        ListItem::new(Line::from(Span::styled(format!("wireguard server user ip {}", cfg.wg_server_virtual_ip.to_string()), Style::default().fg(Color::White)))),
        ListItem::new(Line::from(Span::styled(format!("network card mac address {}", nic_mac_str), Style::default().fg(Color::White)))),
        ListItem::new(Line::from(Span::styled(format!("gateway mac address {}", gateway_mac_str), Style::default().fg(Color::White)))),
        ListItem::new(Line::from(Span::styled(format!("network card name {}", cfg.network_adapter_name), Style::default().fg(Color::White)))),
        ListItem::new(Line::from(Span::styled(format!("network card ipv4 address {}", cfg.network_adapter_ipv4), Style::default().fg(Color::White)))),
    ];

    List::new(items)
        .block(
            Block::default()
                .title("Settings")
                .borders(Borders::ALL)
                .border_style(if *active_window == ActiveWindow::Settings {
                    Style::default().fg(Color::Rgb(209, 28, 235))
                } else {
                    Style::default().fg(Color::Cyan)
                }),
        )
        .highlight_symbol("-> ")
        .highlight_style(Style::default().fg(Color::Rgb(209, 28, 235)))
}



pub struct ChoiceSetting<'a> {
    pub label: &'a str,
    pub choices: Vec<&'a str>,
    pub selected: usize, // which choice is "checked"
    pub active: usize,   // which choice is currently highlighted by arrow keys
}

pub fn render_choice_setting<'a>(setting: &ChoiceSetting, is_focused: bool) -> List<'a> {
    let mut spans: Vec<Span<'_>> = vec![
        Span::styled(
            format!("{}: ", setting.label),
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        ),
    ];

    for (i, choice) in setting.choices.iter().enumerate() {
        let checked = if i == setting.selected { "x" } else { " " };
        let text = format!("{} [{}] ", choice, checked);

        let style = if i == setting.active && is_focused {
            Style::default()
                .bg(Color::Yellow)
                .fg(Color::Black)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::White)
        };

        spans.push(Span::styled(text, style));
    }

    List::new(spans)
    .block(Block::default().borders(Borders::ALL))

}