use std::{fs, net::IpAddr, str::FromStr};
use serde::{Deserialize, Serialize};
use smoltcp::wire::Ipv4Address;

use crate::{common::networking::{get_physical_network_adapters, windows_retrieve_gateway_mac_addr}, tui::{data::{SettingKind, SettingsView}, logger::UiLogs}};


// This data structure is used to send/recevie with a namedPipe and using the real data type.
#[derive(Default, Debug, Clone, Deserialize, Serialize)]
pub struct Config {
    #[serde(with = "serde_ipv4")]
    pub wg_server_ipv4_addr: Ipv4Address,

    #[serde(with = "serde_ipv4")]
    pub wg_server_virtual_ip: Ipv4Address,
    
    #[serde(with = "serde_ipv4")]
    pub network_adapter_ipv4: Ipv4Address,
    
    pub public_key: String,
    pub private_key: String,
    pub network_adapter_name: String,

    pub gateway_mac_address: [u8; 6],
    pub nic_mac_address: [u8; 6],
}

// This data structure is used to display the Config type to a user interface view.
#[derive(Default, Debug, Clone, Deserialize, Serialize)]
pub struct ConfigView {
    pub wg_server_ipv4_addr: String,
    pub wg_server_virtual_ip: String,
    pub network_adapter_ipv4: String,
    pub public_key: String,
    pub private_key: String,
    pub network_adapter_name: String,
    pub gateway_mac_address: [u8; 6],
    pub nic_mac_address: [u8; 6],
}

impl ConfigView {

    pub fn new(cfg: Config) -> Self {

        ConfigView { 
            wg_server_ipv4_addr: cfg.wg_server_ipv4_addr.to_string(),
            wg_server_virtual_ip: cfg.wg_server_virtual_ip.to_string(), 
            network_adapter_ipv4: cfg.network_adapter_ipv4.to_string(), 
            public_key: cfg.public_key, 
            private_key: cfg.private_key, 
            network_adapter_name: cfg.network_adapter_name, 
            gateway_mac_address: cfg.gateway_mac_address, 
            nic_mac_address: cfg.nic_mac_address 
        }
    }

}

pub mod serde_ipv4 {
    use std::str::FromStr;

    use serde::{de, Deserializer, Serializer};

    use super::*;

    pub fn serialize<S>(addr: &Ipv4Address, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&addr.to_string())
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Ipv4Address, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Ipv4Address::from_str(&s)
            .map_err(|_| de::Error::custom(format!("Invalid IPv4 address: {}", s)))
    }
}

pub fn read_config_file(_logger: &mut UiLogs) -> Config {

    let config: Config = match fs::read_to_string("./cfg/config.yaml"){
        Ok(yaml_str) => {
            _logger.push("found a config.yaml, extracting config from this file");
            serde_yaml::from_str(&yaml_str).expect("Could not deserialize config.yaml into config")
        },
        Err(err) => {
            _logger.push("Could not find file at ./cfg/config.yaml, generating config");
            generate_config(_logger)
        },
    };

    config
}

fn mac_address_to_string(bytes: &[u8;6]) -> String {
    let result = bytes
                    .iter()
                    .map(|b| format!("{:02X}", b))
                    .collect::<Vec<_>>()
                    .join(":");

    result
}

