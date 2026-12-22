//! Turns message stream commands (JSON) into `LiveEvent`s.

use base64::Engine;
use serde_json::Value;

use super::api::lenient_u64;
use crate::events::{LiveEvent, GUARD_LEVEL_CAPTAIN};

const INTERACT_ENTER: u64 = 1;
const INTERACT_FOLLOW: u64 = 2;
/// Paid gifts are priced in "gold" units, 1000 per CNY.
const GOLD_PER_CNY: f64 = 1000.0;
const COIN_TYPE_GOLD: &str = "gold";

const PB_FIELD_UID: u64 = 1;
const PB_FIELD_USER_NAME: u64 = 2;
const PB_FIELD_MESSAGE_TYPE: u64 = 5;
const PB_WIRE_VARINT: u64 = 0;
const PB_WIRE_FIXED64: u64 = 1;
const PB_WIRE_BYTES: u64 = 2;
const PB_WIRE_FIXED32: u64 = 5;

pub fn parse_command(message: &Value) -> Option<LiveEvent> {
    let command = message.get("cmd")?.as_str()?;
    // Chat commands can carry a suffix such as `DANMU_MSG:4:0:2:2:2:0`.
    let name = command.split(':').next()?;
    match name {
        "DANMU_MSG" => parse_chat(message.get("info")?),
        "SEND_GIFT" => parse_gift(message.get("data")?),
        "SUPER_CHAT_MESSAGE" => parse_super_chat(message.get("data")?),
        "GUARD_BUY" => parse_guard(message.get("data")?),
        "INTERACT_WORD" => parse_interaction(message.get("data")?),
        "INTERACT_WORD_V2" => parse_interaction_v2(message.get("data")?),
        _ => None,
    }
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key)?.as_str().map(str::to_owned)
}

fn number(value: &Value, key: &str) -> Option<u64> {
    lenient_u64(value.get(key)?)
}

fn parse_chat(info: &Value) -> Option<LiveEvent> {
    let sender = info.get(2)?;
    Some(LiveEvent::Chat {
        user: sender.get(1)?.as_str()?.to_owned(),
        uid: lenient_u64(sender.get(0)?)?,
        text: info.get(1)?.as_str()?.to_owned(),
    })
}

fn gift_price_cny(data: &Value, count: u64) -> f64 {
    if data.get("coin_type").and_then(Value::as_str) != Some(COIN_TYPE_GOLD) {
        return 0.0;
    }
    let total = number(data, "total_coin")
        .or_else(|| number(data, "price").map(|price| price * count))
        .unwrap_or_default();
    total as f64 / GOLD_PER_CNY
}

fn parse_gift(data: &Value) -> Option<LiveEvent> {
    let count = number(data, "num")?;
    Some(LiveEvent::Gift {
        user: text(data, "uname")?,
        uid: number(data, "uid")?,
        gift_name: text(data, "giftName")?,
        count: u32::try_from(count).ok()?,
        price_cny: gift_price_cny(data, count),
    })
}

fn parse_super_chat(data: &Value) -> Option<LiveEvent> {
    Some(LiveEvent::SuperChat {
        user: text(data.get("user_info")?, "uname")?,
        uid: number(data, "uid")?,
        text: text(data, "message")?,
        price_cny: data.get("price")?.as_f64()?,
    })
}

fn parse_guard(data: &Value) -> Option<LiveEvent> {
    let level = u8::try_from(number(data, "guard_level")?).ok()?;
    if !(1..=GUARD_LEVEL_CAPTAIN).contains(&level) {
        return None;
    }
    Some(LiveEvent::Guard {
        user: text(data, "username")?,
        uid: number(data, "uid")?,
        level,
        months: u32::try_from(number(data, "num").unwrap_or(1)).ok()?,
    })
}

