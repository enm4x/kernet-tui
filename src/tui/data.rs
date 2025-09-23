use ipconfig::Adapter;
use ratatui::widgets::ListState;

use crate::{common::networking::get_physical_network_adapters, shared::core_config::Config};


#[derive(Debug, PartialEq)]
pub enum ActiveWindow {
    Settings,
    Menu,
}

pub fn build_settings_view(config: Config, adapters: &Vec<Adapter>) -> SettingsView {

    let settings = get_settings_vec(config, &adapters);

    let ui_states = settings
        .iter()
        .enumerate()
        .map(|(i, setting)| {
            let cursor_position = match &setting.kind {
                SettingKind::Modifiable(val) => {
                    val.chars().count().saturating_sub(1) // last char index
                }
                SettingKind::Array(bytes) => {
                    bytes.len().saturating_sub(1) // last byte index
                }
                SettingKind::List(options, _) => {
                    options.len().saturating_sub(1) // last option index
                }
            };

            SettingState {
                selected: 0,
                active: 0,
                cursor_position
            }
        })
        .collect();

        let mut list_state = ListState::default();
        list_state.select(Some(0));
        
    SettingsView { settings, ui_states, list_state }
}
pub struct SettingsView<'a> { 
    pub settings: Vec<Setting<'a>>, 
    pub ui_states: Vec<SettingState>,
    pub list_state: ListState, 
}

pub struct SettingState {
    pub selected: usize, // which choice is "checked"
    pub active: usize,   // which choice is currently highlighted by arrow keys
    pub cursor_position: usize,
}

#[derive(Clone)]
pub enum SettingKind<'a> {
    Modifiable(String),             // editable text
    Array([u8; 6]),                 // editable text
    List(&'a Vec<Adapter>, usize) // list of options + selected index
}

pub struct Setting<'a> {
    pub label: &'static str,
    pub kind: SettingKind<'a>,
}

pub fn get_settings_vec(config: Config, adapters: &Vec<Adapter>) -> Vec<Setting>{
    let settings = vec![
    Setting { label: "WG Server IPv4 Addr", kind: SettingKind::Modifiable(config.wg_server_ipv4_addr.to_string().clone()) },
    Setting { label: "WG Server Virtual IP", kind: SettingKind::Modifiable(config.wg_server_virtual_ip.to_string().clone()) },
    Setting { label: "Public Key", kind: SettingKind::Modifiable(config.public_key.clone()) },
    Setting { label: "Private Key", kind: SettingKind::Modifiable(config.private_key.clone()) },
    Setting { label: "Network Adapter Name", kind: SettingKind::List(adapters, 0) },
    Setting { label: "Gateway MAC Address", kind: SettingKind::Array(config.gateway_mac_address.clone()) },
    Setting { label: "NIC MAC Address", kind: SettingKind::Array(config.nic_mac_address.clone()) },
    ];
    settings
}