use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::shared::core_config::Config;

//////////////////////////////////////////////////////////////////////////////////////////////
// DATA Section
//
#[derive(Serialize, Deserialize, Debug)]
pub enum ActionResult {
    Success(String),
    NetworkError,
    InvalidConfig,
    Error(String),
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Stats {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

#[derive(Serialize, Deserialize, Debug)]
pub enum Action {
    Start(Config),
    Stop,
    Quit,
}

#[derive(Serialize, Deserialize, Debug)]
pub enum Message {
    Config(Config),
    StatsRequest,
    StatsResponse(Stats),
    Action(Action),
    ActionResult(ActionResult),
}

//////////////////////////////////////////////////////////////////////////////////////////////
// FUNCTIONS section
//
pub async fn send_message<W>(writer: &mut W, msg: &Message) -> Result<(), std::io::Error>
where
    W: AsyncWriteExt + Unpin,
{
    let data = bincode::serialize(msg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

    let len = data.len() as u32;

    writer.write_all(&len.to_le_bytes()).await?;
    writer.write_all(&data).await?;
    Ok(())
}

pub async fn recv_message<R>(reader: &mut R) -> Result<Message, std::io::Error>
where
    R: AsyncReadExt + Unpin,
{
    // 1) Read the 4-byte little-endian length prefix.
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf).await?;
    let len = u32::from_le_bytes(len_buf) as usize;

    // 2) Read exactly `len` bytes of payload.
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).await?;

    // 3) Decode the payload as your Message using bincode (binary, no JSON).
    let msg: Message = bincode::deserialize(&buf)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

    Ok(msg)
}