fn interaction_event(message_type: u64, user: String, uid: u64) -> Option<LiveEvent> {
    match message_type {
        INTERACT_ENTER => Some(LiveEvent::Enter { user, uid }),
        INTERACT_FOLLOW => Some(LiveEvent::Follow { user, uid }),
        _ => None,
    }
}

fn parse_interaction(data: &Value) -> Option<LiveEvent> {
    interaction_event(number(data, "msg_type")?, text(data, "uname")?, number(data, "uid")?)
}

/// The newer variant carries the same fields as a base64 protobuf message.
fn parse_interaction_v2(data: &Value) -> Option<LiveEvent> {
    let encoded = data.get("pb")?.as_str()?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(encoded).ok()?;
    let mut reader = ProtoReader { data: &bytes };
    let (mut uid, mut user, mut message_type) = (None, None, None);
    while let Some((field, value)) = reader.next_field() {
        match (field, value) {
            (PB_FIELD_UID, ProtoValue::Varint(value)) => uid = Some(value),
            (PB_FIELD_USER_NAME, ProtoValue::Bytes(value)) => {
                user = Some(String::from_utf8(value.to_vec()).ok()?);
            }
            (PB_FIELD_MESSAGE_TYPE, ProtoValue::Varint(value)) => message_type = Some(value),
            _ => {}
        }
    }
    interaction_event(message_type?, user?, uid?)
}

enum ProtoValue<'a> {
    Varint(u64),
    Bytes(&'a [u8]),
    Skipped,
}

/// Reads the top-level fields of a protobuf message; just enough for the
/// three fields needed here, so no schema or code generation is involved.
struct ProtoReader<'a> {
    data: &'a [u8],
}

