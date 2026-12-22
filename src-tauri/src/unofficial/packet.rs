//! Binary framing of the live room message stream: a 16-byte header followed
//! by a body that may be plain, zlib-compressed or brotli-compressed.

use std::io::Read;

pub const HEADER_LENGTH: usize = 16;

pub const PROTOCOL_PLAIN: u16 = 0;
pub const PROTOCOL_CONTROL: u16 = 1;
pub const PROTOCOL_ZLIB: u16 = 2;
pub const PROTOCOL_BROTLI: u16 = 3;

pub const OP_HEARTBEAT: u32 = 2;
pub const OP_HEARTBEAT_REPLY: u32 = 3;
pub const OP_COMMAND: u32 = 5;
pub const OP_AUTH: u32 = 7;
pub const OP_AUTH_REPLY: u32 = 8;

const BROTLI_BUFFER_SIZE: usize = 4096;
/// Compressed packets contain packets; one level is all the server sends.
const MAX_NESTING: u8 = 2;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum PacketError {
    #[error("packet shorter than its header says")]
    Truncated,
    #[error("invalid packet header")]
    InvalidHeader,
    #[error("compressed body cannot be read")]
    Decompress,
    #[error("compressed packets nested too deep")]
    TooDeep,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packet {
    pub protocol: u16,
    pub operation: u32,
    pub body: Vec<u8>,
}

pub fn encode(protocol: u16, operation: u32, sequence: u32, body: &[u8]) -> Vec<u8> {
    let total = (HEADER_LENGTH + body.len()) as u32;
    let mut bytes = Vec::with_capacity(total as usize);
    bytes.extend_from_slice(&total.to_be_bytes());
    bytes.extend_from_slice(&(HEADER_LENGTH as u16).to_be_bytes());
    bytes.extend_from_slice(&protocol.to_be_bytes());
    bytes.extend_from_slice(&operation.to_be_bytes());
    bytes.extend_from_slice(&sequence.to_be_bytes());
    bytes.extend_from_slice(body);
    bytes
}

pub fn encode_auth(uid: u64, room_id: u64, token: &str, sequence: u32) -> Vec<u8> {
    let body = serde_json::json!({
        "uid": uid,
        "roomid": room_id,
        "protover": 3,
        "platform": "web",
        "type": 2,
        "key": token,
    });
    encode(PROTOCOL_CONTROL, OP_AUTH, sequence, body.to_string().as_bytes())
}

pub fn encode_heartbeat(sequence: u32) -> Vec<u8> {
    encode(PROTOCOL_CONTROL, OP_HEARTBEAT, sequence, b"")
}

fn read_u32(data: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([data[offset], data[offset + 1], data[offset + 2], data[offset + 3]])
}

fn read_u16(data: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([data[offset], data[offset + 1]])
}

fn inflate_zlib(body: &[u8]) -> Result<Vec<u8>, PacketError> {
    let mut inflated = Vec::new();
    flate2::read::ZlibDecoder::new(body)
        .read_to_end(&mut inflated)
        .map_err(|_| PacketError::Decompress)?;
    Ok(inflated)
}

fn inflate_brotli(body: &[u8]) -> Result<Vec<u8>, PacketError> {
    let mut inflated = Vec::new();
    brotli::Decompressor::new(body, BROTLI_BUFFER_SIZE)
        .read_to_end(&mut inflated)
        .map_err(|_| PacketError::Decompress)?;
    Ok(inflated)
}

/// Splits one WebSocket message into its packets, unpacking compressed ones.
pub fn decode(data: &[u8]) -> Result<Vec<Packet>, PacketError> {
    let mut packets = Vec::new();
    decode_into(data, 0, &mut packets)?;
    Ok(packets)
}

fn decode_into(data: &[u8], depth: u8, packets: &mut Vec<Packet>) -> Result<(), PacketError> {
    if depth >= MAX_NESTING {
        return Err(PacketError::TooDeep);
    }
    let mut offset = 0;
    while offset < data.len() {
        let rest = &data[offset..];
        if rest.len() < HEADER_LENGTH {
            return Err(PacketError::Truncated);
        }
        let total = read_u32(rest, 0) as usize;
        let header = read_u16(rest, 4) as usize;
        if header < HEADER_LENGTH || total < header {
            return Err(PacketError::InvalidHeader);
        }
        if total > rest.len() {
            return Err(PacketError::Truncated);
        }
        let protocol = read_u16(rest, 6);
        let operation = read_u32(rest, 8);
        let body = &rest[header..total];
        match protocol {
            PROTOCOL_ZLIB => decode_into(&inflate_zlib(body)?, depth + 1, packets)?,
            PROTOCOL_BROTLI => decode_into(&inflate_brotli(body)?, depth + 1, packets)?,
            _ => packets.push(Packet { protocol, operation, body: body.to_vec() }),
        }
        offset += total;
    }
    Ok(())
}

#[cfg(test)]
pub mod test_support {
    use std::io::Write;

    use super::*;

    pub fn command_packet(json: &str) -> Vec<u8> {
        encode(PROTOCOL_PLAIN, OP_COMMAND, 0, json.as_bytes())
    }

    pub fn zlib_packet(inner: &[u8]) -> Vec<u8> {
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(inner).unwrap();
        encode(PROTOCOL_ZLIB, OP_COMMAND, 0, &encoder.finish().unwrap())
    }

    pub fn brotli_packet(inner: &[u8]) -> Vec<u8> {
        let mut compressed = Vec::new();
        {
            let mut writer = brotli::CompressorWriter::new(&mut compressed, 4096, 5, 22);
            writer.write_all(inner).unwrap();
        }
        encode(PROTOCOL_BROTLI, OP_COMMAND, 0, &compressed)
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    /// The brotli sample from the documentation, as a hex dump.
    const DOCUMENTED_BROTLI_PACKET: &str = "00000086001000030000000500000000\
        8b3880000000720010000000000005000000007b22636d64223a2257415443484544\
        5f4348414e4745222c2264617461223a7b226e756d223a32323039372c2274657874\
        5f736d616c6c223a22322e32e4b887222c22746578745f6c61726765223a22322e32\
        e4b887e4baba e79c8be8bf87227d7d03";

    fn from_hex(hex: &str) -> Vec<u8> {
        let digits: Vec<u8> = hex.bytes().filter(u8::is_ascii_hexdigit).collect();
        digits
            .chunks(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }

    #[test]
    fn auth_packet_has_documented_header_and_body() {
        let bytes = encode_auth(160148624, 22608112, "token-value", 1);
        assert_eq!(read_u32(&bytes, 0) as usize, bytes.len());
        assert_eq!(&bytes[4..16], &[0x00, 0x10, 0x00, 0x01, 0x00, 0x00, 0x00, 0x07, 0x00, 0x00, 0x00, 0x01]);
        let body: serde_json::Value = serde_json::from_slice(&bytes[HEADER_LENGTH..]).unwrap();
        assert_eq!(
            body,
            serde_json::json!({
                "uid": 160148624u64, "roomid": 22608112, "protover": 3,
                "platform": "web", "type": 2, "key": "token-value"
            })
        );
    }

    #[test]
    fn heartbeat_packet_is_a_bare_header() {
        assert_eq!(
            encode_heartbeat(2),
            [0x00, 0x00, 0x00, 0x10, 0x00, 0x10, 0x00, 0x01, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x02]
        );
    }

    #[test]
    fn decodes_documented_auth_reply() {
        let bytes = from_hex("0000001a001000010000000800000001 7b22636f6465223a307d");
        let packets = decode(&bytes).unwrap();
        assert_eq!(
            packets,
            vec![Packet { protocol: PROTOCOL_CONTROL, operation: OP_AUTH_REPLY, body: b"{\"code\":0}".to_vec() }]
        );
    }

    #[test]
    fn decodes_documented_heartbeat_reply() {
        let bytes = from_hex("00000014001000010000000300000000 000009a2");
        let packets = decode(&bytes).unwrap();
        assert_eq!(packets[0].operation, OP_HEARTBEAT_REPLY);
        assert_eq!(read_u32(&packets[0].body, 0), 2466);
    }

    #[test]
    fn decodes_documented_brotli_packet() {
        let packets = decode(&from_hex(DOCUMENTED_BROTLI_PACKET)).unwrap();
        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].operation, OP_COMMAND);
        let json: serde_json::Value = serde_json::from_slice(&packets[0].body).unwrap();
        assert_eq!(json["cmd"], "WATCHED_CHANGE");
        assert_eq!(json["data"]["num"], 22097);
    }

    #[test]
    fn decodes_zlib_body() {
        let packets = decode(&zlib_packet(&command_packet(r#"{"cmd":"A"}"#))).unwrap();
        assert_eq!(packets, vec![Packet { protocol: PROTOCOL_PLAIN, operation: OP_COMMAND, body: br#"{"cmd":"A"}"#.to_vec() }]);
    }

    #[test]
    fn decodes_several_messages_in_one_brotli_packet() {
        let inner = [command_packet(r#"{"cmd":"A"}"#), command_packet(r#"{"cmd":"B"}"#), command_packet(r#"{"cmd":"C"}"#)].concat();
        let packets = decode(&brotli_packet(&inner)).unwrap();
        let bodies: Vec<&[u8]> = packets.iter().map(|packet| packet.body.as_slice()).collect();
        assert_eq!(bodies, [br#"{"cmd":"A"}"#, br#"{"cmd":"B"}"#, br#"{"cmd":"C"}"#]);
    }

    #[test]
    fn decodes_packets_sent_back_to_back() {
        let data = [command_packet("{}"), zlib_packet(&command_packet("[]")), encode_heartbeat(0)].concat();
        let operations: Vec<u32> = decode(&data).unwrap().iter().map(|packet| packet.operation).collect();
        assert_eq!(operations, [OP_COMMAND, OP_COMMAND, OP_HEARTBEAT]);
    }

    #[test]
    fn rejects_truncated_and_malformed_data() {
        assert_eq!(decode(&[0, 0, 0]), Err(PacketError::Truncated));
        let mut short = command_packet("{}");
        short.pop();
        assert_eq!(decode(&short), Err(PacketError::Truncated));
        let mut bad_header = command_packet("{}");
        bad_header[5] = 4;
        assert_eq!(decode(&bad_header), Err(PacketError::InvalidHeader));
        assert_eq!(decode(&encode(PROTOCOL_ZLIB, OP_COMMAND, 0, b"not zlib")), Err(PacketError::Decompress));
    }

    #[test]
    fn rejects_compressed_packets_nested_too_deep() {
        let nested = zlib_packet(&zlib_packet(&command_packet("{}")));
        assert_eq!(decode(&nested), Err(PacketError::TooDeep));
    }
}
