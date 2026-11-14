use keyknob_core::frame::*;
use keyknob_core::Error;

#[test]
fn write_single_packet_header() {
    let p = encode_write(0x03, 1, &[0xAA; 512]).unwrap();
    assert_eq!(p.len(), 1);
    assert_eq!(&p[0][..8], &[0x06, 0x03, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02]);
    assert_eq!(p[0][8], 0xAA);
    assert_eq!(p[0][519], 0xAA);
}

#[test]
fn write_splits_and_indexes() {
    let p = encode_write(0x05, 0, &[1u8; 1100]).unwrap();
    assert_eq!(p.len(), 3);
    assert_eq!((p[2][4], p[2][5]), (3, 2));
    assert_eq!(u16::from_le_bytes([p[2][6], p[2][7]]), 76);
    assert!(p[2][8 + 76..].iter().all(|&b| b == 0));
}

#[test]
fn write_rejects_empty() {
    assert!(matches!(encode_write(3, 0, &[]), Err(Error::EmptyPayload)));
}

#[test]
fn read_request_sets_high_bit() {
    // the request carries the length we want back (vendor: 06 84 00 00 01 00 80 00)
    let r = encode_read_request(0x03, 2, 512);
    assert_eq!(&r[..8], &[0x06, 0x83, 0x02, 0, 1, 0, 0x00, 0x02]);
    assert_eq!(&encode_read_request(0x04, 0, 128)[..8], &[0x06, 0x84, 0, 0, 1, 0, 0x80, 0]);
    assert_eq!(r.len(), 520);
}

#[test]
fn decode_ok() {
    let mut b = [0u8; 520];
    b[0] = 6;
    b[1] = 0x83;
    b[6] = 4;
    b[8..12].copy_from_slice(&[1, 2, 3, 4]);
    assert_eq!(decode_reply(0x03, 4, &b).unwrap(), vec![1, 2, 3, 4]);
    // the payload length comes from what we asked for, not the reply header
    b[6] = 0;
    assert_eq!(decode_reply(0x03, 4, &b).unwrap(), vec![1, 2, 3, 4]);
}

#[test]
fn decode_rejects_wrong_cmd_bad_len_bad_id() {
    let mut b = [0u8; 520];
    b[0] = 6;
    b[1] = 0x84;
    b[6] = 4;
    assert!(matches!(decode_reply(0x03, 4, &b), Err(Error::BadReply(_))));
    b[1] = 0x83;
    assert!(matches!(decode_reply(0x03, 513, &b), Err(Error::BadReply(_))));
    // the 8-byte echo the real board sent when we asked for 0 bytes
    assert!(matches!(decode_reply(0x03, 512, &b[..8]), Err(Error::BadReply(_))));
    b[0] = 0x05;
    assert!(matches!(decode_reply(0x03, 4, &b), Err(Error::BadReply(_))));
}
