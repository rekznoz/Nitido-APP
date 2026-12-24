//! Open TCP and UDP endpoints with their owning process (no elevation needed).
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use serde::Serialize;
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID,
    MIB_UDP6ROW_OWNER_PID, MIB_UDPROW_OWNER_PID, TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};

#[derive(Debug, Clone, Serialize)]
pub struct Connection {
    pub pid: u32,
    pub protocol: &'static str,
    pub local: String,
    pub remote: Option<String>,
    pub state: &'static str,
}

/// Calls a "give me the table" function until the buffer is big enough and returns its rows.
fn rows<Row: Copy>(fill: impl Fn(*mut core::ffi::c_void, *mut u32) -> u32) -> Vec<Row> {
    let mut size = 0u32;
    fill(std::ptr::null_mut(), &mut size);
    // The table can grow between the two calls, so try a few times.
    for _ in 0..4 {
        let mut buffer = vec![0u32; (size as usize).div_ceil(4) + 256];
        size = (buffer.len() * 4) as u32;
        if fill(buffer.as_mut_ptr().cast(), &mut size) != 0 {
            continue;
        }
        let count = buffer[0] as usize;
        // Every one of these tables is a u32 count followed by rows of u32-aligned fields.
        let first = buffer[1..].as_ptr().cast::<Row>();
        let available = (buffer.len() - 1) * 4 / std::mem::size_of::<Row>();
        return (0..count.min(available))
            // SAFETY: the index is within the buffer and rows are plain data.
            .map(|i| unsafe { first.add(i).read() })
            .collect();
    }
    Vec::new()
}

fn tcp<Row: Copy>(family: u16) -> Vec<Row> {
    rows(|table, size| {
        // SAFETY: the size pointer describes the table buffer (or is a size query).
        unsafe {
            GetExtendedTcpTable(
                table,
                size,
                0,
                u32::from(family),
                TCP_TABLE_OWNER_PID_ALL,
                0,
            )
        }
    })
}

fn udp<Row: Copy>(family: u16) -> Vec<Row> {
    rows(|table, size| {
        // SAFETY: as above.
        unsafe { GetExtendedUdpTable(table, size, 0, u32::from(family), UDP_TABLE_OWNER_PID, 0) }
    })
}

/// Addresses and ports arrive in network byte order.
fn v4(address: u32, port: u32) -> SocketAddr {
    SocketAddr::new(
        IpAddr::V4(Ipv4Addr::from(address.to_ne_bytes())),
        u16::from_be(port as u16),
    )
}

fn v6(address: [u8; 16], port: u32) -> SocketAddr {
    SocketAddr::new(
        IpAddr::V6(Ipv6Addr::from(address)),
        u16::from_be(port as u16),
    )
}

fn state_name(state: u32) -> &'static str {
    match state {
        1 => "CLOSED",
        2 => "LISTEN",
        3 => "SYN_SENT",
        4 => "SYN_RECEIVED",
        5 => "ESTABLISHED",
        6 => "FIN_WAIT_1",
        7 => "FIN_WAIT_2",
        8 => "CLOSE_WAIT",
        9 => "CLOSING",
        10 => "LAST_ACK",
        11 => "TIME_WAIT",
        12 => "DELETE_TCB",
        _ => "UNKNOWN",
    }
}

fn tcp_row(pid: u32, state: u32, local: SocketAddr, remote: SocketAddr) -> Connection {
    Connection {
        pid,
        protocol: "TCP",
        local: local.to_string(),
        remote: (state != 2).then(|| remote.to_string()),
        state: state_name(state),
    }
}

fn udp_row(pid: u32, local: SocketAddr) -> Connection {
    Connection {
        pid,
        protocol: "UDP",
        local: local.to_string(),
        remote: None,
        state: "",
    }
}

pub fn list() -> Vec<Connection> {
    let mut result = Vec::new();
    for row in tcp::<MIB_TCPROW_OWNER_PID>(AF_INET) {
        result.push(tcp_row(
            row.dwOwningPid,
            row.dwState,
            v4(row.dwLocalAddr, row.dwLocalPort),
            v4(row.dwRemoteAddr, row.dwRemotePort),
        ));
    }
    for row in tcp::<MIB_TCP6ROW_OWNER_PID>(AF_INET6) {
        result.push(tcp_row(
            row.dwOwningPid,
            row.dwState,
            v6(row.ucLocalAddr, row.dwLocalPort),
            v6(row.ucRemoteAddr, row.dwRemotePort),
        ));
    }
    for row in udp::<MIB_UDPROW_OWNER_PID>(AF_INET) {
        result.push(udp_row(
            row.dwOwningPid,
            v4(row.dwLocalAddr, row.dwLocalPort),
        ));
    }
    for row in udp::<MIB_UDP6ROW_OWNER_PID>(AF_INET6) {
        result.push(udp_row(
            row.dwOwningPid,
            v6(row.ucLocalAddr, row.dwLocalPort),
        ));
    }
    result
}
