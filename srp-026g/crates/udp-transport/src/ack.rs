//! Allocating compatibility API for the shared ACK codec.

pub use net_protocol::ack::{Acks, MAX_TAIL, MAX_TAIL_READ, decode, tail_for_depth};

/// Encode with the server's original allocating API. The shared codec uses
/// bounded storage; invalid lengths retain the original panic contract.
pub fn encode(bits: u128, n: usize, multi: bool) -> (u8, Vec<u8>) {
    let len = net_protocol::ack::TailLen::new(n)
        .unwrap_or_else(|| panic!("at most {MAX_TAIL} tail ack bytes"));
    let encoded = net_protocol::ack::encode(bits, len, multi);
    (encoded.header(), encoded.tail().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window from the list of `k` with `b(k) = 1`.
    fn window(back: &[usize]) -> u128 {
        back.iter().fold(1 << 127, |bits, k| bits | 1 << (127 - k))
    }

    fn datagram(bits: u128, n: usize, multi: bool, body: &[u8]) -> Vec<u8> {
        let (ack0, tail) = encode(bits, n, multi);
        let mut datagram = vec![9, 5, ack0];
        datagram.extend(body);
        datagram.extend(tail);
        datagram
    }

    #[test]
    fn the_keepalive_of_the_note_has_ack0_0x50() {
        // transport.md §9 (a): received 5, 4 and 2, so b(1) and b(3).
        assert_eq!(encode(window(&[1, 3]), 0, false), (0x50, vec![]));
        assert_eq!(
            datagram(window(&[1, 3]), 0, false, &[0xFC]),
            [9, 5, 0x50, 0xFC]
        );
    }

    #[test]
    fn the_flag_sits_in_the_terminating_byte() {
        assert_eq!(encode(1 << 127, 0, true), (0x01, vec![]));
        assert_eq!(encode(1 << 127, 1, true), (0x80, vec![0x01]));
        assert_eq!(encode(1 << 127, 2, false), (0x80, vec![0x00, 0x80]));
        // b(1) in ack0 bit 6; b(8) in t_1 bit 6; b(14) in t_1 bit 0;
        // b(15) in t_2 bit 6; b(20) in t_2 bit 1; b(21) is not carried.
        let bits = window(&[1, 8, 14, 15, 20, 21]);
        assert_eq!(encode(bits, 2, true), (0xC0, vec![0x43, 0xC1]));
        // With one tail byte t_1 terminates: b(8)..b(13) in bits 6..1.
        assert_eq!(encode(bits, 1, false), (0xC0, vec![0x40]));
    }

    #[test]
    fn eighteen_tail_bytes_are_read_and_nineteen_are_not() {
        // Every byte a continuation with all its bits: b(1)..b(126), then
        // the terminating byte's b(127) (its lower bits are past the
        // window).
        let mut datagram = vec![9, 5, 0xFF, 0xFC];
        datagram.push(0x7E); // t_18, terminating
        datagram.extend([0xFF; 17]); // t_17 .. t_1
        let acks = decode(&datagram).unwrap();
        assert_eq!(acks.tail, 18);
        assert_eq!(acks.count, 127);
        assert_eq!(acks.bits, u128::MAX);
        assert!(!acks.multi);
        // The flag is still the terminating byte's bit 0.
        datagram[4] = 0x01;
        let acks = decode(&datagram).unwrap();
        assert!(acks.multi);
        assert_eq!(acks.bits, u128::MAX << 1);
        let mut longer = vec![9, 5, 0xFF, 0xFC, 0x00];
        longer.extend([0xFF; 18]);
        assert_eq!(decode(&longer), None);
    }

    #[test]
    fn every_tail_length_round_trips() {
        // A fixed irregular pattern over all 127 back bits.
        let back: Vec<usize> = (1..=127).filter(|k| k * k % 7 < 4 || k % 5 == 0).collect();
        let bits = window(&back);
        for n in 0..=MAX_TAIL {
            for multi in [false, true] {
                let acks = decode(&datagram(bits, n, multi, &[0xFC])).unwrap();
                let carried = 7 * n + 6;
                assert_eq!(acks.tail, n);
                assert_eq!(acks.multi, multi);
                assert_eq!(acks.count as usize, carried + 1);
                let expected: Vec<usize> = back.iter().copied().filter(|k| *k <= carried).collect();
                assert_eq!(acks.bits, window(&expected), "n = {n}");
            }
        }
    }

    #[test]
    fn the_depth_picks_the_tail_length() {
        assert_eq!(tail_for_depth(0), 0);
        assert_eq!(tail_for_depth(6), 0);
        assert_eq!(tail_for_depth(7), 1);
        assert_eq!(tail_for_depth(13), 1);
        assert_eq!(tail_for_depth(14), 2);
        assert_eq!(tail_for_depth(125), 17);
        assert_eq!(tail_for_depth(127), 17);
    }

    #[test]
    fn a_broken_tail_is_rejected() {
        assert_eq!(decode(&[0, 0]), None);
        // ack0 promises a tail byte that is not there.
        assert_eq!(decode(&[0, 0, 0x80]), None);
        // Tail bytes that never terminate.
        assert_eq!(decode(&[0x80; 40]), None);
        // The shortest valid ones.
        assert!(decode(&[0, 0, 0]).is_some());
        assert_eq!(decode(&[0, 0, 0x80, 0x01]).map(|acks| acks.tail), Some(1));
    }
}
