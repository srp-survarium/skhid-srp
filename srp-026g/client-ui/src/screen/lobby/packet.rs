//! Only owned values cross the two anonymous pipes. A packet is bounded
//! independently of the queue, including its object count and recursion.
//! Decode the whole packet before handling a callback. Neither pipe can
//! then block waiting to write while the other endpoint is writing.
#![forbid(unsafe_code)]

use super::super::IN_FLIGHT;
use crate::{
    Error, Result, Value,
    arguments::{MAX_STRING_BYTES, Payload},
};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
};

// Named arrays become a pair of items and properties, so a resolved
// argument may use twice the depth of the original object graph.
const DEPTH: usize = 96;
const MAX_PACKET: usize = IN_FLIGHT + 1024 * 1024;
const MAX_VALUES: usize = IN_FLIGHT / 64;
pub(super) const BAD: Error = Error::Movie("invalid lobby pipe message");

pub(super) fn read_word(source: &mut impl Read) -> Result<u32> {
    let mut word = [0; 4];
    source.read_exact(&mut word)?;
    Ok(u32::from_le_bytes(word))
}

pub(super) fn read_bytes(source: &mut impl Read, limit: usize) -> Result<Vec<u8>> {
    let size = read_word(source)? as usize;
    if size > limit {
        return Err(BAD);
    }
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(size).map_err(|_| Error::Memory)?;
    bytes.resize(size, 0);
    source.read_exact(&mut bytes)?;
    Ok(bytes)
}

pub(super) fn send_bytes(to: &mut impl Write, bytes: &[u8]) -> Result<()> {
    to.write_all(&u32::try_from(bytes.len()).map_err(|_| BAD)?.to_le_bytes())?;
    to.write_all(bytes)?;
    to.flush()?;
    Ok(())
}

#[derive(Default)]
pub(super) struct Packet(Vec<u8>);

impl Packet {
    pub fn send(&self, to: &mut impl Write) -> Result<()> {
        if self.0.len() > MAX_PACKET {
            return Err(BAD);
        }
        send_bytes(to, &self.0)
    }

    pub fn receive(from: &mut impl Read) -> Result<Self> {
        read_bytes(from, MAX_PACKET).map(Self)
    }

    pub fn reader(&self) -> Reader<'_> {
        Reader {
            bytes: &self.0,
            left: MAX_VALUES,
        }
    }

    pub fn byte(&mut self, tag: u8) {
        self.0.push(tag);
    }

    pub fn word(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    pub fn count(&mut self, n: usize) -> Result<()> {
        self.word(u32::try_from(n).map_err(|_| BAD)?);
        Ok(())
    }

    pub fn string(&mut self, v: &str) -> Result<()> {
        if v.len() > MAX_STRING_BYTES || self.0.len() + v.len() > MAX_PACKET {
            return Err(BAD);
        }
        self.count(v.len())?;
        self.0.extend_from_slice(v.as_bytes());
        Ok(())
    }

    pub fn values(&mut self, items: &[Value]) -> Result<()> {
        self.items(items, DEPTH)
    }

    fn items(&mut self, items: &[Value], depth: usize) -> Result<()> {
        self.count(items.len())?;
        for v in items {
            self.value(v, depth)?;
        }
        Ok(())
    }

    fn value(&mut self, v: &Value, depth: usize) -> Result<()> {
        let next = depth.checked_sub(1).ok_or(BAD)?;
        if self.0.len() >= MAX_PACKET {
            return Err(BAD);
        }
        match v {
            Value::Undefined => self.byte(0),
            Value::Null => self.byte(1),
            Value::Bool(false) => self.byte(2),
            Value::Bool(true) => self.byte(3),
            Value::Number(n) => {
                self.byte(4);
                self.0.extend_from_slice(&n.to_le_bytes());
            }
            Value::String(s) => {
                self.byte(5);
                self.string(s)?;
            }
            Value::List(items) => {
                self.byte(6);
                self.items(items, next)?;
            }
            Value::Object(props) => {
                self.byte(7);
                self.count(props.len())?;
                for (k, v) in props {
                    self.string(k)?;
                    self.value(v, next)?;
                }
            }
        }
        Ok(())
    }

    pub fn payload(&mut self, args: &Payload) -> Result<()> {
        self.byte(u8::from(matches!(args, Payload::WithMembers(_))));
        self.values(args.values())
    }
}

pub(super) struct Reader<'a> {
    bytes: &'a [u8],
    left: usize,
}