fn generate_config(_logger: &mut UiLogs) -> Config {

    let crypto_keys = get_wireguard_crypto_keys();

    let binding = get_physical_network_adapters().unwrap();
    let adapter = binding.first().unwrap();
    let temp = match adapter.ip_addresses().first().unwrap(){
        std::net::IpAddr::V4(ipv4_addr) => {ipv4_addr.octets()},
        std::net::IpAddr::V6(ipv6_addr) => { [0,0,0,0] },
    };
    let ipaddr: Ipv4Address = Ipv4Address::from_bytes(&temp);
    let smoltcp_gateway_mac_addr = windows_retrieve_gateway_mac_addr().unwrap();
    
    let cfg = Config {
        wg_server_ipv4_addr: get_wireguard_server_address(),
        wg_server_virtual_ip: get_wireguard_user_address(),
        public_key: crypto_keys.public_key,
        private_key: crypto_keys.private_key,
        network_adapter_name: adapter.friendly_name().to_string(),
        network_adapter_ipv4: ipaddr,
        gateway_mac_address: smoltcp_gateway_mac_addr,
        nic_mac_address: adapter.physical_address().unwrap()[0..6].try_into().unwrap()
    };

    _logger.push(format!("-------------------- USER Config -------------------------------"));
    _logger.push(format!("================================================================"));
    _logger.push(format!("| [ {} ] -> Ip to the WireguardServer", cfg.wg_server_ipv4_addr));
    _logger.push(format!("| [ {} ] -> User IP to the wireguard server: ", cfg.wg_server_virtual_ip));
    _logger.push(format!("----------------------------------------------------------------"));
    _logger.push(format!("| [ {} ] -> Public Key", cfg.public_key));
    _logger.push(format!("| [ {} ] -> Private Key", cfg.private_key));
    _logger.push(format!("----------------------------------------------------------------"));
    _logger.push(format!("| [ {} ] -> Will be the network adapter selected", cfg.network_adapter_name));
    _logger.push(format!("| [ {} ] -> {} ", cfg.network_adapter_name, cfg.network_adapter_ipv4));
    _logger.push(format!("----------------------------------------------------------------"));
    _logger.push(format!("| [ {} ] -> gateway mac address ", mac_address_to_string(&cfg.gateway_mac_address)));
    _logger.push(format!("| [ {} ] -> {} mac address ", cfg.network_adapter_name, mac_address_to_string(&cfg.nic_mac_address)));
    _logger.push(format!("================================================================ \n"));

    cfg 
}

fn get_wireguard_server_address() -> Ipv4Address {
    Ipv4Address::from_bytes(&[172,252,62,2])
}

fn get_wireguard_user_address() -> Ipv4Address {
    Ipv4Address::from_bytes(&[10,0,0,3])
}

struct WGCryptoKey {
    public_key: String,
    private_key: String
}

fn get_wireguard_crypto_keys() -> WGCryptoKey {

    let cryptokeys = WGCryptoKey {
        public_key: "mYxg27vHjW/21vCArtOJ5AMrxaV9nKzaVyJ8PlT3UCg=".to_string(),
        private_key: "iHqrRx4rcAeJOQ04aGQ6xMnAB3hkXPikEnllDOhJxHY=".to_string(),
    };

    cryptokeys
}

pub fn update_config(config: &mut Config, settings_view: &SettingsView){
    
    for setting in &settings_view.settings{
        match setting.label {
            "WG Server IPv4 Addr" => {            
                if let SettingKind::Modifiable(val) = &setting.kind {
                    config.wg_server_ipv4_addr = Ipv4Address::from_str(val).unwrap();
                }
            },
            "WG Server Virtual IP" => {
                if let SettingKind::Modifiable(val) = &setting.kind {
                    config.wg_server_virtual_ip = Ipv4Address::from_str(val).unwrap();
                }
            },
            "Public Key"=> {
                if let SettingKind::Modifiable(val) = &setting.kind {
                    config.public_key = val.clone();
                }
            },
            "Private Key"=> {
                if let SettingKind::Modifiable(val) = &setting.kind {
                    config.private_key = val.clone();
                }
            }, 
            "Network Adapter Name"=> {
                if let SettingKind::List(adapters, _) = &setting.kind {
                    let friendly_name = adapters.first().unwrap().friendly_name();
                    let v4_ipaddr = match adapters.first().unwrap().ip_addresses().first().unwrap(){
                        std::net::IpAddr::V4(ipv4_addr) => {ipv4_addr.octets()},
                        std::net::IpAddr::V6(ipv6_addr) => { [0,0,0,0] },
                    };

                    config.network_adapter_name = friendly_name.to_string().clone();
                    config.network_adapter_ipv4 = Ipv4Address::from_bytes(&v4_ipaddr);
                }
            },
            "Gateway MAC Address"=> {
                if let SettingKind::Array(mac) = &setting.kind {
                    config.gateway_mac_address = *mac;
                }
            }, 
            "NIC MAC Address"=> {
                if let SettingKind::Array(mac) = &setting.kind {
                    config.nic_mac_address = *mac;
                }
            },
            _ => {}
        }
    }

} 