impl<'a> ProtoReader<'a> {
    fn varint(&mut self) -> Option<u64> {
        let mut value = 0u64;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = self.data.split_first()?;
            self.data = rest;
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }

    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        if length > self.data.len() {
            return None;
        }
        let (taken, rest) = self.data.split_at(length);
        self.data = rest;
        Some(taken)
    }

    fn next_field(&mut self) -> Option<(u64, ProtoValue<'a>)> {
        let tag = self.varint()?;
        let value = match tag & 0x7 {
            PB_WIRE_VARINT => ProtoValue::Varint(self.varint()?),
            PB_WIRE_BYTES => {
                let length = usize::try_from(self.varint()?).ok()?;
                ProtoValue::Bytes(self.take(length)?)
            }
            PB_WIRE_FIXED64 => self.take(8).map(|_| ProtoValue::Skipped)?,
            PB_WIRE_FIXED32 => self.take(4).map(|_| ProtoValue::Skipped)?,
            _ => return None,
        };
        Some((tag >> 3, value))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn parses_chat() {
        let message = json!({
            "cmd": "DANMU_MSG",
            "dm_v2": "",
            "info": [
                [0, 1, 25, 9920249, 1723979200123u64, -1528846713, 0, "c5cc4ccd", 0, 0, 0, "", 0, "{}", "{}",
                    { "extra": "{}", "mode": 0, "show_player_type": 0, "user": { "uid": 6088969 } },
                    { "activity_identity": "", "activity_source": 0, "not_show": 0 }, 0],
                "three hundred wasted[hot]",
                [6088969, "tim1997", 0, 0, 0, 10000, 1, ""],
                [29, "medal", "anchor", 31180317, 2951253, "", 0, 16771156, 2951253, 10329087, 1, 1, 3546569288714792u64],
                [39, 0, 10512625, 42523, 2],
                ["", ""],
                0, 0, null,
                { "ct": "AFFF4206", "ts": 1723979200 },
                0, 0, null, null, 0, 1040, [49], null
            ]
        });
        assert_eq!(
            parse_command(&message),
            Some(LiveEvent::Chat { user: "tim1997".into(), uid: 6088969, text: "three hundred wasted[hot]".into() })
        );
    }

    #[test]
    fn parses_chat_with_command_suffix() {
        let message = json!({ "cmd": "DANMU_MSG:4:0:2:2:2:0", "info": [[], "hi", [7, "viewer"]] });
        assert_eq!(parse_command(&message), Some(LiveEvent::Chat { user: "viewer".into(), uid: 7, text: "hi".into() }));
    }

    fn documented_gift() -> Value {
        json!({
            "cmd": "SEND_GIFT",
            "data": {
                "action": "feed",
                "batch_combo_id": "batch:gift:combo_id:510149209:36047134:31036:1673622464.8445",
                "coin_type": "gold",
                "combo_total_coin": 100,
                "discount_price": 100,
                "giftId": 31036,
                "giftName": "little flower",
                "is_first": true,
                "num": 1,
                "price": 100,
                "receive_user_info": { "uid": 36047134, "uname": "anchor" },
                "super_gift_num": 1,
                "total_coin": 100,
                "uid": 510149209,
                "uname": "12138"
            }
        })
    }

    #[test]
    fn parses_paid_gift_with_total_price_in_cny() {
        assert_eq!(
            parse_command(&documented_gift()),
            Some(LiveEvent::Gift {
                user: "12138".into(),
                uid: 510149209,
                gift_name: "little flower".into(),
                count: 1,
                price_cny: 0.1,
            })
        );
    }

    #[test]
    fn gift_total_covers_every_item_in_the_send() {
        let mut message = documented_gift();
        message["data"]["num"] = json!(20);
        message["data"]["total_coin"] = json!(2000);
        let Some(LiveEvent::Gift { count, price_cny, .. }) = parse_command(&message) else {
            panic!("expected a gift");
        };
        assert_eq!((count, price_cny), (20, 2.0));
    }

    #[test]
    fn gift_without_total_falls_back_to_unit_price_times_count() {
        let mut message = documented_gift();
        message["data"].as_object_mut().unwrap().remove("total_coin");
        message["data"]["num"] = json!(3);
        let Some(LiveEvent::Gift { price_cny, .. }) = parse_command(&message) else {
            panic!("expected a gift");
        };
        assert!((price_cny - 0.3).abs() < 1e-9);
    }

    #[test]
    fn silver_gift_is_free() {
        let mut message = documented_gift();
        message["data"]["coin_type"] = json!("silver");
        let Some(LiveEvent::Gift { price_cny, .. }) = parse_command(&message) else {
            panic!("expected a gift");
        };
        assert_eq!(price_cny, 0.0);
    }

    #[test]
    fn parses_super_chat() {
        let message = json!({
            "cmd": "SUPER_CHAT_MESSAGE",
            "data": {
                "background_color": "#EDF5FF",
                "end_time": 1677069095,
                "gift": { "gift_id": 12000, "gift_name": "super chat", "num": 1 },
                "id": 6522809,
                "message": "perfect prediction",
                "price": 30,
                "rate": 1000,
                "start_time": 1677069035,
                "time": 60,
                "uid": 294094150,
                "user_info": { "guard_level": 3, "uname": "sender", "user_level": 6 }
            },
            "roomid": 6154037
        });
        assert_eq!(
            parse_command(&message),
            Some(LiveEvent::SuperChat {
                user: "sender".into(),
                uid: 294094150,
                text: "perfect prediction".into(),
                price_cny: 30.0,
            })
        );
    }

    fn documented_guard(level: u64) -> Value {
        json!({
            "cmd": "GUARD_BUY",
            "data": {
                "uid": 14225357,
                "username": "buyer",
                "guard_level": level,
                "num": 1,
                "price": 198000,
                "gift_id": 10003,
                "gift_name": "captain",
                "start_time": 1677069316,
                "end_time": 1677069316
            }
        })
    }

    #[test]
    fn parses_guard_purchase() {
        assert_eq!(
            parse_command(&documented_guard(3)),
            Some(LiveEvent::Guard { user: "buyer".into(), uid: 14225357, level: 3, months: 1 })
        );
    }

    #[test]
    fn ignores_guard_level_outside_known_tiers() {
        assert_eq!(parse_command(&documented_guard(0)), None);
        assert_eq!(parse_command(&documented_guard(4)), None);
    }

    fn documented_interaction(message_type: u64) -> Value {
        json!({
            "cmd": "INTERACT_WORD",
            "data": {
                "contribution": { "grade": 0 },
                "dmscore": 4,
                "identities": [1],
                "is_spread": 0,
                "msg_type": message_type,
                "roomid": 24143902,
                "timestamp": 1644563948,
                "uid": 335979315,
                "uname": "TIM_Init",
                "uname_color": ""
            }
        })
    }

    #[test]
    fn parses_enter_and_follow() {
        assert_eq!(
            parse_command(&documented_interaction(1)),
            Some(LiveEvent::Enter { user: "TIM_Init".into(), uid: 335979315 })
        );
        assert_eq!(
            parse_command(&documented_interaction(2)),
            Some(LiveEvent::Follow { user: "TIM_Init".into(), uid: 335979315 })
        );
    }

    #[test]
    fn ignores_share_interaction() {
        assert_eq!(parse_command(&documented_interaction(3)), None);
    }

    #[test]
    fn parses_documented_protobuf_interaction() {
        let message = json!({
            "cmd": "INTERACT_WORD_V2",
            "data": {
                "dmscore": 3,
                "pb": "CJTwwNEBEgpTdGFyU2VhMjQ2IgIDASgBMNWgITispaTDBkDUubHe/jJKLAiv8CkQEhoG55Sf5oCBIKS6ngYopLqeBjCkup4GOKS6ngZAAWDVoCFo9JQRYgB4gZ/v1tmc1qcYmgEAsgHPAQiU8MDRARJYCgpTdGFyU2VhMjQ2EkpodHRwczovL2kwLmhkc2xiLmNvbS9iZnMvZmFjZS8xMDliNzg3YzVmMTEzYzRhM2M3NDE1YmI5YmY2YjgyYmMzM2JjNGUyLmpwZxpnCgbnlJ/mgIEQEhikup4GIKS6ngYopLqeBjCkup4GOP/hAUgBUK/wKWD0lBF6CSNEQzZCNkI5OYIBCSNEQzZCNkI5OYoBCSNEQzZCNkI5OZIBCSNGRkZGRkZGRpoBCSM4MTAwMUY5OSICCAkyALoBAA=="
            }
        });
        assert_eq!(
            parse_command(&message),
            Some(LiveEvent::Enter { user: "StarSea246".into(), uid: 439367700 })
        );
    }

    #[test]
    fn protobuf_follow_is_recognised() {
        // uid = 7, uname = "ab", msg_type = 2
        let bytes = [0x08, 0x07, 0x12, 0x02, b'a', b'b', 0x28, 0x02];
        let message = json!({
            "cmd": "INTERACT_WORD_V2",
            "data": { "pb": base64::engine::general_purpose::STANDARD.encode(bytes) }
        });
        assert_eq!(parse_command(&message), Some(LiveEvent::Follow { user: "ab".into(), uid: 7 }));
    }

    #[test]
    fn broken_protobuf_is_ignored() {
        let message = json!({ "cmd": "INTERACT_WORD_V2", "data": { "pb": "CJTw" } });
        assert_eq!(parse_command(&message), None);
        let not_base64 = json!({ "cmd": "INTERACT_WORD_V2", "data": { "pb": "***" } });
        assert_eq!(parse_command(&not_base64), None);
    }

    #[test]
    fn ignores_unrelated_and_malformed_commands() {
        assert_eq!(parse_command(&json!({ "cmd": "WATCHED_CHANGE", "data": { "num": 1 } })), None);
        assert_eq!(parse_command(&json!({ "cmd": "DANMU_MSG", "info": [] })), None);
        assert_eq!(parse_command(&json!({ "data": {} })), None);
    }
}