impl Reader<'_> {
    pub fn finish(self) -> Result<()> {
        if self.bytes.is_empty() {
            Ok(())
        } else {
            Err(BAD)
        }
    }

    fn fixed<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (data, rest) = self.bytes.split_first_chunk().ok_or(BAD)?;
        self.bytes = rest;
        Ok(*data)
    }

    pub fn byte(&mut self) -> Result<u8> {
        Ok(self.fixed::<1>()?[0])
    }

    pub fn flag(&mut self) -> Result<bool> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(BAD),
        }
    }

    pub fn word(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.fixed()?))
    }

    pub fn count(&mut self, limit: usize) -> Result<usize> {
        let count = self.word()? as usize;
        if count > limit || count > self.bytes.len() {
            return Err(BAD);
        }
        Ok(count)
    }

    pub fn string(&mut self) -> Result<String> {
        let n = self.count(MAX_STRING_BYTES)?;
        let (data, rest) = self.bytes.split_at(n);
        self.bytes = rest;
        Ok(std::str::from_utf8(data).map_err(|_| BAD)?.to_owned())
    }

    pub fn values(&mut self) -> Result<Vec<Value>> {
        self.items(DEPTH)
    }

    fn items(&mut self, depth: usize) -> Result<Vec<Value>> {
        let n = self.count(self.left)?;
        (0..n).map(|_| self.value(depth)).collect()
    }

    fn value(&mut self, depth: usize) -> Result<Value> {
        let next = depth.checked_sub(1).ok_or(BAD)?;
        self.left = self.left.checked_sub(1).ok_or(BAD)?;
        Ok(match self.byte()? {
            0 => Value::Undefined,
            1 => Value::Null,
            2 => Value::Bool(false),
            3 => Value::Bool(true),
            4 => Value::Number(f64::from_le_bytes(self.fixed()?)),
            5 => Value::String(self.string()?),
            6 => Value::List(self.items(next)?),
            7 => {
                let mut props = BTreeMap::new();
                for _ in 0..self.count(self.left)? {
                    if props.insert(self.string()?, self.value(next)?).is_some() {
                        return Err(BAD);
                    }
                }
                Value::Object(props)
            }
            _ => return Err(BAD),
        })
    }

    pub fn payload(&mut self) -> Result<Payload> {
        if self.flag()? {
            Ok(Payload::WithMembers(self.values()?))
        } else {
            Ok(Payload::Plain(self.values()?))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_values_cross_without_text_or_number_conversions() {
        let args = Payload::WithMembers(vec![
            Value::Object(BTreeMap::from([(
                "ж".into(),
                Value::List(vec![
                    Value::Undefined,
                    Value::Null,
                    Value::Bool(true),
                    Value::Number(-0.0),
                    Value::String("ї\0🎮".into()),
                ]),
            )])),
            Value::Number(f64::NEG_INFINITY),
        ]);
        let mut packet = Packet::default();
        packet.payload(&args).unwrap();
        packet
            .values(&[Value::Number(f64::from_bits(0xfff8_0000_0000_0001))])
            .unwrap();
        let mut pipe = vec![];
        packet.send(&mut pipe).unwrap();
        for end in 0..pipe.len() {
            assert!(Packet::receive(&mut &pipe[..end]).is_err());
        }
        let packet = Packet::receive(&mut pipe.as_slice()).unwrap();
        let mut data = packet.reader();
        assert_eq!(data.payload().unwrap(), args);
        assert!(
            matches!(data.values().unwrap().as_slice(), [Value::Number(v)] if v.to_bits()==0xfff8_0000_0000_0001)
        );
        data.finish().unwrap();
    }
    #[test]
    fn refusal_before_an_unbounded_allocation_or_recursion() {
        assert!(Packet::receive(&mut &u32::MAX.to_le_bytes()[..]).is_err());
        for v in [
            vec![255; 4],
            vec![1, 0, 0, 0, 100],
            vec![1, 0, 0, 0, 5, 1, 0, 0, 0, 255],
        ] {
            assert!(Packet(v).reader().values().is_err());
        }
        let mut data = Packet::default();
        for _ in 0..=DEPTH {
            data.word(1);
            data.byte(6);
        }
        data.word(0);
        assert!(data.reader().values().is_err());
        assert!(Packet(vec![2]).reader().flag().is_err());
        assert!(Packet(vec![1]).reader().finish().is_err());
    }
}
