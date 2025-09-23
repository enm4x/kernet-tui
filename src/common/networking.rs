use std::{ net::Ipv4Addr, ptr};
use ipconfig::{Adapter, IfType, OperStatus};
use windows::Win32::{
        Foundation::{ERROR_BUFFER_OVERFLOW, NO_ERROR},
        NetworkManagement::IpHelper::{
            GetAdaptersAddresses, GetIpNetTable, GAA_FLAG_INCLUDE_GATEWAYS, IP_ADAPTER_ADDRESSES_LH, MIB_IPNETTABLE
        },
        Networking::WinSock::{AF_INET, SOCKADDR_IN},
    };

pub fn get_physical_network_adapters() -> Result<Vec<Adapter>, ipconfig::error::Error> {

    let mut adapters: Vec<Adapter> = Vec::new();

    for adapter in ipconfig::get_adapters()? {
        let if_type = adapter.if_type();
        let name = adapter.friendly_name().to_lowercase();
        let desc = adapter.description().to_lowercase();

        let skip_keywords = [
            "virtual", "vethernet", "hyper-v", "virtualbox", "vpn", "loopback", "tap", "microsoft km-test"
        ];
        if skip_keywords.iter().any(|k| name.contains(k) || desc.contains(k)) {
            continue;
        }

        if if_type == IfType::EthernetCsmacd || if_type == IfType::Ieee80211 {
            if let Some(mac) = adapter.physical_address() {
                if mac[4] != 0 && adapter.oper_status() == OperStatus::IfOperStatusUp {
                    adapters.push(adapter);
                }
            }
        }
    }

    Ok(adapters)
}

fn get_default_gateway_ip() -> windows::core::Result<Option<Ipv4Addr>> {
    unsafe {
        let mut size: u32 = 0;

        // First call to get required buffer size
        let ret = GetAdaptersAddresses(
            AF_INET.0.into(),
            GAA_FLAG_INCLUDE_GATEWAYS,
            None,
            Some(ptr::null_mut()),
            &mut size,
        );

        if ret != ERROR_BUFFER_OVERFLOW.0 {
            return Err(windows::core::Error::from_thread());
        }

        // Allocate buffer for adapter list
        let mut buffer: Vec<u8> = vec![0; size as usize];
        let adapter_ptr = buffer.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;

        let ret = GetAdaptersAddresses(
            AF_INET.0.into(),
            GAA_FLAG_INCLUDE_GATEWAYS,
            None,
            Some(adapter_ptr),
            &mut size,
        );

        if ret != NO_ERROR.0 {
            return Err(windows::core::Error::from_thread());
        }

        // Walk the linked list of adapters
        let mut current = adapter_ptr;
        while !current.is_null() {
            let adapter = &*current;

            let mut gateway_addr = adapter.FirstGatewayAddress;
            while !gateway_addr.is_null() {
                let sockaddr = (*gateway_addr).Address.lpSockaddr;
                if !sockaddr.is_null() && (*sockaddr).sa_family == AF_INET {
                    let ipv4 = *(sockaddr as *const SOCKADDR_IN);
                    let octets = ipv4.sin_addr.S_un.S_un_b;
                    return Ok(Some(Ipv4Addr::new(
                        octets.s_b1,
                        octets.s_b2,
                        octets.s_b3,
                        octets.s_b4,
                    )));
                }
                gateway_addr = (*gateway_addr).Next;
            }

            current = adapter.Next;
        }
    }

    Ok(None)
}

pub fn windows_retrieve_gateway_mac_addr() -> Option<[u8; 6]> {
    unsafe {  
        let mut size = 0u32;
  
        // Get required buffer size  
        GetIpNetTable(Some(ptr::null_mut()), &mut size, true);  
        if size == 0 {  
            return None;  
        }  
        
        // Allocate buffer  
        let mut buffer = vec![0u8; size as usize];  
        let table = buffer.as_mut_ptr() as *mut MIB_IPNETTABLE;  
          
        // Get ARP table  
        if GetIpNetTable(Some(table), &mut size, true) != 0 {  
            return None;  
        }  
        
        let gateway_ip = get_default_gateway_ip().ok()??;
        //let gateway_ip = get_default_gateway()?;  
        let gateway_addr = u32::from(gateway_ip).to_be();  

        // Search for gateway in ARP table  
        let num_entries = (*table).dwNumEntries;  
        let entries = std::slice::from_raw_parts(  
            (*table).table.as_ptr(),  
            num_entries as usize  
        );
        
        for entry in entries {  
            if entry.dwAddr == gateway_addr && entry.dwPhysAddrLen == 6 {
                let mut mac = [0u8; 6];  
                mac.copy_from_slice(&entry.bPhysAddr[..6]);  
                return Some(mac);  
            }  
        }  
    }  

    None  
}