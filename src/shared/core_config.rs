use std::fs;
use serde::{Deserialize, Serialize};
use smoltcp::wire::Ipv4Address;

use crate::tui::logger::UiLogs;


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

pub fn read_and_set_config(_logger: &mut UiLogs) -> Config {
    let yaml_str = fs::read_to_string("./cfg/config.yaml").expect("could not find config.yaml");
    let config: Config = serde_yaml::from_str(&yaml_str).expect("Could not deserialize config.yaml into config");

    let cfg = Config {
        wg_server_ipv4_addr: config.wg_server_ipv4_addr,
        wg_server_virtual_ip: config.wg_server_virtual_ip,
        public_key: config.public_key,
        private_key: config.private_key,
        network_adapter_name: config.network_adapter_name,
        network_adapter_ipv4: config.network_adapter_ipv4,
        gateway_mac_address: config.gateway_mac_address,
        nic_mac_address: config.nic_mac_address
    };

    // logger.push(format!("-------------------- USER Config -------------------------------"));
    // logger.push(format!("================================================================"));
    // logger.push(format!("| [ {} ] -> Ip to the WireguardServer", cfg.wg_server_ipv4_addr));
    // logger.push(format!("| [ {} ] -> User inner packet Virtual IP: ", cfg.wg_server_virtual_ip));
    // logger.push(format!("----------------------------------------------------------------"));
    // logger.push(format!("| [ {} ] -> Public Key", cfg.public_key));
    // logger.push(format!("| [ {} ] -> Private Key", cfg.private_key));
    // logger.push(format!("----------------------------------------------------------------"));
    // logger.push(format!("| [ {} ] -> Will be the network adapter selected", cfg.network_adapter_name));
    // logger.push(format!("| [ {} ] -> {} ", cfg.network_adapter_name, cfg.network_adapter_ipv4));
    // logger.push(format!("================================================================ \n"));

    cfg
}
